// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded images and snapshot pins for the anonymous listing trial.

use alloc::vec::Vec;
use core::mem::size_of;
use ironafs_budget::{Account, Allocation, Reservation, ReserveError};
use ironafs_proto::{DataVersion, Decision, FileId, ObjectKind, Operation, Uniquifier, Vnode};
use ironafs_time::BootInstant;
use ironafs_vfs::{HandleId, VfsError};

use crate::location::{LOCATION_WORDS, LocationUse, TrialLocation};
use crate::proof::{CacheKey, ProofFence, RetainedProof};

#[cfg(test)]
mod tests;

/// Total trial byte allowance, including the fresh comparison buffer.
pub const TRIAL_BYTES: usize = 224 * 1024;
const MAX_IMAGE_BYTES: usize = 51_200;
const MAX_INDEX: usize = 1_600;
const IMAGE_BYTES: usize = MAX_IMAGE_BYTES + MAX_INDEX * size_of::<IndexRecord>();
const MAX_OPENS: usize = 8;
const MAX_PINS: usize = 4;

/// A checked status bound to the requested reader and incarnation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirectoryStatus {
    /// Private cache key.
    pub key: CacheKey,
    /// The owner's incarnation identity.
    pub incarnation: u64,
    /// Object kind.
    pub kind: ObjectKind,
    /// Whole-object extent.
    pub extent: u64,
    /// Version of the bytes.
    pub version: DataVersion,
}

impl DirectoryStatus {
    fn same_object(self, other: Self) -> bool {
        self.key == other.key && self.incarnation == other.incarnation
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
    fn fits(self, length: usize) -> bool {
        self.length != 0
            && usize::try_from(self.offset)
                .ok()
                .and_then(|start| start.checked_add(usize::from(self.length)))
                .is_some_and(|end| end <= length)
    }
}

/// Live checks supplied by the owner for a local page or a kept Start.
#[derive(Clone, Copy, Debug)]
pub struct LiveProofs {
    /// Reader and binding of the current open.
    pub key: CacheKey,
    /// The open's live ticket identities and fence.
    pub open: ProofFence,
    /// The image's live ticket identities and fence.
    pub image: ProofFence,
    /// Valid boot time for this check.
    pub now: BootInstant,
    /// The owner checked the open right for this handle.
    pub open_right: bool,
}

/// Where a status supplied listing authority.
#[derive(Clone, Copy, Debug)]
pub enum StatusPhase {
    /// Planning status, with the pinned handle on continuation.
    Planning(Option<HandleId>),
    /// Data status, with the pinned handle on continuation.
    Data(Option<HandleId>),
}

impl StatusPhase {
    fn continuation(self) -> Option<HandleId> {
        match self {
            Self::Planning(handle) | Self::Data(handle) => handle,
        }
    }

    fn refuses(self, decision: Decision) -> bool {
        decision == Decision::Denied
            || (matches!(self, Self::Data(_)) && decision == Decision::Undecided)
    }
}

/// The result of applying checked evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservationUse {
    /// Continue the operation.
    Proceed,
    /// Continue on the fresh path only.
    FreshOnly,
    /// Refuse the operation with this error.
    Reject(VfsError),
    /// All cache state for handles has ended. The owner advances the count
    /// once, finishes every handle and returns stale without a retry.
    Retire,
}

/// Inputs for a fill's whole reply after the owner checked its ticket and
/// the directory decoder checked the bytes and index.
#[derive(Clone, Copy, Debug)]
pub struct FillReply<'a> {
    /// Checked data status.
    pub status: DirectoryStatus,
    /// Listing decision from the data status.
    pub decision: Decision,
    /// Whether the reply was checked under wide suspicion.
    pub wide: bool,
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
}

impl ImageView<'_> {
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

// Field order keeps the charge until after the vector is freed.
#[derive(Debug)]
struct Funded<'a, T> {
    storage: Vec<T>,
    _charge: Allocation<'a>,
}

impl<'a, T> Funded<'a, T> {
    fn new(account: &'a Account, slots: usize) -> Result<Self, ReserveError> {
        let (storage, charge) = account.fixed_vec(slots)?;
        let funded = Self {
            storage,
            _charge: charge,
        };
        if funded.storage.capacity() != slots {
            return Err(ReserveError::Busy);
        }
        Ok(funded)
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
    fn view(&self) -> ImageView<'_> {
        ImageView {
            bytes: &self.bytes.storage,
            index: &self.index.storage,
        }
    }

    fn eligible(&self, open: &Open, live: &LiveProofs) -> bool {
        !self.defeated
            && open.status == self.status
            && self
                .proof
                .matches(live.key, Operation::ReadDirectory, &live.image, live.now)
    }
}

