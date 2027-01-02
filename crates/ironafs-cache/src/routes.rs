// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Kept volume routes for one mount.

use alloc::vec::Vec;
use core::mem::size_of;
use core::net::{IpAddr, SocketAddr};
use core::time::Duration;
use ironafs_budget::{Account, Allocation, Reservation, ReserveError};
use ironafs_proto::{
    ServerUuid, VolumeId,
    fs::valid_mount_volume_name,
    vl::{Lookup, Version},
};
use ironafs_time::{BootDeadline, BootInstant, Stamp};
use ironafs_vfs::{BindingId, ContextId, CredentialGeneration, VfsError};

use crate::directory::LiveProofs;
use crate::funded::Funded;
use crate::location::LocationUse;
use crate::proof::{
    CacheCell, CacheKey, Fence, FileProofInput, LinkIdentity, LiveFence, Observation, ProofInput,
    RetainedProof, TicketIdentity,
};

mod evidence;
#[cfg(test)]
mod tests;

pub use evidence::{
    Address, Entry, IdentityCheck, IdentityRefusal, LocationCall, Replies, RouteValues,
    SiteIdentity,
};

const SLOT_BYTES: usize = 240;
const AGE: Duration = Duration::from_secs(30);
const SELECTION_MARGIN: Duration = Duration::from_secs(3);

/// Owner-wide components of the route key, including the null protection profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteScope {
    /// The configured reader.
    pub context: ContextId,
    /// The reader's credential generation.
    pub credential: CredentialGeneration,
    /// The mount binding.
    pub binding: BindingId,
    /// The cell, protocol and full configuration generation.
    pub cell: CacheCell,
    /// Owner identity for the qualified null protection profile.
    pub security: u64,
}

/// The route key. This store only holds read/write routes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteKey<'a> {
    /// The owner-wide components of the key.
    pub scope: RouteScope,
    /// The exact configured volume name.
    pub name: &'a str,
}

/// A live link and its current permit bound.
#[derive(Clone, Copy, Debug)]
pub struct RouteLink {
    /// Owner-issued connection, permit and peer identities.
    pub identity: LinkIdentity,
    /// End of the permit's authority.
    pub expires: BootDeadline,
}

/// The qualified file-service connection and its site.
#[derive(Clone, Copy, Debug)]
pub struct FileRouteLink {
    /// The live link and current permit.
    pub link: RouteLink,
    /// The qualified server identity of this connection.
    pub server: ServerUuid,
    /// The actual peer of this connection.
    pub peer: SocketAddr,
}

/// The owner state at one check. Supply a fresh sample after each wait or
/// drain. Supply only qualified live and permitted links.
#[derive(Clone, Copy, Debug)]
pub struct LiveRoute {
    /// The current sample, or none if sampling failed.
    pub sample: Option<Stamp>,
    /// The current mount scope.
    pub scope: RouteScope,
    /// The current owner identity.
    pub owner: u64,
    /// The current endpoint generation.
    pub endpoint: u64,
    /// The current network generation.
    pub network: u64,
    /// The file admission fence. Its count does not qualify bare routes.
    pub fence: Fence,
    /// The live location link and permit.
    pub location: Option<RouteLink>,
    /// The live file link and permit.
    pub file: Option<FileRouteLink>,
}

impl LiveRoute {
    fn before_deadline(&self, deadline: BootDeadline) -> Result<BootInstant, VfsError> {
        let now = self.sample.ok_or(VfsError::TimedOut)?.boot;
        (!deadline.has_passed(now))
            .then_some(now)
            .ok_or(VfsError::TimedOut)
    }

    /// Supplies the current link identities for retained proof checks.
    pub(crate) fn proof_fence(&self, route: Option<RetainedRoute>) -> Option<LiveFence> {
        Some(LiveFence {
            fence: self.fence,
            owner: self.owner,
            endpoint: self.endpoint,
            location: self.location?.identity,
            file: self.file?.link.identity,
            route,
        })
    }

    /// Supplies the checked route's stamp, or the current stamp for an unbound proof.
    #[must_use]
    pub fn live_proofs(
        &self,
        key: CacheKey,
        open_right: bool,
        route: Option<RetainedRoute>,
    ) -> Option<LiveProofs> {
        let now = match route {
            Some(route) => route.checked_at,
            None => self.sample?.boot,
        };
        Some(LiveProofs {
            key,
            now,
            current: self.proof_fence(route)?,
            open_right,
        })
    }

    /// Caps a held end by the current permits without extending it.
    #[must_use]
    pub fn bound(&self, end: BootDeadline) -> BootDeadline {
        let end = self.location.map_or(end, |link| end.min(link.expires));
        self.file.map_or(end, |file| end.min(file.link.expires))
    }
}

/// Whether the owner is still qualifying startup roots or serving requests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestMode {
    /// Use checked fresh evidence and discard both location replies.
    Startup,
    /// Allow retention in the approved route trial.
    Serving,
}

/// A refusal of the request itself, including what decided an identity error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteError {
    /// A deadline, lifecycle or liveness refusal.
    Request(VfsError),
    /// Stale from the deciding identity evidence.
    Identity(IdentityRefusal),
}

/// Identifies one of the checked differences that ends the combined trial.
pub(crate) fn is_incarnation_difference<T>(decision: &Result<T, RouteError>) -> bool {
    matches!(
        decision,
        Err(RouteError::Identity(
            IdentityRefusal::Open | IdentityRefusal::Earlier | IdentityRefusal::Recorded
        ))
    )
}

/// Identity of one kept pair in the issuing store. Never renewed or reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RouteSerial(u64);

/// The checked live reference to a kept route dependency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetainedRoute {
    pub(crate) serial: RouteSerial,
    pub(crate) fence: Fence,
    pub(crate) checked_at: BootInstant,
    end: BootDeadline,
}

impl RetainedRoute {
    pub(crate) fn matches(self, serial: RouteSerial, fence: Fence, now: BootInstant) -> bool {
        self.serial == serial
            && self.fence == fence
            && self.checked_at == now
            && !self.end.has_passed(now)
    }

    /// The route dependency's end.
    #[must_use]
    pub const fn end(self) -> BootDeadline {
        self.end
    }
}

/// One qualified pair. The same layout serves as the request candidate.
#[repr(C)]
#[derive(Debug)]
pub struct Pair {
    entry_sent: Stamp,
    address_sent: Stamp,
    entry_call: u64,
    address_call: u64,
    location_connection: u64,
    file_connection: u64,
    location_permit: u64,
    file_permit: u64,
    endpoint: u64,
    network: u64,
    serial: RouteSerial,
    end: BootDeadline,
    server: ServerUuid,
    address: [u8; 16],
    read_write: VolumeId,
    read_only: VolumeId,
    port: u16,
    family: u8,
    row: u8,
}

