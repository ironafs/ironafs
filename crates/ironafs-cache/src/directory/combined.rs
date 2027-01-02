// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Installed and staged images for the combined directory trial.

use core::mem::{self, size_of};
use core::time::Duration;
use ironafs_budget::Account;
use ironafs_proto::directory::compare_names;
use ironafs_proto::{Decision, FileId, ObjectKind, Operation};
use ironafs_time::{BootDeadline, BootInstant};
use ironafs_vfs::{HandleId, MAX_NAME_BYTES, Name, VfsError};

use super::{
    Comparison, DirectoryStatus, DirectoryStore, FIRST_SEND_CAP, Image, ImageView, IndexRecord,
    LiveProofs, LocalPage, MAX_IMAGE_BYTES, MAX_INDEX, MAX_OPENS, MAX_PINS, ObservationUse, Pin,
    StatusPhase,
};
use crate::funded::Funded;
use crate::location::{LOCATION_WORDS, LocationUse};
use crate::proof::{CacheKey, Fence, Observation, RetainedProof};
use crate::routes::{
    IdentityCheck, LiveRoute, RequestMode, RetainedRoute, RouteError, RouteKey, RouteSerial,
    Routes, is_incarnation_difference,
};
use ironafs_budget::Reservation;

/// Bounds for the combined directory trial.
#[derive(Clone, Copy, Debug)]
pub struct DirectoryLimits {
    /// Byte share for metadata and buffers.
    pub bytes: usize,
    /// Maximum whole directory extent.
    pub image_bytes: usize,
    /// Maximum records in an index.
    pub records: usize,
    /// Maximum installed images.
    pub images: usize,
    /// Maximum eligible opens.
    pub opens: usize,
    /// Maximum pinned snapshots.
    pub pins: usize,
    /// Maximum time from each first hand-off.
    pub first_send: Duration,
}

#[derive(Debug)]
struct Buffers<'a> {
    bytes: Funded<'a, u8>,
    index: Funded<'a, IndexRecord>,
}

impl<'a> Buffers<'a> {
    fn new(account: &'a Account, limits: DirectoryLimits) -> Result<Self, VfsError> {
        Ok(Self {
            bytes: Funded::new(account, limits.image_bytes)?,
            index: Funded::new(account, limits.records)?,
        })
    }
}

#[derive(Clone, Copy, Debug)]
struct Fill {
    plan: DirectoryStatus,
    handle: Option<HandleId>,
    comparison_lost: bool,
}

impl Fill {
    fn operation(self) -> Operation {
        self.handle
            .map_or(Operation::Lookup, |_| Operation::ReadDirectory)
    }
}

#[derive(Clone, Copy, Debug)]
struct Staged {
    fill: Fill,
    slot: usize,
    length: usize,
    proof: RetainedProof,
    other: Option<RetainedProof>,
    claimed: bool,
}

#[derive(Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "rule 3: the single workspace is funded inline"
)]
enum Work {
    Fetch(Fill),
    Staged(Staged),
    Reuse { pin: Pin, claimed: bool },
}

/// Both operation decisions evaluated from the same ticket-checked rights.
#[derive(Clone, Copy, Debug)]
pub struct CheckedDirectoryStatus {
    /// The object described by this reply.
    pub status: DirectoryStatus,
    /// The caller's listing decision from this reply.
    pub listing: Decision,
    /// The caller's Lookup decision from the same reply.
    pub lookup: Decision,
}

impl CheckedDirectoryStatus {
    pub(super) fn decision(self, operation: Operation) -> Decision {
        match operation {
            Operation::Lookup => self.lookup,
            Operation::ReadDirectory => self.listing,
            _ => Decision::Undecided,
        }
    }
}

/// Checked whole data and its operation evidence for a combined fill.
#[derive(Debug)]
pub struct CombinedFillReply<'a> {
    /// Status and both decisions from the whole data reply.
    pub checked: CheckedDirectoryStatus,
    /// Length of its validated bytes in the comparison buffer.
    pub length: usize,
    /// Checked records in enumeration order, including dots.
    pub index: &'a [IndexRecord],
    /// The request operation's proof from planning and data.
    pub proof: RetainedProof,
    /// The current live facts.
    pub live: LiveProofs,
}

/// The result of consulting a kept parent directory.
#[derive(Debug)]
pub enum NameAnswer<'a> {
    /// No kept answer.
    AskFresh,
    /// Identity to qualify with fresh child status.
    Found(FileId, BootDeadline),
    /// Checked absence and its parent proof.
    Absent(&'a RetainedProof, BootDeadline),
}

#[derive(Debug)]
struct HeldName {
    slot: usize,
    bytes: [u8; MAX_NAME_BYTES],
    length: usize,
    child: Option<FileId>,
    selected: BootInstant,
    status: Option<Observation>,
    location: Option<[Observation; 2]>,
    child_route: Option<RetainedRoute>,
}