#[derive(Clone, Copy, Debug)]
struct Open {
    handle: HandleId,
    status: DirectoryStatus,
    proof: RetainedProof,
    defeated: bool,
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
        slot: usize,
        plan: DirectoryStatus,
    },
    Start {
        pin: Pin,
        staged: bool,
        claimed: bool,
    },
}

impl Attempt {
    fn handle(self) -> HandleId {
        match self {
            Self::Fill { handle, .. } => handle,
            Self::Start { pin, .. } => pin.handle,
        }
    }
}

/// A run's retained listing state and its funded fresh comparison buffer.
/// The owner supplies checked evidence and owns handles, cookies and writes.
#[derive(Debug)]
pub struct DirectoryStore<'a> {
    account: &'a Account,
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
    ///
    /// # Errors
    ///
    /// Returns busy if this room cannot be funded or out of range if its
    /// allocation layout cannot be represented.
    pub fn new(account: &'a Account, ceiling: usize) -> Result<Self, VfsError> {
        let mut fresh = Funded::new(account, MAX_IMAGE_BYTES).map_err(budget_error)?;
        let metadata = size_of::<Self>();
        let base = fresh
            .storage
            .capacity()
            .checked_add(metadata)
            .ok_or(VfsError::OutOfRange)?;
        if base > ceiling.min(TRIAL_BYTES) {
            return Err(VfsError::Busy);
        }
        let fixed = account.reserve(metadata).map_err(budget_error)?;
        let room = ceiling
            .min(TRIAL_BYTES)
            .checked_sub(base)
            .ok_or(VfsError::Busy)?;
        fresh.storage.resize(MAX_IMAGE_BYTES, 0);
        Ok(Self {
            account,
            image_slots: 2.min(room / IMAGE_BYTES),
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

    /// The space reserved for fresh whole replies. The owner writes the
    /// complete checked bytes before giving the store their length.
    pub fn fresh_bytes(&mut self) -> &mut [u8] {
        &mut self.fresh.storage
    }

    /// The directory chosen by the first accepted kept Start.
    #[must_use]
    pub fn chosen(&self) -> Option<FileId> {
        self.chosen.map(|key| key.file)
    }

    /// Whether any location record is present.
    #[must_use]
    pub const fn has_location(&self) -> bool {
        self.location.is_kept()
    }

    /// Applies checked location evidence before routing or refusing it.
    pub fn observe_location(
        &mut self,
        words: Option<&[u32; LOCATION_WORDS]>,
        may_start: bool,
        known_difference: bool,
    ) -> LocationUse {
        if self.retired {
            return LocationUse::Fresh;
        }
        let result = self.location.observe(words, may_start, known_difference);
        if result == LocationUse::Retire {
            self.retire();
        }
        result
    }

    /// Ends the request's attempt and clears any retirement latch.
    /// An unused location record leaves with the request.
    pub fn end_request(&mut self) {
        self.settle_start(false);
        self.clear_unused_location();
        self.retired = false;
    }

    /// Records evidence for an ordinary directory's own fresh open.
    /// False leaves the handle available for the fresh path.
    pub fn admit_open(
        &mut self,
        handle: HandleId,
        status: DirectoryStatus,
        proof: RetainedProof,
        live: &LiveProofs,
    ) -> bool {
        if !self.has_location()
            || !self.right_directory(status)
            || status.kind != ObjectKind::Directory
            || status.key != live.key
            || !live.open_right
            || proof.has_data()
            || !proof.matches(live.key, Operation::ReadDirectory, &live.open, live.now)
        {
            return false;
        }
        if self
            .opens
            .iter()
            .flatten()
            .any(|open| open.handle == handle)
        {
            return false;
        }
        let Some(slot) = self.opens.iter_mut().find(|open| open.is_none()) else {
            return false;
        };
        *slot = Some(Open {
            handle,
            status,
            proof,
            defeated: false,
        });
        true
    }

    /// Gives up the eligible open and any pin owned by the handle.
    pub fn release(&mut self, handle: HandleId) {
        if self
            .attempt
            .is_some_and(|attempt| attempt.handle() == handle)
        {
            self.settle_start(false);
        }
        self.end_snapshot(handle);
        for open in &mut self.opens {
            if open.is_some_and(|open| open.handle == handle) {
                *open = None;
            }
        }
        self.clear_unused_location();
    }

    /// Ends a snapshot. EOF leaves it live.
    pub fn end_snapshot(&mut self, handle: HandleId) {
        for pin in &mut self.pins {
            if pin.is_some_and(|pin| pin.handle == handle) {
                *pin = None;
            }
        }
    }

    /// Clears retention when an incarnation change ends the run's handles.
    pub fn retire(&mut self) {
        self.attempt = None;
        self.pins = [None; MAX_PINS];
        self.opens = [None; MAX_OPENS];
        self.images = [None, None];
        self.location.clear();
        self.retired = true;
    }

    /// Prepares a kept Start from the newest eligible image.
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

    /// Reserves a free slot or the oldest defeated or expired unpinned
    /// slot. Its bytes remain visible until the whole fetch is compared.
    pub fn begin_fill(&mut self, handle: HandleId, live: &LiveProofs) -> bool {
        let Some(open) = self.can_start(handle, live) else {
            return false;
        };
        let slots = || self.images.iter().take(self.image_slots).enumerate();
        let slot = slots()
            .find_map(|(slot, image)| image.is_none().then_some(slot))
            .or_else(|| {
                slots()
                    .filter(|(slot, _)| !self.is_pinned(*slot))
                    .filter_map(|(slot, image)| image.as_ref().map(|image| (slot, image)))
                    .filter(|(_, image)| {
                        image.defeated || image.proof.expires().has_passed(live.now)
                    })
                    .min_by_key(|(_, image)| image.age)
                    .map(|(slot, _)| slot)
            });
        let Some(slot) = slot else { return false };
        self.attempt = Some(Attempt::Fill {
            handle,
            slot,
            plan: open.status,
        });
        true
    }

    /// Applies a checked status, with authority refusal before file-level
    /// staleness. A planning denial applies even at EOF.
    pub fn observe_status(
        &mut self,
        status: DirectoryStatus,
        phase: StatusPhase,
        decision: Decision,
        wide: bool,
    ) -> ObservationUse {
        let lower = self.is_lower(status);
        if wide && lower {
            self.retire();
            return ObservationUse::Retire;
        }
        self.apply_status(status, phase, decision, lower)
    }

    /// Compares an authorised whole fetch, including LOOKUP, before any
    /// image is reclaimed. The owner checks the reply's ticket first.
    pub fn fetched(
        &mut self,
        status: DirectoryStatus,
        operation: Operation,
        decision: Decision,
        wide: bool,
        length: usize,
    ) -> ObservationUse {
        self.compare_fetch(
            status,
            StatusPhase::Data(None),
            operation,
            decision,
            wide,
            length,
        )
    }

    /// Compares a checked whole reply for one revalidated page, including
    /// EOF. A matching page uses its own single-use grant.
    pub fn fetched_for_page(
        &mut self,
        handle: HandleId,
        status: DirectoryStatus,
        decision: Decision,
        wide: bool,
        length: usize,
    ) -> ObservationUse {
        let result = self.compare_fetch(
            status,
            StatusPhase::Data(Some(handle)),
            Operation::ReadDirectory,
            decision,
            wide,
            length,
        );
        if result != ObservationUse::Proceed {
            return result;
        }
        if self
            .pin(handle)
            .and_then(|pin| self.image(pin.slot))
            .is_some_and(|image| image.status == status)
        {
            ObservationUse::Proceed
        } else {
            ObservationUse::Reject(VfsError::Stale)
        }
    }

    /// Compares the fetch and stages an image only while the open,
    /// planning and data proof still agree. A failed retention leaves a
    /// checked fresh reply available.
    pub fn fetched_for_start(&mut self, reply: &FillReply<'_>) -> ObservationUse {
        let result = self.fetched(
            reply.status,
            Operation::ReadDirectory,
            reply.decision,
            reply.wide,
            reply.length,
        );
        if result != ObservationUse::Proceed {
            if matches!(self.attempt, Some(Attempt::Fill { .. })) {
                self.attempt = None;
            }
            return result;
        }
        let Some(attempt @ Attempt::Fill { .. }) = self.attempt else {
            return ObservationUse::FreshOnly;
        };
        self.attempt = None;
        if self.stage_image(attempt, reply) {
            ObservationUse::Proceed
        } else {
            ObservationUse::FreshOnly
        }
    }

    /// Reads the candidate page's image after checking both proofs.
    #[must_use]
    pub fn start_page(&self, live: &LiveProofs) -> Option<ImageView<'_>> {
        let Attempt::Start { pin, .. } = self.attempt? else {
            return None;
        };
        self.eligible_pin(pin, live).map(Image::view)
    }

    /// Checks both proofs again at claim, before the owner writes.
    pub fn check_start(&mut self, live: &LiveProofs) -> bool {
        let ok = self.start_page(live).is_some();
        if let Some(Attempt::Start { claimed, .. }) = &mut self.attempt {
            *claimed = ok;
        }
        ok
    }

    /// Gives effect to an accepted kept Start. On refusal it releases any
    /// staged image and leaves the prior snapshot in place.
    pub fn settle_start(&mut self, accepted: bool) -> bool {
        let Some(Attempt::Start {
            pin,
            staged,
            claimed,
        }) = self.attempt.take()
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
            let target = self
                .pins
                .iter()
                .position(|item| item.is_some_and(|item| item.handle == pin.handle))
                .or_else(|| self.pins.iter().position(Option::is_none));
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

    /// Borrows the live snapshot's image after both proofs pass. A miss
    /// requires fresh validation, including for the empty last page.
    #[must_use]
    pub fn local_page(&self, handle: HandleId, live: &LiveProofs) -> Option<ImageView<'_>> {
        self.eligible_pin(self.pin(handle)?, live).map(Image::view)
    }

    /// Reclaims unpinned expired images. A fill that lost comparison
    /// evidence cannot install its resulting image.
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
                    .matches(live.key, Operation::ReadDirectory, &live.open, live.now)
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

    fn is_pinned(&self, slot: usize) -> bool {
        self.pins.iter().flatten().any(|pin| pin.slot == slot)
    }

    fn eligible_pin(&self, pin: Pin, live: &LiveProofs) -> Option<&Image<'a>> {
        let open = self.open(pin.handle, live)?;
        self.image(pin.slot)
            .filter(|image| image.eligible(open, live))
    }

    fn clear_unused_location(&mut self) {
        if self.opens.iter().all(Option::is_none) && self.images.iter().all(Option::is_none) {
            self.location.clear();
        }
    }

    fn discard_slot(&mut self, slot: usize) {
        if let Some(image) = self.images.get_mut(slot) {
            *image = None;
        }
        if matches!(self.attempt, Some(Attempt::Fill { .. }))
            || matches!(self.attempt, Some(Attempt::Start { pin, .. }) if pin.slot == slot)
        {
            self.attempt = None;
        }
    }

    fn is_lower(&self, status: DirectoryStatus) -> bool {
        self.images.iter().flatten().any(|image| {
            image.status.same_object(status) && status.version.0 < image.status.version.0
        })
    }

    fn apply_status(
        &mut self,
        status: DirectoryStatus,
        phase: StatusPhase,
        decision: Decision,
        lower: bool,
    ) -> ObservationUse {
        let conflicts = |kept: DirectoryStatus| {
            kept.same_object(status) && (kept != status || decision != Decision::Granted)
        };
        for image in self.images.iter_mut().flatten() {
            image.defeated |= conflicts(image.status);
        }
        for open in self.opens.iter_mut().flatten() {
            open.defeated |= conflicts(open.status);
        }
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
                    self.discard_slot(slot);
                }
            }
        }
        let mismatch = phase.continuation().is_some_and(|handle| {
            let pinned = self
                .pin(handle)
                .and_then(|pin| self.image(pin.slot))
                .map(|image| image.status);
            if pinned
                .is_some_and(|kept| kept.same_object(status) && kept.version.0 < status.version.0)
            {
                self.end_snapshot(handle);
            }
            pinned != Some(status)
        });
        if phase.refuses(decision) {
            ObservationUse::Reject(VfsError::Access)
        } else if mismatch {
            ObservationUse::Reject(VfsError::Stale)
        } else if lower {
            ObservationUse::FreshOnly
        } else {
            ObservationUse::Proceed
        }
    }

    fn compare_fetch(
        &mut self,
        status: DirectoryStatus,
        phase: StatusPhase,
        operation: Operation,
        decision: Decision,
        wide: bool,
        length: usize,
    ) -> ObservationUse {
        let lower = self.is_lower(status);
        if wide && lower {
            self.retire();
            return ObservationUse::Retire;
        }
        if decision == Decision::Granted {
            let Some(bytes) = self.fresh.storage.get(..length).filter(|_| {
                status.kind == ObjectKind::Directory
                    && usize::try_from(status.extent) == Ok(length)
                    && matches!(operation, Operation::Lookup | Operation::ReadDirectory)
            }) else {
                return ObservationUse::Reject(VfsError::Protocol);
            };
            if self.images.iter().flatten().any(|image| {
                image.status.same_object(status)
                    && image.status.version == status.version
                    && (image.status.extent != status.extent || image.bytes.storage != bytes)
            }) {
                self.retire();
                return ObservationUse::Retire;
            }
        }
        self.apply_status(status, phase, decision, lower)
    }

    fn stage_image(&mut self, attempt: Attempt, reply: &FillReply<'_>) -> bool {
        let Attempt::Fill { handle, slot, plan } = attempt else {
            return false;
        };
        if reply.status != plan
            || reply.index.len() > MAX_INDEX
            || !reply.index.iter().all(|record| record.fits(reply.length))
            || self.open(handle, &reply.live).is_none()
            || !reply.proof.has_data()
            || !reply.proof.matches(
                reply.live.key,
                Operation::ReadDirectory,
                &reply.live.image,
                reply.live.now,
            )
        {
            return false;
        }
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
                proof: reply.proof,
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
        image.proof = reply.proof;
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

fn budget_error(error: ReserveError) -> VfsError {
    match error {
        ReserveError::Busy => VfsError::Busy,
        ReserveError::Overflow => VfsError::OutOfRange,
    }
}
