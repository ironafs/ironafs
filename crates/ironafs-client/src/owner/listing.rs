// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Anonymous root reads through the direct connection owner.

use core::{fmt, net::Ipv4Addr};

use ironafs_proto::{
    DataVersion, Decision, Error, ErrorKind, FileId, ObjectKind, Operation, OperationGrants,
    Procedure, Uniquifier, Vnode,
    directory::Directory,
    fs::{self, FetchPlan, FetchStatus, Status},
    vl::{self, GetAddrs, Lookup, LookupDiagnostics, Site},
};
use ironafs_rx::{ConnId, NotSentCause, NullClass, Peer, ServiceId, machine::Local};
use ironafs_time::{Deadline, WatchRef};

use super::{Call, Connection, Owner, ResultReply, Server, Ticket};
use crate::{Context, Datagram};

mod error;
#[cfg(test)]
mod tests;

pub use error::ListingError;

/// Inputs to one explicit read/write root listing.
pub struct ListingRequest<'a> {
    /// Validated as a base volume name before sending.
    pub volume: &'a [u8],
    /// The configured volume-location server selected by the caller.
    pub location: Ipv4Addr,
    /// Whether every configured volume-location server is on loopback.
    pub location_loopback_only: bool,
    /// File-service addresses that this request is permitted to use.
    pub file_addresses: &'a [Ipv4Addr],
    /// The original deadline for every call and delivery.
    pub deadline: Deadline,
    /// The caller's cancel flag.
    pub cancel: WatchRef,
}

impl fmt::Debug for ListingRequest<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ListingRequest").finish_non_exhaustive()
    }
}

/// Location qualified for this request and used as its local incarnation.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Location {
    root: FileId,
    flags: u32,
    site: Site,
    address: Ipv4Addr,
}

struct ListingGrant<'a> {
    context: Context<'a>,
    local: Local,
    peer: Peer,
    fid: FileId,
    location: Location,
    version: DataVersion,
    rights: OperationGrants,
    expiry: Deadline,
}

impl ListingGrant<'_> {
    /// Checks the private grant after the owner's ticket and deadline fences.
    fn publish(
        &self,
        owner: &mut Owner<'_, impl Datagram>,
        tickets: [&Ticket; 2],
        request: &ListingRequest<'_>,
        location: &Location,
        status: Status,
        names: Vec<Vec<u8>>,
    ) -> Result<Vec<Vec<u8>>, ListingError> {
        owner
            .publish_with(
                tickets,
                request.cancel.as_ref(),
                |_, context, local, link| {
                    Some(self.context) == context
                        && self.local == local
                        && self.peer == link.wire.peer
                        && self.fid == location.root
                        && self.location == *location
                        && status
                            .extent()
                            .is_some_and(|(_, version)| self.version == version)
                        && self.rights.decision(Operation::ReadDirectory) == Decision::Granted
                        && self.expiry == request.deadline
                },
                names,
            )
            .map_err(ListingError::Publish)
    }
}

impl<'a, D: Datagram> Owner<'a, D> {
    /// Lists one read/write volume root in record order using the owner's
    /// current anonymous policy. Each name contains its original octets.
    ///
    /// Use the direct first-read profile in the callback specification.
    /// The caller owns the callback descriptors and must retire the owner
    /// if its network generation changes.
    ///
    /// # Errors
    ///
    /// Refuses invalid input, unavailable location, failed calls, invalid
    /// directory data or a listing that cannot pass the publication fence.
    /// The operation closes the connections it opens on both outcomes.
    ///
    /// # Cancellation safety
    ///
    /// Cancellation observed before publication prevents delivery and the
    /// operation closes its connections before returning.
    ///
    /// ```
    /// use ironafs_client::{Datagram, ListingError, ListingRequest, Owner};
    ///
    /// fn names(
    ///     owner: &mut Owner<'_, impl Datagram>,
    ///     request: &ListingRequest<'_>,
    /// ) -> Result<Vec<Vec<u8>>, ListingError> {
    ///     owner.list_root(request)
    /// }
    /// ```
    pub fn list_root(
        &mut self,
        request: &ListingRequest<'_>,
    ) -> Result<Vec<Vec<u8>>, ListingError> {
        let lookup = Lookup::new(request.volume, request.volume, vl::Version::ReadWrite)?;
        let location = self.with_listing_connection(
            Procedure::GetEntryByName,
            request.location,
            |owner, connection| owner.locate_root(request, lookup, connection),
        )?;
        self.with_listing_connection(
            Procedure::FetchStatus,
            location.address,
            |owner, connection| owner.read_root(request, &location, connection),
        )
    }

    fn with_listing_connection<T>(
        &mut self,
        procedure: Procedure,
        address: Ipv4Addr,
        read: impl FnOnce(&mut Self, ConnId) -> Result<T, ListingError>,
    ) -> Result<T, ListingError> {
        self.finish_close();
        if self.active.is_some() {
            return Err(ListingError::NotSent(procedure, NotSentCause::Admission));
        }
        let server = procedure_server(procedure);
        let (port, service) = match server {
            Server::Location => (vl::PORT, vl::SERVICE_ID),
            Server::File => (fs::PORT, fs::SERVICE_ID),
        };
        let connection = self
            .open(
                server,
                Peer((address, port).into()),
                ServiceId(service),
                &NullClass,
            )
            .map_err(|error| ListingError::call(procedure, &super::CallError::Rpc(error)))?;
        let result = read(self, connection);
        let closed = self
            .retire(connection)
            .map_err(|cause| ListingError::Close(server, cause));
        result.and_then(|value| closed.map(|()| value))
    }

