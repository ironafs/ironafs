// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Live route facts from the direct owner's qualified links.

use ironafs_cache::{
    proof::{CacheCell, Fence, LinkIdentity},
    routes::{FileRouteLink, LiveRoute, RouteLink, RouteScope},
};
use ironafs_config::Protocol;
use ironafs_rx::{ConnId, Peer, SecurityObject};
use ironafs_time::BootDeadline;
use ironafs_vfs::{BindingId, ContextId, CredentialGeneration};

use super::{Datagram, NullClass, Owner, Server};
use crate::owner::{ipv4_peer, peer_identity};

impl<D: Datagram> Owner<'_, D> {
    /// Samples the current route facts for the caller's store and mount reader.
    /// Pass the store's owner and cell ids and the mount's reader and binding.
    /// A snapshot requires a sending mark and a permitted context.
    #[must_use]
    pub fn live_route(
        &mut self,
        owner: u64,
        cell: u64,
        (context, credential, binding): (ContextId, CredentialGeneration, BindingId),
    ) -> Option<LiveRoute> {
        let expires = BootDeadline::at(self.send_limit.as_ref()?.mark);
        let sample = self.sample().ok();
        let policy = self.permit()?;
        let protocol = match policy.protocol {
            Protocol::Afs3 => 3,
        };
        let null_profile = u64::from(NullClass.index());
        let scope = RouteScope {
            context,
            credential,
            binding,
            cell: CacheCell {
                cell,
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
        Some(LiveRoute {
            sample,
            scope,
            owner,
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

    fn live_route_link(
        &self,
        kind: Server,
        connection: ConnId,
        expires: BootDeadline,
    ) -> Option<(RouteLink, Peer)> {
        let link = self.links.get(&connection)?;
        if link.kind != kind
            || self.send_retirement_pending(kind)
            || !self.machine.is_open(connection)
        {
            return None;
        }
        let wire = link.wire;
        self.check(kind, Some(wire), true).ok()?;
        self.check_listing_peer(kind, wire.peer).ok()?;
        let identity = LinkIdentity {
            connection: wire.handle.0,
            permit: wire.permit,
            peer: peer_identity(ipv4_peer(wire.peer)?),
        };
        Some((RouteLink { identity, expires }, wire.peer))
    }
}
