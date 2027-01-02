// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded images and snapshot pins for the anonymous listing trial.

use core::mem::size_of;
use core::time::Duration;
use ironafs_budget::{Account, Reservation};
use ironafs_proto::{DataVersion, Decision, FileId, ObjectKind, Operation, Uniquifier, Vnode};
use ironafs_proto::{VolumeId, directory::DirectoryEntry};
use ironafs_time::{BootDeadline, BootInstant};
use ironafs_vfs::{BindingId, ContextId, HandleId, VfsError};

use crate::funded::Funded;
use crate::location::{LOCATION_WORDS, LocationUse, TrialLocation};
use crate::proof::{CacheKey, Fence, LiveFence, RetainedProof};
use crate::routes::Routes;

mod combined;

#[cfg(test)]
pub(crate) mod tests;

pub use combined::{
    CheckedDirectoryStatus, CombinedDirectories, CombinedFillReply, DirectoryLimits, FillInput,
    FixedCombinedDirectories, NameAnswer,
};

/// Total trial byte allowance, including the fresh comparison buffer.
pub const TRIAL_BYTES: usize = 224 * 1024;
const MAX_IMAGE_BYTES: usize = 51_200;
const MAX_INDEX: usize = 1_600;
const IMAGE_BYTES: usize = MAX_IMAGE_BYTES + MAX_INDEX * size_of::<IndexRecord>();
const MAX_OPENS: usize = 8;
const MAX_PINS: usize = 4;
const FIRST_SEND_CAP: Duration = Duration::from_secs(30);

/// A checked status bound to the requested reader and incarnation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirectoryStatus {
    /// Private cache key of the caller and checked file.
    pub key: CacheKey,
    /// The owner's incarnation identity.
    pub incarnation: u64,
    /// Checked kind, or `None` when the checked status has an unsupported kind.
    pub kind: Option<ObjectKind>,
    /// Whole-object extent.
    pub extent: u64,
    /// Version of the bytes.
    pub version: DataVersion,
}

impl DirectoryStatus {
    fn same_object(self, other: Self) -> bool {
        self.key == other.key && self.incarnation == other.incarnation
    }

    fn conflicts(self, observed: Self, decision: Decision) -> bool {
        self.same_object(observed) && (self != observed || decision != Decision::Granted)
    }

    fn comparable(self, other: Self) -> bool {
        self.same_object(other) && self.version == other.version
    }

    fn data_proof(
        self,
        proof: &RetainedProof,
        operation: Operation,
        live: &LiveProofs,
        cap: Duration,
    ) -> Option<RetainedProof> {
        let proof = proof.with_first_send_cap(cap, live.now)?;
        (proof.has_data()
            && proof.is_for(self.incarnation, self.version)
            && proof.matches(live.key, operation, &live.current, live.now))
        .then_some(proof)
    }
}

/// One checked name's byte range and identity in enumeration order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexRecord {
    /// Start of the name in the checked bytes.
    pub offset: u32,
    /// Octet count of the name.
    pub length: u16,
    /// Vnode within the directory's volume.
    pub vnode: Vnode,
    /// Uniquifier of the vnode.
    pub uniquifier: Uniquifier,
}

impl IndexRecord {
    /// Reads this entry within the supplied directory bytes.
    #[must_use]
    pub fn entry(self, bytes: &[u8], volume: VolumeId) -> Option<DirectoryEntry<'_>> {
        Some(DirectoryEntry {
            name: bytes.get(self.range()?)?,
            id: FileId {
                volume,
                vnode: self.vnode,
                uniquifier: self.uniquifier,
            },
        })
    }

    fn range(self) -> Option<core::ops::Range<usize>> {
        if self.length == 0 {
            return None;
        }
        let start = usize::try_from(self.offset).ok()?;
        Some(start..start.checked_add(usize::from(self.length))?)
    }

    fn fits(self, length: usize) -> bool {
        self.range().is_some_and(|range| range.end <= length)
    }
}

/// Live checks supplied by the owner for a local page or a kept Start.
#[derive(Clone, Copy, Debug)]
pub struct LiveProofs {
    /// Reader and binding of the current open.
    pub key: CacheKey,
    /// Current count, period and live links and permits for this route.
    pub current: LiveFence,
    /// Fresh valid sample of the serving boot clock for this check.
    pub now: BootInstant,
    /// Whether the owner verified the handle's own listing right.
    pub open_right: bool,
}

/// Where a status supplied listing authority.
#[derive(Clone, Copy, Debug)]
enum StatusPhase {
    Planning(Option<HandleId>),
    Data {
        handle: Option<HandleId>,
        operation: Operation,
        length: usize,
    },
}

impl StatusPhase {
    fn continuation(self) -> Option<HandleId> {
        match self {
            Self::Planning(handle) | Self::Data { handle, .. } => handle,
        }
    }

    fn refuses(self, decision: Decision) -> bool {
        decision == Decision::Denied
            || (matches!(self, Self::Data { .. }) && decision == Decision::Undecided)
    }