const _: () = assert!(size_of::<Stamp>() == 56 && size_of::<Pair>() == SLOT_BYTES);

impl Pair {
    /// The checked first-send samples of the entry and address calls.
    #[must_use]
    pub const fn first_sends(&self) -> (Stamp, Stamp) {
        (self.entry_sent, self.address_sent)
    }

    /// The boot end of this pair, including any earlier checked bound.
    #[must_use]
    pub const fn end(&self) -> BootDeadline {
        self.end
    }

    /// The read/write volume id.
    #[must_use]
    pub const fn volume(&self) -> VolumeId {
        self.read_write
    }

    /// The selected row of the entry.
    #[must_use]
    pub const fn row(&self) -> u8 {
        self.row
    }

    /// The qualified server and its fixed peer.
    #[must_use]
    pub fn site(&self) -> (ServerUuid, SocketAddr) {
        let ip = if self.family == 4 {
            let [a, b, c, d, ..] = self.address;
            IpAddr::from([a, b, c, d])
        } else {
            IpAddr::from(self.address)
        };
        (self.server, SocketAddr::new(ip, self.port))
    }

    /// Checks the volume, site and peer recorded for a dependent file call.
    /// Obtain the pair through [`Request::pair`] at each required check.
    ///
    /// # Errors
    /// Returns stale if any recorded value differs from this pair.
    pub fn check_file(
        &self,
        volume: VolumeId,
        server: ServerUuid,
        peer: SocketAddr,
    ) -> Result<(), VfsError> {
        if volume != self.volume() || (server, peer) != self.site() {
            return Err(VfsError::Stale);
        }
        Ok(())
    }

    /// The values for this name from the checked entry.
    #[must_use]
    pub fn values(&self) -> RouteValues {
        RouteValues::checked(self.read_write, self.read_only.0, Some(self.server))
    }

    fn uses_link(&self, connection: u64) -> bool {
        self.location_connection == connection || self.file_connection == connection
    }

    fn effective_end(
        &self,
        live: &LiveRoute,
        location_peer: u64,
        file_peer: u64,
        end: BootDeadline,
    ) -> Option<BootDeadline> {
        let now = live.sample?;
        let location = live.location?;
        let file = live.file?;
        (self.endpoint == live.endpoint
            && self.network == live.network
            && self.entry_sent.doubt == now.doubt
            && self.address_sent.doubt == now.doubt
            && self.address_sent.boot <= now.boot
            && self.address_sent.awake <= now.awake
            && !end.has_passed(now.boot)
            && location.identity
                == (LinkIdentity {
                    connection: self.location_connection,
                    permit: self.location_permit,
                    peer: location_peer,
                })
            && file.link.identity
                == (LinkIdentity {
                    connection: self.file_connection,
                    permit: self.file_permit,
                    peer: file_peer,
                })
            && self.site() == (file.server, file.peer))
            .then_some(end)
    }
}

#[derive(Debug)]
struct Kept<'a> {
    slot: Funded<'a, Pair>,
    location_peer: u64,
    file_peer: u64,
    first_fence: Option<Fence>,
}

#[derive(Clone, Copy, Debug)]
struct Borrow {
    serial: RouteSerial,
    refusal: Option<IdentityRefusal>,
}

#[derive(Debug, Default)]
struct Place<'a> {
    kept: Option<Kept<'a>>,
    borrow: Option<Borrow>,
    ended: bool,
}

impl Place<'_> {
    fn bounded_pair(&self, live: &LiveRoute, held: Option<BootDeadline>) -> Option<BootDeadline> {
        let kept = self.kept.as_ref()?;
        let pair = self.pair()?;
        let end = live.bound(pair.end);
        pair.effective_end(
            live,
            kept.location_peer,
            kept.file_peer,
            held.map_or(end, |held| end.min(held)),
        )
    }

    fn reap_ended(&mut self, finishing: bool) {
        let fence = self.kept.as_ref().and_then(|kept| kept.first_fence);
        let free = self.borrow.is_none() || fence.is_none();
        if self.ended && free && (!finishing || fence.is_some()) {
            self.kept = None;
        }
    }

    fn pair(&self) -> Option<&Pair> {
        self.kept.as_ref()?.slot.storage.first()
    }

    /// Records an earlier checked permit bound on the combined pair itself.
    fn observe_end(&mut self, live: &LiveRoute) -> Option<BootDeadline> {
        if self.ended && self.borrow.is_none_or(|borrow| borrow.refusal.is_none()) {
            return None;
        }
        self.pair()?;
        let end = self.bounded_pair(live, None);
        if let Some(borrow) = self.borrow.as_mut().filter(|_| end.is_none()) {
            borrow.refusal = None;
        }
        if let (Some(end), Some(kept)) = (end, &mut self.kept)
            && kept.first_fence.is_some()
            && let Some(pair) = kept.slot.storage.first_mut()
        {
            pair.end = end;
        }
        end
    }
}

/// The configured names and their retained routes. The owner supplies the
/// mount's approved name count as `N` and funds safety storage before work.
/// A single active request can qualify one name at a time. The store owns
/// that request's fresh receipt. Free the storage it covers before calling
/// [`Self::finish_request`] or dropping the active store.
#[derive(Debug)]
pub struct Routes<'a, 'names, const N: usize> {
    // Drop kept storage before the active request's receipts.
    store: RouteStore<'a, 'names, N>,
    active: Option<ActiveRequest<'a>>,
}

#[derive(Debug)]
struct RouteStore<'a, 'names, const N: usize> {
    places: [Place<'a>; N],
    account: &'a Account,
    scope: RouteScope,
    names: &'names [&'names str],
    peer: SocketAddr,
    sending_mark: BootDeadline,
    owner: u64,
    file_period: Option<(u64, u64)>,
    retired_file: Option<u64>,
    serial: u64,
    closing: bool,
}

