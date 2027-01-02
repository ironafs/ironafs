// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Anonymous file and directory reads through the direct connection owner.

use core::{fmt, net::Ipv4Addr, time::Duration};
use std::sync::Arc;

use ironafs_proto::{
    DataVersion, Decision, Error, ErrorKind, FileId, ObjectKind, Operation, Procedure, ServerUuid,
    Uniquifier, Vnode, VolumeId,
    directory::Directory,
    fs::{self, FetchPlan, FetchStatus, FileAssembly, LinkKind, Status, StatusRecord, StatusReply},
    vl::{self, GetAddrs, Lookup, LookupDiagnostics, Site},
};
use ironafs_rx::{ConnId, NotSentCause, NullClass, Peer, ServiceId, machine::Local};
use ironafs_time::{Deadline, Stamp, WatchRef};
use ironafs_vfs::{LinkTarget, MAX_LINK_TARGET_BYTES};

use super::calls::{ListingFence, ListingReply, PublicationEnd, check_time};
use super::{Call, CallError, Connection, OpenRefusal, Owner, PublishError, Server, Ticket};
use crate::Datagram;
use crate::mount_tables::chains::VolumeSlot;

pub(super) mod crossing;
mod error;
mod route_evidence;
pub(super) use route_evidence::RouteIdentity;
use route_evidence::RouteSnapshotError;
#[cfg(test)]
mod tests;

pub use error::ListingError;
#[cfg(test)]
pub(crate) use tests::prepared;
#[cfg(test)]
pub(crate) use tests::{DirectoryEvent, during_directory_decodes};

const MAX_VOLUME_ID: u32 = i32::MAX as u32;
const MAX_PATH_COMPONENTS: usize = 32;
const MAX_READ_RANGE: u64 = 1_048_576;
// Each ancestor uses status and data. The final status can plan sixteen
// chunks (VL/FS Q1, row 7). Each status can also retry once inside the owner.
const MAX_LOCATION_TICKETS: usize = 2;
const MAX_TICKETS: usize = MAX_LOCATION_TICKETS + 2 * MAX_PATH_COMPONENTS + 1 + 16;

pub(crate) struct VolumeRead<'r> {
    request: &'r ListingRequest<'r>,
    mode: ReadMode,
    location: Location,
    connection: ConnId,
    tickets: Vec<Ticket>,
    directory_versions: Vec<(FileId, u64, DataVersion)>,
    publication: Option<ReadPublication>,
    crossing: Option<crossing::Ledger>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReadMode {
    Standalone,
    Mount,
    Startup(VolumeSlot),
}

#[derive(Clone, Copy)]
pub(crate) enum FileRead {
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

/// Incarnation evidence from a wholly decoded, name-matched location entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocationEvidence {
    /// The read/write volume ID, if present.
    pub read_write_id: Option<VolumeId>,
    /// The recorded read-only ID, when usable as evidence.
    pub read_only_id: Option<VolumeId>,
    /// The server identity from a qualified read/write layout.
    pub server: Option<ServerUuid>,
}

/// A failed by-ID read, with incarnation evidence when an entry was accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocatedError {
    /// The read's failure.
    pub error: ListingError,
    /// Values the caller may compare before applying the failure.
    pub evidence: Option<LocationEvidence>,
}

impl From<ListingError> for LocatedError {
    fn from(error: ListingError) -> Self {
        Self {
            error,
            evidence: None,
        }
    }
}

impl From<Error> for LocatedError {
    fn from(error: Error) -> Self {
        ListingError::from(error).into()
    }
}

impl fmt::Display for LocatedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.error.fmt(f)
    }
}

impl std::error::Error for LocatedError {}

/// A fresh result and the location that selected the fileserver called.
#[derive(Debug)]
pub struct Located<T> {
    /// The read/write volume identifier from this request's location entry.
    pub volume: VolumeId,
    /// The recorded read-only ID, when usable as evidence.
    pub read_only_id: Option<VolumeId>,
    /// The identity of the called site as supplied by the location service.
    pub server: ServerUuid,
    /// The result from this request.
    pub value: T,
}

/// A reply body or object-dependent refusal that still needs its final check.
#[must_use]
#[derive(Debug)]
pub struct UncheckedRead<T> {
    answer: Result<Located<T>, LocatedError>,
    check: ReadCheck,
}

impl<T> UncheckedRead<T> {
    /// Gives the caller the answer to encode and the check to hold beside it.
    ///
    /// Compare the location evidence with any required handle incarnation.
    /// Pass the check to [`Owner::check_read`] before writing the encoded
    /// answer, including an object-dependent refusal. If replaced with a
    /// driver error, drop the check and use [`Owner::claim_deadline`].
    pub fn into_unchecked_parts(self) -> (Result<Located<T>, LocatedError>, ReadCheck) {
        (self.answer, self.check)
    }
}

/// The owned authority for one unchecked answer.
///
/// The caller holds this with the encoded answer and consumes it using
/// [`Owner::check_read`] immediately before submission on the same owner.
/// Starting another operation or claiming the deadline for a replacement
/// error invalidates the check. Closing leaves it subject to the live fence.
///
/// ```compile_fail
/// use ironafs_client::{Datagram, Owner, ReadCheck};
///
/// fn reuse(owner: &mut Owner<'_, impl Datagram>, check: ReadCheck) {
///     let _ = owner.check_read(check);
///     let _ = owner.check_read(check);
/// }
/// ```
#[must_use]
pub struct ReadCheck {
    owner: Arc<()>,
    sequence: u64,
    tickets: Vec<Ticket>,
    cancel: WatchRef,
    evidence: LocationEvidence,
    location: Location,
    publication: ReadPublication,
}

impl ReadCheck {
    pub(crate) fn kind_tickets(&self) -> &[Ticket] {
        &self.tickets
    }
}

impl fmt::Debug for ReadCheck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReadCheck").finish_non_exhaustive()
    }
}

struct ReadPublication {
    end: PublicationEnd,
    authority: Option<(ListingGrant, (FileId, Status), Decision)>,
    access: Option<AccessStatus>,
}

struct AccessStatus {
    ticket: Ticket,
    record: StatusRecord,
    operation: crossing::CrossingOperation,
    verdict: Result<(), ListingError>,
}

impl AccessStatus {
    fn matches(&self, check: &ReadCheck) -> bool {
        check
            .tickets
            .last()
            .is_some_and(|ticket| self.ticket.binds(ticket))
            && self.verdict == access_status_decision(self.operation, self.record).map(|_| ())
    }
}

fn access_status_decision(
    operation: crossing::CrossingOperation,
    record: StatusRecord,
) -> Result<StatusReply, ListingError> {
    require_extent(record)?;
    let status = known_status(record, false)?;
    operation.status_decision(status, false)?;
    Ok(status)
}

/// Location qualified for this request and used as its local incarnation.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Location {
    root: FileId,
    flags: u32,
    site: Site,
    address: Ipv4Addr,
}

fn volume_root(volume: VolumeId) -> FileId {
    FileId {
        volume,
        vnode: Vnode(1),
        uniquifier: Uniquifier(1),
    }
}

struct ListingGrant {
    permit: u64,
    local: Local,
    peer: Peer,
    fid: FileId,
    location: Location,
    status: Status,
    operation: Operation,
    expiry: Deadline,
}

impl ListingGrant {
    fn new(
        link: Connection<'_>,
        location: Location,
        status: StatusReply,
        operation: Operation,
        expiry: Deadline,
    ) -> Self {
        Self {
            permit: link.wire.permit,
            local: link.wire.local,
            peer: link.wire.peer,
            fid: status.fid,
            location,
            status: status.status,
            operation,
            expiry,
        }
    }