    /// Planning has no whole bytes and may leave listing authority undecided.
    fn stales(
        self,
        decision: Decision,
        pinned: Option<DirectoryStatus>,
        status: DirectoryStatus,
        lower: bool,
    ) -> bool {
        match self {
            Self::Planning(Some(_)) => {
                decision == Decision::Granted
                    && pinned.is_none_or(|kept| {
                        !kept.same_object(status)
                            || kept.version != status.version
                            || (lower && kept.extent == status.extent)
                    })
            }
            Self::Data {
                handle: Some(_), ..
            } => lower || pinned != Some(status),
            _ => false,
        }
    }
}

/// The result of applying checked evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservationUse {
    /// Continue using the checked evidence. Admission kept the open and
    /// Start staging kept a candidate, subject to the last check.
    Proceed,
    /// Continue only with this request's fresh authority, if it permits
    /// a reply. No open or image was installed by this call.
    FreshOnly,
    /// Hold a refusal that applies to the operation for its last check.
    /// An `Access` refusal from [`DirectoryStore::observe_status`] applies
    /// only when the operation needs listing on the observed object.
    Reject(VfsError),
    /// The owner advances the count once, finishes every handle and its
    /// cookies immediately, and answers `Stale` without retry. Keep the
    /// deciding evidence for the last check.
    Retire,
}

/// The result of checking a kept snapshot for a local page.
#[derive(Debug)]
pub enum LocalPage<'a> {
    /// The current image. Recheck at claim before writing.
    Page(ImageView<'a>),
    /// A live snapshot needs fresh revalidation, including at EOF.
    Revalidate,
    /// The snapshot is ended or unknown. Answer `Stale` before any call.
    Stale,
}

/// Inputs for the current fill. Follow the
/// [data reply checks](DirectoryStore#submitting-data-replies) before submission.
#[derive(Clone, Copy, Debug)]
pub struct FillReply<'a> {
    /// Checked data status.
    pub status: DirectoryStatus,
    /// Listing decision from the data status.
    pub decision: Decision,
    /// Valid whole bytes supplied in the fresh buffer.
    pub length: usize,
    /// Checked records, including dots, in directory order.
    pub index: &'a [IndexRecord],
    /// Retained proof of the location pair, planning and data grants.
    pub proof: RetainedProof,
    /// Current checks for the open and fill.
    pub live: LiveProofs,
}

/// An immutable image borrow, with the complete bytes and index.
#[derive(Debug)]
pub struct ImageView<'a> {
    bytes: &'a [u8],
    index: &'a [IndexRecord],
    end: BootDeadline,
}

impl ImageView<'_> {
    /// The earliest applicable retained bound for this view.
    #[must_use]
    pub const fn end(&self) -> BootDeadline {
        self.end
    }

    /// The checked directory bytes.
    #[must_use]
    pub const fn bytes(&self) -> &[u8] {
        self.bytes
    }

    /// The checked records in directory order, including dots.
    #[must_use]
    pub const fn index(&self) -> &[IndexRecord] {
        self.index
    }
}

#[derive(Debug)]
struct Image<'a> {
    status: DirectoryStatus,
    proof: RetainedProof,
    age: u64,
    defeated: bool,
    bytes: Funded<'a, u8>,
    index: Funded<'a, IndexRecord>,
}

impl Image<'_> {
    fn comparison(&self) -> Comparison<'_> {
        Comparison {
            status: self.status,
            fence: self.proof.fence(),
            bytes: &self.bytes.storage,
        }
    }

    fn view(&self) -> ImageView<'_> {
        ImageView {
            bytes: &self.bytes.storage,
            index: &self.index.storage,
            end: self.proof.expires(),
        }
    }

    fn eligible(&self, open: &Open, live: &LiveProofs) -> bool {
        open.status == self.status
            && self.proof.operation() == Operation::ReadDirectory
            && self.is_live(live)
    }

    fn is_live(&self, live: &LiveProofs) -> bool {
        !self.defeated
            && self.proof.matches(
                self.status.key,
                self.proof.operation(),
                &live.current,
                live.now,
            )
    }
}

struct Comparison<'a> {
    status: DirectoryStatus,
    fence: Fence,
    bytes: &'a [u8],
}

impl Comparison<'_> {
    fn check(
        stored: impl Iterator<Item = Self>,
        status: DirectoryStatus,
        fence: Fence,
        bytes: Result<Option<&[u8]>, ObservationUse>,
    ) -> Result<bool, ObservationUse> {
        let mut lower = false;
        let mut different = false;
        for image in stored {
            if image.status.same_object(status) && status.version.0 < image.status.version.0 {
                if image.fence != fence {
                    return Err(ObservationUse::Retire);
                }
                lower = true;
            }
            if let Ok(Some(bytes)) = bytes
                && image.status.comparable(status)
                && (image.status.extent != status.extent || image.bytes != bytes)
            {
                different = true;
            }
        }
        if different {
            return Err(ObservationUse::Retire);
        }
        bytes.map(|_| lower)
    }
}