impl HeldName {
    fn child_end(
        status: Observation,
        location: Option<[Observation; 2]>,
        used_route: Option<RetainedRoute>,
        live: &LiveProofs,
        cap: Duration,
    ) -> Option<BootDeadline> {
        let end = status.live_end(&live.current, live.now, cap, true)?;
        if let Some([entry, address]) = location {
            if entry.first_sent > address.first_sent || address.first_sent > status.first_sent {
                return None;
            }
            let entry = entry.live_end(&live.current, live.now, cap, false)?;
            let address = address.live_end(&live.current, live.now, cap, false)?;
            Some(end.min(entry).min(address))
        } else {
            let used = used_route?;
            let current = live.current.route?;
            current
                .matches(used.serial, live.current.fence, live.now)
                .then_some(end.min(used.end()).min(current.end()))
        }
    }
}

/// One reader and volume's combined directory state.
///
/// Supply ticket-checked replies and complete validated indexes under
/// [the listing store's data rules](DirectoryStore#submitting-data-replies).
/// The owner serializes requests and makes the full final claim check.
#[derive(Debug)]
pub struct CombinedDirectories<'a> {
    scope: CacheKey,
    limits: DirectoryLimits,
    pub(in crate::directory) staging: Option<Funded<'a, IndexRecord>>,
    spare: [Option<Buffers<'a>>; 2],
    work: Option<Work>,
    name: Option<HeldName>,
    other: [Option<RetainedProof>; 2],
    pub(in crate::directory) state: DirectoryStore<'a>,
}

impl<'a> CombinedDirectories<'a> {
    /// Funds comparison room first. Supply the configured volume and reader.
    /// Pressure can leave fewer installed slots available.
    ///
    /// # Errors
    /// Invalid caps or layout give out of range. Refused fresh room gives busy.
    pub fn new(
        account: &'a Account,
        scope: CacheKey,
        limits: DirectoryLimits,
    ) -> Result<Self, VfsError> {
        if limits.images > 2
            || limits.image_bytes > MAX_IMAGE_BYTES
            || limits.records > MAX_INDEX
            || limits.opens > MAX_OPENS
            || limits.pins > MAX_PINS
            || limits.first_send > FIRST_SEND_CAP
        {
            return Err(VfsError::OutOfRange);
        }
        let metadata = size_of::<Self>();
        let fresh = metadata
            .checked_add(limits.image_bytes)
            .ok_or(VfsError::OutOfRange)?;
        let index = limits
            .records
            .checked_mul(size_of::<IndexRecord>())
            .ok_or(VfsError::OutOfRange)?;
        let slot = limits
            .image_bytes
            .checked_add(index)
            .ok_or(VfsError::OutOfRange)?;
        let room = limits.bytes.checked_sub(fresh).ok_or(VfsError::Busy)?;
        let mut state = DirectoryStore::fund_fresh(
            account,
            scope.context,
            scope.binding,
            limits.image_bytes,
            metadata,
            0,
        )?;
        let mut spare = [None, None];
        let slots = room
            .checked_sub(index)
            .and_then(|room| room.checked_div(slot))
            .unwrap_or_default()
            .min(limits.images);
        let mut staging = None;
        if slots != 0 {
            staging = Funded::new(account, limits.records).ok();
            if staging.is_some() {
                for place in spare.iter_mut().take(slots) {
                    let Ok(buffers) = Buffers::new(account, limits) else {
                        break;
                    };
                    *place = Some(buffers);
                    state.image_slots += 1;
                }
            }
            if state.image_slots == 0 {
                staging = None;
            }
        }
        Ok(Self {
            state,
            scope,
            limits,
            staging,
            spare,
            work: None,
            name: None,
            other: [None, None],
        })
    }

