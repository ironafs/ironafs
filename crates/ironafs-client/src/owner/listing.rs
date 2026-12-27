// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Anonymous reads inside one read/write volume through the direct connection owner.

use core::{fmt, net::Ipv4Addr};

use ironafs_proto::{
    DataVersion, Decision, Error, ErrorKind, FileId, ObjectKind, Operation, OperationGrants,
    Procedure, Uniquifier, Vnode,
    directory::Directory,
    fs::{self, FetchPlan, FetchStatus, FileAssembly, StatusReply},
    vl::{self, GetAddrs, Lookup, LookupDiagnostics, Site},
};
use ironafs_rx::{ConnId, NotSentCause, NullClass, Peer, ServiceId, machine::Local};
use ironafs_time::{Deadline, WatchRef};

use super::calls::PublicationEnd;
use super::{Call, Connection, Owner, ResultReply, Server, Ticket};
use crate::{Context, Datagram};

mod error;
#[cfg(test)]
mod tests;

pub use error::ListingError;

const MAX_PATH_COMPONENTS: usize = 32;
// Each ancestor uses status and data. The final status can plan sixteen
// chunks (VL/FS Q1, row 7). Each status can also retry once inside the owner.
const MAX_FILESERVER_TICKETS: usize = 2 * MAX_PATH_COMPONENTS + 1 + 16;

struct VolumeRead<'r> {
    request: &'r ListingRequest<'r>,
    location: Location,
    connection: ConnId,
    tickets: Vec<Ticket>,
    directory_versions: Vec<(FileId, u64, DataVersion)>,
}

/// Inputs shared by the anonymous reads of one explicit read/write volume.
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
        read: &VolumeRead<'_>,
        fid: FileId,
        status: StatusReply,
        names: Vec<Vec<u8>>,
    ) -> Result<Vec<Vec<u8>>, ListingError> {
        owner
            .publish_with(
                &read.tickets,
                read.request.cancel.as_ref(),
                PublicationEnd::Data,
                |_, context, local, link| {
                    Some(self.context) == context
                        && self.local == local
                        && self.peer == link.wire.peer
                        && self.fid == fid
                        && status.fid == fid
                        && self.location == read.location
                        && status
                            .status
                            .extent()
                            .is_some_and(|(_, version)| self.version == version)
                        && self.rights.decision(Operation::ReadDirectory) == Decision::Granted
                        && self.expiry == read.request.deadline
                },
                names,
            )
            .map_err(ListingError::Publish)
    }
}