#[derive(Clone, Copy, Debug)]
struct Open {
    handle: HandleId,
    status: DirectoryStatus,
    proof: RetainedProof,
    defeated: bool,
}

impl Open {
    fn page_end(&self, image: &RetainedProof, live: &LiveProofs) -> BootDeadline {
        self.proof
            .live_bound(&live.current)
            .min(image.live_bound(&live.current))
    }
}

#[derive(Clone, Copy, Debug)]
struct Pin {
    handle: HandleId,
    slot: usize,
}

#[derive(Clone, Copy, Debug)]
enum Attempt {
    Fill {
        handle: HandleId,
        slot: Option<usize>,
        plan: DirectoryStatus,
    },
    Start {
        pin: Pin,
        staged: bool,
        claimed: bool,
    },
}

/// A run's retained listing state and fresh comparison buffer for one
/// credential context and binding.
/// The owner serializes requests and binds evidence to the current
/// request, caller, handle, file, incarnation and route. It owns fresh
/// location selection, ticket and grant checks, and handles and cookies.
/// See first mount §§5.2, 5.5, 5.6 and 5.8.
///
/// # Submitting data replies
///
/// Before any data entry point, check the reply ticket and apply the ordered
/// fetch consistency checks from first mount §5.8 point 7, using
/// `ironafs_proto::fs::FetchPlan` with the actual planning status. Never
/// submit a reply that fails the first or third row (including framing,
/// count, extent or required agreement with the planned length).
/// Submit a reply that passes the checks preceding the kind check but
/// reports another kind, including an unsupported kind. This supplies
/// status evidence for T8 and invalidation. Apply the kind refusal and
/// link retirement from §5.8 point 7. Submit otherwise consistent version
/// changes too, and enforce that section's planning-version rule when
/// deciding the answer. Keep the deciding ticket at claim.
/// Supply the decision from the reply's own status for the requested
/// operation. Before submitting a granted directory fetch, copy its whole
/// bytes to the fresh buffer. Use the checked directory decoder before
/// inspecting names or supplying an image index. Compare every checked
/// whole fetch here before reclaiming its comparison images.
///
/// # Claim and settlement
///
/// Check the handle, binding, reader, generation, incarnation, open right
/// and cookie before calls or inspecting kept bytes. Recheck the live
/// proofs after waiting and at claim. The owner performs the full last
/// check in first mount §5.2 point 7, including final drain, fresh clock
/// sample, deadline and socket gap, both policies, admission and service
/// state, and stop or cutoff. For a server-backed answer check its
/// tickets and own right. A fresh revalidation authorises only that page.
/// Reserve the page's records and cookie and fit and encode the reply
/// before claim. Treat only a complete write as accepted, then publish
/// the new snapshot and cookies. Call [`Self::end_snapshot`] after an
/// accepted fresh Start replaces a kept snapshot. An unaccepted fresh
/// Start leaves its prior pin alone. Spend every drawn mark. Under §5.5,
/// an eligible fence refusal during answer preparation permits one fresh
/// attempt on the same request after discarding the candidate; a new Start
/// draws a new mark. At claim substitute the error or stop, with no retry.
#[derive(Debug)]
pub struct DirectoryStore<'a> {
    account: &'a Account,
    context: ContextId,
    binding: BindingId,
    image_slots: usize,
    age: u64,
    chosen: Option<CacheKey>,
    location: TrialLocation,
    retired: bool,
    opens: [Option<Open>; MAX_OPENS],
    pins: [Option<Pin>; MAX_PINS],
    attempt: Option<Attempt>,
    images: [Option<Image<'a>>; 2],
    fresh: Funded<'a, u8>,
    _metadata: Reservation<'a>,
}