    /// The live link's permit also binds its credential context and generation.
    fn matches(
        &self,
        check: &ReadCheck,
        (fid, status): (FileId, Status),
        decision: Decision,
        local: Local,
        link: Connection<'_>,
    ) -> bool {
        self.permit == link.wire.permit
            && self.local == local
            && self.peer == link.wire.peer
            && self.fid == fid
            && self.location == check.location
            && self.status == status
            && status.grants().decision(self.operation) == decision
            && check
                .tickets
                .last()
                .is_some_and(|ticket| self.expiry == ticket.deadline)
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
    /// The owner retains usable connections. The caller closes the owner
    /// when the bounded run ends.
    ///
    /// # Cancellation safety
    ///
    /// Cancellation observed before publication prevents delivery. No
    /// request data or tickets are retained.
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
    /// Uses the publication and request cleanup of [`Self::list_root`].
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
    /// Uses the publication and request cleanup of [`Self::list_root`].
    pub fn read_file(
        &mut self,
        request: &ListingRequest<'_>,
        path: &[&[u8]],
        limit: u64,
    ) -> Result<Vec<u8>, ListingError> {
        self.pending_read = None;
        check_path(path)?;
        let answer = self.with_volume(request, None, |owner, read| {
            let fid = read.resolve(owner, path)?;
            read.file(owner, fid, FileRead::Whole { limit })
        });
        self.finish_read(answer)
            .map(|located| located.value.0)
            .map_err(|failure| failure.error.without_abort_evidence())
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
    /// Uses the publication and request cleanup of [`Self::list_root`].
    pub fn status_by_id(
        &mut self,
        request: &ListingRequest<'_>,
        fid: FileId,
    ) -> Result<Located<(FileId, Status)>, LocatedError> {
        let answer = self.prepare_status_by_id(request, fid);
        self.finish_read(answer)
    }

    /// Prepares this request's object status.
    ///
    /// Encode the held answer, then consume its check on this owner with
    /// [`Self::check_read`] immediately before writing it.
    ///
    /// # Errors
    ///
    /// Returns input, location or fetch failures directly. The caller must
    /// use [`Self::claim_deadline`] before submitting those failures.
    /// Object-dependent refusals are held with the check.
    ///
    /// # Cancellation safety
    ///
    /// Cancellation observed before the final check prevents answer delivery.
    pub fn prepare_status_by_id(
        &mut self,
        request: &ListingRequest<'_>,
        fid: FileId,
    ) -> Result<UncheckedRead<(FileId, Status)>, LocatedError> {
        self.pending_read = None;
        FetchStatus::new(fid)?;
        self.with_volume(request, Some(fid.volume), |owner, read| {
            let (status, _, _) = read.status(owner, fid)?;
            read.hold_answer(
                PublicationEnd::Status,
                None,
                Ok((status.fid, status.status)),
            )
        })
    }

    pub(crate) fn prepare_mount_status(
        &mut self,
        request: &ListingRequest<'_>,
        fid: Option<FileId>,
        operation: crossing::CrossingOperation,
        compare: impl FnOnce(LocationEvidence) -> Result<(), ListingError>,
    ) -> Result<UncheckedRead<(FileId, Status)>, LocatedError> {
        self.pending_read = None;
        if let Some(fid) = fid {
            FetchStatus::new(fid)?;
        }
        self.with_volume_check(
            request,
            fid.map(|id| id.volume),
            true,
            compare,
            |owner, read| read.mount_status(owner, fid.unwrap_or(read.location.root), operation),
        )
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
    /// Uses the publication and request cleanup of [`Self::list_root`].
    pub fn list_by_id(
        &mut self,
        request: &ListingRequest<'_>,
        fid: FileId,
    ) -> Result<Located<(Directory, Status)>, LocatedError> {
        let answer = self.prepare_list_by_id(request, fid);
        self.finish_read(answer)
    }

    /// Prepares a directory in record order and its data status.
    ///
    /// Encode the held answer, then consume its check on this owner with
    /// [`Self::check_read`] immediately before writing it.
    ///
    /// # Errors
    ///
    /// Returns input, location or fetch failures directly. The caller must
    /// use [`Self::claim_deadline`] before submitting those failures.
    /// Object-dependent refusals are held with the check.
    ///
    /// # Cancellation safety
    ///
    /// Cancellation observed before the final check prevents answer delivery.
    pub fn prepare_list_by_id(
        &mut self,
        request: &ListingRequest<'_>,
        fid: FileId,
    ) -> Result<UncheckedRead<(Directory, Status)>, LocatedError> {
        self.prepare_list_with_location(request, fid, false, |_| Ok(()))
    }

    pub(crate) fn prepare_list_with_location(
        &mut self,
        request: &ListingRequest<'_>,
        fid: FileId,
        mount: bool,
        compare: impl FnOnce(LocationEvidence) -> Result<(), ListingError>,
    ) -> Result<UncheckedRead<(Directory, Status)>, LocatedError> {
        self.pending_read = None;
        FetchStatus::new(fid)?;
        self.with_volume_check(request, Some(fid.volume), mount, compare, |owner, read| {
            read.mount_directory(owner, fid)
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
    /// Uses the publication and request cleanup of [`Self::list_root`].
    pub fn lookup_by_id(
        &mut self,
        request: &ListingRequest<'_>,
        parent: FileId,
        name: &[u8],
    ) -> Result<Located<Option<(FileId, Status)>>, LocatedError> {
        let answer = self.prepare_lookup_by_id(request, parent, name);
        self.finish_read(answer)
    }

    /// Prepares a child lookup, including a checked directory's absence of the name.
    ///
    /// Encode the held answer, then consume its check on this owner with
    /// [`Self::check_read`] immediately before writing it.
    ///
    /// # Errors
    ///
    /// Returns input, location or fetch failures directly. The caller must
    /// use [`Self::claim_deadline`] before submitting those failures.
    /// Object-dependent refusals are held with the check.
    ///
    /// # Cancellation safety
    ///
    /// Cancellation observed before the final check prevents answer delivery.
    pub fn prepare_lookup_by_id(
        &mut self,
        request: &ListingRequest<'_>,
        parent: FileId,
        name: &[u8],
    ) -> Result<UncheckedRead<Option<(FileId, Status)>>, LocatedError> {
        self.prepare_lookup(request, parent, name, false)
    }

    pub(crate) fn prepare_lookup(
        &mut self,
        request: &ListingRequest<'_>,
        parent: FileId,
        name: &[u8],
        mount: bool,
    ) -> Result<UncheckedRead<Option<(FileId, Status)>>, LocatedError> {
        self.pending_read = None;
        check_path(&[name])?;
        FetchStatus::new(parent)?;
        self.with_volume_check(
            request,
            Some(parent.volume),
            mount,
            |_| Ok(()),
            |owner, read| {
                let (child, grant, directory_status) = read.lookup_entry(owner, parent, name)?;
                let (end, answer) = if let Some(child) = child {
                    let (record, _, _) = read.status_record(owner, child)?;
                    let answer = match record {
                        StatusRecord::Known(status)
                            if !mount && status.status.kind() == ObjectKind::Link =>
                        {
                            Err(ListingError::LinkOrMount)
                        }
                        StatusRecord::Known(status) => Ok(Some((status.fid, status.status))),
                        StatusRecord::UnknownKind { refusal, .. } => {
                            Err(ListingError::from(refusal))
                        }
                    };
                    (PublicationEnd::Status, answer)
                } else {
                    (PublicationEnd::Data, Ok(None))
                };
                read.hold_answer(
                    end,
                    Some((
                        grant,
                        (directory_status.fid, directory_status.status),
                        Decision::Granted,
                    )),
                    answer,
                )
            },
        )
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
    /// Uses the publication and request cleanup of [`Self::list_root`].
    ///
    /// ```
    /// use ironafs_client::{Datagram, LocatedError, ListingRequest, Located, Owner};
    /// use ironafs_proto::{FileId, fs::Status};
    ///
    /// fn header(
    ///     owner: &mut Owner<'_, impl Datagram>,
    ///     request: &ListingRequest<'_>,
    ///     file: FileId,
    /// ) -> Result<Located<(Vec<u8>, Status)>, LocatedError> {
    ///     owner.read_range_by_id(request, file, 0, 512)
    /// }
    /// ```
    pub fn read_range_by_id(
        &mut self,
        request: &ListingRequest<'_>,
        fid: FileId,
        offset: u64,
        length: u64,
    ) -> Result<Located<(Vec<u8>, Status)>, LocatedError> {
        let answer = self.prepare_read_range_by_id(request, fid, offset, length);
        self.finish_read(answer)
    }

    /// Prepares up to 1 MiB of a regular file with its planning status.
    ///
    /// Encode the held answer, then consume its check on this owner with
    /// [`Self::check_read`] immediately before writing it.
    ///
    /// # Errors
    ///
    /// Returns input, location or fetch failures directly. The caller must
    /// use [`Self::claim_deadline`] before submitting those failures.
    /// Object-dependent refusals are held with the check.
    ///
    /// # Cancellation safety
    ///
    /// Cancellation observed before the final check prevents answer delivery.
    pub fn prepare_read_range_by_id(
        &mut self,
        request: &ListingRequest<'_>,
        fid: FileId,
        offset: u64,
        length: u64,
    ) -> Result<UncheckedRead<(Vec<u8>, Status)>, LocatedError> {
        self.prepare_range_with_location(request, fid, (offset, length), false, |_| Ok(()))
    }

    pub(crate) fn prepare_range_with_location(
        &mut self,
        request: &ListingRequest<'_>,
        fid: FileId,
        (offset, length): (u64, u64),
        mount: bool,
        compare: impl FnOnce(LocationEvidence) -> Result<(), ListingError>,
    ) -> Result<UncheckedRead<(Vec<u8>, Status)>, LocatedError> {
        self.pending_read = None;
        crossing::check_range(length)?;
        FetchStatus::new(fid)?;
        self.with_volume_check(request, Some(fid.volume), mount, compare, |owner, read| {
            read.file(owner, fid, FileRead::Range { offset, length })
        })
    }

    /// Prepares a mount link answer under the caller's own status and data tickets.
    pub(crate) fn prepare_mount_link(
        &mut self,
        request: &ListingRequest<'_>,
        fid: FileId,
    ) -> Result<UncheckedRead<LinkTarget>, LocatedError> {
        self.pending_read = None;
        FetchStatus::new(fid)?;
        self.with_volume_check(
            request,
            Some(fid.volume),
            true,
            |_| Ok(()),
            |owner, read| read.link(owner, fid),
        )
    }

    /// Applies the publication fence to a held answer.
    ///
    /// The caller must submit the answer immediately after success, within
    /// the same serial step and without reading another request or packet.
    /// This consumes the check, including on failure.
    ///
    /// # Errors
    ///
    /// Refuses a check from a different owner or from a superseded request,
    /// or one whose time, tickets, policy or authority no longer permit it.
    /// The caller uses the error to replace the held answer.
    pub fn check_read(&mut self, check: ReadCheck) -> Result<(), LocatedError> {
        self.check_read_at(check, None)
    }

    pub(crate) fn check_read_at(
        &mut self,
        check: ReadCheck,
        deadline: Option<Deadline>,
    ) -> Result<(), LocatedError> {
        self.used = true;
        let failure = |error| LocatedError {
            error: ListingError::Publish(error),
            evidence: Some(check.evidence),
        };
        if !Arc::ptr_eq(&self.identity, &check.owner) || self.pending_read != Some(check.sequence) {
            return Err(failure(PublishError::Stale));
        }
        self.pending_read = None;
        let verdict = self
            .publish_with(
                &check.tickets,
                check.cancel.as_ref(),
                check.publication.end,
                (Some(check.location.root.volume), deadline),
                |_, _, local, link| {
                    check
                        .publication
                        .authority
                        .as_ref()
                        .is_none_or(|(grant, status, decision)| {
                            grant.matches(&check, *status, *decision, local, link)
                        })
                        && check
                            .publication
                            .access
                            .as_ref()
                            .is_none_or(|access| access.matches(&check))
                },
                (),
            )
            .map_err(failure);
        drop(check);
        verdict
    }

    /// Claims the request's deadline for a held error using a fresh sample.
    ///
    /// The caller supplies the original deadline and, on success, immediately
    /// submits the error in the same serial step. This claim uses only time.
    ///
    /// # Errors
    ///
    /// Refuses a failed or doubtful clock sample or a deadline that has passed.
    pub fn claim_deadline(&mut self, deadline: Deadline) -> Result<(), PublishError> {
        self.claim_sample(deadline).map(|_| ())
    }

    fn claim_sample(&mut self, deadline: Deadline) -> Result<Stamp, PublishError> {
        self.used = true;
        self.pending_read = None;
        let now = self.sample().map_err(PublishError::Refused)?;
        check_time(deadline, now, Duration::ZERO).map_err(PublishError::Refused)?;
        Ok(now)
    }

    fn finish_read<T>(
        &mut self,
        read: Result<UncheckedRead<T>, LocatedError>,
    ) -> Result<Located<T>, LocatedError> {
        let (answer, check) = read?.into_unchecked_parts();
        self.check_read(check)?;
        answer
    }

    fn list_path(
        &mut self,
        request: &ListingRequest<'_>,
        path: &[&[u8]],
        legacy_root: bool,
    ) -> Result<Vec<Vec<u8>>, ListingError> {
        self.pending_read = None;
        check_path(path)?;
        let answer = self.with_volume(request, None, |owner, read| {
            let fid = read.resolve(owner, path)?;
            read.list(owner, fid, legacy_root, |directory, _| {
                listing_names(&directory)
            })
        });
        self.finish_read(answer)
            .map(|located| located.value)
            .map_err(|failure| failure.error.without_abort_evidence())
    }

    fn with_volume<T>(
        &mut self,
        request: &ListingRequest<'_>,
        required_volume: Option<VolumeId>,
        read: impl FnOnce(&mut Self, &mut VolumeRead<'_>) -> Result<T, ListingError>,
    ) -> Result<UncheckedRead<T>, LocatedError> {
        self.with_volume_check(request, required_volume, false, |_| Ok(()), read)
    }

    fn with_volume_check<T>(
        &mut self,
        request: &ListingRequest<'_>,
        required_volume: Option<VolumeId>,
        mount: bool,
        compare: impl FnOnce(LocationEvidence) -> Result<(), ListingError>,
        read: impl FnOnce(&mut Self, &mut VolumeRead<'_>) -> Result<T, ListingError>,
    ) -> Result<UncheckedRead<T>, LocatedError> {
        let lookup = Lookup::new(request.volume, request.volume, vl::Version::ReadWrite)?;
        self.begin_listing(request)?;
        let connection =
            self.listing_connection(Procedure::GetEntryByName, request.location, None)?;
        let entry = self.entry_reply(request, connection, lookup, ListingFence::Legacy(&[]))?;
        let located = self.checked_reply(
            connection,
            decode_entry(lookup, &entry.reply.bytes).map_err(ListingError::from),
        )?;
        let evidence = entry_evidence(&located);
        let result = (|| {
            // Apply a known difference even if retiring the old connection fails.
            let comparison = compare(evidence);
            let changed = required_volume
                .zip(evidence.read_write_id)
                .is_some_and(|(required, actual)| required != actual);
            if changed || comparison == Err(ListingError::VolumeMismatch) {
                self.idle_change();
            }
            let retirement = self.retire_changed_file(evidence.server, None);
            if !mount {
                retirement?;
            }
            if changed {
                return Err(ListingError::VolumeMismatch);
            }
            comparison?;
            retirement?;
            let mut entry_ticket = entry
                .ticket
                .ok_or(ListingError::Stale(Procedure::GetEntryByName))?;
            let entry = located.entry?;
            entry_ticket.volume = Some(entry.volume);
            let site = entry.sites().next().ok_or(Error {
                procedure: Procedure::GetEntryByName,
                kind: ErrorKind::Offline,
                field: "site flags",
            })?;
            let (address, address_ticket) =
                self.resolve_site(request, connection, site, &entry_ticket)?;
            let file_connection =
                self.listing_connection(Procedure::FetchStatus, address, Some(site.server))?;
            let location = Location {
                root: volume_root(entry.volume),
                flags: entry.flags,
                site,
                address,
            };
            let mut tickets = Vec::new();
            tickets
                .try_reserve_exact(MAX_LOCATION_TICKETS)
                .map_err(|_| ListingError::Allocation)?;
            tickets.extend([entry_ticket, address_ticket]);
            let mode = if mount {
                ReadMode::Mount
            } else {
                ReadMode::Standalone
            };
            let mut volume = VolumeRead::new(request, mode, location, file_connection, tickets);
            let answer = read(self, &mut volume);
            volume.into_unchecked(self, evidence, answer)
        })();
        result.map_err(|error| LocatedError {
            error,
            evidence: Some(evidence),
        })
    }

    fn begin_listing(&mut self, request: &ListingRequest<'_>) -> Result<(), ListingError> {
        self.finish_close();
        if self.active.is_some() {
            return Err(ListingError::NotSent(
                Procedure::GetEntryByName,
                NotSentCause::Admission,
            ));
        }
        self.drain(&[], request.cancel.as_ref(), Some(request.deadline))
            .map_err(|failure| match failure {
                PublishError::Refused(cause) => {
                    ListingError::NotSent(Procedure::GetEntryByName, cause)
                }
                other => ListingError::Publish(other),
            })
    }

    fn entry_reply(
        &mut self,
        request: &ListingRequest<'_>,
        connection: ConnId,
        lookup: Lookup<'_>,
        fence: ListingFence<'_>,
    ) -> Result<ListingReply, ListingError> {
        self.listing_call(
            request,
            (connection, Procedure::GetEntryByName),
            &lookup.encode()?,
            (Lookup::REQUEST_CAP as usize, Lookup::REPLY_CAP as usize),
            (None, |bytes: &[u8]| decode_entry(lookup, bytes).is_ok()),
            fence,
        )
        .map(|(result, _)| result)
    }

    fn listing_connection(
        &mut self,
        procedure: Procedure,
        address: Ipv4Addr,
        identity: Option<ServerUuid>,
    ) -> Result<ConnId, ListingError> {
        let server = procedure_server(procedure);
        let (service, cached) = match server {
            Server::Location => (
                vl::SERVICE_ID,
                self.location_connection.map(|id| (id, None)),
            ),
            Server::File => (
                fs::SERVICE_ID,
                self.file_connection.map(|(id, uuid)| (id, Some(uuid))),
            ),
        };
        let peer = self.server_peer(server, address);
        if let Some((id, previous)) = cached {
            if let Some(link) = self.links.get(&id)
                && link.wire.peer == peer
                && previous == identity
                && self.check(server, Some(link.wire), false).is_ok()
                && self.machine.is_open(id)
            {
                return Ok(id);
            }
            self.retire(id)
                .map_err(|cause| ListingError::Close(server, cause))?;
        }
        self.check_listing_peer(server, peer)
            .map_err(|cause| ListingError::NotSent(procedure, cause))?;
        let connection = self
            .open_link(server, peer, ServiceId(service), &NullClass)
            .map_err(|error| match error {
                OpenRefusal::Rpc(error) => {
                    ListingError::call(procedure, &super::CallError::Rpc(error))
                }
                OpenRefusal::IdentityExhausted => ListingError::IdentityExhausted(procedure),
                OpenRefusal::Allocation => ListingError::Allocation,
            })?;
        if let Some(uuid) = identity {
            self.file_connection = Some((connection, uuid));
        } else {
            self.location_connection = Some(connection);
        }
        Ok(connection)
    }

    fn check_listing_peer(&self, server: Server, peer: Peer) -> Result<(), NotSentCause> {
        self.check_endpoint(peer)?;
        self.check_lab_destination(server, peer)
            .map_err(|_| NotSentCause::Admission)
    }

    fn resolve_site(
        &mut self,
        request: &ListingRequest<'_>,
        connection: ConnId,
        site: Site,
        entry_ticket: &Ticket,
    ) -> Result<(Ipv4Addr, Ticket), ListingError> {
        let (address, ticket, _) = self.site_reply(
            request,
            connection,
            site,
            entry_ticket,
            ListingFence::Legacy(core::slice::from_ref(entry_ticket)),
        )?;
        let address = address.ok_or(ListingError::Address(Error {
            procedure: Procedure::GetAddrs,
            kind: ErrorKind::Offline,
            field: "unusable site address",
        }))?;
        let peer = self.server_peer(Server::File, address);
        self.retire_changed_file(None, Some(peer))?;
        if !request.file_addresses.contains(&address) {
            return Err(ListingError::Address(Error {
                procedure: Procedure::GetAddrs,
                kind: ErrorKind::Offline,
                field: "site address outside allowed set",
            }));
        }
        let mut ticket = ticket.ok_or(ListingError::Stale(Procedure::GetAddrs))?;
        ticket
            .record_resolution(Some(peer))
            .map_err(|cause| ListingError::NotSent(Procedure::GetAddrs, cause))?;
        Ok((address, ticket))
    }

    fn site_reply(
        &mut self,
        request: &ListingRequest<'_>,
        connection: ConnId,
        site: Site,
        entry_ticket: &Ticket,
        fence: ListingFence<'_>,
    ) -> Result<(Option<Ipv4Addr>, Option<Ticket>, ServerUuid), ListingError> {
        let addresses = GetAddrs::new(site.server);
        let (result, _) = self.listing_call(
            request,
            (connection, Procedure::GetAddrs),
            &addresses.encode()?,
            (GetAddrs::REQUEST_CAP as usize, GetAddrs::REPLY_CAP as usize),
            (Some(entry_ticket), |bytes: &[u8]| {
                addresses.decode(bytes).is_ok()
            }),
            fence,
        )?;
        let addresses = self.checked_reply(
            connection,
            addresses
                .decode(&result.reply.bytes)
                .map_err(|error| match fence {
                    ListingFence::Checked(_) | ListingFence::RetryChecked(_) => {
                        ListingError::Protocol(error)
                    }
                    ListingFence::Legacy(_) => ListingError::Address(error),
                }),
        )?;
        let use_reply = if self.combined_trial() {
            let ticket = result
                .ticket
                .as_ref()
                .ok_or(ListingError::Stale(Procedure::GetAddrs))?;
            Some(
                self.settled_observation(
                    (ticket, result.comparison_refusal),
                    fence.earlier(),
                    request.cancel.as_ref(),
                    Procedure::GetAddrs,
                )?
                .1,
            )
        } else {
            if let Some(ticket) = &result.ticket {
                self.fresh_after_decode(ticket)?;
            }
            None
        };
        let address =
            addresses.usable(request.location_loopback_only && request.location.is_loopback());
        if let Some(use_reply) = use_reply {
            let peer = address.map(|address| self.server_peer(Server::File, address));
            let retirement = self.retire_changed_file(None, peer);
            use_reply?;
            retirement?;
        }
        Ok((address, result.ticket, addresses.server()))
    }

    /// Retires a connection whose completed reply failed protocol validation.
    fn checked_reply<T>(
        &mut self,
        connection: ConnId,
        reply: Result<T, ListingError>,
    ) -> Result<T, ListingError> {
        if reply.is_err() {
            let _ = self.retire(connection);
        }
        reply
    }

    fn listing_call(
        &mut self,
        request: &ListingRequest<'_>,
        (connection, procedure): (ConnId, Procedure),
        bytes: &[u8],
        caps: (usize, usize),
        (planning, fits): (Option<&Ticket>, impl FnMut(&[u8]) -> bool),
        fence: ListingFence<'_>,
    ) -> Result<(ListingReply, Connection<'a>), ListingError> {
        if let ListingFence::Checked(earlier) | ListingFence::RetryChecked(earlier) = fence {
            self.claim_deadline(request.deadline)
                .map_err(ListingError::Publish)?;
            self.crossing_fence(earlier, request.cancel.as_ref())?;
        }
        self.fetch_with_link(
            Call {
                connection,
                server: procedure_server(procedure),
                bytes,
                request_cap: caps.0,
                reply_cap: caps.1,
                deadline: request.deadline,
                cancel: request.cancel.clone(),
                planning,
            },
            Some(procedure),
            fence,
            fits,
        )
        .map_err(|error| ListingError::call(procedure, &error))
    }
}

impl<'r> VolumeRead<'r> {
    fn new(
        request: &'r ListingRequest<'r>,
        mode: ReadMode,
        location: Location,
        connection: ConnId,
        tickets: Vec<Ticket>,
    ) -> Self {
        Self {
            request,
            mode,
            location,
            connection,
            tickets,
            directory_versions: Vec::new(),
            publication: None,
            crossing: None,
        }
    }
}

impl VolumeRead<'_> {
    fn into_unchecked<T>(
        self,
        owner: &mut Owner<'_, impl Datagram>,
        evidence: LocationEvidence,
        answer: Result<T, ListingError>,
    ) -> Result<UncheckedRead<T>, ListingError> {
        let Some(publication) = self.publication else {
            return Err(answer
                .err()
                .unwrap_or(ListingError::Publish(PublishError::Stale)));
        };
        // An accepted call has advanced the owner's non-repeating sequence.
        owner.pending_read = Some(owner.sequence);
        Ok(UncheckedRead {
            answer: answer
                .map(|value| Located {
                    volume: self.location.root.volume,
                    read_only_id: evidence.read_only_id,
                    server: self.location.site.server,
                    value,
                })
                .map_err(|error| LocatedError {
                    error,
                    evidence: Some(evidence),
                }),
            check: ReadCheck {
                owner: Arc::clone(&owner.identity),
                sequence: owner.sequence,
                tickets: self.tickets,
                cancel: self.request.cancel.clone(),
                evidence,
                location: self.location,
                publication,
            },
        })
    }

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
        self.hold_answer(
            PublicationEnd::Data,
            Some((grant, (status.fid, status.status), Decision::Granted)),
            Ok(result),
        )
    }

    pub(crate) fn file(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        fid: FileId,
        read: FileRead,
    ) -> Result<(Vec<u8>, Status), ListingError> {
        let (status, planning, _) = self.status(owner, fid)?;
        if self.crossing.is_none() && status.status.kind() == ObjectKind::Directory {
            self.mount_data_plan(status)?;
        }
        let single = self.crossing.as_ref().is_some_and(crossing::Ledger::single);
        if let Err(error) = require_kind(status, ObjectKind::File, single) {
            return self.hold_answer(PublicationEnd::Status, None, Err(error));
        }
        if let FileRead::Whole { limit } = read
            && status
                .status
                .extent()
                .is_some_and(|(length, _)| length > limit)
        {
            return self.hold_answer(
                PublicationEnd::Status,
                None,
                Err(ListingError::FileTooLarge),
            );
        }
        let size = match match read {
            FileRead::Whole { .. } => FileAssembly::buffer_len(status),
            FileRead::Range { offset, length } => {
                FileAssembly::range_buffer_len(status, offset, length)
            }
        } {
            Ok(size) => size,
            Err(error) if error.kind == ErrorKind::RangeNotSupported => {
                return self.hold_answer(
                    PublicationEnd::Status,
                    None,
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
            let (mut result, _) = self.data(owner, plan, &planning, |_| true)?;
            if self.crossing.is_some() {
                self.decode_crossing_data(owner, plan, &planning, &mut result, Operation::Read)?;
            }
            let bytes = &result.reply.bytes;
            let fetched = match assembly.push(bytes) {
                Ok(fetched) => fetched,
                Err(error) => {
                    // The assembler also checks agreement between individually valid replies.
                    owner.checked_reply(
                        self.connection,
                        plan.decode(bytes).map_err(ListingError::from),
                    )?;
                    return Err(error.into());
                }
            };
            if matches!(read, FileRead::Whole { .. }) {
                check_extent(status, fetched)?;
            }
            if self.crossing.is_none() {
                self.record_data(result.ticket, fetched.fid)?;
            }
        }
        assembly.finish()?;
        self.hold_answer(PublicationEnd::Data, None, Ok((bytes, status.status)))
    }

    /// Reads a whole target without using a grant or bytes from another request.
    pub(crate) fn link(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        fid: FileId,
    ) -> Result<LinkTarget, ListingError> {
        let (status, planning, _) = self.status(owner, fid)?;
        if let Err(error) = link_status(status) {
            if error == ListingError::LinkOrMount {
                return self.hold_answer(PublicationEnd::Status, None, Err(error));
            }
            return Err(error);
        }
        let plan = FetchPlan::for_symbolic_link(status)?;
        // The narrowed profile leaves ReadLink undecided. The caller's own
        // successful fetch supplies the bytes under the server's lookup check.
        let (mut result, _) = self.data(owner, plan, &planning, |reply| {
            LinkTarget::check(reply.data()).is_ok()
        })?;
        if self.crossing.is_some() {
            let fetched = self.decode_crossing_frame(
                owner,
                plan,
                &planning,
                &mut result,
                Operation::ReadLink,
                None,
            )?;
            let target = LinkTarget::new(fetched.data());
            self.ledger()?.contents(
                target
                    .as_ref()
                    .map(|_| crossing::Contents::Link)
                    .map_err(|_| invalid_link_target().into()),
            )?;
            let Ok(target) = target else {
                return self.defer_refusal(owner, invalid_link_target().into());
            };
            self.observe_fetch_extent(fetched.status_reply())?;
            return Ok(target);
        }
        let (fetched_status, target) = owner.checked_reply(
            self.connection,
            plan.decode(&result.reply.bytes)
                .and_then(|reply| {
                    let status = reply.status_reply();
                    let target =
                        LinkTarget::new(reply.data()).map_err(|_| invalid_link_target())?;
                    Ok((status, target))
                })
                .map_err(ListingError::from),
        )?;
        check_extent(status, fetched_status)?;
        self.record_data(result.ticket, fetched_status.fid)?;
        self.hold_answer(PublicationEnd::Data, None, Ok(target))
    }

    /// Marks the terminal answer. Status or data tickets supply authority
    /// for answers that do not depend on a directory's access mask.
    fn hold_answer<T>(
        &mut self,
        end: PublicationEnd,
        authority: Option<(ListingGrant, (FileId, Status), Decision)>,
        answer: Result<T, ListingError>,
    ) -> Result<T, ListingError> {
        self.publication = Some(ReadPublication {
            end,
            authority,
            access: None,
        });
        answer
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
                return self.hold_answer(
                    PublicationEnd::Data,
                    Some((grant, (status.fid, status.status), Decision::Granted)),
                    Err(ListingError::NameAbsent),
                );
            };
            fid = child;
        }
        Ok(fid)
    }

    fn lookup_entry(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        fid: FileId,
        name: &[u8],
    ) -> Result<(Option<FileId>, ListingGrant, StatusReply), ListingError> {
        let (directory, grant, status) = self.directory(owner, fid, Operation::Lookup, false)?;
        Ok((directory.lookup(name)?.map(|entry| entry.id), grant, status))
    }

    pub(crate) fn mount_status(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        fid: FileId,
        operation: crossing::CrossingOperation,
    ) -> Result<(FileId, Status), ListingError> {
        use crossing::CrossingOperation;

        let check_access = matches!(
            operation,
            CrossingOperation::Access | CrossingOperation::Search
        );
        let (record, planning, link) =
            self.status_record_with_extent(owner, fid, !check_access, None)?;
        if let Some(ledger) = &self.crossing {
            if ledger.kind != Some(operation) {
                return Err(ListingError::VolumeMismatch);
            }
            let status = known_status(record, false)?;
            operation.status_decision(status, ledger.single())?;
            if let Some(grant) = operation.status_grant(status.status.kind()) {
                self.observe_grant(grant, true)?;
            }
            return Ok((status.fid, status.status));
        }

        let (status, access) = if check_access {
            let status = access_status_decision(operation, record);
            let evidence = AccessStatus {
                ticket: planning.clone(),
                record,
                operation,
                verdict: status.map(|_| ()),
            };
            (status, Some(evidence))
        } else {
            let status = known_status(record, false);
            if operation == CrossingOperation::OpenDirectory
                && let Ok(status) = status
            {
                self.mount_data_plan(status)?;
            }
            (status, None)
        };
        let mut authority = None;
        let answer = status.and_then(|status| {
            if let Some(operation) = operation.status_grant(status.status.kind()) {
                let decision = status.status.grants().decision(operation);
                let grant =
                    ListingGrant::new(link, self.location, status, operation, planning.deadline);
                authority = Some((grant, (status.fid, status.status), decision));
                match decision {
                    Decision::Granted => (),
                    Decision::Denied => return Err(ListingError::Denied(Procedure::FetchStatus)),
                    Decision::Undecided => return Err(ListingError::Undecided),
                }
            }
            Ok((status.fid, status.status))
        });
        self.publication = Some(ReadPublication {
            end: PublicationEnd::Status,
            authority,
            access,
        });
        answer
    }

    pub(crate) fn mount_directory(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        fid: FileId,
    ) -> Result<(Directory, Status), ListingError> {
        let operation = self.crossing.as_ref().and_then(|ledger| ledger.kind);
        self.list(owner, fid, false, |directory, status| {
            if let Some(operation) = operation {
                operation.directory_decision(status.status, directory.entry_count())?;
            }
            Ok((directory, status.status))
        })
    }

    fn status<'a>(
        &mut self,
        owner: &mut Owner<'a, impl Datagram>,
        fid: FileId,
    ) -> Result<(StatusReply, Ticket, Connection<'a>), ListingError> {
        let (record, ticket, link) = self.status_record(owner, fid)?;
        match known_status(record, false) {
            Ok(status) => Ok((status, ticket, link)),
            Err(error) => self.hold_answer(PublicationEnd::Status, None, Err(error)),
        }
    }

    fn status_record<'a>(
        &mut self,
        owner: &mut Owner<'a, impl Datagram>,
        fid: FileId,
    ) -> Result<(StatusRecord, Ticket, Connection<'a>), ListingError> {
        self.status_record_with_extent(owner, fid, true, None)
    }

    fn status_record_with_extent<'a>(
        &mut self,
        owner: &mut Owner<'a, impl Datagram>,
        fid: FileId,
        qualify_extent: bool,
        directory: Option<Operation>,
    ) -> Result<(StatusRecord, Ticket, Connection<'a>), ListingError> {
        if let Some(ledger) = &self.crossing
            && owner.has_trial()
        {
            ledger.destination(self.location, fid.volume)?;
        }
        self.reserve_ticket()?;
        let call = FetchStatus::new(fid)?;
        let mount = self.mode != ReadMode::Standalone;
        let decode = |bytes: &[u8]| {
            if mount {
                call.decode_record(bytes)
            } else {
                call.decode(bytes).map(StatusRecord::Known)
            }
        };
        let (result, link) = owner.listing_call(
            self.request,
            (self.connection, Procedure::FetchStatus),
            &call.encode()?,
            (
                FetchStatus::REQUEST_CAP as usize,
                FetchStatus::REPLY_CAP as usize,
            ),
            (None, |bytes: &[u8]| decode(bytes).is_ok()),
            if self.mode == ReadMode::Startup(VolumeSlot::Binding) || owner.single_trial() {
                ListingFence::RetryChecked(&self.tickets)
            } else {
                self.call_fence()
            },
        )?;
        let mut ticket = result
            .ticket
            .ok_or(ListingError::Stale(Procedure::FetchStatus))?;
        let status = owner.checked_reply(
            self.connection,
            decode(&result.reply.bytes).map_err(ListingError::from),
        )?;
        if !owner.combined_trial()
            && (matches!(self.mode, ReadMode::Startup(_)) || self.crossing.is_some())
        {
            owner.crossing_fence(&self.tickets, self.request.cancel.as_ref())?;
        }
        ticket.volume = Some(fid.volume);
        if let Some(ledger) = &self.crossing {
            let file = crossing::FileObservation::new(
                ledger.current_slot,
                fid,
                status,
                self.location,
                None,
            );
            let compare = directory.is_none() || !owner.combined_trial();
            let operation = directory.unwrap_or(Operation::ReadDirectory);
            self.record_crossing_file(
                owner,
                (ticket.clone(), result.comparison_refusal),
                file,
                (operation, None),
                compare,
            )?;
            return Ok((status, ticket, link));
        }
        if mount && qualify_extent {
            require_extent(status)?;
        }
        self.tickets.push(ticket.clone());
        if let Err(error) = self.check_directory_version(fid, status) {
            return self.hold_answer(PublicationEnd::Status, None, Err(error));
        }
        Ok((status, ticket, link))
    }

    fn record_crossing_file(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        (ticket, refusal): (Ticket, Option<CallError>),
        mut file: crossing::FileObservation,
        (operation, whole): (Operation, Option<crossing::WholeFetch<'_, '_>>),
        compare: bool,
    ) -> Result<(), ListingError> {
        self.tickets.push(ticket);
        if owner.combined_trial() {
            let open = self
                .crossing
                .as_ref()
                .and_then(|ledger| ledger.opening_directory(file.fid));
            file.observed = owner
                .observe_combined_file(
                    &self.tickets,
                    &file,
                    operation,
                    (whole, open, refusal),
                    self.request.cancel.as_ref(),
                )?
                .map(|verdict| (operation, verdict));
        }
        let ticket = self.tickets.last().ok_or(ListingError::VolumeMismatch)?;
        self.crossing
            .as_mut()
            .ok_or(ListingError::VolumeMismatch)?
            .file(ticket, file, compare)
    }

    fn data<'a>(
        &mut self,
        owner: &mut Owner<'a, impl Datagram>,
        plan: FetchPlan,
        planning: &Ticket,
        fits: impl Fn(fs::FetchReply<'_>) -> bool,
    ) -> Result<(ListingReply, Connection<'a>), ListingError> {
        if let Some(ledger) = &self.crossing
            && owner.has_trial()
        {
            ledger.fetch_target(self.location, planning, plan)?;
        }
        self.reserve_ticket()?;
        let (result, link) = owner.listing_call(
            self.request,
            (self.connection, Procedure::FetchData64),
            &plan.encode()?,
            (
                FetchPlan::REQUEST_CAP as usize,
                usize::try_from(plan.reply_cap()).map_err(|_| Error {
                    procedure: Procedure::FetchData64,
                    kind: ErrorKind::RequestInvalid,
                    field: "reply cap",
                })?,
            ),
            (Some(planning), |bytes: &[u8]| {
                if self.crossing.is_some() {
                    plan.frame(bytes).is_ok()
                } else {
                    plan.decode(bytes).is_ok_and(&fits)
                }
            }),
            self.call_fence(),
        )?;
        Ok((result, link))
    }

    fn decode_crossing_frame<'a>(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        plan: FetchPlan,
        planning: &Ticket,
        result: &'a mut ListingReply,
        operation: Operation,
        index_source: Option<crossing::LookupDecoder<'_>>,
    ) -> Result<fs::FetchReply<'a>, ListingError> {
        let bytes = &result.reply.bytes;
        let (contents, record) = owner.checked_reply(
            self.connection,
            plan.frame(bytes).map_err(ListingError::from),
        )?;
        if !owner.combined_trial() {
            owner.crossing_fence(&self.tickets, self.request.cancel.as_ref())?;
        }
        let mut ticket = result
            .ticket
            .take()
            .ok_or(ListingError::Stale(Procedure::FetchData64))?;
        ticket.volume = planning.volume;
        let decoded = plan.decode(bytes);
        let count = u64::try_from(contents.len()).map_err(|_| ListingError::CallLimit)?;
        let location = self.location;
        let ledger = self.ledger()?;
        let fid = ledger.planned_file(planning)?;
        let file = crossing::FileObservation::new(
            ledger.current_slot,
            fid,
            record,
            location,
            Some(crossing::FetchProof {
                plan,
                planning: planning.call,
                count,
                verdict: decoded.map(|_| ()),
            }),
        );
        let whole = decoded
            .ok()
            .filter(|_| file.whole_directory())
            .map(|reply| (reply.data(), index_source));
        self.record_crossing_file(
            owner,
            (ticket, result.comparison_refusal.take()),
            file,
            (operation, whole),
            false,
        )?;
        match decoded {
            Ok(fetched) => Ok(fetched),
            Err(error) if error.field == "mount text version" => Err(error.into()),
            Err(error) => self.defer_refusal(owner, error.into()),
        }
    }

    fn observe_fetch_extent(&mut self, fetched: StatusReply) -> Result<(), ListingError> {
        self.ledger()?.compare_last(fetched.fid)
    }

    fn decode_crossing_data<'a>(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        plan: FetchPlan,
        planning: &Ticket,
        result: &'a mut ListingReply,
        operation: Operation,
    ) -> Result<fs::FetchReply<'a>, ListingError> {
        let fetched = self.decode_crossing_frame(owner, plan, planning, result, operation, None)?;
        self.observe_fetch_extent(fetched.status_reply())?;
        Ok(fetched)
    }