impl<'a, 'names, const N: usize> Routes<'a, 'names, N> {
    /// Starts empty with inline bookkeeping. Supply the fixed owner id
    /// and names in binding order. Use the mount's approved count as `N`.
    /// The route checks support only a binding name and one second name.
    ///
    /// # Errors
    /// Invalid names, a mismatch with the configured count, or a peer
    /// whose scope or flow information cannot be kept give out of range.
    pub fn new(
        account: &'a Account,
        scope: RouteScope,
        names: &'names [&'names str],
        owner: u64,
        peer: SocketAddr,
        sending_mark: BootDeadline,
    ) -> Result<Self, VfsError> {
        if names.is_empty()
            || N > 2
            || names.len() != N
            || names.iter().enumerate().any(|(i, name)| {
                let bytes = name.as_bytes();
                let valid = if N == 1 {
                    Lookup::new(bytes, bytes, Version::ReadWrite).is_ok()
                } else {
                    valid_mount_volume_name(bytes)
                };
                !valid || names.iter().take(i).any(|prior| prior == name)
            })
            || SocketAddr::new(peer.ip(), peer.port()) != peer
        {
            return Err(VfsError::OutOfRange);
        }
        Ok(Self {
            store: RouteStore {
                places: core::array::from_fn(|_| Place::default()),
                account,
                scope,
                names,
                peer,
                sending_mark,
                owner,
                file_period: None,
                retired_file: None,
                serial: 0,
                closing: false,
            },
            active: None,
        })
    }

    /// Applies the live facts and reports whether a request is active.
    pub(crate) fn observe_active(&mut self, live: &LiveRoute) -> bool {
        self.request().is_ok_and(|mut request| {
            request.observe(live);
            true
        })
    }

    /// Frees ended pairs using the latest live facts before funding a request.
    /// Active requests retain their usual observation and settlement rules.
    pub fn reap(&mut self, live: &LiveRoute) {
        if self.observe_active(live) {
            return;
        }
        if !self.store.same_owner(live) {
            self.close();
            return;
        }
        self.store.retire_prior_period(live, None);
        for place in &mut self.store.places {
            if place.observe_end(live).is_none() {
                place.kept = None;
            }
        }
    }

    /// Begins a plain route request with its fresh receipt. Fund fresh and safety room
    /// in this store's account before calling. Use startup mode until startup
    /// qualification is complete. Each successful begin needs exactly one
    /// [`Self::finish_request`] at the end of that request.
    /// Closing still permits a request record for checks and settlement.
    ///
    /// # Errors
    /// If a request is already active, defeat it, cancel its candidate and
    /// clear its borrows. Return the incoming receipt. The owner must stop
    /// work on the defeated request and finish it to recover its receipt.
    pub fn begin_request(
        &mut self,
        fresh: Reservation<'a>,
        mode: RequestMode,
    ) -> Result<(), Reservation<'a>> {
        self.begin(fresh, mode, false)
    }

    pub(crate) fn begin(
        &mut self,
        fresh: Reservation<'a>,
        mode: RequestMode,
        combined: bool,
    ) -> Result<(), Reservation<'a>> {
        if let Some(active) = self.active.as_mut() {
            active.defeat();
            self.store.clear_borrows();
            return Err(fresh);
        }
        self.active = Some(ActiveRequest {
            mode,
            combined,
            staging: None,
            pending: None,
            admitted: None,
            retained: None,
            end: None,
            defeated: false,
            fresh,
        });
        Ok(())
    }

    /// Gives a short-lived view of the active request. Its state persists
    /// between views until the owner finishes the request.
    ///
    /// # Errors
    /// Stale if there is no active request.
    pub fn request(&mut self) -> Result<Request<'_, 'a, 'names, N>, VfsError> {
        let active = self.active.as_mut().ok_or(VfsError::Stale)?;
        Ok(Request {
            routes: &mut self.store,
            active,
        })
    }

    pub(crate) fn combined_request(&mut self) -> Result<Request<'_, 'a, 'names, N>, VfsError> {
        let request = self.request()?;
        request
            .active
            .combined
            .then_some(request)
            .ok_or(VfsError::Stale)
    }

    /// Call at the end of every begun request, including startup, failure
    /// and stop, even without an answer or settlement. Settle or discard any
    /// reply and free the storage covered by the fresh receipt before calling.
    /// Clears staging and all borrows and returns the active fresh receipt,
    /// if any.
    pub fn finish_request(&mut self) -> Option<Reservation<'a>> {
        let mut active = self.active.take()?;
        active.cancel_candidate();
        self.store.clear_borrows();
        Some(active.fresh)
    }

    /// Ends the routes and their active qualification on a checked
    /// incarnation difference. Only a later request may admit a new pair.
    pub(crate) fn retire_incarnation(&mut self) {
        if let Some(active) = &mut self.active {
            active.defeat();
        }
        for place in &mut self.store.places {
            place.ended = true;
            place.reap_ended(false);
        }
    }

    pub(crate) fn location_holder(
        &mut self,
        key: CacheKey,
        live: &LiveRoute,
    ) -> Option<RouteSerial> {
        if self.store.closing
            || self.store.scope != key.route_scope()
            || !self.store.same_owner(live)
            || self
                .store
                .file_period
                .is_some_and(|(_, period)| period != live.fence.period)
        {
            return None;
        }
        self.store.places.iter_mut().find_map(|place| {
            let end = place.observe_end(live);
            place.ended |= place.kept.is_some() && end.is_none();
            end.filter(|_| !place.ended)?;
            let pair = place.pair()?;
            (place.kept.as_ref()?.first_fence.is_some() && pair.volume() == key.file.volume)
                .then_some(pair.serial)
        })
    }

    /// Checks a slot's route for eviction ordering without borrowing it.
    pub(crate) fn image_route(
        &self,
        serial: RouteSerial,
        key: CacheKey,
        live: &LiveFence,
        now: BootInstant,
    ) -> Option<RetainedRoute> {
        if self.store.closing
            || self.store.scope != key.route_scope()
            || self.store.owner != live.owner
        {
            return None;
        }
        self.store.places.iter().find_map(|place| {
            let pair = place.pair()?;
            (!place.ended
                && pair.serial == serial
                && pair.volume() == key.file.volume
                && place.kept.as_ref()?.first_fence == Some(live.fence)
                && !pair.end.has_passed(now))
            .then_some(RetainedRoute {
                serial,
                fence: live.fence,
                checked_at: now,
                end: pair.end,
            })
        })
    }

    /// Latches Closing and cancels active staging before freeing retained
    /// pairs. Use this operation on stop as well.
    pub fn close(&mut self) {
        self.store.close(self.active.as_mut());
    }

    /// Ends pairs on a retired connection. Defeats affected active work
    /// before freeing. Retire the live link first, after write for deferred
    /// kinds. A matched abort leaves the link and pairs alone. Never publish
    /// that connection as live again.
    pub fn retire_link(&mut self, connection: u64) {
        self.store.retire_link(connection, self.active.as_mut());
    }
}

