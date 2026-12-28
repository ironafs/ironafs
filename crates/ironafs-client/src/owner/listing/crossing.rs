// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Qualification and fences for the fixed two-volume mount.

use core::net::Ipv4Addr;

use ironafs_proto::{
    Error, ErrorKind, FileId, ObjectKind, Procedure, Uniquifier, Vnode, fs,
    vl::{self, Lookup},
};
use ironafs_time::Watch;

use super::{
    ListingError, ListingFence, ListingRequest, Location, ReadMode, VolumeRead, decode_entry,
    entry_evidence,
};
use crate::{Datagram, Owner, PublishError, Server, Ticket};

const STARTUP_TICKETS: usize = 6;

impl<D: Datagram> Owner<'_, D> {
    /// Qualifies both names before opening the shared file connection.
    pub(crate) fn start_crossing(
        &mut self,
        request: &ListingRequest<'_>,
        second: &[u8],
    ) -> Result<FileId, ListingError> {
        let binding = request.volume;
        if !fs::valid_mount_volume_name(binding)
            || !fs::valid_mount_volume_name(second)
            || binding == second
        {
            return Err(ListingError::Plan(Error {
                procedure: Procedure::GetEntryByName,
                kind: ErrorKind::NameInvalid,
                field: "mount volume names",
            }));
        }
        let [fixed_address] = request.file_addresses else {
            return Err(offline(Procedure::GetAddrs, "fixed fileserver address"));
        };
        let mut tickets = Vec::new();
        self.begin_listing(request)?;
        let location =
            self.qualify_crossing(request, binding, *fixed_address, None, &mut tickets)?;
        let target = self.qualify_crossing(
            request,
            second,
            *fixed_address,
            Some(location),
            &mut tickets,
        )?;
        let connection = self.listing_connection(
            Procedure::FetchStatus,
            location.address,
            Some(location.site.server),
        )?;
        let mut read = VolumeRead::new(request, ReadMode::Startup, location, connection, tickets);
        read.crossing_root(self, location)?;
        read.crossing_root(self, target)?;
        self.claim_crossing(request, &read.tickets)?;
        Ok(location.root)
    }

    /// Checks an accepted name before resolving its address, so an unrelated
    /// or disqualified site cannot replace the file link in use.
    fn qualify_crossing(
        &mut self,
        request: &ListingRequest<'_>,
        name: &[u8],
        fixed_address: Ipv4Addr,
        binding: Option<Location>,
        tickets: &mut Vec<Ticket>,
    ) -> Result<Location, ListingError> {
        reserve_startup_ticket(tickets)?;
        let connection =
            self.listing_connection(Procedure::GetEntryByName, request.location, None)?;
        let lookup = Lookup::new(name, name, vl::Version::ReadWrite)?;
        let reply =
            self.entry_reply(request, connection, lookup, ListingFence::Startup(tickets))?;
        let decoded = self.checked_reply(
            connection,
            decode_entry(lookup, &reply.reply.bytes).map_err(ListingError::from),
        )?;
        self.crossing_fence(tickets, request.cancel.as_ref())?;
        let evidence = entry_evidence(&decoded);
        let mut ticket = reply
            .ticket
            .ok_or(ListingError::Stale(Procedure::GetEntryByName))?;
        ticket.volume = evidence.read_write_id;
        tickets.push(ticket.clone());
        if binding.is_some_and(|binding| Some(binding.root.volume) == evidence.read_write_id) {
            return Err(ListingError::VolumeMismatch);
        }
        let entry = decoded.entry?;
        let site = entry
            .sites()
            .next()
            .ok_or_else(|| offline(Procedure::GetEntryByName, "read/write site"))?;
        if binding.is_some_and(|binding| binding.site.server != site.server) {
            return Err(ListingError::VolumeMismatch);
        }
        reserve_startup_ticket(tickets)?;
        let (address, address_ticket) = self.site_reply(
            request,
            connection,
            site,
            &ticket,
            ListingFence::Startup(tickets),
        )?;
        self.crossing_fence(tickets, request.cancel.as_ref())?;
        let mut address_ticket = address_ticket.ok_or(ListingError::Stale(Procedure::GetAddrs))?;
        address_ticket.resolved = address.map(|address| self.server_peer(Server::File, address));
        tickets.push(address_ticket);
        let address = address
            .filter(|&address| address == fixed_address)
            .ok_or_else(|| offline(Procedure::GetAddrs, "fixed fileserver address"))?;
        let peer = self.server_peer(Server::File, address);
        self.check_listing_peer(Server::File, peer)
            .map_err(|_| offline(Procedure::GetAddrs, "fixed fileserver peer"))?;
        Ok(Location {
            root: FileId {
                volume: entry.volume,
                vnode: Vnode(1),
                uniquifier: Uniquifier(1),
            },
            flags: entry.flags,
            site,
            address,
        })
    }

    pub(super) fn crossing_fence(
        &self,
        tickets: &[Ticket],
        cancel: &dyn Watch,
    ) -> Result<(), ListingError> {
        self.publication_fence(tickets, cancel, false)
            .map_err(ListingError::Publish)?;
        for ticket in tickets {
            self.fence_ticket(ticket).map_err(ListingError::Publish)?;
        }
        Ok(())
    }

    fn claim_crossing(
        &mut self,
        request: &ListingRequest<'_>,
        tickets: &[Ticket],
    ) -> Result<(), ListingError> {
        let drained = self.drain(tickets, request.cancel.as_ref(), Some(request.deadline));
        self.claim_deadline(request.deadline)
            .map_err(ListingError::Publish)?;
        drained.map_err(ListingError::Publish)?;
        self.crossing_fence(tickets, request.cancel.as_ref())?;
        self.check(Server::File, None, false)
            .map_err(|cause| ListingError::Publish(PublishError::Refused(cause)))
    }
}

impl VolumeRead<'_> {
    fn crossing_root(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        location: Location,
    ) -> Result<(), ListingError> {
        self.location = location;
        let (root, _, _) = self.status(owner, location.root)?;
        match root.status.kind() {
            ObjectKind::Directory => Ok(()),
            ObjectKind::File => Err(ListingError::DirectoryExpected),
            ObjectKind::Link => Err(ListingError::LinkOrMount),
        }
    }
}

pub(super) fn reserve_startup_ticket(tickets: &mut Vec<Ticket>) -> Result<(), ListingError> {
    if tickets.len() >= STARTUP_TICKETS {
        return Err(ListingError::CallLimit);
    }
    tickets
        .try_reserve_exact(1)
        .map_err(|_| ListingError::Allocation)
}

fn offline(procedure: Procedure, field: &'static str) -> ListingError {
    Error {
        procedure,
        kind: ErrorKind::Offline,
        field,
    }
    .into()
}