    fn locate_root(
        &mut self,
        request: &ListingRequest<'_>,
        lookup: Lookup<'_>,
        connection: ConnId,
    ) -> Result<Location, ListingError> {
        let (entry, _) = self.listing_call(
            request,
            connection,
            Procedure::GetEntryByName,
            &lookup.encode()?,
            (Lookup::REQUEST_CAP as usize, Lookup::REPLY_CAP as usize),
            None,
        )?;
        let entry = lookup.decode(&entry.reply.bytes, &mut LookupDiagnostics::default())?;
        let site = entry.sites().next().ok_or(Error {
            procedure: Procedure::GetEntryByName,
            kind: ErrorKind::Offline,
            field: "site flags",
        })?;
        let addresses = GetAddrs::new(site.server);
        let (address_reply, _) = self.listing_call(
            request,
            connection,
            Procedure::GetAddrs,
            &addresses.encode()?,
            (GetAddrs::REQUEST_CAP as usize, GetAddrs::REPLY_CAP as usize),
            None,
        )?;
        let address = addresses
            .decode(&address_reply.reply.bytes)
            .map_err(ListingError::Address)?
            .usable(request.location_loopback_only && request.location.is_loopback())
            .ok_or(ListingError::Address(Error {
                procedure: Procedure::GetAddrs,
                kind: ErrorKind::Offline,
                field: "unusable site address",
            }))?;
        if !request.file_addresses.contains(&address) {
            return Err(ListingError::Address(Error {
                procedure: Procedure::GetAddrs,
                kind: ErrorKind::Offline,
                field: "site address outside allowed set",
            }));
        }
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

    fn read_root(
        &mut self,
        request: &ListingRequest<'_>,
        location: &Location,
        connection: ConnId,
    ) -> Result<Vec<Vec<u8>>, ListingError> {
        let status_call = FetchStatus::new(location.root)?;
        let (status, _) = self.listing_call(
            request,
            connection,
            Procedure::FetchStatus,
            &status_call.encode()?,
            (
                FetchStatus::REQUEST_CAP as usize,
                FetchStatus::REPLY_CAP as usize,
            ),
            None,
        )?;
        let planning = status
            .ticket
            .ok_or(ListingError::Stale(Procedure::FetchStatus))?;
        let status = status_call.decode(&status.reply.bytes)?;
        if status.status.kind() != ObjectKind::Directory {
            return Err(Error {
                procedure: Procedure::FetchStatus,
                kind: ErrorKind::FetchObjectMismatch,
                field: "kind",
            }
            .into());
        }
        if status.status.grants().decision(Operation::ReadDirectory) == Decision::Denied {
            return Err(ListingError::Denied(Procedure::FetchStatus));
        }
        let plan = FetchPlan::from_status(status, 0).map_err(ListingError::Plan)?;

        let (fetched, accepted_link) = self.listing_call(
            request,
            connection,
            Procedure::FetchData64,
            &plan.encode()?,
            (
                FetchPlan::REQUEST_CAP as usize,
                usize::try_from(plan.reply_cap()).map_err(|_| Error {
                    procedure: Procedure::FetchData64,
                    kind: ErrorKind::RequestInvalid,
                    field: "reply cap",
                })?,
            ),
            Some(&planning),
        )?;
        let ticket = fetched
            .ticket
            .ok_or(ListingError::Stale(Procedure::FetchData64))?;
        let via = fetched.reply.via;
        let fetched = plan.decode(&fetched.reply.bytes)?;
        let status = fetched.status_reply();
        let rights = status.status.grants();
        match rights.decision(Operation::ReadDirectory) {
            Decision::Denied => return Err(ListingError::Denied(Procedure::FetchData64)),
            Decision::Undecided => return Err(ListingError::Undecided),
            Decision::Granted => {}
        }
        let grant = ListingGrant {
            context: accepted_link.context,
            local: (via.family, via.local_generation),
            peer: accepted_link.wire.peer,
            fid: status.fid,
            location: *location,
            version: fetched.data_version(),
            rights,
            expiry: ticket.deadline,
        };
        let directory = Directory::decode(fetched.data(), location.root, true)?;
        let names = listing_names(&directory)?;
        grant.publish(
            self,
            [&planning, &ticket],
            request,
            location,
            status.status,
            names,
        )
    }

    fn listing_call(
        &mut self,
        request: &ListingRequest<'_>,
        connection: ConnId,
        procedure: Procedure,
        bytes: &[u8],
        caps: (usize, usize),
        planning: Option<&Ticket>,
    ) -> Result<(ResultReply, Connection<'a>), ListingError> {
        self.fetch_with_link(Call {
            connection,
            server: procedure_server(procedure),
            bytes,
            request_cap: caps.0,
            reply_cap: caps.1,
            deadline: request.deadline,
            cancel: request.cancel.clone(),
            planning,
        })
        .map_err(|error| ListingError::call(procedure, &error))
    }
}

const fn procedure_server(procedure: Procedure) -> Server {
    match procedure {
        Procedure::GetEntryByName | Procedure::GetAddrs => Server::Location,
        Procedure::FetchStatus | Procedure::FetchData64 => Server::File,
    }
}

fn listing_names(directory: &Directory) -> Result<Vec<Vec<u8>>, ListingError> {
    // The decoder bounds the number of records and total octets in their names.
    let mut names = Vec::new();
    names
        .try_reserve_exact(directory.entries().count())
        .map_err(|_| ListingError::Allocation)?;
    for entry in directory.entries() {
        let mut name = Vec::new();
        name.try_reserve_exact(entry.name.len())
            .map_err(|_| ListingError::Allocation)?;
        name.extend_from_slice(entry.name);
        names.push(name);
    }
    Ok(names)
}