impl Routes<'_, '_, 1> {
    /// Checks the request's actual borrow for a sealed retirement refusal.
    pub(crate) fn check_retired_request(
        &mut self,
        key: RouteKey<'_>,
        (pre, deciding): (Fence, Option<RouteSerial>),
        live: &LiveRoute,
        deadline: BootDeadline,
        retired: bool,
    ) -> Result<Option<BootDeadline>, VfsError> {
        let request = self.combined_request()?;
        let borrowed = request.borrowed_serial();
        if deciding.is_some() && deciding != borrowed {
            return Err(VfsError::Stale);
        }
        let Some(serial) = borrowed else {
            return Ok(None);
        };
        let expected = request.active.retained.map(|_| pre);
        let end = self.check_retired_borrow(key, serial, expected, live, deadline, retired)?;
        if deciding.is_some() {
            return self.combined_request()?.check(live, deadline).map(Some);
        }
        Ok(Some(end))
    }

    /// Checks the held route of a sealed retirement refusal without reopening it.
    pub(crate) fn check_retired_borrow(
        &mut self,
        key: RouteKey<'_>,
        serial: RouteSerial,
        expected_527: Option<Fence>,
        live: &LiveRoute,
        deadline: BootDeadline,
        retired: bool,
    ) -> Result<BootDeadline, VfsError> {
        live.before_deadline(deadline)?;
        if self.store.closing {
            return Err(VfsError::Interrupted);
        }
        if !retired || !self.store.same_owner(live) || !self.store.current_file_period(live) {
            return Err(VfsError::Stale);
        }
        let active = self
            .active
            .as_mut()
            .filter(|active| active.combined && active.defeated)
            .ok_or(VfsError::Stale)?;
        let place = self
            .store
            .index(key)
            .and_then(|i| self.store.places.get(i))
            .filter(|place| {
                place.ended && place.borrow.is_some_and(|borrow| borrow.serial == serial)
            })
            .ok_or(VfsError::Stale)?;
        if place.pair().is_none_or(|pair| pair.serial != serial)
            || match expected_527 {
                Some(fence) => {
                    active.retained != Some(serial)
                        || place.kept.as_ref().and_then(|kept| kept.first_fence) != Some(fence)
                }
                None => active.retained == Some(serial),
            }
        {
            return Err(VfsError::Stale);
        }
        let held = active.end.ok_or(VfsError::Stale)?;
        let held = live.bound(held);
        active.end = Some(held);
        let end = place
            .bounded_pair(live, Some(held))
            .ok_or(VfsError::Stale)?;
        active.end = Some(end);
        Ok(end.min(deadline))
    }
}

impl<const N: usize> RouteStore<'_, '_, N> {
    fn same_owner(&self, live: &LiveRoute) -> bool {
        live.scope == self.scope && live.owner == self.owner
    }

    fn current_file_period(&self, live: &LiveRoute) -> bool {
        live.file.is_some_and(|file| {
            self.file_period == Some((file.link.identity.connection, live.fence.period))
        })
    }

    fn clear_borrows(&mut self) {
        for place in &mut self.places {
            place.borrow = None;
            place.reap_ended(true);
        }
    }

    fn close(&mut self, active: Option<&mut ActiveRequest<'_>>) {
        self.closing = true;
        if let Some(active) = active {
            active.defeat();
        }
        for place in &mut self.places {
            place.kept = None;
        }
    }

    fn retire_prior_period(&mut self, live: &LiveRoute, active: Option<&mut ActiveRequest<'_>>) {
        if let Some((file, period)) = self.file_period
            && period != live.fence.period
        {
            self.retire_link(file, active);
        }
    }

    fn retire_link(&mut self, connection: u64, active: Option<&mut ActiveRequest<'_>>) {
        if let Some(active) = active
            && (self.places.iter().any(|place| {
                place.borrow.is_some()
                    && place.pair().is_some_and(|pair| pair.uses_link(connection))
            }) || active
                .pending
                .is_some_and(|sent| sent.call.ticket.link.connection == connection))
        {
            active.defeat();
        }
        if self.file_period.is_some_and(|(file, _)| file == connection) {
            self.file_period = None;
            self.retired_file = Some(connection);
        }
        for place in &mut self.places {
            if place.pair().is_some_and(|pair| pair.uses_link(connection)) {
                place.kept = None;
            }
        }
    }

    fn index(&self, key: RouteKey<'_>) -> Option<usize> {
        (key.scope == self.scope)
            .then(|| self.names.iter().position(|name| *name == key.name))
            .flatten()
    }
}

/// A temporary view of the active route request. The owner can borrow it
/// again between calls and ends the request with [`Routes::finish_request`].
#[derive(Debug)]
pub struct Request<'r, 'a, 'names, const N: usize> {
    routes: &'r mut RouteStore<'a, 'names, N>,
    active: &'r mut ActiveRequest<'a>,
}

#[derive(Debug)]
struct ActiveRequest<'a> {
    mode: RequestMode,
    combined: bool,
    staging: Option<Reservation<'a>>,
    pending: Option<Pending>,
    admitted: Option<RouteSerial>,
    retained: Option<RouteSerial>,
    end: Option<BootDeadline>,
    defeated: bool,
    fresh: Reservation<'a>,
}

impl ActiveRequest<'_> {
    fn defeat(&mut self) -> VfsError {
        self.defeated = true;
        self.cancel_candidate();
        VfsError::Stale
    }

    fn cancel_candidate(&mut self) {
        self.pending = None;
        self.staging = None;
    }
}

#[derive(Clone, Copy, Debug)]
struct Pending {
    serial: Option<RouteSerial>,
    name: usize,
    call: LocationCall,
    first_fence: Option<Fence>,
}

impl<'a, const N: usize> Request<'_, 'a, '_, N> {
    /// Funds one candidate before the entry hand-off. Continue fresh on
    /// refusal. Startup never stages or keeps a pair.
    #[must_use]
    pub fn stage(&mut self) -> bool {
        if self.active.mode == RequestMode::Startup
            || self.routes.closing
            || self.active.defeated
            || self.active.staging.is_some()
            || self.active.pending.is_some()
        {
            return false;
        }
        self.active.staging = self.routes.account.reserve(SLOT_BYTES).ok();
        self.active.staging.is_some()
    }

    /// Records every successful entry hand-off, including fresh fallback
    /// and serial exhaustion. Call only after a successful send with a
    /// sample. Retransmission keeps the original ticket and stamp.
    /// `Ok(None)` records the hand-off without reserving a route serial.
    /// For a terminal sample fault apply the owner's stop rule.
    ///
    /// # Errors
    /// Closing gives interrupted. Stale defeats the request on an unknown
    /// key, missing stamp, or a second hand-off that differs from the first.
    pub fn first_send(
        &mut self,
        key: RouteKey<'_>,
        entry: &LocationCall,
    ) -> Result<Option<RouteSerial>, VfsError> {
        self.record_first_send(key, entry, None)
    }

