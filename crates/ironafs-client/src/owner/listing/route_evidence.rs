// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Live route facts from the direct owner's qualified links.

use ironafs_cache::{
    proof::{CacheCell, CacheKey, Fence, LinkIdentity},
    routes::{FileRouteLink, LiveRoute, RouteLink, RouteScope},
};
use ironafs_config::{CellName, Protocol};
use ironafs_rx::{ConnId, NotSentCause, Peer, SecurityObject};
use ironafs_time::{BootDeadline, Stamp};
use ironafs_vfs::{BindingId, ContextId, CredentialGeneration};

use super::{Datagram, NullClass, Owner, Server};
use crate::owner::{Admission, OwnerStop, ipv4_peer, peer_identity};

/// Why the direct owner could not supply a route snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::owner) enum RouteSnapshotError {
    /// A stop takes precedence over route evidence.
    Stopped(OwnerStop),
    /// The active call must be settled before checking the links.
    Unsettled,
    /// The owner lacks route settings, a sending mark or a permitted cell.
    Unavailable,
}

#[derive(Clone, Copy)]
pub(in crate::owner) struct RouteIdentity<'a> {
    pub(in crate::owner) owner: u64,
    cell: u64,
    name: &'a CellName,
    binding: BindingId,
}

impl<D: Datagram> Owner<'_, D> {
    /// Binds this owner to its route store and the currently permitted cell.
    ///
    /// Each store owner id must be used only once in the process. The store
    /// must end with this owner. Its cell id must identify the current cell.
    /// The binding and the policy's reader context and credential generation
    /// must match those of the mount using the store.
    ///
    /// # Errors
    ///
    /// Refuses another setup or a missing permit.
    pub(super) fn set_route_identity(
        &mut self,
        owner: u64,
        cell: u64,
        binding: BindingId,
    ) -> Result<(), NotSentCause> {
        if self.route_identity.is_some() {
            return Err(NotSentCause::Admission);
        }
        let policy = self.permit().ok_or(NotSentCause::Closed)?;
        self.route_identity = Some(RouteIdentity {
            owner,
            cell,
            name: policy.cell,
            binding,
        });
        Ok(())
    }

    /// Samples the live links and fence for the configured route store.
    ///
    /// Drain and settle calls before taking a fresh snapshot at selection or
    /// claim. Apply a returned stop to the request and store before using
    /// route evidence. Links held for deferred retirement remain live for
    /// claim. Retire them at settlement after the write. The sending mark
    /// is the sole permit end for these anonymous links.
    ///
    /// # Errors
    ///
    /// Reports a stop, an unsettled call, or missing settings or permission.
    pub(super) fn live_route(&mut self) -> Result<LiveRoute, RouteSnapshotError> {
        self.check_route_stop()?; // A stop takes precedence over admission refusals.
        if self.active.is_some() {
            return Err(RouteSnapshotError::Unsettled);
        }
        self.route_facts(|owner| owner.sample().ok())
    }

    /// The caller checks stop first. Obtain the stamp only after checking
    /// settings, then read both links and the fence at that same observation.
    /// A caller already holding the send guard can supply its existing stamp.
    pub(in crate::owner) fn route_facts(
        &mut self,
        sample: impl FnOnce(&mut Self) -> Option<Stamp>,
    ) -> Result<LiveRoute, RouteSnapshotError> {
        let identity = self.route_identity.ok_or(RouteSnapshotError::Unavailable)?;
        let policy = self
            .permit()
            .filter(|policy| policy.cell == identity.name)
            .ok_or(RouteSnapshotError::Unavailable)?;
        let limit = self
            .send_limit
            .as_ref()
            .ok_or(RouteSnapshotError::Unavailable)?;
        let expires = BootDeadline::at(limit.mark);
        let sample = sample(self);
        let protocol = match policy.protocol {
            Protocol::Afs3 => 3,
        };
        let null_profile = CacheKey::protection_code(NullClass.index(), 0, 0);
        let scope = RouteScope {
            context: ContextId(policy.credential.0),
            credential: CredentialGeneration(policy.credential.1),
            binding: identity.binding,
            cell: CacheCell {
                cell: identity.cell,
                protocol,
                configuration: policy.configuration,
            },
            security: null_profile,
        };

        let location = self.location_connection.and_then(|connection| {
            self.live_route_link(Server::Location, connection, expires)
                .map(|(link, _)| link)
        });
        let file = self.file_connection.and_then(|(connection, server)| {
            let (link, peer) = self.live_route_link(Server::File, connection, expires)?;
            Some(FileRouteLink {
                link,
                server,
                peer: peer.0,
            })
        });
        self.check_route_stop()?; // A stop can arrive during either link check.
        Ok(LiveRoute {
            sample,
            scope,
            owner: identity.owner,
            endpoint: self.local.1.0,
            network: self.network,
            fence: Fence {
                count: self.count,
                period: self.period,
            },
            location,
            file,
        })
    }

    pub(super) fn check_route_stop(&mut self) -> Result<(), RouteSnapshotError> {
        if let Some(cause) = self.stopped() {
            self.latch(cause);
            return Err(RouteSnapshotError::Stopped(self.stopped().unwrap_or(cause)));
        }
        if self.shutdown {
            return Err(RouteSnapshotError::Stopped(OwnerStop::Shutdown));
        }
        Ok(())
    }

    fn live_route_link(
        &self,
        kind: Server,
        connection: ConnId,
        expires: BootDeadline,
    ) -> Option<(RouteLink, Peer)> {
        let link = self.links.get(&connection)?;
        if link.kind != kind
            || self.service_lost
            || matches!(self.admission, Admission::Closing(_))
            || !self.machine.is_open(connection)
        {
            return None;
        }
        let wire = link.wire;
        self.check(kind, Some(wire), kind == Server::File).ok()?;
        self.check_listing_peer(kind, wire.peer).ok()?;
        let identity = LinkIdentity {
            connection: wire.handle.0,
            permit: wire.permit,
            peer: peer_identity(ipv4_peer(wire.peer)?),
        };
        Some((RouteLink { identity, expires }, wire.peer))
    }
}