    /// Selects a name under the parent's own live Lookup proof. A hit
    /// reserves the parent slot and gives the child's file identity and the
    /// last time for dependent work.
    /// The caller handles special names and crossings before selection.
    /// Each lookup scans at most 1,600 checked index records.
    pub fn kept_name(
        &mut self,
        incarnation: u64,
        name: &Name,
        live: &LiveProofs,
    ) -> NameAnswer<'_> {
        self.name_with(incarnation, name, live, |image, name| {
            for record in &image.index.storage {
                let candidate = image.bytes.storage.get(record.range()?)?;
                if compare_names(candidate, name.as_bytes()).is_eq() {
                    return Some(Some(FileId {
                        volume: live.key.file.volume,
                        vnode: record.vnode,
                        uniquifier: record.uniquifier,
                    }));
                }
            }
            Some(None)
        })
    }

    pub(in crate::directory) fn name_with(
        &mut self,
        incarnation: u64,
        name: &Name,
        live: &LiveProofs,
        read: impl Fn(&Image<'_>, &Name) -> Option<Option<FileId>>,
    ) -> NameAnswer<'_> {
        if self.name.is_some() || self.work.is_some() || !self.state.has_location() {
            return NameAnswer::AskFresh;
        }
        let Some((slot, image, proof)) =
            self.state
                .images
                .iter()
                .enumerate()
                .find_map(|(slot, place)| {
                    let image = place.as_ref()?;
                    Self::lookup_proof(
                        self.other.get(slot).and_then(Option::as_ref),
                        image,
                        incarnation,
                        live,
                    )
                    .map(|proof| (slot, image, proof))
                })
        else {
            return NameAnswer::AskFresh;
        };
        let Some(result) = read(image, name) else {
            return NameAnswer::AskFresh;
        };
        let mut bytes = [0; MAX_NAME_BYTES];
        let length = name.as_bytes().len();
        let Some(dst) = bytes.get_mut(..length) else {
            return NameAnswer::AskFresh;
        };
        dst.copy_from_slice(name.as_bytes());
        self.name = Some(HeldName {
            slot,
            bytes,
            length,
            child: result,
            selected: live.now,
            status: None,
            location: None,
            child_route: None,
        });
        let end = proof.live_bound(&live.current);
        result.map_or(NameAnswer::Absent(proof, end), |file| {
            NameAnswer::Found(file, end)
        })
    }

    /// Rechecks the held parent and exact name against the latest live proof.
    /// The owner also checks any fresh child status before publication.
    #[must_use]
    pub fn check_name(&self, incarnation: u64, name: &Name, live: &LiveProofs) -> bool {
        self.state.has_location()
            && self.name.as_ref().is_some_and(|held| {
                held.bytes.get(..held.length) == Some(name.as_bytes())
                    && self.parent_proof(held, incarnation, live).is_some()
            })
    }

    /// Binds the selected child's own successful first status hand-off.
    /// Supply its fresh entry and address hand-offs, or the checked borrowed
    /// route in the live facts. Apply the status to held grants after its own
    /// evidence passes and before checking the selected child. A non-directory
    /// status can defeat an old directory grant for that file. The parent's
    /// Lookup grant authorizes the name.
    /// The owner still checks what the child's reply decides at claim.
    pub fn record_child(
        &mut self,
        routes: &mut Routes<'_, '_, 1>,
        checked: CheckedDirectoryStatus,
        status: Observation,
        location: Option<[Observation; 2]>,
        live: &LiveProofs,
    ) -> ObservationUse {
        let file = checked.status.key.file;
        if !self.in_scope(checked.status.key)
            || HeldName::child_end(
                status,
                location,
                live.current.route,
                live,
                self.limits.first_send,
            )
            .is_none()
        {
            return ObservationUse::Reject(VfsError::Stale);
        }
        if self.observe_status(routes, checked, Operation::Lookup, status.fence)
            == ObservationUse::Retire
        {
            return ObservationUse::Retire;
        }
        if self.name.as_ref().is_none_or(|held| {
            self.parent_proof(held, checked.status.incarnation, live)
                .is_none()
        }) {
            return ObservationUse::Reject(VfsError::Stale);
        }
        let Some(held) = &mut self.name else {
            return ObservationUse::Reject(VfsError::Stale);
        };
        if held.child != Some(file) || held.status.is_some() || status.first_sent < held.selected {
            return ObservationUse::Reject(VfsError::Stale);
        }
        if location.is_some_and(|[entry, _]| entry.first_sent < held.selected) {
            return ObservationUse::Reject(VfsError::Stale);
        }
        held.status = Some(status);
        held.location = location;
        held.child_route = live.current.route;
        ObservationUse::Proceed
    }

    /// Checks the selected name's parent and any fresh child at one claim
    /// sample. The caller supplies the checked deadline, stop and live facts
    /// from the final drain, including current policy and reply decisions.
    ///
    /// # Errors
    /// The deadline wins over stop. Defeated or missing evidence gives stale.
    pub fn claim_name(
        &self,
        incarnation: u64,
        name: &Name,
        live: &LiveProofs,
        deadline: BootDeadline,
        stopping: bool,
    ) -> Result<BootDeadline, VfsError> {
        if deadline.has_passed(live.now) {
            return Err(VfsError::TimedOut);
        }
        if stopping {
            return Err(VfsError::Interrupted);
        }
        if !self.check_name(incarnation, name, live) {
            return Err(VfsError::Stale);
        }
        let held = self.name.as_ref().ok_or(VfsError::Stale)?;
        let proof = self
            .parent_proof(held, incarnation, live)
            .ok_or(VfsError::Stale)?;
        let mut end = deadline.min(proof.expires());
        if let Some(route) = live.current.route {
            end = end.min(route.end());
        }
        if held.child.is_some() {
            end = end.min(
                HeldName::child_end(
                    held.status.ok_or(VfsError::Stale)?,
                    held.location,
                    held.child_route,
                    live,
                    self.limits.first_send,
                )
                .ok_or(VfsError::Stale)?,
            );
        }
        Ok(end)
    }

    fn parent_proof(
        &self,
        held: &HeldName,
        incarnation: u64,
        live: &LiveProofs,
    ) -> Option<&RetainedProof> {
        let image = self.state.image(held.slot)?;
        self.state.has_location().then_some(())?;
        Self::lookup_proof(
            self.other.get(held.slot).and_then(Option::as_ref),
            image,
            incarnation,
            live,
        )
    }

    fn lookup_proof<'s>(
        other: Option<&'s RetainedProof>,
        image: &'s Image<'a>,
        incarnation: u64,
        live: &LiveProofs,
    ) -> Option<&'s RetainedProof> {
        if image.status.incarnation != incarnation {
            return None;
        }
        [(!image.defeated).then_some(&image.proof), other]
            .into_iter()
            .flatten()
            .find(|proof| proof.matches(live.key, Operation::Lookup, &live.current, live.now))
    }

    /// Whether the checked raw location record is still held.
    #[must_use]
    pub const fn has_location(&self) -> bool {
        self.state.has_location()
    }

    fn clear_unused_location(&mut self, routes: &mut Routes<'_, '_, 1>, live: &LiveRoute) {
        if routes.observe_active(live) {
            return;
        }
        let holder = routes.location_holder(self.scope, live);
        for open in self.state.opens.iter_mut().flatten() {
            open.defeated |= !open.proof.keeps_location(live, holder);
        }
        if holder.is_none()
            && self.state.images.iter().all(Option::is_none)
            && self.state.opens.iter().flatten().all(|open| open.defeated)
        {
            self.state.location.clear();
        }
    }

    fn in_scope(&self, key: CacheKey) -> bool {
        key.file.volume == self.scope.file.volume
            && key
                == (CacheKey {
                    file: key.file,
                    ..self.scope
                })
    }

    /// Supplies the next fresh whole fetch with comparison storage.
    /// Discards a previous candidate before the workspace can be overwritten.
    pub fn fresh_bytes(&mut self) -> &mut [u8] {
        if self.name.is_some() || matches!(self.work, Some(Work::Staged(_) | Work::Reuse { .. })) {
            self.discard_fill();
        }
        self.state.fresh_bytes()
    }

    /// Selects a route for new combined work. Checked incarnation
    /// differences retire the route and directories before this call returns.
    /// On a checked difference, the owner ends every trial handle and snapshot at once.
    ///
    /// # Errors
    /// As for [`crate::routes::Request::select`].
    pub fn select_route(
        &mut self,
        routes: &mut Routes<'_, '_, 1>,
        key: RouteKey<'_>,
        identity: IdentityCheck<'_>,
        live: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<Option<RouteSerial>, RouteError> {
        let result = routes
            .combined_request()
            .map_err(RouteError::Request)?
            .select(key, identity, live, deadline);
        if is_incarnation_difference(&result) {
            self.retire(routes);
        }
        result
    }

    /// Supplies checked location evidence under the listing store's rules.
    pub fn observe_location(
        &mut self,
        routes: &mut Routes<'_, '_, 1>,
        live: &LiveRoute,
        words: Option<&[u32; LOCATION_WORDS]>,
        may_start: bool,
        known_difference: bool,
    ) -> LocationUse {
        routes.observe_active(live);
        let result =
            self.state
                .location
                .observe(words, may_start && !self.state.retired, known_difference);
        if result == LocationUse::Retire {
            self.retire(routes);
        }
        result
    }

    /// Applies the open's checked listing status and offers its own proof
    /// admission. Release the open unless `check_open` passed and the
    /// original success was accepted.
    pub fn admit_open(
        &mut self,
        handle: HandleId,
        checked: CheckedDirectoryStatus,
        routes: &mut Routes<'_, '_, 1>,
        proof: Option<RetainedProof>,
        live: &LiveProofs,
    ) -> ObservationUse {
        let status = checked.status;
        let proof = proof
            .filter(|_| {
                self.in_scope(status.key)
                    && self.state.opens.iter().flatten().count() < self.limits.opens
                    && usize::try_from(status.extent).is_ok_and(|n| n <= self.limits.image_bytes)
            })
            .and_then(|proof| proof.with_first_send_cap(self.limits.first_send, live.now));
        let result = self.observe_status(
            routes,
            checked,
            Operation::ReadDirectory,
            live.current.fence,
        );
        if result != ObservationUse::Retire && checked.listing != Decision::Granted {
            return ObservationUse::Reject(VfsError::Access);
        }
        if result != ObservationUse::Proceed {
            return result;
        }
        self.state.keep_open(handle, status, proof.as_ref(), live)
    }

    /// Rechecks retention of the open at claim using the final live sample.
    /// Release the open unless this check passed and the original success
    /// was accepted.
    #[must_use]
    pub fn check_open(&self, handle: HandleId, live: &LiveProofs) -> bool {
        self.state.has_location() && self.state.open(handle, live).is_some()
    }

    /// Reserves an installed listing image for a Start. Its age and any
    /// previous snapshot stay in place until the owner settles the reply.
    #[must_use]
    pub fn begin_page_reuse(&mut self, handle: HandleId, live: &LiveProofs) -> bool {
        if self.name.is_some()
            || self.work.is_some()
            || self.state.pin_target(handle, self.limits.pins).is_none()
        {
            return false;
        }
        let Some(pin) = self
            .state
            .images
            .iter()
            .enumerate()
            .map(|(slot, _)| Pin { handle, slot })
            .find(|&pin| self.page_image(pin, live).is_some())
        else {
            return false;
        };
        self.work = Some(Work::Reuse {
            pin,
            claimed: false,
        });
        true
    }

    /// Applies the checked planning or whole-fetch evidence for one
    /// revalidated page, including EOF. A matching fetch grants only this
    /// fresh page. The owner retains the deciding ticket through claim.
    pub fn revalidate_page(
        &mut self,
        handle: HandleId,
        checked: CheckedDirectoryStatus,
        routes: &mut Routes<'_, '_, 1>,
        fence: Fence,
        bytes: Option<&[u8]>,
    ) -> ObservationUse {
        let operation = Operation::ReadDirectory;
        let phase = bytes.map_or(StatusPhase::Planning(Some(handle)), |bytes| {
            StatusPhase::Data {
                handle: Some(handle),
                operation,
                length: bytes.len(),
            }
        });
        self.observe(routes, checked, phase, operation, fence, bytes)
    }

    /// Begins a Start fill with the open's current proof and room for a pin.
    #[must_use]
    pub fn begin_page_fill(&mut self, handle: HandleId, live: &LiveProofs) -> bool {
        let Some(open) = self.state.open(handle, live) else {
            return false;
        };
        self.state.pin_target(handle, self.limits.pins).is_some()
            && self.begin_fill(open.status, Some(handle), live)
    }

    /// Borrows a Start page only while the open and image proofs both hold.
    #[must_use]
    pub fn staged_page(&self, live: &LiveProofs) -> Option<ImageView<'_>> {
        if let Some(Work::Reuse { pin, .. }) = self.work {
            return self.page_image(pin, live);
        }
        let Some(Work::Staged(staged)) = &self.work else {
            return None;
        };
        self.staged_live(staged, live).then_some(())?;
        let handle = staged.fill.handle?;
        let open = self.state.open(handle, live)?;
        Some(ImageView {
            bytes: self.state.fresh.storage.get(..staged.length)?,
            index: &self.staging.as_ref()?.storage,
            end: open.page_end(&staged.proof, live),
        })
    }

    /// Checks a pinned snapshot, including at EOF. EOF leaves its pin.
    #[must_use]
    pub fn local_page(&self, handle: HandleId, live: &LiveProofs) -> LocalPage<'_> {
        let Some(pin) = self.state.pin(handle) else {
            return LocalPage::Stale;
        };
        self.page_image(pin, live)
            .map_or(LocalPage::Revalidate, LocalPage::Page)
    }

    fn page_image(&self, pin: Pin, live: &LiveProofs) -> Option<ImageView<'_>> {
        self.state.has_location().then_some(())?;
        let open = self.state.open(pin.handle, live)?;
        let image = self
            .state
            .image(pin.slot)
            .filter(|image| image.status == open.status)?;
        let grant = if image.eligible(open, live) {
            &image.proof
        } else {
            self.other.get(pin.slot)?.as_ref().filter(|proof| {
                proof.matches(live.key, Operation::ReadDirectory, &live.current, live.now)
            })?
        };
        Some(ImageView {
            end: open.page_end(grant, live),
            ..image.view()
        })
    }

    /// Ends the handle's retained open and snapshot.
    pub fn release(&mut self, handle: HandleId, routes: &mut Routes<'_, '_, 1>, live: &LiveRoute) {
        if matches!(&self.work, Some(Work::Fetch(fill) | Work::Staged(Staged { fill, .. })) if fill.handle == Some(handle))
            || matches!(self.work, Some(Work::Reuse { pin, .. }) if pin.handle == handle)
        {
            self.discard_fill();
        }
        self.state.release_open(handle);
        self.clear_unused_location(routes, live);
    }

    /// Ends a pin when its snapshot ends or an accepted fresh Start replaces it.
    pub fn end_snapshot(&mut self, handle: HandleId) {
        self.state.end_snapshot(handle);
    }

    /// Reclaims expired state before starting a combined request.
    /// The owner funds fresh and safety room before this call.
    ///
    /// # Errors
    /// Returns the fresh receipt and defeats the old request if one is active.
    pub fn begin_request(
        &mut self,
        routes: &mut Routes<'a, '_, 1>,
        fresh: Reservation<'a>,
        mode: RequestMode,
        live: &LiveRoute,
    ) -> Result<(), Reservation<'a>> {
        routes.reap(live);
        if let Some(sample) = live.sample {
            self.reclaim_expired(routes, live, sample.boot);
        } else {
            self.clear_unused_location(routes, live);
        }
        routes.begin(fresh, mode, true)
    }

    /// Ends the combined state at close and releases the location record.
    pub fn close(&mut self, routes: &mut Routes<'_, '_, 1>) {
        self.retire(routes);
        routes.close();
    }

    /// Ends directory work and the actual route request. Return the fresh
    /// receipt after the owner releases the storage it covers.
    pub fn end_request(
        &mut self,
        routes: &mut Routes<'a, '_, 1>,
        live: &LiveRoute,
    ) -> Option<Reservation<'a>> {
        self.discard_fill();
        let fresh = routes.finish_request();
        self.clear_unused_location(routes, live);
        // The finding request could not start a new location record.
        self.state.retired = false;
        fresh
    }

    /// Begins a LOOKUP fill after checking the planning status. No slot is
    /// reserved until the whole reply has been compared.
    #[must_use]
    pub fn begin_lookup_fill(&mut self, plan: DirectoryStatus, live: &LiveProofs) -> bool {
        self.begin_fill(plan, None, live)
    }

    fn begin_fill(
        &mut self,
        plan: DirectoryStatus,
        handle: Option<HandleId>,
        live: &LiveProofs,
    ) -> bool {
        if self.work.is_some()
            || self.name.is_some()
            || self.state.image_slots == 0
            || !self.state.has_location()
            || !self.in_scope(plan.key)
            || plan.key != live.key
            || plan.kind != Some(ObjectKind::Directory)
            || !usize::try_from(plan.extent).is_ok_and(|length| length <= self.limits.image_bytes)
        {
            return false;
        }
        self.work = Some(Work::Fetch(Fill {
            plan,
            handle,
            comparison_lost: false,
        }));
        true
    }

    /// Submit every checked directory status, including a fresh parent's
    /// child status and statuses that decide a refusal.
    pub fn observe_status(
        &mut self,
        routes: &mut Routes<'_, '_, 1>,
        checked: CheckedDirectoryStatus,
        operation: Operation,
        fence: Fence,
    ) -> ObservationUse {
        self.observe(
            routes,
            checked,
            StatusPhase::Planning(None),
            operation,
            fence,
            None,
        )
    }

    /// Compares a ticket-checked whole fetch before reclaiming any held image.
    /// Supply its own authorised bytes, as distinct from any staged candidate.
    pub fn observe_fetch(
        &mut self,
        routes: &mut Routes<'_, '_, 1>,
        checked: CheckedDirectoryStatus,
        operation: Operation,
        fence: Fence,
        bytes: &[u8],
    ) -> ObservationUse {
        self.observe(
            routes,
            checked,
            StatusPhase::Data {
                handle: None,
                operation,
                length: bytes.len(),
            },
            operation,
            fence,
            Some(bytes),
        )
    }

    fn observe(
        &mut self,
        routes: &mut Routes<'_, '_, 1>,
        checked: CheckedDirectoryStatus,
        phase: StatusPhase,
        operation: Operation,
        fence: Fence,
        external: Option<&[u8]>,
    ) -> ObservationUse {
        let status = checked.status;
        let decision = checked.decision(operation);
        let staged = match &self.work {
            Some(Work::Staged(staged)) => {
                self.state
                    .fresh
                    .storage
                    .get(..staged.length)
                    .map(|bytes| Comparison {
                        status: staged.fill.plan,
                        fence: staged.proof.fence(),
                        bytes,
                    })
            }
            _ => None,
        };
        let compared = Comparison::check(
            self.state
                .images
                .iter()
                .flatten()
                .map(Image::comparison)
                .chain(staged),
            status,
            fence,
            DirectoryStore::whole_bytes(
                status,
                phase,
                decision,
                external.unwrap_or(&self.state.fresh.storage),
            ),
        );
        let lower = match compared {
            Ok(lower) => lower,
            Err(result) => {
                if result == ObservationUse::Retire {
                    self.retire(routes);
                }
                return result;
            }
        };
        for (image, other) in self.state.images.iter().zip(&mut self.other) {
            if image
                .as_ref()
                .zip(other.as_ref())
                .is_some_and(|(image, proof)| {
                    image
                        .status
                        .conflicts(status, checked.decision(proof.operation()))
                })
            {
                *other = None;
            }
        }
        if matches!(self.work, Some(Work::Reuse { pin, .. }) if self.state.image(pin.slot).is_some_and(|image|
            image.status.conflicts(status, checked.listing)))
        {
            self.discard_fill();
        }
        if let Some(Work::Staged(staged)) = &mut self.work {
            if staged
                .fill
                .plan
                .conflicts(status, checked.decision(staged.fill.operation()))
            {
                self.discard_fill();
            } else if staged.other.is_some_and(|proof| {
                staged
                    .fill
                    .plan
                    .conflicts(status, checked.decision(proof.operation()))
            }) {
                staged.other = None;
            }
        }
        let result = self
            .state
            .apply_for(status, phase, decision, lower, Some(checked));
        if lower {
            for ((place, spare), other) in self
                .state
                .images
                .iter_mut()
                .zip(&mut self.spare)
                .zip(&mut self.other)
            {
                if place
                    .as_ref()
                    .is_some_and(|image| image.status.same_object(status))
                {
                    Self::recycle(place, spare, &mut self.work);
                    *other = None;
                }
            }
        }
        result
    }

    fn recycle(
        place: &mut Option<Image<'a>>,
        spare: &mut Option<Buffers<'a>>,
        work: &mut Option<Work>,
    ) {
        if let Some(image) = place.take() {
            if let Some(Work::Fetch(fill)) = work {
                fill.comparison_lost |= image.status.comparable(fill.plan);
            }
            *spare = Some(Buffers {
                bytes: image.bytes,
                index: image.index,
            });
        }
    }

    fn retire(&mut self, routes: &mut Routes<'_, '_, 1>) {
        self.discard_fill();
        self.other.fill(None);
        for (place, spare) in self.state.images.iter_mut().zip(&mut self.spare) {
            Self::recycle(place, spare, &mut self.work);
        }
        self.state.retire();
        routes.retire_incarnation();
    }

    /// Applies the checked data reply before reserving a destination.
    /// The candidate remains in the comparison and staging buffers.
    /// Supply the complete record count from the decoder of this same fetch.
    pub fn stage_fill(
        &mut self,
        routes: &mut Routes<'_, '_, 1>,
        reply: &CombinedFillReply<'_>,
        entry_count: usize,
    ) -> ObservationUse {
        self.stage_fill_with(routes, reply, entry_count, None)
    }

    /// Stages with a second operation's independent planning and data proof.
    /// Supply it only from the same checked planning and data replies.
    pub fn stage_fill_with(
        &mut self,
        routes: &mut Routes<'_, '_, 1>,
        reply: &CombinedFillReply<'_>,
        entry_count: usize,
        other: Option<RetainedProof>,
    ) -> ObservationUse {
        let Some(Work::Fetch(fill)) = self.work.take_if(|work| matches!(work, Work::Fetch(_)))
        else {
            return ObservationUse::FreshOnly;
        };
        let operation = fill.operation();
        let result = self.observe(
            routes,
            reply.checked,
            StatusPhase::Data {
                handle: None,
                operation,
                length: reply.length,
            },
            operation,
            reply.live.current.fence,
            None,
        );
        if result != ObservationUse::Proceed {
            return result;
        }
        if fill.comparison_lost
            || fill.plan != reply.checked.status
            || reply.live.key != fill.plan.key
        {
            return ObservationUse::FreshOnly;
        }
        let Some(proof) =
            fill.plan
                .data_proof(&reply.proof, operation, &reply.live, self.limits.first_send)
        else {
            return ObservationUse::FreshOnly;
        };
        if fill
            .handle
            .is_some_and(|handle| self.state.open(handle, &reply.live).is_none())
            || reply.index.len() != entry_count
            || entry_count > self.limits.records
            || !reply.index.iter().all(|record| record.fits(reply.length))
        {
            return ObservationUse::FreshOnly;
        }
        let Some(slot) =
            self.state
                .fill_slot(fill.plan, &reply.live, true, &self.other, Some(routes))
        else {
            return ObservationUse::FreshOnly;
        };
        let Some(staging) = self.staging.as_mut() else {
            return ObservationUse::FreshOnly;
        };
        staging.storage.clear();
        staging.storage.extend_from_slice(reply.index);
        let other = other.and_then(|proof| {
            let other_operation = proof.operation();
            if other_operation == operation
                || reply.checked.decision(other_operation) != Decision::Granted
                || !matches!(
                    other_operation,
                    Operation::Lookup | Operation::ReadDirectory
                )
            {
                return None;
            }
            fill.plan
                .data_proof(&proof, other_operation, &reply.live, self.limits.first_send)
        });
        self.work = Some(Work::Staged(Staged {
            fill,
            slot,
            length: reply.length,
            proof,
            other,
            claimed: false,
        }));
        ObservationUse::Proceed
    }

    /// Checks the staged proof and reservation with the final live sample.
    /// The owner also checks the deciding reply and performs the full claim.
    pub fn check_fill(&mut self, live: &LiveProofs) -> bool {
        if let Some(Work::Reuse { pin, .. }) = self.work {
            let claimed = self.page_image(pin, live).is_some();
            self.work = Some(Work::Reuse { pin, claimed });
            return claimed;
        }
        let Some(Work::Staged(staged)) = &self.work else {
            return false;
        };
        let claimed = self.staged_live(staged, live);
        if let Some(Work::Staged(staged)) = &mut self.work {
            staged.claimed = claimed;
            staged.other = staged.other.filter(|proof| {
                proof.matches(live.key, proof.operation(), &live.current, live.now)
            });
        }
        claimed
    }

    fn staged_live(&self, staged: &Staged, live: &LiveProofs) -> bool {
        !self.state.is_pinned(staged.slot)
            && self.state.has_location()
            && staged
                .proof
                .matches(live.key, staged.fill.operation(), &live.current, live.now)
            && staged
                .fill
                .handle
                .is_none_or(|handle| self.state.open(handle, live).is_some())
    }

    /// Installs a claimed candidate on acceptance of the original checked
    /// success or absence. A refusal or second settlement installs nothing.
    pub fn settle_fill(&mut self, accepted: bool) -> bool {
        if let Some(Work::Reuse { pin, claimed }) = self.work {
            self.work = None;
            if !accepted || !claimed {
                return false;
            }
            let Some(place) = self
                .state
                .pin_target(pin.handle, self.limits.pins)
                .and_then(|index| self.state.pins.get_mut(index))
            else {
                return false;
            };
            *place = Some(pin);
            return true;
        }
        let Some(Work::Staged(staged)) = self.work.take() else {
            return false;
        };
        if !accepted || !staged.claimed {
            self.discard_fill();
            return false;
        }
        let pin_index = if let Some(handle) = staged.fill.handle {
            let Some(slot) = self
                .state
                .pin_target(handle, self.limits.pins)
                .and_then(|index| self.state.pins.get_mut(index))
            else {
                return false;
            };
            Some((
                slot,
                Pin {
                    handle,
                    slot: staged.slot,
                },
            ))
        } else {
            None
        };
        let Some(age) = self.state.age.checked_add(1) else {
            return false;
        };
        let (Some(place), Some(spare), Some(staging)) = (
            self.state.images.get_mut(staged.slot),
            self.spare.get_mut(staged.slot),
            self.staging.as_mut(),
        ) else {
            return false;
        };
        let Some(mut buffers) = place
            .take()
            .map(|image| Buffers {
                bytes: image.bytes,
                index: image.index,
            })
            .or_else(|| spare.take())
        else {
            return false;
        };
        self.state.fresh.storage.truncate(staged.length);
        mem::swap(&mut buffers.bytes, &mut self.state.fresh);
        mem::swap(&mut buffers.index, staging);
        self.state.fresh.storage.resize(self.limits.image_bytes, 0);
        staging.storage.clear();
        *place = Some(Image {
            status: staged.fill.plan,
            proof: staged.proof,
            age,
            defeated: false,
            bytes: buffers.bytes,
            index: buffers.index,
        });
        if let Some((place, pin)) = pin_index {
            *place = Some(pin);
        }
        if let Some(other) = self.other.get_mut(staged.slot) {
            *other = staged.other;
        }
        self.state.age = age;
        true
    }

    /// Discards staging and any kept-name reservation before a fresh retry.
    pub fn discard_fill(&mut self) {
        self.work = None;
        self.name = None;
        if let Some(staging) = &mut self.staging {
            staging.storage.clear();
        }
    }

    /// Frees expired unpinned slots while preserving the staged destination.
    /// Losing a comparable image before a reply bars installation.
    pub fn reclaim_expired(
        &mut self,
        routes: &mut Routes<'_, '_, 1>,
        live: &LiveRoute,
        now: BootInstant,
    ) {
        for (slot, (place, spare)) in self
            .state
            .images
            .iter_mut()
            .zip(&mut self.spare)
            .enumerate()
        {
            if self.state.pins.iter().flatten().any(|pin| pin.slot == slot)
                || self.name.as_ref().is_some_and(|name| name.slot == slot)
                || matches!(self.work, Some(Work::Reuse { pin, .. }) if pin.slot == slot)
                || matches!(self.work, Some(Work::Staged(staged)) if staged.slot == slot)
                || self
                    .other
                    .get(slot)
                    .and_then(Option::as_ref)
                    .is_some_and(|proof| !proof.expires().has_passed(now))
                || !place
                    .as_ref()
                    .is_some_and(|image| image.proof.expires().has_passed(now))
            {
                continue;
            }
            Self::recycle(place, spare, &mut self.work);
            if let Some(other) = self.other.get_mut(slot) {
                *other = None;
            }
        }
        for open in self.state.opens.iter_mut().flatten() {
            open.defeated |= open.proof.expires().has_passed(now);
        }
        self.clear_unused_location(routes, live);
    }
}