// The index and fixed state fit their own rows in cache §5.2.
const _: () = assert!(size_of::<IndexRecord>() <= 16);
const _: () = assert!(size_of::<Open>() <= 1024 && size_of::<Pin>() <= 1024);
const _: () = assert!(size_of::<DirectoryStore<'_>>() <= 12_288);

impl<'a> DirectoryStore<'a> {
    /// Funds the fresh buffer and fixed metadata before considering retention.
    /// Supply the process byte account, the trial's share and the single
    /// context and binding. Use this store only in the authorized trial.
    ///
    /// # Errors
    ///
    /// Returns busy if this room cannot be funded or out of range if its
    /// allocation layout cannot be represented.
    pub fn new(
        account: &'a Account,
        ceiling: usize,
        context: ContextId,
        binding: BindingId,
    ) -> Result<Self, VfsError> {
        let metadata = size_of::<Self>();
        let base = MAX_IMAGE_BYTES
            .checked_add(metadata)
            .ok_or(VfsError::OutOfRange)?;
        let room = ceiling
            .min(TRIAL_BYTES)
            .min(account.ceiling())
            .checked_sub(base)
            .ok_or(VfsError::Busy)?;
        Self::fund_fresh(
            account,
            context,
            binding,
            MAX_IMAGE_BYTES,
            metadata,
            2.min(room / IMAGE_BYTES),
        )
    }

    fn fund_fresh(
        account: &'a Account,
        context: ContextId,
        binding: BindingId,
        bytes: usize,
        metadata: usize,
        image_slots: usize,
    ) -> Result<Self, VfsError> {
        let fixed = account.reserve(metadata)?;
        let mut fresh = Funded::new(account, bytes)?;
        fresh.storage.resize(bytes, 0);
        Ok(Self {
            account,
            context,
            binding,
            image_slots,
            age: 0,
            chosen: None,
            location: TrialLocation::default(),
            retired: false,
            opens: [None; MAX_OPENS],
            pins: [None; MAX_PINS],
            attempt: None,
            images: [None, None],
            fresh,
            _metadata: fixed,
        })
    }

    /// The reserved buffer for this request's whole bytes. Write the
    /// complete reply prefix under the [data reply checks](Self#submitting-data-replies)
    /// and pass its exact length to the data entry point.
    pub fn fresh_bytes(&mut self) -> &mut [u8] {
        &mut self.fresh.storage
    }

    /// The directory chosen by the first accepted kept Start.
    #[must_use]
    pub fn chosen(&self) -> Option<FileId> {
        self.chosen.map(|key| key.file)
    }

    /// Whether any location record is present. Route using the request's
    /// freshly qualified location pair.
    #[must_use]
    pub const fn has_location(&self) -> bool {
        self.location.is_kept()
    }

    /// Before using the route or giving any entry, site or route refusal,
    /// supply all 197 raw words from the accepted, ticket-checked entry.
    /// Set `may_start` only for qualified read/write layouts whose selected
    /// site has no release flag. Independently compare the known incarnation
    /// values with all live handle copies and earlier checked entries of
    /// this request.
    /// Set `known_difference` for any such difference or a known read/write
    /// volume ID that differs from the requesting node's or handle's, even
    /// without a retained record. Apply [`LocationUse::Retire`] immediately.
    /// After retirement, a known difference still decides. Call
    /// [`Self::end_request`] at teardown before a later request can start a record.
    pub fn observe_location(
        &mut self,
        words: Option<&[u32; LOCATION_WORDS]>,
        may_start: bool,
        known_difference: bool,
    ) -> LocationUse {
        let result = self
            .location
            .observe(words, may_start && !self.retired, known_difference);
        if result == LocationUse::Retire {
            self.retire();
        }
        result
    }

    /// Call at the end of every request, including failure and stop, after
    /// settling any Start. Drops unfinished attempts and unused location
    /// evidence and clears the request's retirement latch.
    pub fn end_request(&mut self) {
        self.settle_start(false);
        self.attempt = None;
        self.clear_unused_location();
        self.retired = false;
    }

    /// Observes the open's own checked status with its positive listing
    /// decision, then tries to keep its proof. Submit the status even when
    /// no proof can be made. Submit other status decisions through
    /// [`Self::observe_status`]. For an undecided listing decision the
    /// owner refuses `open_directory` with `Access` under first mount
    /// §5.8 points 1 and 2 (case F22), subject to retirement and the last
    /// check. This operation has only the planning status to grant listing.
    /// `Proceed` keeps a granted open and `FreshOnly` leaves it on the fresh
    /// path. Apply `Reject` or `Retire` as returned.
    /// Release the record if the open is refused or its write is unaccepted.
    pub fn admit_open(
        &mut self,
        handle: HandleId,
        status: DirectoryStatus,
        proof: Option<RetainedProof>,
        live: &LiveProofs,
    ) -> ObservationUse {
        let result = self.observe_status(status, None, Decision::Granted, live.current.fence);
        if result != ObservationUse::Proceed {
            return result;
        }
        self.keep_open(handle, status, proof.as_ref(), live)
    }

    fn keep_open(
        &mut self,
        handle: HandleId,
        status: DirectoryStatus,
        proof: Option<&RetainedProof>,
        live: &LiveProofs,
    ) -> ObservationUse {
        let Some(proof) = proof else {
            return ObservationUse::FreshOnly;
        };
        let Some(slot) = self.open_slot(handle, status, live) else {
            return ObservationUse::FreshOnly;
        };
        let Some(proof) = proof.with_first_send_cap(FIRST_SEND_CAP, live.now) else {
            return ObservationUse::FreshOnly;
        };
        if !proof.matches(live.key, Operation::ReadDirectory, &live.current, live.now)
            || proof.has_data()
            || !proof.is_for(status.incarnation, status.version)
        {
            return ObservationUse::FreshOnly;
        }
        *slot = Some(Open {
            handle,
            status,
            proof,
            defeated: false,
        });
        ObservationUse::Proceed
    }

    fn open_slot(
        &mut self,
        handle: HandleId,
        status: DirectoryStatus,
        live: &LiveProofs,
    ) -> Option<&mut Option<Open>> {
        if self.image_slots == 0
            || !self.has_location()
            || status.key.context != self.context
            || status.key.binding != self.binding
            || !self.right_directory(status)
            || status.kind != Some(ObjectKind::Directory)
            || !usize::try_from(status.extent).is_ok_and(|length| length <= MAX_IMAGE_BYTES)
            || status.key != live.key
            || !live.open_right
            || self
                .opens
                .iter()
                .flatten()
                .any(|open| open.handle == handle)
        {
            return None;
        }
        self.opens.iter_mut().find(|open| open.is_none())
    }

    /// Call on handle release, finish, or an unaccepted open. Finish
    /// the corresponding handle and cookie records in the owner.
    pub fn release(&mut self, handle: HandleId) {
        if matches!(self.attempt, Some(Attempt::Start { pin, .. }) if pin.handle == handle) {
            self.settle_start(false);
        }
        self.release_open(handle);
        self.clear_unused_location();
    }

    fn release_open(&mut self, handle: HandleId) {
        self.end_snapshot(handle);
        for open in &mut self.opens {
            if open.is_some_and(|open| open.handle == handle) {
                *open = None;
            }
        }
    }

    /// Ends a snapshot. End its cookies in the owner too. Call this after
    /// an accepted fresh Start replaces the handle's kept snapshot. An
    /// unaccepted fresh Start leaves the prior pin alone. EOF leaves the
    /// snapshot and its pin live.
    pub fn end_snapshot(&mut self, handle: HandleId) {
        for pin in &mut self.pins {
            if pin.is_some_and(|pin| pin.handle == handle) {
                *pin = None;
            }
        }
    }

    /// Clears retention when the owner finds a checked incarnation
    /// difference outside a store observation. Apply the owner duties of
    /// [`ObservationUse::Retire`] and clear the latch at request teardown
    /// with [`Self::end_request`].
    pub fn retire(&mut self) {
        self.attempt = None;
        self.pins = [None; MAX_PINS];
        self.opens = [None; MAX_OPENS];
        self.images = [None, None];
        self.location.clear();
        self.retired = true;
    }

    /// For a kept Start, try the newest eligible image before a fill.
    /// Supply the current handle checks before asking. If reserved, use
    /// [`Self::start_page`], [`Self::check_start`] and [`Self::settle_start`].
    pub fn begin_reuse(&mut self, handle: HandleId, live: &LiveProofs) -> bool {
        let Some(open) = self.can_start(handle, live) else {
            return false;
        };
        let Some((slot, _)) = self
            .images
            .iter()
            .enumerate()
            .filter_map(|(slot, image)| image.as_ref().map(|image| (slot, image)))
            .filter(|(_, image)| image.eligible(open, live))
            .max_by_key(|(_, image)| image.age)
        else {
            return false;
        };
        self.attempt = Some(Attempt::Start {
            pin: Pin { handle, slot },
            staged: false,
            claimed: false,
        });
        true
    }

    /// Reserves a free slot or the oldest unpinned slot with defeated or
    /// no longer live proof. Its image remains for comparison. Use the
    /// current handle checks and submit this attempt's own reply through
    /// [`Self::fetched_for_start`]. While a fill is pending, finish it or
    /// end the request before starting another one. A refusal leaves the
    /// fresh path available. Apply [`Self::observe_status`] to the fetch's actual planning status.
    pub fn begin_fill(&mut self, handle: HandleId, live: &LiveProofs) -> bool {
        let Some(open) = self.can_start(handle, live) else {
            return false;
        };
        let slot = self.fill_slot(open.status, live, false, &[], None);
        let Some(slot) = slot else { return false };
        self.attempt = Some(Attempt::Fill {
            handle,
            slot: Some(slot),
            plan: open.status,
        });
        true
    }

    /// Chooses a destination without reserving it or changing installation order.
    fn fill_slot(
        &self,
        status: DirectoryStatus,
        live: &LiveProofs,
        combined: bool,
        other: &[Option<RetainedProof>],
        routes: Option<&Routes<'_, '_, 1>>,
    ) -> Option<usize> {
        let slots = || self.images.iter().take(self.image_slots).enumerate();
        let protected = |slot| {
            self.is_pinned(slot)
                || match self.attempt {
                    Some(Attempt::Fill { slot: reserved, .. }) => reserved == Some(slot),
                    Some(Attempt::Start { pin, .. }) => pin.slot == slot,
                    None => false,
                }
        };
        if combined
            && let Some((slot, _)) = slots().find(|(_, image)| {
                image
                    .as_ref()
                    .is_some_and(|image| image.status.same_object(status))
            })
        {
            return (!protected(slot)).then_some(slot);
        }
        let current_for = |proof: &RetainedProof| LiveFence {
            route: routes.map_or(live.current.route, |routes| {
                proof.route_serial().and_then(|serial| {
                    routes.image_route(serial, proof.key(), &live.current, live.now)
                })
            }),
            ..live.current
        };
        slots()
            .filter(|(slot, _)| !protected(*slot))
            .filter_map(|(slot, image)| {
                let Some(image) = image else {
                    return Some((0, 0, slot));
                };
                if image.is_live(&LiveProofs {
                    current: current_for(&image.proof),
                    ..*live
                }) || other
                    .get(slot)
                    .and_then(Option::as_ref)
                    .is_some_and(|proof| {
                        proof.matches(
                            image.status.key,
                            proof.operation(),
                            &current_for(proof),
                            live.now,
                        )
                    })
                {
                    combined.then_some((2, image.age, slot))
                } else {
                    Some((1, image.age, slot))
                }
            })
            .min()
            .map(|(_, _, slot)| slot)
    }

    /// Submit each ticket-checked status before using or refusing it,
    /// including denials, undecided listing and unsupported kinds. Supply
    /// the run's current count and period. Pass the handle only for a
    /// revalidated continuation, including EOF. Apply `Retire` and all
    /// invalidation regardless of the operation. Hold `Reject(Access)` only
    /// for an operation that needs listing on this object. For
    /// `get_attributes` and the child's status in `lookup`, use the status
    /// requirements of first mount §5.8 point 1. An undecided planning
    /// status can leave listing for the whole fetch to decide when the
    /// operation has one. See [`Self::admit_open`] for `open_directory`.
    pub fn observe_status(
        &mut self,
        status: DirectoryStatus,
        handle: Option<HandleId>,
        decision: Decision,
        fence: Fence,
    ) -> ObservationUse {
        self.observe(status, StatusPhase::Planning(handle), decision, fence)
    }

    /// Applies a whole fetch for LOOKUP or listing under the
    /// [data reply checks](Self#submitting-data-replies). Use for fetches
    /// outside revalidated continuations when no image will be staged.
    pub fn fetched(
        &mut self,
        status: DirectoryStatus,
        operation: Operation,
        decision: Decision,
        fence: Fence,
        length: usize,
    ) -> ObservationUse {
        self.observe(
            status,
            StatusPhase::Data {
                handle: None,
                operation,
                length,
            },
            decision,
            fence,
        )
    }

    /// Applies the whole reply for one revalidated continuation, including
    /// EOF, under the [data reply checks](Self#submitting-data-replies).
    /// Submit it even if planning ended the snapshot during this request.
    /// A matching reply serves only this page under its own single-use grant.
    pub fn fetched_for_page(
        &mut self,
        handle: HandleId,
        status: DirectoryStatus,
        decision: Decision,
        fence: Fence,
        length: usize,
    ) -> ObservationUse {
        self.observe(
            status,
            StatusPhase::Data {
                handle: Some(handle),
                operation: Operation::ReadDirectory,
                length,
            },
            decision,
            fence,
        )
    }

    /// Submits the pending fill's own reply under the
    /// [data reply checks](Self#submitting-data-replies). `Proceed` stages
    /// an image, subject to claim and settlement. `FreshOnly` leaves the
    /// checked reply available for fresh use. If no retained proof can
    /// be made, use [`Self::fetched`] for the observation and end the attempt
    /// at [`Self::end_request`].
    pub fn fetched_for_start(&mut self, reply: &FillReply<'_>) -> ObservationUse {
        let result = self.fetched(
            reply.status,
            Operation::ReadDirectory,
            reply.decision,
            reply.live.current.fence,
            reply.length,
        );
        let attempt = self
            .attempt
            .take_if(|attempt| matches!(attempt, Attempt::Fill { .. }));
        if result != ObservationUse::Proceed {
            return result;
        }
        let Some(Attempt::Fill {
            handle,
            slot: Some(slot),
            plan,
        }) = attempt
        else {
            return ObservationUse::FreshOnly;
        };
        if self.stage_image(handle, slot, plan, reply) {
            ObservationUse::Proceed
        } else {
            ObservationUse::FreshOnly
        }
    }

    /// Borrows the candidate image after checking both proofs. Use it to
    /// prepare and fit the page. Recheck after waiting and at claim.
    #[must_use]
    pub fn start_page(&self, live: &LiveProofs) -> Option<ImageView<'_>> {
        let Attempt::Start { pin, .. } = self.attempt? else {
            return None;
        };
        self.eligible_pin(pin, live)
    }

    /// Checks both proofs again at claim with the final live sample. The
    /// owner also performs the [full last check](Self#claim-and-settlement)
    /// before writing.
    pub fn check_start(&mut self, live: &LiveProofs) -> bool {
        let ok = self.start_page(live).is_some();
        if let Some(Attempt::Start { claimed, .. }) = &mut self.attempt {
            *claimed = ok;
        }
        ok
    }

    /// Settle a candidate once after claim and write or when discarded.
    /// Pass true only for the completely accepted kept reply. On success
    /// publish its snapshot and cookies in the owner. On failure discard
    /// the candidate and preserve any prior snapshot still live. If a fresh
    /// Start is accepted and replaces a kept snapshot, call
    /// [`Self::end_snapshot`] for that handle after acceptance. An unaccepted
    /// fresh Start leaves the prior pin alone.
    pub fn settle_start(&mut self, accepted: bool) -> bool {
        let Some(Attempt::Start {
            pin,
            staged,
            claimed,
        }) = self
            .attempt
            .take_if(|attempt| matches!(attempt, Attempt::Start { .. }))
        else {
            return false;
        };
        if accepted
            && claimed
            && let Some(key) = self
                .image(pin.slot)
                .filter(|image| !image.defeated)
                .map(|image| image.status.key)
        {
            let target = self.pin_target(pin.handle, MAX_PINS);
            if let Some(target) = target.and_then(|target| self.pins.get_mut(target)) {
                *target = Some(pin);
                self.chosen = Some(key);
                for open in &mut self.opens {
                    if open.is_some_and(|open| !open.status.key.same_directory(key)) {
                        *open = None;
                    }
                }
                return true;
            }
        }
        if staged {
            self.discard_slot(pin.slot);
        }
        false
    }

    /// Check the cookie and handle and call before any RPC for a kept
    /// continuation. `Stale` answers locally. For `Revalidate`, fetch a
    /// fresh location pair, planning status and whole directory, including
    /// at EOF. For `Page`, recheck with the final live sample as part of
    /// [claim](Self#claim-and-settlement).
    #[must_use]
    pub fn local_page(&self, handle: HandleId, live: &LiveProofs) -> LocalPage<'_> {
        let Some(pin) = self.pin(handle) else {
            return LocalPage::Stale;
        };
        self.eligible_pin(pin, live)
            .map_or(LocalPage::Revalidate, LocalPage::Page)
    }

    /// Reclaim unpinned expired images in idle work with a valid boot
    /// sample. A fill that lost comparison evidence stays pending until
    /// reply or request end and cannot install an image.
    pub fn reclaim_expired(&mut self, now: BootInstant) {
        for slot in 0..self.images.len() {
            if !self.is_pinned(slot)
                && !matches!(self.attempt, Some(Attempt::Start { pin, .. }) if pin.slot == slot)
                && self
                    .image(slot)
                    .is_some_and(|image| image.proof.expires().has_passed(now))
            {
                self.discard_slot(slot);
            }
        }
        self.clear_unused_location();
    }

    fn right_directory(&self, status: DirectoryStatus) -> bool {
        self.chosen.is_none_or(|key| key.same_directory(status.key))
    }

    fn open(&self, handle: HandleId, live: &LiveProofs) -> Option<&Open> {
        self.opens.iter().flatten().find(|open| {
            open.handle == handle
                && !open.defeated
                && live.open_right
                && self.right_directory(open.status)
                && open
                    .proof
                    .matches(live.key, Operation::ReadDirectory, &live.current, live.now)
        })
    }

    fn can_start(&self, handle: HandleId, live: &LiveProofs) -> Option<&Open> {
        if self.attempt.is_some()
            || (!self.pins.iter().any(Option::is_none) && self.pin(handle).is_none())
        {
            return None;
        }
        self.open(handle, live)
    }

    fn image(&self, slot: usize) -> Option<&Image<'a>> {
        self.images.get(slot)?.as_ref()
    }

    fn pin(&self, handle: HandleId) -> Option<Pin> {
        self.pins
            .iter()
            .flatten()
            .copied()
            .find(|pin| pin.handle == handle)
    }

    fn pin_target(&self, handle: HandleId, limit: usize) -> Option<usize> {
        let pins = || self.pins.iter().take(limit);
        pins()
            .position(|item| item.is_some_and(|item| item.handle == handle))
            .or_else(|| pins().position(Option::is_none))
    }

    fn is_pinned(&self, slot: usize) -> bool {
        self.pins.iter().flatten().any(|pin| pin.slot == slot)
    }

    fn eligible_pin(&self, pin: Pin, live: &LiveProofs) -> Option<ImageView<'_>> {
        let open = self.open(pin.handle, live)?;
        let image = self
            .image(pin.slot)
            .filter(|image| image.eligible(open, live))?;
        Some(ImageView {
            end: open.page_end(&image.proof, live),
            ..image.view()
        })
    }

    fn clear_unused_location(&mut self) {
        if self.opens.iter().all(Option::is_none) && self.images.iter().all(Option::is_none) {
            self.location.clear();
        }
    }

    fn discard_slot(&mut self, slot: usize) {
        let discarded = self.images.get_mut(slot).and_then(Option::take);
        match &mut self.attempt {
            Some(Attempt::Fill { slot, plan, .. })
                if discarded
                    .as_ref()
                    .is_some_and(|image| image.status.comparable(*plan)) =>
            {
                *slot = None;
            }
            Some(Attempt::Start { pin, .. }) if pin.slot == slot => self.attempt = None,
            _ => {}
        }
    }

    /// Applies T8, compares granted directory bytes, then applies status.
    fn observe(
        &mut self,
        status: DirectoryStatus,
        phase: StatusPhase,
        decision: Decision,
        fence: Fence,
    ) -> ObservationUse {
        let lower = match Comparison::check(
            self.images.iter().flatten().map(Image::comparison),
            status,
            fence,
            Self::whole_bytes(status, phase, decision, &self.fresh.storage),
        ) {
            Ok(lower) => lower,
            Err(result) => {
                if result == ObservationUse::Retire {
                    self.retire();
                }
                return result;
            }
        };
        self.apply_status(status, phase, decision, lower)
    }

    fn whole_bytes(
        status: DirectoryStatus,
        phase: StatusPhase,
        decision: Decision,
        buffer: &[u8],
    ) -> Result<Option<&[u8]>, ObservationUse> {
        if let StatusPhase::Data {
            operation, length, ..
        } = phase
            && decision == Decision::Granted
            && status.kind == Some(ObjectKind::Directory)
        {
            return buffer
                .get(..length)
                .filter(|_| {
                    usize::try_from(status.extent) == Ok(length)
                        && matches!(operation, Operation::Lookup | Operation::ReadDirectory)
                })
                .map(Some)
                .ok_or(ObservationUse::Reject(VfsError::Protocol));
        }
        Ok(None)
    }

    fn apply_status(
        &mut self,
        status: DirectoryStatus,
        phase: StatusPhase,
        decision: Decision,
        lower: bool,
    ) -> ObservationUse {
        self.apply_for(status, phase, decision, lower, None)
    }

    fn apply_for(
        &mut self,
        status: DirectoryStatus,
        phase: StatusPhase,
        decision: Decision,
        lower: bool,
        checked: Option<CheckedDirectoryStatus>,
    ) -> ObservationUse {
        let for_operation =
            |operation| checked.map_or(decision, |checked| checked.decision(operation));
        for image in self.images.iter_mut().flatten() {
            image.defeated |= image
                .status
                .conflicts(status, for_operation(image.proof.operation()));
        }
        for open in self.opens.iter_mut().flatten() {
            open.defeated |= open
                .status
                .conflicts(status, for_operation(Operation::ReadDirectory));
        }
        let pinned = phase.continuation().and_then(|handle| {
            let pinned = self
                .pin(handle)
                .and_then(|pin| self.image(pin.slot))?
                .status;
            if pinned.same_object(status) && pinned.version.0 < status.version.0 {
                self.end_snapshot(handle);
            }
            Some(pinned)
        });
        if lower {
            for slot in 0..self.images.len() {
                if self
                    .image(slot)
                    .is_some_and(|image| image.status.same_object(status))
                {
                    for pin in &mut self.pins {
                        if pin.is_some_and(|pin| pin.slot == slot) {
                            *pin = None;
                        }
                    }
                    if checked.is_none() {
                        self.discard_slot(slot);
                    }
                }
            }
            if checked.is_none() {
                self.clear_unused_location();
            }
        }
        if matches!(phase, StatusPhase::Data { .. }) && status.kind != Some(ObjectKind::Directory) {
            ObservationUse::Reject(VfsError::Stale)
        } else if matches!(phase, StatusPhase::Planning(Some(_)))
            && status.kind != Some(ObjectKind::Directory)
        {
            ObservationUse::Reject(if status.kind.is_none() {
                VfsError::NotSupported
            } else {
                VfsError::Stale
            })
        } else if phase.refuses(decision) {
            ObservationUse::Reject(VfsError::Access)
        } else if phase.stales(decision, pinned, status, lower) {
            ObservationUse::Reject(VfsError::Stale)
        } else if lower && !matches!(phase, StatusPhase::Planning(Some(_))) {
            ObservationUse::FreshOnly
        } else {
            ObservationUse::Proceed
        }
    }

    fn stage_image(
        &mut self,
        handle: HandleId,
        slot: usize,
        plan: DirectoryStatus,
        reply: &FillReply<'_>,
    ) -> bool {
        if reply.status != plan
            || reply.index.len() > MAX_INDEX
            || !reply.index.iter().all(|record| record.fits(reply.length))
            || self.open(handle, &reply.live).is_none()
        {
            return false;
        }
        let Some(proof) = reply.status.data_proof(
            &reply.proof,
            Operation::ReadDirectory,
            &reply.live,
            FIRST_SEND_CAP,
        ) else {
            return false;
        };
        let Some(age) = self.age.checked_add(1) else {
            return false;
        };
        let Some(bytes) = self.fresh.storage.get(..reply.length) else {
            return false;
        };
        let Some(place) = self.images.get_mut(slot) else {
            return false;
        };
        let image = if let Some(image) = place {
            image
        } else {
            let Ok(bytes) = Funded::new(self.account, MAX_IMAGE_BYTES) else {
                return false;
            };
            let Ok(index) = Funded::new(self.account, MAX_INDEX) else {
                return false;
            };
            place.insert(Image {
                status: plan,
                proof,
                age,
                defeated: false,
                bytes,
                index,
            })
        };
        image.bytes.storage.clear();
        image.bytes.storage.extend_from_slice(bytes);
        image.index.storage.clear();
        image.index.storage.extend_from_slice(reply.index);
        image.status = plan;
        image.proof = proof;
        image.defeated = false;
        image.age = age;
        self.age = age;
        self.attempt = Some(Attempt::Start {
            pin: Pin { handle, slot },
            staged: true,
            claimed: false,
        });
        true
    }
}
