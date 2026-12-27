// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Anonymous reads inside one read/write volume through the direct connection owner.

use core::{fmt, net::Ipv4Addr};

use ironafs_proto::{
    DataVersion, Decision, Error, ErrorKind, FileId, ObjectKind, Operation, OperationGrants,
    Procedure, ServerUuid, Uniquifier, Vnode, VolumeId,
    directory::Directory,
    fs::{self, FetchPlan, FetchStatus, FileAssembly, Status, StatusReply},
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
const MAX_READ_RANGE: u64 = 1_048_576;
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

#[derive(Clone, Copy)]
enum FileRead {
    Whole { limit: u64 },
    Range { offset: u64, length: u64 },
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

/// A fresh result and the location that selected the fileserver called.
#[derive(Debug)]
pub struct Located<T> {
    /// The read/write volume identifier from this request's location entry.
    pub volume: VolumeId,
    /// The identity of the called site as supplied by the location service.
    pub server: ServerUuid,
    /// The result accepted for this request.
    pub value: T,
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
    operation: Operation,
    expiry: Deadline,
}

impl ListingGrant<'_> {
    /// Checks the private grant after the owner's ticket and deadline fences.
    fn publish<T>(
        &self,
        owner: &mut Owner<'_, impl Datagram>,
        read: &VolumeRead<'_>,
        status: StatusReply,
        end: PublicationEnd,
        value: T,
    ) -> Result<T, ListingError> {
        owner
            .publish_with(
                &read.tickets,
                read.request.cancel.as_ref(),
                end,
                |_, context, local, link| {
                    Some(self.context) == context
                        && self.local == local
                        && self.peer == link.wire.peer
                        && self.fid == status.fid
                        && self.location == read.location
                        && status
                            .status
                            .extent()
                            .is_some_and(|(_, version)| self.version == version)
                        && self.rights.decision(self.operation) == Decision::Granted
                        && self.expiry == read.request.deadline
                },
                value,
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
        self.list_path(request, &[], true)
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
        self.list_path(request, path, false)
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
        check_path(path)?;
        self.with_volume(request, None, |owner, read| {
            let fid = read.resolve(owner, path)?;
            read.file(owner, fid, FileRead::Whole { limit })
        })
        .map(|located| located.value.0)
        .map_err(ListingError::without_abort_evidence)
    }

    /// Gets the status of an object in this request's read/write volume.
    ///
    /// # Errors
    ///
    /// Refuses an invalid file id, a volume mismatch, failed or invalid replies
    /// or a failed fence.
    ///
    /// # Cancellation safety
    ///
    /// Uses the publication and connection cleanup of [`Self::list_root`].
    pub fn status_by_id(
        &mut self,
        request: &ListingRequest<'_>,
        fid: FileId,
    ) -> Result<Located<(FileId, Status)>, ListingError> {
        FetchStatus::new(fid)?;
        self.with_volume(request, Some(fid.volume), |owner, read| {
            let (status, _) = read.status(owner, fid)?;
            read.publish_answer(
                owner,
                PublicationEnd::Status,
                Ok((status.fid, status.status)),
            )
        })
    }

    /// Lists a directory in record order with the status from its data reply.
    ///
    /// # Errors
    ///
    /// Refuses an invalid file id, a volume mismatch, a changed or invalid
    /// directory, missing listing authority, a failed call or a failed fence.
    ///
    /// # Cancellation safety
    ///
    /// Uses the publication and connection cleanup of [`Self::list_root`].
    pub fn list_by_id(
        &mut self,
        request: &ListingRequest<'_>,
        fid: FileId,
    ) -> Result<Located<(Directory, Status)>, ListingError> {
        FetchStatus::new(fid)?;
        self.with_volume(request, Some(fid.volume), |owner, read| {
            read.list(owner, fid, false, |directory, status| {
                Ok((directory, status.status))
            })
        })
    }

    /// Looks up one raw name in a directory, returning the child's status and id.
    ///
    /// The checked directory's absence of the name returns `None`.
    ///
    /// # Errors
    ///
    /// Refuses an invalid name component or parent id, a volume mismatch, a
    /// link or mount point, a failed or invalid reply, missing lookup
    /// authority or a failed fence.
    ///
    /// # Cancellation safety
    ///
    /// Uses the publication and connection cleanup of [`Self::list_root`].
    pub fn lookup_by_id(
        &mut self,
        request: &ListingRequest<'_>,
        parent: FileId,
        name: &[u8],
    ) -> Result<Located<Option<(FileId, Status)>>, ListingError> {
        check_path(&[name])?;
        FetchStatus::new(parent)?;
        self.with_volume(request, Some(parent.volume), |owner, read| {
            let (child, grant, directory_status) = read.lookup_entry(owner, parent, name)?;
            let (end, answer) = if let Some(child) = child {
                let (status, _) = read.status(owner, child)?;
                let answer = if status.status.kind() == ObjectKind::Link {
                    Err(ListingError::LinkOrMount)
                } else {
                    Ok(Some((status.fid, status.status)))
                };
                (PublicationEnd::Status, answer)
            } else {
                (PublicationEnd::Data, Ok(None))
            };
            grant.publish(owner, read, directory_status, end, answer)?
        })
    }

    /// Reads at most 1 MiB of one regular file with its planning status.
    ///
    /// The bytes are clipped at EOF. An empty result still needs a data reply.
    /// The later-first-chunk case is limited to lab test servers under
    /// the file-service read specification, Q3.
    ///
    /// # Errors
    ///
    /// Refuses an oversized range, an invalid file id, a volume mismatch, an
    /// unsupported or changed object, a failed call or a failed fence.
    ///
    /// # Cancellation safety
    ///
    /// Uses the publication and connection cleanup of [`Self::list_root`].
    ///
    /// ```
    /// use ironafs_client::{Datagram, ListingError, ListingRequest, Located, Owner};
    /// use ironafs_proto::{FileId, fs::Status};
    ///
    /// fn header(
    ///     owner: &mut Owner<'_, impl Datagram>,
    ///     request: &ListingRequest<'_>,
    ///     file: FileId,
    /// ) -> Result<Located<(Vec<u8>, Status)>, ListingError> {
    ///     owner.read_range_by_id(request, file, 0, 512)
    /// }
    /// ```
    pub fn read_range_by_id(
        &mut self,
        request: &ListingRequest<'_>,
        fid: FileId,
        offset: u64,
        length: u64,
    ) -> Result<Located<(Vec<u8>, Status)>, ListingError> {
        if length > MAX_READ_RANGE {
            return Err(ListingError::Plan(Error {
                procedure: Procedure::FetchData64,
                kind: ErrorKind::RangeNotSupported,
                field: "range length",
            }));
        }
        FetchStatus::new(fid)?;
        self.with_volume(request, Some(fid.volume), |owner, read| {
            read.file(owner, fid, FileRead::Range { offset, length })
        })
    }

    fn list_path(
        &mut self,
        request: &ListingRequest<'_>,
        path: &[&[u8]],
        legacy_root: bool,
    ) -> Result<Vec<Vec<u8>>, ListingError> {
        check_path(path)?;
        self.with_volume(request, None, |owner, read| {
            let fid = read.resolve(owner, path)?;
            read.list(owner, fid, legacy_root, |directory, _| {
                listing_names(&directory)
            })
        })
        .map(|located| located.value)
        .map_err(ListingError::without_abort_evidence)
    }

    fn with_volume<T>(
        &mut self,
        request: &ListingRequest<'_>,
        required_volume: Option<VolumeId>,
        read: impl FnOnce(&mut Self, &mut VolumeRead<'_>) -> Result<T, ListingError>,
    ) -> Result<Located<T>, ListingError> {
        let lookup = Lookup::new(request.volume, request.volume, vl::Version::ReadWrite)?;
        let location = self.with_listing_connection(
            Procedure::GetEntryByName,
            request.location,
            |owner, connection| owner.locate_root(request, lookup, connection, required_volume),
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
        .map(|value| Located {
            volume: location.root.volume,
            server: location.site.server,
            value,
        })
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
        required_volume: Option<VolumeId>,
    ) -> Result<Location, ListingError> {
        let (entry, _) = self.listing_call(
            request,
            connection,
            Procedure::GetEntryByName,
            &lookup.encode()?,
            (Lookup::REQUEST_CAP as usize, Lookup::REPLY_CAP as usize),
            None,
        )?;
        let located = lookup.decode(&entry.reply.bytes, &mut LookupDiagnostics::default())?;
        // The ids stand even when no site can be used. A zero names no volume.
        if required_volume
            .is_some_and(|volume| located.read_write_id.0 != 0 && volume != located.read_write_id)
        {
            return Err(ListingError::VolumeMismatch);
        }
        let entry = located.entry?;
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
    fn list<T>(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        fid: FileId,
        legacy_root: bool,
        prepare: impl FnOnce(Directory, StatusReply) -> Result<T, ListingError>,
    ) -> Result<T, ListingError> {
        let (directory, grant, status) =
            self.directory(owner, fid, Operation::ReadDirectory, legacy_root)?;
        let result = prepare(directory, status)?;
        grant.publish(owner, self, status, PublicationEnd::Data, result)
    }

    fn file(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        fid: FileId,
        read: FileRead,
    ) -> Result<(Vec<u8>, Status), ListingError> {
        let (status, planning) = self.status(owner, fid)?;
        let answer = match status.status.kind() {
            ObjectKind::Link => Some(ListingError::LinkOrMount),
            ObjectKind::Directory => Some(ListingError::FileExpected),
            ObjectKind::File
                if matches!(read, FileRead::Whole { limit }
                    if status.status.extent().is_some_and(|(length, _)| length > limit)) =>
            {
                Some(ListingError::FileTooLarge)
            }
            ObjectKind::File => None,
        };
        if let Some(answer) = answer {
            return self.publish_answer(owner, PublicationEnd::Status, Err(answer));
        }
        let size = match match read {
            FileRead::Whole { .. } => FileAssembly::buffer_len(status),
            FileRead::Range { offset, length } => {
                FileAssembly::range_buffer_len(status, offset, length)
            }
        } {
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
        let mut assembly = match read {
            FileRead::Whole { .. } => FileAssembly::new(status, &mut bytes),
            FileRead::Range { offset, length } => {
                FileAssembly::new_range(status, offset, length, &mut bytes)
            }
        }?;
        // In this profile the status mask never decides Read. Only
        // the caller's own successful fetches can supply these bytes.
        while let Some(plan) = assembly.next_fetch()? {
            let (result, _) = self.data(owner, plan, &planning)?;
            let fetched = assembly.push(&result.bytes)?;
            if matches!(read, FileRead::Whole { .. }) {
                check_extent(status, fetched)?;
            }
        }
        assembly.finish()?;
        self.publish_answer(owner, PublicationEnd::Data, Ok((bytes, status.status)))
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
            let (entry, grant, status) = self.lookup_entry(owner, fid, component)?;
            let Some(child) = entry else {
                return grant.publish(
                    owner,
                    self,
                    status,
                    PublicationEnd::Data,
                    Err(ListingError::NameAbsent),
                )?;
            };
            fid = child;
        }
        Ok(fid)
    }

    fn lookup_entry<'a>(
        &mut self,
        owner: &mut Owner<'a, impl Datagram>,
        fid: FileId,
        name: &[u8],
    ) -> Result<(Option<FileId>, ListingGrant<'a>, StatusReply), ListingError> {
        let (directory, grant, status) = self.directory(owner, fid, Operation::Lookup, false)?;
        Ok((directory.lookup(name)?.map(|entry| entry.id), grant, status))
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
        if status.fid != fid {
            return Err(Error {
                procedure: Procedure::FetchStatus,
                kind: ErrorKind::FetchObjectMismatch,
                field: "file id",
            }
            .into());
        }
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
            operation,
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