    fn record_data(&mut self, ticket: Option<Ticket>, fid: FileId) -> Result<(), ListingError> {
        let mut ticket = ticket.ok_or(ListingError::Stale(Procedure::FetchData64))?;
        ticket.volume = Some(fid.volume);
        self.tickets.push(ticket);
        Ok(())
    }

    fn call_fence(&self) -> ListingFence<'_> {
        if matches!(self.mode, ReadMode::Startup(_)) || self.crossing.is_some() {
            ListingFence::Checked(&self.tickets)
        } else {
            ListingFence::Legacy(&self.tickets)
        }
    }

    fn reserve_ticket(&mut self) -> Result<(), ListingError> {
        if let Some(ledger) = &mut self.crossing {
            return ledger.reserve(&self.tickets);
        }
        if matches!(self.mode, ReadMode::Startup(_)) {
            return crossing::reserve_startup_ticket(&mut self.tickets);
        }
        if self.tickets.len() == MAX_TICKETS {
            return Err(ListingError::CallLimit);
        }
        self.tickets
            .try_reserve_exact(1)
            .map_err(|_| ListingError::Allocation)
    }

    /// Checks data size limits before the mount decides kind or rights.
    fn mount_data_plan(&mut self, status: StatusReply) -> Result<Option<FetchPlan>, ListingError> {
        if self.mode == ReadMode::Standalone || status.status.kind() == ObjectKind::Link {
            return Ok(None);
        }
        match FetchPlan::from_status(status, 0) {
            Ok(plan) => Ok(Some(plan)),
            Err(error) if error.kind == ErrorKind::RangeNotSupported => {
                self.hold_answer(PublicationEnd::Status, None, Err(ListingError::Plan(error)))
            }
            Err(error) => Err(ListingError::Plan(error)),
        }
    }

    /// Checks the directory's own authority before exposing a name to lookup or listing.
    fn directory(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        fid: FileId,
        operation: Operation,
        legacy_root: bool,
    ) -> Result<(Directory, ListingGrant, StatusReply), ListingError> {
        let (record, planning, link) =
            self.status_record_with_extent(owner, fid, true, Some(operation))?;
        if let Some(ledger) = &self.crossing {
            let (status, plan) = crossing::directory_plan(
                record,
                ledger.replaying_edge(),
                ledger.single(),
                matches!(
                    ledger.kind,
                    Some(crossing::CrossingOperation::KeptDirectory(_))
                ),
            )?;
            self.observe_grant(operation, false)?;
            if owner.combined_trial()
                && status.status.grants().decision(operation) == Decision::Granted
            {
                self.ledger()?.compare_last(fid)?;
                self.ledger()?.check_revalidation()?;
            }
            return self.directory_contents(owner, status, plan, &planning, operation, legacy_root);
        }
        let status = match known_status(record, false) {
            Ok(status) => status,
            Err(error) => return self.hold_answer(PublicationEnd::Status, None, Err(error)),
        };
        let plan = self.mount_data_plan(status)?;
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
            let authority = matches!(answer, ListingError::Denied(_)).then(|| {
                let grant =
                    ListingGrant::new(link, self.location, status, operation, planning.deadline);
                (grant, (status.fid, status.status), Decision::Denied)
            });
            return self.hold_answer(PublicationEnd::Status, authority, Err(answer));
        }

        let plan = match plan.map_or_else(|| FetchPlan::from_status(status, 0), Ok) {
            Ok(plan) => plan,
            Err(error) if error.kind == ErrorKind::BadLength => {
                return self.hold_answer(
                    PublicationEnd::Status,
                    None,
                    Err(ListingError::Plan(error)),
                );
            }
            Err(error) => return Err(ListingError::Plan(error)),
        };
        self.directory_contents(owner, status, plan, &planning, operation, legacy_root)
    }

    fn directory_contents(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        status: StatusReply,
        plan: FetchPlan,
        planning: &Ticket,
        operation: Operation,
        legacy_root: bool,
    ) -> Result<(Directory, ListingGrant, StatusReply), ListingError> {
        let fid = status.fid;
        let is_root = fid == self.location.root;
        let decode_body = |reply: fs::FetchReply<'_>| decode_directory(reply.data(), fid, is_root);
        let (mut result, link) = self.data(owner, plan, planning, |reply| {
            reply.status_reply().status.grants().decision(operation) != Decision::Granted
                || decode_body(reply).is_ok()
        })?;
        if self.crossing.is_some() {
            let mut decoded = None;
            let index_source =
                (operation == Operation::Lookup || owner.has_start_fill()).then_some(&mut decoded);
            let fetched = self.decode_crossing_frame(
                owner,
                plan,
                planning,
                &mut result,
                operation,
                index_source,
            )?;
            let combined = owner.combined_trial();
            if combined {
                self.observe_grant(operation, true)?;
                self.observe_fetch_extent(fetched.status_reply())?;
                self.ledger()?.check_revalidation()?;
            } else {
                self.observe_fetch_extent(fetched.status_reply())?;
                self.observe_grant(operation, true)?;
            }
            let decoded = decoded.unwrap_or_else(|| decode_body(fetched));
            self.ledger()?.contents(
                decoded
                    .as_ref()
                    .map(|directory| crossing::Contents::Directory(directory.entry_count()))
                    .map_err(|error| *error),
            )?;
            let directory = match decoded {
                Ok(directory) => directory,
                Err(error) => return self.defer_refusal(owner, error),
            };
            if combined {
                owner.crossing_fence(&self.tickets, self.request.cancel.as_ref())?;
            }
            let status = fetched.status_reply();
            return Ok((
                directory,
                ListingGrant::new(link, self.location, status, operation, planning.deadline),
                status,
            ));
        }
        let fetched = owner.checked_reply(
            self.connection,
            plan.decode(&result.reply.bytes).map_err(ListingError::from),
        )?;
        let fetched_status = fetched.status_reply();
        let rights = fetched_status.status.grants();
        let decision = rights.decision(operation);
        let directory = match decision {
            Decision::Granted => owner.checked_reply(self.connection, decode_body(fetched)),
            Decision::Denied => Err(ListingError::Denied(Procedure::FetchData64)),
            Decision::Undecided => Err(ListingError::Undecided),
        };
        // The root-only listing accepts one whole snapshot at the data reply's
        // version (VL/FS 5.4, point 9). Path reads bind it to planning.
        if !legacy_root {
            check_extent(status, fetched_status)?;
        }
        self.record_data(result.ticket.take(), fetched_status.fid)?;
        let grant = ListingGrant::new(
            link,
            self.location,
            fetched_status,
            operation,
            planning.deadline,
        );
        let directory = match directory {
            Err(error @ (ListingError::Denied(_) | ListingError::Undecided)) => {
                return self.hold_answer(
                    PublicationEnd::Data,
                    Some((grant, (fetched_status.fid, fetched_status.status), decision)),
                    Err(error),
                );
            }
            result => result?,
        };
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
    fn check_directory_version(
        &self,
        file: FileId,
        record: StatusRecord,
    ) -> Result<(), ListingError> {
        if let Some(&(_, earlier_length, earlier_version)) = self
            .directory_versions
            .iter()
            .find(|&&(fid, _, _)| fid == file)
            && !matches!(record, StatusRecord::Known(reply)
                if reply.status.kind() == ObjectKind::Directory
                    && reply.status.extent() == Some((earlier_length, earlier_version)))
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

fn entry_evidence(located: &vl::LookupReply<'_>) -> LocationEvidence {
    LocationEvidence {
        read_write_id: (located.read_write_id.0 != 0).then_some(located.read_write_id),
        read_only_id: (1..=MAX_VOLUME_ID)
            .contains(&located.read_only_id)
            .then_some(VolumeId(located.read_only_id)),
        server: located.read_write_server,
    }
}

fn decode_entry<'a>(lookup: Lookup<'_>, bytes: &'a [u8]) -> Result<vl::LookupReply<'a>, Error> {
    lookup.decode(bytes, &mut LookupDiagnostics::default())
}

/// A missing known kind defeats a recorded edge. A new lookup or a final
/// operation reports the decoder's refusal instead.
fn known_status(record: StatusRecord, replay: bool) -> Result<StatusReply, ListingError> {
    match record {
        StatusRecord::Known(status) => Ok(status),
        StatusRecord::UnknownKind { .. } if replay => Err(ListingError::VolumeMismatch),
        StatusRecord::UnknownKind { refusal, .. } => Err(refusal.into()),
    }
}

fn require_kind(
    status: StatusReply,
    expected: ObjectKind,
    single: bool,
) -> Result<(), ListingError> {
    use ObjectKind::{Directory, File, Link};

    // Single-name plans check the actual object's size even on a kind mismatch.
    if single && status.status.kind() != expected && status.status.kind() != Link {
        FetchPlan::from_status(status, 0).map_err(ListingError::Plan)?;
    }

    match (status.status.kind(), expected) {
        (Directory, File) => Err(ListingError::FileExpected),
        (File, Directory) => Err(ListingError::DirectoryExpected),
        (File, File) | (Directory, Directory) | (Link, Link) => Ok(()),
        (Link, _) | (_, Link) => Err(ListingError::LinkOrMount),
    }
}

fn link_status(status: StatusReply) -> Result<(), ListingError> {
    if status.status.link_kind(None) != Some(LinkKind::SymbolicLink) {
        return Err(ListingError::LinkOrMount);
    }
    let (length, _) = status.status.extent().ok_or_else(invalid_link_target)?;
    check_mount_link_length(length).map_err(ListingError::Plan)
}

fn decode_directory(bytes: &[u8], file: FileId, root: bool) -> Result<Directory, ListingError> {
    let directory = Directory::decode(bytes, file, root).map_err(ListingError::from);
    #[cfg(test)]
    tests::directory_event(DirectoryEvent::Decoded);
    directory
}

fn require_extent(status: StatusRecord) -> Result<(), ListingError> {
    status.extent().map(|_| ()).ok_or(ListingError::Plan(Error {
        procedure: Procedure::FetchStatus,
        kind: ErrorKind::ReplyInvalid,
        field: "status extent",
    }))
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

/// Checks a symbolic link's advertised length against the mount's target bound.
pub(crate) fn check_mount_link_length(length: u64) -> Result<(), Error> {
    if !(1..=MAX_LINK_TARGET_BYTES as u64).contains(&length) {
        return Err(invalid_link_target());
    }
    Ok(())
}

const fn invalid_link_target() -> Error {
    Error {
        procedure: Procedure::FetchData64,
        kind: ErrorKind::ReplyInvalid,
        field: "link target",
    }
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
        Procedure::FetchStatus | Procedure::FetchData64 | Procedure::InlineBulkStatus => {
            Server::File
        }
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
