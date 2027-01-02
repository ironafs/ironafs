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

use crate::funded::Funded;
use crate::proof::{CacheCell, Fence, LinkIdentity};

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

/// Identity of one kept pair in the issuing store. Never renewed or reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RouteSerial(u64);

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

    /// The fixed boot end of this pair.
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
    ) -> Option<BootDeadline> {
        let now = live.sample?;
        let location = live.location?;
        let file = live.file?;
        let end = self.end.min(location.expires).min(file.link.expires);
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
    fn pair(&self) -> Option<&Pair> {
        self.kept.as_ref()?.slot.storage.first()
    }

    fn effective_end(&self, live: &LiveRoute) -> Option<BootDeadline> {
        let kept = self.kept.as_ref()?;
        self.pair()?
            .effective_end(live, kept.location_peer, kept.file_peer)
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

    /// Frees ended pairs using the latest live facts before funding a request.
    /// Active requests retain their usual observation and settlement rules.
    pub fn reap(&mut self, live: &LiveRoute) {
        if self.active.is_some() {
            return;
        }
        if live.scope != self.store.scope || live.owner != self.store.owner {
            self.close();
            return;
        }
        self.store.retire_prior_period(live, None);
        for place in &mut self.store.places {
            if place.ended || place.effective_end(live).is_none() {
                place.kept = None;
            }
        }
    }

    /// Begins one request with its fresh receipt. Fund fresh and safety room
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
        if let Some(active) = self.active.as_mut() {
            active.defeat();
            self.store.clear_borrows();
            return Err(fresh);
        }
        self.active = Some(ActiveRequest {
            mode,
            staging: None,
            pending: None,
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

impl<const N: usize> RouteStore<'_, '_, N> {
    fn clear_borrows(&mut self) {
        for place in &mut self.places {
            place.borrow = None;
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
    staging: Option<Reservation<'a>>,
    pending: Option<Pending>,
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
        if self.routes.closing {
            return Err(VfsError::Interrupted);
        }
        let Some(name) = self.routes.index(key) else {
            return Err(self.active.defeat());
        };
        if self.active.defeated || entry.first_sent.is_none() {
            return Err(self.active.defeat());
        }
        if let Some(sent) = self.active.pending {
            if sent.name != name || sent.call != *entry {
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
        });
        Ok(serial)
    }

    /// Cancels the entire qualification. Call when discarding the entry
    /// and address work. Continue to check a fresh hand-off until it settles.
    pub fn cancel_candidate(&mut self) {
        self.active.cancel_candidate();
    }

    /// Releases optional storage while keeping the pending hand-off for validation.
    pub fn release_staging(&mut self) {
        self.active.staging = None;
    }

    /// Checks current authority and the settled entry ticket before deciding
    /// whether to ask for the address. Supply the original deadline and the
    /// retained identity evidence. Act on the entry only after this check.
    /// An identity refusal releases staging. The pending hand-off keeps its
    /// serial for the claim recheck. A later [`Self::admit`] of the same
    /// qualification returns `Ok(false)` if it passes the other checks.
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
        self.check(live, deadline).map_err(RouteError::Request)?;
        let index = self.settled_index(entry)?;
        let result = self.compare_entry(index, identity, entry.values, entry.site.is_some());
        if matches!(result, Err(RouteError::Identity(_))) {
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
        let checked = self.check(live, deadline);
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
        let (Some(_staging), Some(serial)) = (staging, pending.and_then(|sent| sent.serial)) else {
            return Ok(false);
        };
        let Some(pair) = self.candidate(replies, address, live, serial) else {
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
            });
        }
        place.ended = false;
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
        serial: RouteSerial,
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
        let end = BootDeadline::after(entry_sent.boot, AGE)?.min(self.routes.sending_mark);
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
            serial,
            end,
            server,
            address: octets,
            read_write,
            read_only,
            port: address.peer.port(),
            family,
            row,
        };
        pair.effective_end(live, location.identity.peer, file.link.identity.peer)?;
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
    /// stale. Verification at claim only confirms the held decision.
    pub fn select(
        &mut self,
        key: RouteKey<'_>,
        identity: IdentityCheck<'_>,
        live: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<Option<RouteSerial>, RouteError> {
        let checked = self.evaluate(live, deadline);
        for place in &mut self.routes.places {
            if place.ended {
                place.kept = None;
            }
        }
        let (now, _) = checked.map_err(RouteError::Request)?;
        if self.active.mode == RequestMode::Startup {
            return Ok(None);
        }
        let Some(index) = self.routes.index(key) else {
            return Ok(None);
        };
        let Some(place) = self.routes.places.get(index) else {
            return Ok(None);
        };
        let (Some(pair), Some(kept)) = (place.pair(), &place.kept) else {
            return Ok(None);
        };
        let Some(end) = pair.effective_end(live, kept.location_peer, kept.file_peer) else {
            return Ok(None);
        };
        if place.borrow.is_none() && end.remaining(now) < SELECTION_MARGIN {
            return Ok(None);
        }
        let serial = pair.serial;
        let decision = self.compare_entry(index, identity, pair.values(), true);
        if let Some(borrow) = place.borrow {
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
    /// point 7). Generic call failures, local refusals and driver replacements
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
        self.evaluate(live, deadline).map(|(_, end)| end)
    }

    fn evaluate(
        &mut self,
        live: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<(BootInstant, BootDeadline), VfsError> {
        self.observe(live);
        let now = live.sample.ok_or(VfsError::TimedOut)?.boot;
        if self.active.end.is_some_and(|end| end.has_passed(now)) {
            self.active.defeat();
        }
        if deadline.has_passed(now) {
            return Err(VfsError::TimedOut);
        }
        if self.routes.closing {
            return Err(VfsError::Interrupted);
        }
        if self.active.defeated {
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
        self.check(live, deadline)?;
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

    fn observe(&mut self, live: &LiveRoute) {
        if live.scope != self.routes.scope || live.owner != self.routes.owner {
            self.routes.close(Some(self.active));
            return;
        }
        if self
            .active
            .pending
            .is_some_and(|sent| !sent.call.matches(live))
        {
            self.active.defeat();
        }
        self.routes.retire_prior_period(live, Some(self.active));
        if let Some(file) = live.file
            && Some(file.link.identity.connection) != self.routes.retired_file
        {
            self.routes.file_period = Some((file.link.identity.connection, live.fence.period));
        }
        let mut defeated = false;
        for place in &mut self.routes.places {
            let end = place.effective_end(live);
            place.ended |= place.kept.is_some() && end.is_none();
            if let Some(borrow) = place.borrow {
                if place.ended || place.pair().is_none_or(|pair| pair.serial != borrow.serial) {
                    defeated = true;
                } else if let Some(end) = end {
                    Self::cap(&mut self.active.end, end);
                }
            }
        }
        if defeated {
            self.active.defeat();
        }
    }
}