    /// Records the combined first hand-off and its checked live bounds.
    /// Preserve the original ticket and fence on retransmission.
    ///
    /// # Errors
    /// As for [`Self::first_send`], or stale if the live evidence differs.
    pub fn first_send_with_fence(
        &mut self,
        key: RouteKey<'_>,
        entry: &LocationCall,
        live: &LiveRoute,
    ) -> Result<Option<RouteSerial>, VfsError> {
        let serial = self.record_first_send(key, entry, Some(live.fence))?;
        if let Some(end) = entry.first_sent.and_then(|sent| self.first_end(sent)) {
            Self::cap(&mut self.active.end, end);
        } else {
            self.active.staging = None;
        }
        self.evaluate(live, self.routes.sending_mark, false)?;
        Ok(serial)
    }

    fn first_end(&self, sent: Stamp) -> Option<BootDeadline> {
        Some(BootDeadline::after(sent.boot, AGE)?.min(self.routes.sending_mark))
    }

    fn record_first_send(
        &mut self,
        key: RouteKey<'_>,
        entry: &LocationCall,
        first_fence: Option<Fence>,
    ) -> Result<Option<RouteSerial>, VfsError> {
        if self.routes.closing {
            return Err(VfsError::Interrupted);
        }
        let Some(name) = self.routes.index(key) else {
            return Err(self.active.defeat());
        };
        if self.active.defeated
            || entry.first_sent.is_none()
            || self.active.combined != first_fence.is_some()
        {
            return Err(self.active.defeat());
        }
        if let Some(sent) = self.active.pending {
            if sent.name != name || sent.call != *entry || sent.first_fence != first_fence {
                return Err(self.active.defeat());
            }
            return Ok(sent.serial);
        }
        let serial = if self.active.staging.is_some() {
            self.routes.serial.checked_add(1).map(|serial| {
                self.routes.serial = serial;
                RouteSerial(serial)
            })
        } else {
            None
        };
        if serial.is_none() {
            self.active.staging = None;
        }
        self.active.pending = Some(Pending {
            serial,
            name,
            call: *entry,
            first_fence,
        });
        Ok(serial)
    }