impl<'a, D: Datagram> Owner<'a, D> {
    /// Lists one read/write volume root in record order using the owner's
    /// current anonymous policy. Each name contains its original octets.
    /// This entry point returns the whole snapshot at the data reply's version.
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
        self.with_volume(request, &[], |owner, read| read.list(owner, &[], true))
    }

    /// Lists a directory by raw path components from the read/write root.
    ///
    /// # Errors
    ///
    /// Refuses invalid components, an unavailable or changed directory,
    /// missing lookup or listing authority, or a failed call or fence.
    ///
    /// # Cancellation safety
    ///
    /// Uses the publication and connection cleanup of [`Self::list_root`].
    pub fn list_directory(
        &mut self,
        request: &ListingRequest<'_>,
        path: &[&[u8]],
    ) -> Result<Vec<Vec<u8>>, ListingError> {
        self.with_volume(request, path, |owner, read| read.list(owner, path, false))
    }

    /// Reads one whole regular file by raw path components, up to `limit` bytes.
    ///
    /// # Errors
    ///
    /// Refuses invalid paths, failed calls, files outside the size limits,
    /// changed extents or a failed publication fence. Returns no partial data.
    ///
    /// # Cancellation safety
    ///
    /// Uses the publication and connection cleanup of [`Self::list_root`].
    pub fn read_file(
        &mut self,
        request: &ListingRequest<'_>,
        path: &[&[u8]],
        limit: u64,
    ) -> Result<Vec<u8>, ListingError> {
        self.with_volume(request, path, |owner, read| read.file(owner, path, limit))
    }

    fn with_volume<T>(
        &mut self,
        request: &ListingRequest<'_>,
        path: &[&[u8]],
        read: impl FnOnce(&mut Self, &mut VolumeRead<'_>) -> Result<T, ListingError>,
    ) -> Result<T, ListingError> {
        check_path(path)?;
        let lookup = Lookup::new(request.volume, request.volume, vl::Version::ReadWrite)?;
        let location = self.with_listing_connection(
            Procedure::GetEntryByName,
            request.location,
            |owner, connection| owner.locate_root(request, lookup, connection),
        )?;
        self.with_listing_connection(
            Procedure::FetchStatus,
            location.address,
            |owner, connection| {
                read(
                    owner,
                    &mut VolumeRead {
                        request,
                        location,
                        connection,
                        tickets: Vec::new(),
                        directory_versions: Vec::new(),
                    },
                )
            },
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
        let entry = lookup
            .decode(&entry.reply.bytes, &mut LookupDiagnostics::default())?
            .entry?;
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

impl VolumeRead<'_> {
    fn list(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        path: &[&[u8]],
        legacy_root: bool,
    ) -> Result<Vec<Vec<u8>>, ListingError> {
        let fid = self.resolve(owner, path)?;
        let (directory, grant, status) =
            self.directory(owner, fid, Operation::ReadDirectory, legacy_root)?;
        let names = listing_names(&directory)?;
        grant.publish(owner, self, fid, status, names)
    }

    fn file(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        path: &[&[u8]],
        limit: u64,
    ) -> Result<Vec<u8>, ListingError> {
        let fid = self.resolve(owner, path)?;
        let (status, planning) = self.status(owner, fid)?;
        let answer = match status.status.kind() {
            ObjectKind::Link => Some(ListingError::LinkOrMount),
            ObjectKind::Directory => Some(ListingError::FileExpected),
            ObjectKind::File
                if status
                    .status
                    .extent()
                    .is_some_and(|(length, _)| length > limit) =>
            {
                Some(ListingError::FileTooLarge)
            }
            ObjectKind::File => None,
        };
        if let Some(answer) = answer {
            return self.publish_answer(owner, PublicationEnd::Status, Err(answer));
        }
        let size = match FileAssembly::buffer_len(status) {
            Ok(size) => size,
            Err(error) if error.kind == ErrorKind::RangeNotSupported => {
                return self.publish_answer(
                    owner,
                    PublicationEnd::Status,
                    Err(ListingError::Plan(error)),
                );
            }
            Err(error) => return Err(ListingError::Plan(error)),
        };
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(size)
            .map_err(|_| ListingError::Allocation)?;
        bytes.resize(size, 0);
        let mut assembly = FileAssembly::new(status, &mut bytes)?;
        // In this profile the status mask never decides Read. Only
        // the caller's own successful fetches can supply these bytes.
        while let Some(plan) = assembly.next_fetch()? {
            let (result, _) = self.data(owner, plan, &planning)?;
            let fetched = assembly.push(&result.bytes)?;
            check_extent(status, fetched)?;
        }
        assembly.finish()?;
        self.publish_answer(owner, PublicationEnd::Data, Ok(bytes))
    }

    /// Publishes read answers that do not carry a listing grant.
    fn publish_answer<T>(
        &self,
        owner: &mut Owner<'_, impl Datagram>,
        end: PublicationEnd,
        answer: Result<T, ListingError>,
    ) -> Result<T, ListingError> {
        owner
            .publish_with(
                &self.tickets,
                self.request.cancel.as_ref(),
                end,
                |_, _, _, _| true,
                answer,
            )
            .map_err(ListingError::Publish)?
    }

    fn resolve(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        path: &[&[u8]],
    ) -> Result<FileId, ListingError> {
        let mut fid = self.location.root;
        for component in path {
            let (directory, _, _) = self.directory(owner, fid, Operation::Lookup, false)?;
            let Some(entry) = directory.lookup(component)? else {
                return self.publish_answer(
                    owner,
                    PublicationEnd::Data,
                    Err(ListingError::NameAbsent),
                );
            };
            fid = entry.id;
        }
        Ok(fid)
    }

    fn status(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        fid: FileId,
    ) -> Result<(StatusReply, Ticket), ListingError> {
        self.reserve_ticket()?;
        let call = FetchStatus::new(fid)?;
        let (result, _) = owner.listing_call(
            self.request,
            self.connection,
            Procedure::FetchStatus,
            &call.encode()?,
            (
                FetchStatus::REQUEST_CAP as usize,
                FetchStatus::REPLY_CAP as usize,
            ),
            None,
        )?;
        let ticket = result
            .ticket
            .ok_or(ListingError::Stale(Procedure::FetchStatus))?;
        self.tickets.push(ticket.clone());
        let status = call.decode(&result.reply.bytes)?;
        if let Err(error) = self.check_directory_version(status) {
            return self.publish_answer(owner, PublicationEnd::Status, Err(error));
        }
        Ok((status, ticket))
    }

    fn data<'a>(
        &mut self,
        owner: &mut Owner<'a, impl Datagram>,
        plan: FetchPlan,
        planning: &Ticket,
    ) -> Result<(ironafs_rx::Reply, Connection<'a>), ListingError> {
        self.reserve_ticket()?;
        let (result, link) = owner.listing_call(
            self.request,
            self.connection,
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
            Some(planning),
        )?;
        self.tickets.push(
            result
                .ticket
                .ok_or(ListingError::Stale(Procedure::FetchData64))?,
        );
        Ok((result.reply, link))
    }

    fn reserve_ticket(&mut self) -> Result<(), ListingError> {
        if self.tickets.len() == MAX_FILESERVER_TICKETS {
            return Err(ListingError::CallLimit);
        }
        self.tickets
            .try_reserve_exact(1)
            .map_err(|_| ListingError::Allocation)
    }

    /// Checks the directory's own authority before exposing a name to lookup or listing.
    fn directory<'a>(
        &mut self,
        owner: &mut Owner<'a, impl Datagram>,
        fid: FileId,
        operation: Operation,
        legacy_root: bool,
    ) -> Result<(Directory, ListingGrant<'a>, StatusReply), ListingError> {
        let (status, planning) = self.status(owner, fid)?;
        let answer = match status.status.kind() {
            ObjectKind::Directory => (status.status.grants().decision(operation)
                == Decision::Denied)
                .then_some(ListingError::Denied(Procedure::FetchStatus)),
            _ if legacy_root => Some(
                Error {
                    procedure: Procedure::FetchStatus,
                    kind: ErrorKind::FetchObjectMismatch,
                    field: "kind",
                }
                .into(),
            ),
            ObjectKind::Link => Some(ListingError::LinkOrMount),
            ObjectKind::File => Some(ListingError::DirectoryExpected),
        };
        if let Some(answer) = answer {
            return self.publish_answer(owner, PublicationEnd::Status, Err(answer));
        }

        let plan = match FetchPlan::from_status(status, 0) {
            Ok(plan) => plan,
            Err(error) if error.kind == ErrorKind::BadLength => {
                return self.publish_answer(
                    owner,
                    PublicationEnd::Status,
                    Err(ListingError::Plan(error)),
                );
            }
            Err(error) => return Err(ListingError::Plan(error)),
        };
        let (result, link) = self.data(owner, plan, &planning)?;
        let fetched = plan.decode(&result.bytes)?;
        let fetched_status = fetched.status_reply();
        // The root-only listing accepts one whole snapshot at the reply's
        // version (VL/FS 5.4, point 9). Path reads bind it to planning.
        if !legacy_root {
            check_extent(status, fetched_status)?;
        }
        let rights = fetched_status.status.grants();
        let answer = match rights.decision(operation) {
            Decision::Denied => Some(ListingError::Denied(Procedure::FetchData64)),
            Decision::Undecided => Some(ListingError::Undecided),
            Decision::Granted => None,
        };
        if let Some(answer) = answer {
            return self.publish_answer(owner, PublicationEnd::Data, Err(answer));
        }
        let grant = ListingGrant {
            context: link.context,
            local: (result.via.family, result.via.local_generation),
            peer: link.wire.peer,
            fid: fetched_status.fid,
            location: self.location,
            version: fetched.data_version(),
            rights,
            expiry: planning.deadline,
        };
        let directory = Directory::decode(fetched.data(), fid, fid == self.location.root)?;
        if !legacy_root
            && let Some((length, version)) = fetched_status.status.extent()
            && !self
                .directory_versions
                .iter()
                .any(|&(seen, _, _)| seen == fid)
        {
            self.directory_versions
                .try_reserve_exact(1)
                .map_err(|_| ListingError::Allocation)?;
            self.directory_versions.push((fid, length, version));
        }
        Ok((directory, grant, fetched_status))
    }

    /// A later status must agree with the checked directory from the first visit.
    fn check_directory_version(&self, reply: StatusReply) -> Result<(), ListingError> {
        if let Some(&(_, earlier_length, earlier_version)) = self
            .directory_versions
            .iter()
            .find(|&&(fid, _, _)| fid == reply.fid)
            && (reply.status.kind() != ObjectKind::Directory
                || reply.status.extent() != Some((earlier_length, earlier_version)))
        {
            return Err(Error {
                procedure: Procedure::FetchStatus,
                kind: ErrorKind::FetchObjectMismatch,
                field: "directory extent",
            }
            .into());
        }
        Ok(())
    }
}

fn check_extent(planned: StatusReply, fetched: StatusReply) -> Result<(), ListingError> {
    if planned.fid == fetched.fid && planned.status.extent() == fetched.status.extent() {
        return Ok(());
    }
    Err(Error {
        procedure: Procedure::FetchData64,
        kind: ErrorKind::FetchObjectMismatch,
        field: "planning extent",
    }
    .into())
}

fn check_path(path: &[&[u8]]) -> Result<(), ListingError> {
    if path.len() > MAX_PATH_COMPONENTS {
        return Err(ListingError::PathTooDeep);
    }
    for &component in path {
        match component {
            b"" => return Err(ListingError::EmptyComponent),
            b"." => return Err(ListingError::DotComponent),
            b".." => return Err(ListingError::DotDotComponent),
            _ if component.contains(&0) => return Err(ListingError::NulInComponent),
            _ if component.contains(&b'/') => return Err(ListingError::SlashInComponent),
            _ => {}
        }
    }
    Ok(())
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
