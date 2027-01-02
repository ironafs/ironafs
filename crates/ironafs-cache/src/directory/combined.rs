// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Installed and staged images for the combined directory trial.

use alloc::boxed::Box;
use core::mem::{self, size_of};
use core::time::Duration;
use ironafs_budget::{Account, Allocation};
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
use crate::proof::{CacheKey, Fence, FileProofInput, Observation, RetainedProof};
use crate::routes::{
    IdentityCheck, LiveRoute, RequestMode, RetainedRoute, RouteError, RouteKey, RouteSerial,
    Routes, is_incarnation_difference,
};
use ironafs_budget::Reservation;

#[cfg(test)]
type LookupFillState = (
    alloc::vec::Vec<(DirectoryStatus, usize, bool)>,
    Option<(usize, bool)>,
);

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
    /// The whole reply's own first-hand-off fence.
    pub fence: Fence,
    /// The current live facts.
    pub live: LiveProofs,
}

/// Checked whole-data evidence and optional installation authority.
#[derive(Clone, Copy, Debug)]
pub struct FillInput<'a> {
    /// Status and both decisions from the whole data reply.
    pub checked: CheckedDirectoryStatus,
    /// The operation for which the fetch was checked.
    pub op: Operation,
    /// The whole reply's data, for comparison even when staging is unavailable.
    pub bytes: &'a [u8],
    /// The handle right checked for this page; LOOKUP supplies false.
    pub open_right: bool,
    /// Route, request deadline and the planning and data grants.
    pub offer: (RouteKey<'a>, RouteSerial, BootDeadline, FileProofInput),
    /// The other operation's independent grants from the same replies.
    pub other: Option<FileProofInput>,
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

/// Out-of-line storage for one combined directory state and its metadata charge.
#[derive(Debug)]
pub struct FixedCombinedDirectories<'a> {
    storage: Box<[CombinedDirectories<'a>; 1]>,
    _charge: Allocation<'a>,
}

impl<'a> FixedCombinedDirectories<'a> {
    /// Funds the fixed allocation and its directory buffers in the same account.
    ///
    /// # Errors
    /// Refuses invalid limits and unavailable or excess required capacity.
    pub fn new(
        account: &'a Account,
        scope: CacheKey,
        limits: DirectoryLimits,
    ) -> Result<Self, VfsError> {
        let layout = CombinedDirectories::buffer_layout(limits)?;
        let mut funded = Funded::new(account, 1)?;
        funded.storage.push(CombinedDirectories::fund(
            account, scope, limits, layout, 0,
        )?);
        let (storage, charge) = funded.into_parts();
        let storage = storage
            .into_boxed_slice()
            .try_into()
            .map_err(|_| VfsError::Busy)?;
        Ok(Self {
            storage,
            _charge: charge,
        })
    }

    /// Borrows the directory state without transferring its storage charge.
    pub fn directories(&mut self) -> &mut CombinedDirectories<'a> {
        let [directories] = self.storage.as_mut();
        directories
    }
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
        let layout = Self::buffer_layout(limits)?;
        Self::fund(account, scope, limits, layout, size_of::<Self>())
    }

    fn buffer_layout(limits: DirectoryLimits) -> Result<(usize, usize, usize), VfsError> {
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
        Ok((room, index, slot))
    }

    fn fund(
        account: &'a Account,
        scope: CacheKey,
        limits: DirectoryLimits,
        (room, index, slot): (usize, usize, usize),
        local_metadata: usize,
    ) -> Result<Self, VfsError> {
        let mut state = DirectoryStore::fund_fresh(
            account,
            scope.context,
            scope.binding,
            limits.image_bytes,
            local_metadata,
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
    ///
    /// # Errors
    /// A refused request or failed borrow supplies no name answer.
    pub fn kept_name(
        &mut self,
        incarnation: u64,
        name: &Name,
        key: CacheKey,
        routes: &mut Routes<'_, '_, 1>,
        at: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<NameAnswer<'_>, VfsError> {
        let mut request = routes.combined_request()?;
        let Some(route) = request.preview_route(key, at, deadline)? else {
            return Ok(NameAnswer::AskFresh);
        };
        let live = at
            .live_proofs(key, true, Some(route))
            .ok_or(VfsError::Stale)?;
        self.select_name(
            incarnation,
            name,
            &live,
            Some(route.serial),
            Self::read_name,
            || {
                request
                    .retained_route(route.serial, at, deadline)
                    .map(|_| ())
            },
        )
    }

    fn read_name(image: &Image<'_>, name: &Name) -> Result<Option<FileId>, VfsError> {
        for record in &image.index.storage {
            let candidate = record
                .entry(&image.bytes.storage, image.status.key.file.volume)
                .ok_or(VfsError::Stale)?;
            if compare_names(candidate.name, name.as_bytes()).is_eq() {
                return Ok(Some(candidate.id));
            }
        }
        Ok(None)
    }

    #[cfg(test)]
    pub(crate) fn kept_name_with(
        &mut self,
        incarnation: u64,
        name: &Name,
        live: &LiveProofs,
    ) -> NameAnswer<'_> {
        self.name_with(incarnation, name, live, Self::read_name)
    }

    #[cfg(test)]
    pub(in crate::directory) fn name_with(
        &mut self,
        incarnation: u64,
        name: &Name,
        live: &LiveProofs,
        read: impl Fn(&Image<'_>, &Name) -> Result<Option<FileId>, VfsError>,
    ) -> NameAnswer<'_> {
        self.select_name(incarnation, name, live, None, read, || Ok(()))
            .unwrap_or(NameAnswer::AskFresh)
    }

    #[cfg(test)]
    pub(in crate::directory) fn name_with_borrow(
        &mut self,
        incarnation: u64,
        name: &Name,
        live: &LiveProofs,
        borrow: impl FnOnce() -> Result<(), VfsError>,
    ) -> Result<NameAnswer<'_>, VfsError> {
        self.select_name(incarnation, name, live, None, Self::read_name, borrow)
    }

    fn select_name(
        &mut self,
        incarnation: u64,
        name: &Name,
        live: &LiveProofs,
        serial: Option<RouteSerial>,
        read: impl Fn(&Image<'_>, &Name) -> Result<Option<FileId>, VfsError>,
        borrow: impl FnOnce() -> Result<(), VfsError>,
    ) -> Result<NameAnswer<'_>, VfsError> {
        if self.name.is_some() || self.work.is_some() || !self.state.has_location() {
            return Ok(NameAnswer::AskFresh);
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
                    .filter(|proof| serial.is_none() || proof.route_serial() == serial)
                    .map(|proof| (slot, image, proof))
                })
        else {
            return Ok(NameAnswer::AskFresh);
        };
        let Ok(result) = read(image, name) else {
            return Ok(NameAnswer::AskFresh);
        };
        let mut bytes = [0; MAX_NAME_BYTES];
        let length = name.as_bytes().len();
        let Some(dst) = bytes.get_mut(..length) else {
            return Ok(NameAnswer::AskFresh);
        };
        dst.copy_from_slice(name.as_bytes());
        borrow()?;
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
        Ok(result.map_or(NameAnswer::Absent(proof, end), |file| {
            NameAnswer::Found(file, end)
        }))
    }

    #[cfg(test)]
    pub(crate) fn test_child_location(&self) -> Option<bool> {
        let held = self.name.as_ref()?;
        held.status.map(|_| held.location.is_some())
    }

    /// Rechecks the parent, component and exact selected identity or absence.
    #[must_use]
    pub fn check_selection(
        &self,
        incarnation: u64,
        name: &Name,
        live: &LiveProofs,
        expected: Option<FileId>,
    ) -> bool {
        self.check_selection_bytes(incarnation, name.as_bytes(), live, expected)
    }

    /// Rechecks the exact selected component from the owner's bounded request storage.
    #[must_use]
    pub fn check_selection_bytes(
        &self,
        incarnation: u64,
        name: &[u8],
        live: &LiveProofs,
        expected: Option<FileId>,
    ) -> bool {
        self.name
            .as_ref()
            .is_some_and(|held| held.child == expected)
            && self.check_name_bytes(incarnation, name, live)
    }

    /// Rechecks the held parent and exact name against the latest live proof.
    /// The owner also checks any fresh child status before publication.
    #[must_use]
    pub fn check_name(&self, incarnation: u64, name: &Name, live: &LiveProofs) -> bool {
        self.check_name_bytes(incarnation, name.as_bytes(), live)
    }

    fn check_name_bytes(&self, incarnation: u64, name: &[u8], live: &LiveProofs) -> bool {
        self.state.has_location()
            && self.name.as_ref().is_some_and(|held| {
                held.bytes.get(..held.length) == Some(name)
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
        let mut request = routes.combined_request().map_err(RouteError::Request)?;
        let result = request.select(key, identity, live, deadline);
        if is_incarnation_difference(&result) {
            self.retire(routes);
        }
        result
    }

    /// Checks an ended borrow for the sealed retirement refusal alone.
    ///
    /// # Errors
    /// Deadline and Closing precede stale evidence.
    pub fn check_retired_borrow(
        &self,
        routes: &mut Routes<'_, '_, 1>,
        key: RouteKey<'_>,
        serial: RouteSerial,
        expected_527: Option<Fence>,
        at: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<BootDeadline, VfsError> {
        routes.check_retired_borrow(key, serial, expected_527, at, deadline, self.state.retired)
    }

    /// Checks the request's borrow, if any, after the deciding prefix retired the volume.
    ///
    /// # Errors
    /// Refuses a missing deciding borrow or an ended borrow whose evidence no longer holds.
    pub fn check_retired_request(
        &self,
        routes: &mut Routes<'_, '_, 1>,
        key: RouteKey<'_>,
        prefix: (Fence, Option<RouteSerial>),
        at: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<Option<BootDeadline>, VfsError> {
        routes.check_retired_request(key, prefix, at, deadline, self.state.retired)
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
        fence: Fence,
        at: &LiveRoute,
        offer: Option<(RouteKey<'_>, RouteSerial, BootDeadline, FileProofInput)>,
    ) -> ObservationUse {
        match self.observe_open(routes, checked, fence) {
            ObservationUse::Proceed => {}
            result => return result,
        }
        let status = checked.status;
        let Some(offer @ (_, _, _, file)) = offer else {
            return ObservationUse::FreshOnly;
        };
        let Some(mut live) = Self::fill_facts(
            routes,
            fence,
            at,
            &offer,
            checked.listing == Decision::Granted,
        ) else {
            return ObservationUse::FreshOnly;
        };
        if !self.open_room(status)
            || self.state.open_slot(handle, status, &live).is_none()
            || file.data.is_some()
        {
            return ObservationUse::FreshOnly;
        }
        let Some(proof) = self.bind_offer(
            routes,
            checked,
            Operation::ReadDirectory,
            at,
            offer,
            &mut live,
        ) else {
            return ObservationUse::FreshOnly;
        };
        self.state.keep_open(handle, status, Some(&proof), &live)
    }

    fn observe_open(
        &mut self,
        routes: &mut Routes<'_, '_, 1>,
        checked: CheckedDirectoryStatus,
        fence: Fence,
    ) -> ObservationUse {
        let result = self.observe_status(routes, checked, Operation::ReadDirectory, fence);
        if result != ObservationUse::Retire && checked.listing != Decision::Granted {
            return ObservationUse::Reject(VfsError::Access);
        }
        result
    }

    fn open_room(&self, status: DirectoryStatus) -> bool {
        self.in_scope(status.key)
            && self.state.opens.iter().flatten().count() < self.limits.opens
            && usize::try_from(status.extent).is_ok_and(|n| n <= self.limits.image_bytes)
    }

    /// Exercises open admission with proofs already built by the pure models.
    #[cfg(test)]
    pub(crate) fn admit_open_with(
        &mut self,
        handle: HandleId,
        checked: CheckedDirectoryStatus,
        routes: &mut Routes<'_, '_, 1>,
        fence: Fence,
        proof: Option<&RetainedProof>,
        live: &LiveProofs,
    ) -> ObservationUse {
        let result = self.observe_open(routes, checked, fence);
        if result != ObservationUse::Proceed {
            return result;
        }
        let status = checked.status;
        let proof = proof
            .filter(|_| fence == live.current.fence && self.open_room(status))
            .and_then(|proof| proof.with_first_send_cap(self.limits.first_send, live.now));
        self.state.keep_open(handle, status, proof.as_ref(), live)
    }

    /// Rechecks retention of the open at claim using the final live sample.
    /// Release the open unless this check passed and the original success
    /// was accepted.
    #[must_use]
    pub fn check_open(&self, handle: HandleId, live: &LiveProofs) -> bool {
        self.state.has_location() && self.state.open(handle, live).is_some()
    }

    #[cfg(test)]
    pub(crate) fn test_open_keys(&self) -> impl Iterator<Item = (HandleId, CacheKey)> + '_ {
        self.state
            .opens
            .iter()
            .flatten()
            .map(|open| (open.handle, open.status.key))
    }

    /// Rechecks provisional open retention under the checked handle right.
    /// The optional offer supplies no borrow or new bound for the answer.
    pub fn check_offered_open(
        &self,
        handle: HandleId,
        routes: &mut Routes<'_, '_, 1>,
        offer: (RouteKey<'_>, RouteSerial, CacheKey),
        at: &LiveRoute,
        deadline: BootDeadline,
        right: Option<HandleId>,
    ) -> bool {
        Self::offered_proof_facts(routes, offer, at, deadline, right == Some(handle))
            .is_some_and(|live| self.check_open(handle, &live))
    }

    /// Reserves an installed listing image for a Start. Its age and any
    /// previous snapshot stay in place until the owner settles the reply.
    ///
    /// # Errors
    /// A refused request or failed borrow supplies no Start reservation.
    pub fn begin_page_reuse(
        &mut self,
        handle: HandleId,
        key: CacheKey,
        open_right: bool,
        routes: &mut Routes<'_, '_, 1>,
        at: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<bool, VfsError> {
        let mut request = routes.combined_request()?;
        let Some(route) = request.preview_route(key, at, deadline)? else {
            return Ok(false);
        };
        let live = at
            .live_proofs(key, open_right, Some(route))
            .ok_or(VfsError::Stale)?;
        let serial = route.serial;
        let Some(pin) = self.reuse_pin(handle, &live, Some(serial)) else {
            return Ok(false);
        };
        request.retained_route(serial, at, deadline)?;
        self.reserve_reuse(pin);
        Ok(true)
    }

    #[cfg(test)]
    pub(crate) fn begin_page_reuse_with(&mut self, handle: HandleId, live: &LiveProofs) -> bool {
        let Some(pin) = self.reuse_pin(handle, live, None) else {
            return false;
        };
        self.reserve_reuse(pin);
        true
    }

    fn reuse_pin(
        &self,
        handle: HandleId,
        live: &LiveProofs,
        serial: Option<RouteSerial>,
    ) -> Option<Pin> {
        if self.name.is_some()
            || self.work.is_some()
            || self.state.pin_target(handle, self.limits.pins).is_none()
        {
            return None;
        }
        self.state
            .images
            .iter()
            .enumerate()
            .map(|(slot, _)| Pin { handle, slot })
            .find(|&pin| self.page_image(pin, live, serial).is_some())
    }

    fn reserve_reuse(&mut self, pin: Pin) {
        self.work = Some(Work::Reuse {
            pin,
            claimed: false,
        });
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

    /// Reserves a fresh Start fill using the qualifying route without borrowing it.
    pub fn begin_offered_page_fill(
        &mut self,
        handle: HandleId,
        routes: &mut Routes<'_, '_, 1>,
        offer: (RouteKey<'_>, RouteSerial, CacheKey),
        at: &LiveRoute,
        deadline: BootDeadline,
        right: Option<HandleId>,
    ) -> bool {
        let open_right = right == Some(handle);
        Self::offered_proof_facts(routes, offer, at, deadline, open_right)
            .is_some_and(|live| self.begin_page_fill(handle, &live))
    }

    /// Borrows a Start page only while the open and image proofs both hold.
    #[must_use]
    pub fn staged_page(&self, live: &LiveProofs) -> Option<ImageView<'_>> {
        if let Some(Work::Reuse { pin, .. }) = self.work {
            return self.page_image(pin, live, None);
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
    ///
    /// # Errors
    /// A refused request or failed borrow supplies no local page.
    pub fn local_page(
        &self,
        handle: HandleId,
        key: CacheKey,
        open_right: bool,
        routes: &mut Routes<'_, '_, 1>,
        at: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<LocalPage<'_>, VfsError> {
        let mut request = routes.combined_request()?;
        let route = request.preview_route(key, at, deadline)?;
        let Some(pin) = self.state.pin(handle) else {
            return Ok(LocalPage::Stale);
        };
        let Some(route) = route else {
            return Ok(LocalPage::Revalidate);
        };
        let live = at
            .live_proofs(key, open_right, Some(route))
            .ok_or(VfsError::Stale)?;
        let Some(page) = self.page_image(pin, &live, Some(route.serial)) else {
            return Ok(LocalPage::Revalidate);
        };
        let held = request.retained_route(route.serial, at, deadline)?;
        Ok(LocalPage::Page(ImageView {
            end: page.end.min(held.end()),
            ..page
        }))
    }

    #[cfg(test)]
    pub(crate) fn local_page_with(&self, handle: HandleId, live: &LiveProofs) -> LocalPage<'_> {
        let Some(pin) = self.state.pin(handle) else {
            return LocalPage::Stale;
        };
        self.page_image(pin, live, None)
            .map_or(LocalPage::Revalidate, LocalPage::Page)
    }

    /// Whether the handle still owns a snapshot pin, regardless of proof expiry.
    #[must_use]
    pub fn has_pin(&self, handle: HandleId) -> bool {
        self.state.pin(handle).is_some()
    }

    fn page_image(
        &self,
        pin: Pin,
        live: &LiveProofs,
        serial: Option<RouteSerial>,
    ) -> Option<ImageView<'_>> {
        self.state.has_location().then_some(())?;
        let open = self.state.open(pin.handle, live)?;
        let image = self
            .state
            .image(pin.slot)
            .filter(|image| image.status == open.status)?;
        let on_route = |proof: &RetainedProof| {
            serial.is_none_or(|serial| proof.route_serial() == Some(serial))
        };
        on_route(&open.proof).then_some(())?;
        let grant = if image.eligible(open, live) && on_route(&image.proof) {
            &image.proof
        } else {
            self.other.get(pin.slot)?.as_ref().filter(|proof| {
                on_route(proof)
                    && proof.matches(live.key, Operation::ReadDirectory, &live.current, live.now)
            })?
        };
        Some(ImageView {
            end: open.page_end(grant, live),
            ..image.view()
        })
    }

    /// Ends the handle's retained open, fill work and pin. The next sampled
    /// maintenance turn checks whether any holders of the location record remain.
    pub fn release_handle(&mut self, handle: HandleId) {
        if matches!(&self.work, Some(Work::Fetch(fill) | Work::Staged(Staged { fill, .. })) if fill.handle == Some(handle))
            || matches!(self.work, Some(Work::Reuse { pin, .. }) if pin.handle == handle)
        {
            self.discard_fill();
        }
        self.state.release_open(handle);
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
        live: Option<&LiveRoute>,
    ) -> Option<Reservation<'a>> {
        routes.combined_request().ok()?;
        self.discard_fill();
        let fresh = routes.finish_request();
        if let Some(live) = live {
            self.clear_unused_location(routes, live);
        }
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
        let operation = match self.work {
            Some(Work::Fetch(fill)) => fill.operation(),
            _ => reply.proof.operation(),
        };
        let fence = reply.fence;
        let result = self.observe(
            routes,
            reply.checked,
            StatusPhase::Data {
                handle: None,
                operation,
                length: reply.length,
            },
            operation,
            fence,
            None,
        );
        let fill = self.take_fetch();
        if result != ObservationUse::Proceed {
            return result;
        }
        let Some((fill, slot)) = self.fill_destination(
            routes,
            fill,
            reply.checked.status,
            operation,
            fence,
            &reply.live,
        ) else {
            return ObservationUse::FreshOnly;
        };
        let Some(proof) =
            fill.plan
                .data_proof(&reply.proof, operation, &reply.live, self.limits.first_send)
        else {
            return ObservationUse::FreshOnly;
        };
        let other = other
            .filter(|other| {
                other.route_serial() == proof.route_serial()
                    && Self::other_granted(reply.checked, operation, other.operation())
            })
            .and_then(|other| {
                fill.plan.data_proof(
                    &other,
                    other.operation(),
                    &reply.live,
                    self.limits.first_send,
                )
            });
        if !self.stage_index(
            entry_count,
            reply.length,
            reply.index.iter().copied().map(Some),
        ) {
            return ObservationUse::FreshOnly;
        }
        self.keep_fill(fill, slot, reply.length, &proof, other.as_ref())
    }

    /// Observes the whole reply even when no candidate can be installed.
    /// The producer supplies a complete validated index in directory order.
    /// A refused candidate leaves the independently checked fresh bytes usable.
    pub fn stage_fill_from<I: Iterator<Item = Option<IndexRecord>>>(
        &mut self,
        routes: &mut Routes<'_, '_, 1>,
        reply: FillInput<'_>,
        fence: Fence,
        at: &LiveRoute,
        make_index: impl FnOnce() -> Option<(usize, I)>,
    ) -> ObservationUse {
        let result = self.observe_fetch(routes, reply.checked, reply.op, fence, reply.bytes);
        let fill = self.take_fetch();
        if result != ObservationUse::Proceed {
            return result;
        }
        let (key, serial, deadline, grants) = reply.offer;
        let Some(mut live) = Self::fill_facts(routes, fence, at, &reply.offer, reply.open_right)
        else {
            return ObservationUse::FreshOnly;
        };
        let length = reply.bytes.len();
        if self.state.fresh.storage.get(..length) != Some(reply.bytes)
            || deadline.has_passed(live.now)
            || grants.data.is_none()
            || !Self::file_grants(&grants, reply.checked, reply.op, &live)
        {
            return ObservationUse::FreshOnly;
        }
        let Some((fill, slot)) =
            self.fill_destination(routes, fill, reply.checked.status, reply.op, fence, &live)
        else {
            return ObservationUse::FreshOnly;
        };
        if !make_index().is_some_and(|(count, index)| self.stage_index(count, length, index)) {
            return ObservationUse::FreshOnly;
        }
        let Some(proof) =
            self.bind_offer(routes, reply.checked, reply.op, at, reply.offer, &mut live)
        else {
            self.discard_fill();
            return ObservationUse::FreshOnly;
        };
        let other = reply
            .other
            .filter(|other| {
                Self::other_granted(reply.checked, reply.op, other.operation)
                    && other.status.observation == grants.status.observation
                    && other.data.map(|grant| grant.observation)
                        == grants.data.map(|grant| grant.observation)
            })
            .and_then(|other| {
                self.bind_offer(
                    routes,
                    reply.checked,
                    other.operation,
                    at,
                    (key, serial, deadline, other),
                    &mut live,
                )
            });
        self.keep_fill(fill, slot, length, &proof, other.as_ref())
    }

    fn other_granted(
        checked: CheckedDirectoryStatus,
        primary: Operation,
        other: Operation,
    ) -> bool {
        other != primary && checked.decision(other) == Decision::Granted
    }

    fn take_fetch(&mut self) -> Option<Fill> {
        match self.work.take_if(|work| matches!(work, Work::Fetch(_))) {
            Some(Work::Fetch(fill)) => Some(fill),
            _ => None,
        }
    }

    fn fill_destination(
        &self,
        routes: &Routes<'_, '_, 1>,
        fill: Option<Fill>,
        status: DirectoryStatus,
        operation: Operation,
        fence: Fence,
        live: &LiveProofs,
    ) -> Option<(Fill, usize)> {
        let fill = fill?;
        if fill.comparison_lost
            || fill.plan != status
            || fill.operation() != operation
            || live.key != status.key
            || fence != live.current.fence
            || !self.state.has_location()
            || self.state.age.checked_add(1).is_none()
            || self.staging.is_none()
            || fill.handle.is_some_and(|handle| {
                self.state.open(handle, live).is_none()
                    || self.state.pin_target(handle, self.limits.pins).is_none()
            })
        {
            return None;
        }
        let slot = self
            .state
            .fill_slot(status, live, true, &self.other, Some(routes))?;
        Some((fill, slot))
    }

    fn fill_facts(
        routes: &mut Routes<'_, '_, 1>,
        fence: Fence,
        at: &LiveRoute,
        (key, serial, deadline, file): &(RouteKey<'_>, RouteSerial, BootDeadline, FileProofInput),
        open_right: bool,
    ) -> Option<LiveProofs> {
        if fence != at.fence {
            return None;
        }
        Self::offered_proof_facts(routes, (*key, *serial, file.key), at, *deadline, open_right)
    }

    fn offered_proof_facts(
        routes: &mut Routes<'_, '_, 1>,
        (key, serial, file): (RouteKey<'_>, RouteSerial, CacheKey),
        at: &LiveRoute,
        deadline: BootDeadline,
        open_right: bool,
    ) -> Option<LiveProofs> {
        let (route, _) = routes
            .combined_request()
            .ok()?
            .preview_binding_route(key, serial, at, deadline, file)
            .ok()?;
        at.live_proofs(file, open_right, Some(route))
    }

    fn capped_file(&self, mut file: FileProofInput) -> FileProofInput {
        file.first_send_cap = file.first_send_cap.min(self.limits.first_send);
        file
    }

    fn file_grants(
        file: &FileProofInput,
        checked: CheckedDirectoryStatus,
        operation: Operation,
        live: &LiveProofs,
    ) -> bool {
        file.key == checked.status.key
            && file.operation == operation
            && checked.decision(operation) == Decision::Granted
            && [Some(file.status), file.data]
                .into_iter()
                .flatten()
                .all(|grant| {
                    grant.incarnation == checked.status.incarnation
                        && grant.version == checked.status.version
                        && grant.decision == Decision::Granted
                        && grant.observation.fence == live.current.fence
                })
    }

    fn bind_offer(
        &self,
        routes: &mut Routes<'_, '_, 1>,
        checked: CheckedDirectoryStatus,
        operation: Operation,
        at: &LiveRoute,
        (key, serial, deadline, file): (RouteKey<'_>, RouteSerial, BootDeadline, FileProofInput),
        live: &mut LiveProofs,
    ) -> Option<RetainedProof> {
        if !Self::file_grants(&file, checked, operation, live) {
            return None;
        }
        let file = self.capped_file(file);
        let (proof, route) = routes
            .combined_request()
            .ok()?
            .bind_with_route(key, serial, at, deadline, &file)
            .ok()?;
        live.current.route = Some(route);
        Some(proof)
    }

    fn stage_index(
        &mut self,
        count: usize,
        length: usize,
        mut index: impl Iterator<Item = Option<IndexRecord>>,
    ) -> bool {
        let Some(staging) = &mut self.staging else {
            return false;
        };
        staging.storage.clear();
        if count > staging.storage.capacity() {
            return false;
        }
        let complete = (0..count).all(|_| {
            let Some(record) = index.next().flatten().filter(|record| record.fits(length)) else {
                return false;
            };
            staging.storage.push(record);
            true
        }) && index.next().is_none();
        if !complete {
            staging.storage.clear();
        }
        complete
    }

    fn keep_fill(
        &mut self,
        fill: Fill,
        slot: usize,
        length: usize,
        proof: &RetainedProof,
        other: Option<&RetainedProof>,
    ) -> ObservationUse {
        self.work = Some(Work::Staged(Staged {
            fill,
            slot,
            length,
            proof: *proof,
            other: other.copied(),
            claimed: false,
        }));
        ObservationUse::Proceed
    }

    #[cfg(test)]
    pub(crate) fn test_lookup_fill(&self) -> LookupFillState {
        let images = self
            .state
            .images
            .iter()
            .zip(&self.other)
            .filter_map(|(image, other)| {
                let image = image.as_ref()?;
                Some((image.status, image.index.storage.len(), other.is_some()))
            })
            .collect();
        let staged = match (&self.work, &self.staging) {
            (Some(Work::Staged(staged)), Some(index)) => {
                Some((index.storage.len(), staged.claimed))
            }
            _ => None,
        };
        (images, staged)
    }

    /// Rechecks the candidate at a live sample without claiming it.
    #[must_use]
    pub fn fill_live(&self, live: &LiveProofs) -> bool {
        match &self.work {
            Some(Work::Reuse { pin, .. }) => self.page_image(*pin, live, None).is_some(),
            Some(Work::Staged(staged)) => self.staged_live(staged, live),
            _ => false,
        }
    }

    /// Rechecks an optional fresh fill against its offered route. This does
    /// not borrow the route or shorten the checked answer's bound.
    pub fn check_offered_fill(
        &mut self,
        routes: &mut Routes<'_, '_, 1>,
        offer: (RouteKey<'_>, RouteSerial, CacheKey),
        at: &LiveRoute,
        deadline: BootDeadline,
        claim: bool,
    ) -> bool {
        Self::offered_proof_facts(routes, offer, at, deadline, false).is_some_and(|live| {
            if claim {
                self.check_fill(&live)
            } else {
                self.fill_live(&live)
            }
        })
    }

    /// Rechecks a Start with its checked handle right and returns the earlier open or image end.
    pub fn check_offered_page(
        &mut self,
        routes: &mut Routes<'_, '_, 1>,
        offer: (RouteKey<'_>, RouteSerial, CacheKey),
        at: &LiveRoute,
        deadline: BootDeadline,
        right: Option<HandleId>,
        claim: bool,
    ) -> Option<BootDeadline> {
        let handle = match &self.work {
            Some(Work::Staged(staged)) => staged.fill.handle,
            _ => None,
        };
        let live = Self::offered_proof_facts(
            routes,
            offer,
            at,
            deadline,
            handle.is_some() && handle == right,
        )?;
        let end = self.staged_page(&live)?.end();
        (!claim || self.check_fill(&live)).then_some(end)
    }

    /// Checks the staged proof and reservation with the final live sample.
    /// The owner also checks the deciding reply and performs the full claim.
    pub fn check_fill(&mut self, live: &LiveProofs) -> bool {
        let claimed = self.fill_live(live);
        match &mut self.work {
            Some(Work::Reuse {
                claimed: accepted, ..
            }) => *accepted = claimed,
            Some(Work::Staged(staged)) => {
                staged.claimed = claimed;
                staged.other = staged.other.filter(|proof| {
                    proof.matches(live.key, proof.operation(), &live.current, live.now)
                });
            }
            _ => {}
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