    /// Rechecks the exact route named by a retained directory dependency.
    /// Holds its earliest end for this request, even below the selection
    /// margin for choosing a route for new work.
    ///
    /// # Errors
    /// As for [`Self::check`], or stale if the serial or original fence differs.
    pub fn retained_route(
        &mut self,
        serial: RouteSerial,
        live: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<RetainedRoute, VfsError> {
        if !self.active.combined {
            return Err(VfsError::Stale);
        }
        let (now, _) = self.evaluate(live, deadline, false)?;
        let (index, route) = self
            .retained_candidate(Some(serial), live, now)
            .ok_or(VfsError::Stale)?;
        let place = self.routes.places.get_mut(index).ok_or(VfsError::Stale)?;
        Self::cap(&mut self.active.end, route.end());
        place.borrow = Some(Borrow {
            serial,
            refusal: None,
        });
        self.active.retained = Some(serial);
        Ok(route)
    }

    fn preview_now(
        &self,
        live: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<BootInstant, VfsError> {
        let now = live.before_deadline(deadline)?;
        if self.routes.closing || !self.routes.same_owner(live) {
            return Err(VfsError::Interrupted);
        }
        let defeated = self.active.defeated;
        if defeated
            || !self.active.combined
            || self
                .active
                .end
                .is_some_and(|end| live.bound(end).has_passed(now))
            || self
                .active
                .pending
                .is_some_and(|sent| !sent.call.matches(live))
            || self.routes.places.iter().any(|place| {
                place.borrow.is_some_and(|borrow| {
                    place.ended
                        || borrow.refusal.is_some()
                        || place.pair().is_none_or(|pair| borrow.serial != pair.serial)
                        || !self.routes.current_file_period(live)
                        || place.bounded_pair(live, self.active.end).is_none()
                })
            })
        {
            return Err(VfsError::Stale);
        }
        Ok(now)
    }

    fn retained_candidate(
        &self,
        serial: Option<RouteSerial>,
        live: &LiveRoute,
        now: BootInstant,
    ) -> Option<(usize, RetainedRoute)> {
        if self.active.mode != RequestMode::Serving || !self.routes.current_file_period(live) {
            return None;
        }
        self.routes
            .places
            .iter()
            .enumerate()
            .find_map(|(index, place)| {
                let pair = place.pair()?;
                if !place.ended
                    && serial.is_none_or(|serial| pair.serial == serial)
                    && place.borrow.is_none_or(|borrow| {
                        borrow.serial == pair.serial && borrow.refusal.is_none()
                    })
                    && place
                        .kept
                        .as_ref()
                        .is_some_and(|kept| kept.first_fence == Some(live.fence))
                {
                    Some((
                        index,
                        RetainedRoute {
                            serial: pair.serial,
                            fence: live.fence,
                            checked_at: now,
                            end: place.bounded_pair(live, self.active.end)?,
                        },
                    ))
                } else {
                    None
                }
            })
    }

    /// Builds a directory proof on the checked pair's original location
    /// observations and this request's own file observations.
    ///
    /// # Errors
    /// As for [`Self::retained_route`], or stale if the object or observations
    /// do not match the checked route.
    pub fn bind_retained(
        &mut self,
        key: RouteKey<'_>,
        serial: RouteSerial,
        live: &LiveRoute,
        deadline: BootDeadline,
        file: FileProofInput,
    ) -> Result<RetainedProof, VfsError> {
        self.bind_with_route(key, serial, live, deadline, &file)
            .map(|(proof, _)| proof)
    }

    /// Returns the proof and live route for installation. The qualifying
    /// borrow or this request's admission already holds the slot in this walk.
    pub(crate) fn bind_with_route(
        &mut self,
        key: RouteKey<'_>,
        serial: RouteSerial,
        live: &LiveRoute,
        deadline: BootDeadline,
        file: &FileProofInput,
    ) -> Result<(RetainedProof, RetainedRoute), VfsError> {
        let (proof, route) = self.preview_binding(key, serial, live, deadline, file)?;
        Ok((proof.bind_route(serial), route))
    }

    /// Finds this request's offered pair without borrowing or extending authority.
    pub(crate) fn preview_binding_route(
        &self,
        key: RouteKey<'_>,
        serial: RouteSerial,
        live: &LiveRoute,
        deadline: BootDeadline,
        file: CacheKey,
    ) -> Result<(RetainedRoute, &Pair), VfsError> {
        let now = self.preview_now(live, deadline)?;
        let (index, route) = self
            .retained_candidate(Some(serial), live, now)
            .ok_or(VfsError::Stale)?;
        let place = self.routes.places.get(index).ok_or(VfsError::Stale)?;
        let pair = place.pair().ok_or(VfsError::Stale)?;
        if self.routes.index(key) != Some(index)
            || (self.active.admitted != Some(serial) && place.borrow.is_none())
            || file.route_scope() != key.scope
            || file.file.volume != pair.volume()
        {
            return Err(VfsError::Stale);
        }
        Ok((route, pair))
    }

    fn preview_binding(
        &self,
        key: RouteKey<'_>,
        serial: RouteSerial,
        live: &LiveRoute,
        deadline: BootDeadline,
        file: &FileProofInput,
    ) -> Result<(RetainedProof, RetainedRoute), VfsError> {
        let (route, pair) = self.preview_binding_route(key, serial, live, deadline, file.key)?;
        let fence = live.proof_fence(Some(route)).ok_or(VfsError::Stale)?;
        if pair.entry_sent.boot > pair.address_sent.boot
            || file.status.observation.first_sent < pair.address_sent.boot
            || file.data.is_some_and(|data| {
                data.observation.first_sent < file.status.observation.first_sent
            })
        {
            return Err(VfsError::Stale);
        }
        let observation = |sent: Stamp, call| Observation {
            first_sent: sent.boot,
            fence: route.fence,
            ticket: TicketIdentity {
                owner: live.owner,
                endpoint: live.endpoint,
                link: fence.location,
                call,
            },
            permit_end: route.end(),
        };
        let input = ProofInput {
            entry: observation(pair.entry_sent, pair.entry_call),
            address: observation(pair.address_sent, pair.address_call),
            status: file.status,
            data: file.data,
            run_end: file.run_end,
        };
        RetainedProof::new(
            file.key,
            file.operation,
            input,
            file.first_send_cap,
            route.checked_at,
        )
        .filter(|proof| proof.live_links(&fence))
        .map(|proof| (proof, route))
        .ok_or(VfsError::Stale)
    }

    /// Cancels the entire qualification. Call when discarding the entry
    /// and address work. Continue to check a fresh hand-off until it settles.
    pub fn cancel_candidate(&mut self) {
        self.active.cancel_candidate();
    }

    /// Checks current authority and the settled entry ticket before deciding
    /// whether to ask for the address. Supply the original deadline and the
    /// retained identity evidence. Act on the entry only after this check.
    /// An identity refusal releases staging, as does any combined entry refusal.
    /// The pending hand-off keeps its serial for the claim recheck. A later
    /// [`Self::admit`] of the same qualification returns `Ok(false)` if it passes
    /// the other checks.
    ///
    /// # Errors
    /// Applies [`Self::check`]'s error order before comparing any entry
    /// values. On the first refusal apply the duties of [`Self::admit`].
    pub fn check_entry(
        &mut self,
        entry: &Entry<'_>,
        identity: IdentityCheck<'_>,
        live: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<(), RouteError> {
        self.evaluate(live, deadline, false)
            .map_err(RouteError::Request)?;
        let index = self.settled_index(entry)?;
        let result = self.compare_entry(index, identity, entry.values, entry.site.is_some());
        if matches!(result, Err(RouteError::Identity(_))) || self.active.combined && result.is_err()
        {
            self.active.staging = None;
        }
        result
    }

    fn settled_index(&mut self, entry: &Entry<'_>) -> Result<usize, RouteError> {
        if let Some(sent) = self.active.pending
            && self.routes.index(entry.key) == Some(sent.name)
            && entry.call == sent.call
        {
            return Ok(sent.name);
        }
        Err(RouteError::Request(self.active.defeat()))
    }

    /// Settles the qualification after checking both replies and their
    /// tickets. Supply the original request deadline and the same entry
    /// ticket and stamp as at hand-off. Startup pairs are always discarded.
    /// For a second name use the checked binding result of this request.
    /// The owner preserves fresh tickets, link and permit identity, network
    /// generation and doubt through every dependent send, use and claim.
    ///
    /// # Errors
    /// Stop at the first refusal and retain its deciding evidence. On an
    /// applicable known difference advance the suspicion count. On an open
    /// difference finish that handle and its cookies at once. `Ok(false)`
    /// leaves the qualified location replies available for fresh use only.
    pub fn admit(
        &mut self,
        replies: &Replies<'_>,
        live: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<bool, RouteError> {
        self.admit_mode(replies, live, deadline, None)
    }

    /// Qualifies the combined route after the directory store has compared
    /// this entry's raw words. An unkept record allows fresh use only.
    /// Save the admitted serial from the first hand-off for use across requests.
    ///
    /// # Errors
    /// Applies [`Self::admit`]'s ticket and identity checks.
    pub fn admit_directory(
        &mut self,
        replies: &Replies<'_>,
        live: &LiveRoute,
        deadline: BootDeadline,
        record: LocationUse,
    ) -> Result<bool, RouteError> {
        self.admit_mode(replies, live, deadline, Some(record))
    }

    fn admit_mode(
        &mut self,
        replies: &Replies<'_>,
        live: &LiveRoute,
        deadline: BootDeadline,
        record: Option<LocationUse>,
    ) -> Result<bool, RouteError> {
        let fenced = self
            .active
            .pending
            .is_some_and(|pending| pending.first_fence.is_some());
        if record != fenced.then_some(LocationUse::Kept) {
            self.active.staging = None;
        }
        self.admit_with(replies, live, deadline, |account, slots| {
            account.fixed_vec(slots)
        })
    }

    fn admit_with(
        &mut self,
        replies: &Replies<'_>,
        live: &LiveRoute,
        deadline: BootDeadline,
        allocate: impl FnOnce(&'a Account, usize) -> Result<(Vec<Pair>, Allocation<'a>), ReserveError>,
    ) -> Result<bool, RouteError> {
        let checked = self.evaluate(live, deadline, false);
        let staging = self.active.staging.take();
        let index = checked
            .map_err(RouteError::Request)
            .and_then(|_| self.settled_index(&replies.entry));
        let pending = self.active.pending.take();
        let index = index?;
        self.compare_entry(
            index,
            replies.check,
            replies.entry.values,
            replies.entry.site.is_some(),
        )?;
        let address = self.checked_address(replies, live)?;
        let (Some(_staging), Some(pending)) = (staging, pending) else {
            return Ok(false);
        };
        let Some(pair) = self.candidate(replies, address, live, pending) else {
            return Ok(false);
        };
        let (Some(location), Some(file)) = (live.location, replies.file) else {
            return Ok(false);
        };
        let location_peer = location.identity.peer;
        let file_peer = file.link.identity.peer;
        let Some(place) = self.routes.places.get_mut(index) else {
            return Ok(false);
        };
        if place.borrow.is_some() {
            return Ok(false);
        }
        if place.ended {
            place.kept = None;
        }
        if let Some(kept) = &mut place.kept {
            let Some(old) = kept.slot.storage.first_mut() else {
                return Ok(false);
            };
            if (pair.entry_sent.boot, pair.serial) <= (old.entry_sent.boot, old.serial)
                || (pair.entry_call == old.entry_call
                    && pair.location_connection == old.location_connection)
            {
                return Ok(false);
            }
            *old = pair;
            kept.location_peer = location_peer;
            kept.file_peer = file_peer;
            kept.first_fence = pending.first_fence;
        } else {
            let Ok(mut storage) =
                Funded::with_allocator(1, |slots| allocate(self.routes.account, slots))
            else {
                return Ok(false);
            };
            storage.storage.push(pair);
            place.kept = Some(Kept {
                slot: storage,
                location_peer,
                file_peer,
                first_fence: pending.first_fence,
            });
        }
        place.ended = false;
        if pending.first_fence.is_some() {
            self.active.admitted = pending.serial;
        }
        Ok(true)
    }

    fn compare_entry(
        &self,
        index: usize,
        mut check: IdentityCheck<'_>,
        values: RouteValues,
        site: bool,
    ) -> Result<(), RouteError> {
        if index == 0 {
            check.binding = None;
        } else if let Some(binding) = self
            .routes
            .places
            .first()
            .filter(|place| {
                !place.ended && place.borrow.is_some_and(|borrow| borrow.refusal.is_none())
            })
            .and_then(Place::pair)
        {
            check.binding = Some(binding.values());
        }
        check.qualify(values, site, index != 0)
    }

    fn checked_address<'r, 'key>(
        &mut self,
        replies: &'r Replies<'key>,
        live: &LiveRoute,
    ) -> Result<&'r Address<'key>, RouteError> {
        let entry = replies.entry;
        let Some(address) = replies.address.as_ref() else {
            return Err(RouteError::Request(VfsError::Offline));
        };
        let ordered = entry
            .call
            .first_sent
            .zip(address.call.first_sent)
            .is_some_and(|(entry, address)| {
                entry.boot <= address.boot && entry.awake <= address.awake
            });
        if address.entry_call != entry.call.ticket.call
            || address.call.ticket.call == entry.call.ticket.call
            || address.site.key != entry.key
            || !entry.values.matches_site(address.site)
            || address.returned != address.site.server
            || !address.call.matches(live)
            || !ordered
        {
            return Err(RouteError::Request(self.active.defeat()));
        }
        if address.peer != self.routes.peer {
            return Err(RouteError::Request(VfsError::Offline));
        }
        Ok(address)
    }

    fn candidate(
        &self,
        replies: &Replies<'_>,
        address: &Address<'_>,
        live: &LiveRoute,
        pending: Pending,
    ) -> Option<Pair> {
        let location = live.location?;
        let file = replies.file?;
        let entry = replies.entry;
        let entry_sent = entry.call.first_sent?;
        let address_sent = address.call.first_sent?;
        let row = entry.site?;
        let (read_write, read_only, server) = entry.values.complete()?;
        if entry.releasing
            || (file.server, file.peer) != (server, address.peer)
            || self.routes.retired_file == Some(file.link.identity.connection)
        {
            return None;
        }
        let combined = pending.first_fence.is_some();
        let end = if combined {
            self.active.end?
        } else {
            self.first_end(entry_sent)?
        };
        let (family, octets) = match address.peer.ip() {
            IpAddr::V4(ip) => {
                let [a, b, c, d] = ip.octets();
                (4, [a, b, c, d, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
            }
            IpAddr::V6(ip) => (6, ip.octets()),
        };
        let pair = Pair {
            entry_sent,
            address_sent,
            entry_call: entry.call.ticket.call,
            address_call: address.call.ticket.call,
            location_connection: location.identity.connection,
            file_connection: file.link.identity.connection,
            location_permit: location.identity.permit,
            file_permit: file.link.identity.permit,
            endpoint: live.endpoint,
            network: live.network,
            serial: pending.serial?,
            end,
            server,
            address: octets,
            read_write,
            read_only,
            port: address.peer.port(),
            family,
            row,
        };
        let checked_end = if combined { end } else { live.bound(end) };
        pair.effective_end(
            live,
            location.identity.peer,
            file.link.identity.peer,
            checked_end,
        )?;
        Some(pair)
    }

    /// Selects an exact-name slot and checks the request's identity evidence
    /// before exposing a serial. Supply the original deadline as for
    /// [`Self::check`]. A new borrow requires at least three boot seconds of
    /// authority. Startup uses fresh evidence. This method can borrow a pair
    /// admitted earlier in the same request. At claim, call it only to verify
    /// a borrow already held, using the deciding evidence even after the
    /// handle was finished. Fresh qualification uses its own tickets through
    /// claim. See [`Self::check`] for which replies need route verification.
    ///
    /// # Errors
    /// As for [`Self::check`], or a deciding identity refusal. Stop at the
    /// first refusal and keep the deciding borrow. At that first decision,
    /// advance the suspicion count on an applicable known difference and
    /// finish the handle and its cookies at once on an open difference.
    /// A changed decision for an existing borrow defeats the request with
    /// stale. A combined route still needs the selection margin for new
    /// work. Use [`Self::retained_route`] to verify an existing dependency.
    /// Combined callers select through
    /// [`crate::directory::CombinedDirectories::select_route`] for retirement.
    pub fn select(
        &mut self,
        key: RouteKey<'_>,
        identity: IdentityCheck<'_>,
        live: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<Option<RouteSerial>, RouteError> {
        let checked = self.evaluate(live, deadline, false);
        for place in &mut self.routes.places {
            place.reap_ended(false);
        }
        let (now, _) = checked.map_err(RouteError::Request)?;
        if self.active.mode == RequestMode::Startup {
            return Ok(None);
        }
        let Some(index) = self.routes.index(key) else {
            return Ok(None);
        };
        let Some(place) = self.routes.places.get(index).filter(|place| !place.ended) else {
            return Ok(None);
        };
        let (Some(pair), Some(kept)) = (place.pair(), &place.kept) else {
            return Ok(None);
        };
        let combined = kept.first_fence.is_some();
        if combined != self.active.combined {
            return Ok(None);
        }
        let end = if combined {
            pair.end
        } else {
            live.bound(pair.end)
        };
        let selection_end = if combined {
            self.active.end.map_or(end, |earlier| end.min(earlier))
        } else {
            end
        };
        if (place.borrow.is_none() || combined) && selection_end.remaining(now) < SELECTION_MARGIN {
            return Ok(None);
        }
        let serial = pair.serial;
        let decision = self.compare_entry(index, identity, pair.values(), true);
        if let Some(borrow) = place.borrow
            && !(combined && is_incarnation_difference(&decision))
        {
            let held = borrow
                .refusal
                .map_or(Ok(()), |reason| Err(RouteError::Identity(reason)));
            return if decision == held {
                decision.map(|()| Some(serial))
            } else {
                Err(RouteError::Request(self.active.defeat()))
            };
        }
        let refusal = match decision {
            Ok(()) => None,
            Err(RouteError::Request(VfsError::Offline)) => return Ok(None),
            Err(RouteError::Identity(refusal)) => Some(refusal),
            Err(error) => return Err(error),
        };
        let Some(place) = self.routes.places.get_mut(index) else {
            return Ok(None);
        };
        place.borrow = Some(Borrow { serial, refusal });
        Self::cap(&mut self.active.end, end);
        decision.map(|()| Some(serial))
    }

    /// Checks every borrowed serial and the pending location hand-off.
    /// Recheck before each later hand-off and use. At claim, verify routes
    /// for route-dependent answers and checked refusals (first mount §5.2
    /// point 7). An ended pair can confirm only its recorded refusal.
    /// Generic call failures, local refusals and driver replacements
    /// use the owner's deadline-only check and keep their result if it passes.
    /// Pass the original boot deadline before capping later work. The owner
    /// separately checks its latched deadline and doubt, final drain, file
    /// proofs and terminal sample faults. For fresh work the owner preserves
    /// and rechecks tickets, link and permit identity, network generation
    /// and doubt at every dependent send, use and claim.
    ///
    /// # Errors
    /// Timed out takes precedence on a failed sample or reached request
    /// deadline, followed by interrupted at Closing or stop, then stale
    /// for ended or defeated work.
    pub fn check(
        &mut self,
        live: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<BootDeadline, VfsError> {
        self.evaluate(live, deadline, true).map(|(_, end)| end)
    }

    fn evaluate(
        &mut self,
        live: &LiveRoute,
        deadline: BootDeadline,
        confirm_refusal: bool,
    ) -> Result<(BootInstant, BootDeadline), VfsError> {
        let refusal = self.observe(live);
        let now = live.sample.ok_or(VfsError::TimedOut)?.boot;
        let expired = self.active.end.is_some_and(|end| end.has_passed(now));
        if expired {
            self.active.defeat();
        }
        if deadline.has_passed(now) {
            return Err(VfsError::TimedOut);
        }
        if self.routes.closing {
            return Err(VfsError::Interrupted);
        }
        if self.active.defeated && !(confirm_refusal && refusal && !expired) {
            return Err(VfsError::Stale);
        }
        Ok((
            now,
            self.active.end.map_or(deadline, |end| deadline.min(end)),
        ))
    }

    fn cap(bound: &mut Option<BootDeadline>, end: BootDeadline) {
        *bound = Some(bound.map_or(end, |first| first.min(end)));
    }

    /// Checks the borrow before accessing its route. The owner compares
    /// the returned volume, site and peer against the dependent work.
    ///
    /// # Errors
    /// As for [`Self::check`], or stale on a key or serial mismatch.
    pub fn pair(
        &mut self,
        key: RouteKey<'_>,
        serial: RouteSerial,
        live: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<&Pair, VfsError> {
        self.evaluate(live, deadline, false)?;
        self.routes
            .index(key)
            .and_then(|i| self.routes.places.get(i))
            .filter(|place| {
                place
                    .borrow
                    .is_some_and(|borrow| borrow.serial == serial && borrow.refusal.is_none())
            })
            .and_then(Place::pair)
            .filter(|pair| pair.serial == serial)
            .ok_or(VfsError::Stale)
    }

    fn observe(&mut self, live: &LiveRoute) -> bool {
        if !self.routes.same_owner(live) {
            self.routes.close(Some(self.active));
            return false;
        }
        if self
            .active
            .pending
            .is_some_and(|sent| !sent.call.matches(live))
        {
            self.active.defeat();
        }
        self.active.end = self.active.end.map(|end| live.bound(end));
        self.routes.retire_prior_period(live, Some(self.active));
        if let Some(file) = live.file
            && Some(file.link.identity.connection) != self.routes.retired_file
        {
            self.routes.file_period = Some((file.link.identity.connection, live.fence.period));
        }
        let mut defeated = false;
        let mut refusal = false;
        for place in &mut self.routes.places {
            let end = place.observe_end(live);
            place.ended |= place.kept.is_some() && end.is_none();
            if let Some(borrow) = place.borrow {
                if end.is_none() || place.pair().is_none_or(|pair| pair.serial != borrow.serial) {
                    defeated = true;
                } else if let Some(end) = end {
                    refusal |= place.ended && borrow.refusal.is_some();
                    Self::cap(&mut self.active.end, end);
                }
            }
        }
        if defeated {
            self.active.defeat();
        }
        refusal && !defeated
    }
}

impl Request<'_, '_, '_, 1> {
    /// Gives up a retained dependency for a fresh attempt. The existing borrow,
    /// its bound and the request's disposition remain in force.
    pub fn release_retained(&mut self) {
        self.active.retained = None;
    }

    /// The sole serial actually borrowed by this request.
    #[must_use]
    pub fn borrowed_serial(&self) -> Option<RouteSerial> {
        self.routes
            .places
            .first()?
            .borrow
            .map(|borrow| borrow.serial)
    }

    /// Looks for the retained dependency without taking a borrow or changing its end.
    pub(crate) fn preview_route(
        &self,
        key: CacheKey,
        live: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<Option<RetainedRoute>, VfsError> {
        let now = self.preview_now(live, deadline)?;
        Ok(self
            .retained_candidate(None, live, now)
            .and_then(|(index, route)| {
                let pair = self.routes.places.get(index)?.pair()?;
                (key.route_scope() == self.routes.scope && pair.volume() == key.file.volume)
                    .then_some(route)
            }))
    }
}
