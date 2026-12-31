// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Admission and request-local reply construction for mount operations.

use ironafs_proto::{
    Error, ErrorKind, FileId, ObjectKind, Procedure,
    fs::{LinkKind, Status},
};
use ironafs_time::Rng;
use ironafs_vfs::{
    AccessMask, AccessMode, Attributes, CallerCap, Displayed, Extensions, FileSize, Mode, Name,
    NodeId, NodeKind, Open, OpenFlags, OpenTarget, Promise, ReadData, Reply, ShareAccess,
    StatusChange, VfsError,
};

use crate::{
    Datagram, ListingError, ListingRequest, Located, LocatedError, LocationEvidence, Owner,
    PublishError, ReadCheck, UncheckedRead,
    mount_tables::{
        MountTables,
        chains::Identity,
        handles::{HandleClaim, HandleUse, KeptRight, Locations},
    },
    owner::{
        CrossingCheck, CrossingDecision, CrossingInput, CrossingOperation, CrossingOutcome,
        FileRead, VolumeRead, check_attributes,
    },
};

use super::{
    HandleKind, MountRequest,
    error::{handle_error, lasting_refusal, listing_error, needs_read_check},
};

pub(super) struct Operations<'a, 'owner, D> {
    owner: &'a mut Owner<'owner, D>,
    request: &'a ListingRequest<'a>,
    mint: &'a ironafs_vfs::Mint,
    random: &'a dyn Rng,
    crossing: Option<(FileId, &'a [u8])>,
    admission: Option<ClaimAuthority>,
    pub(super) check: AnswerCheck,
    pub(super) page: Option<Vec<FileId>>,
    pub(super) stop: bool,
}

/// The path that decided the answer and any authority it obtained.
#[derive(Default)]
pub(super) struct AnswerCheck {
    from_read: bool,
    read_refusal: bool,
    read: Option<ReadFence>,
    crossing: bool,
}

impl AnswerCheck {
    pub(super) const fn from_read() -> Self {
        Self {
            from_read: true,
            read_refusal: false,
            read: None,
            crossing: false,
        }
    }

    pub(super) const fn local(&self) -> bool {
        !self.from_read && !self.crossing
    }

    /// Refuse to publish an object answer without the authority to check it.
    pub(super) fn hold(
        self,
        outcome: Result<Reply, VfsError>,
        tables: &mut MountTables,
    ) -> (Result<Reply, VfsError>, Option<ReadFence>) {
        if self.crossing {
            // A refusal produced after a successful read uses only the deadline.
            let local_failure = outcome.is_err()
                && matches!(&self.read, Some(ReadFence::Crossing(_, decision, _, _))
                    if decision.outcome.is_ok());
            if local_failure || matches!(outcome, Err(VfsError::Busy)) {
                return (outcome, None);
            }
            if self.read.is_some() || outcome.is_err() {
                return (outcome, self.read);
            }
        } else if self.read_refusal && self.read.is_some() {
            // The prepared refusal depends on a reply, even for Protocol.
            return (outcome, self.read);
        } else if !needs_read_check(&outcome) || !self.from_read && outcome.is_err() {
            return (outcome, None);
        }
        if self.read.is_some() {
            return (outcome, self.read);
        }
        let _ = tables.settle(None);
        (Err(VfsError::Protocol), None)
    }
}

#[expect(
    clippy::large_enum_variant,
    reason = "the checked proof includes both route choices without allocation"
)]
pub(super) enum ReadFence {
    Legacy(ReadCheck),
    Crossing(CrossingCheck, CrossingDecision, ClaimAuthority, bool),
}

pub(super) enum ClaimAuthority {
    Caller(CallerCap, Option<(NodeId, Identity, HandleKind)>),
    Handle(HandleClaim),
}

impl ClaimAuthority {
    pub(super) fn context(&self) -> (bool, Option<Locations>) {
        match self {
            Self::Caller(_, opened) => (opened.is_some(), None),
            Self::Handle(claim) => (false, claim.locations),
        }
    }

    pub(super) fn check(self, tables: &MountTables, finished: bool) -> Result<(), PublishError> {
        let admitted = match self {
            Self::Caller(cap, opened) => {
                tables.caller_matches(&cap)
                    && opened.is_none_or(|(node, identity, kind)| {
                        tables.open_identity(node, kind) == Ok(identity)
                    })
            }
            Self::Handle(claim) => tables.check_handle_claim(&claim, finished).is_ok(),
        };
        if admitted {
            Ok(())
        } else {
            Err(PublishError::Stale)
        }
    }
}

impl<'a, 'owner, D: Datagram> Operations<'a, 'owner, D> {
    pub(super) fn new(
        owner: &'a mut Owner<'owner, D>,
        request: &'a ListingRequest<'a>,
        mint: &'a ironafs_vfs::Mint,
        random: &'a dyn Rng,
        crossing: Option<(FileId, &'a [u8])>,
    ) -> Self {
        Self {
            owner,
            request,
            mint,
            random,
            crossing,
            admission: None,
            check: AnswerCheck::default(),
            page: None,
            stop: false,
        }
    }

    pub(super) fn answer(
        &mut self,
        tables: &mut MountTables,
        extensions: &Extensions,
        op: MountRequest<'_>,
    ) -> Result<Reply, VfsError> {
        match &op {
            MountRequest::Lookup { caller, .. }
            | MountRequest::GetAttributes { caller, .. }
            | MountRequest::Access { caller, .. }
            | MountRequest::Open { caller, .. }
            | MountRequest::OpenDirectory { caller, .. }
            | MountRequest::ReadLink { caller, .. } => {
                tables.check_caller(caller)?;
                check_extensions(extensions)?;
                if self.crossing.is_some() {
                    self.admission = Some(ClaimAuthority::Caller((*caller).clone(), None));
                }
                self.caller_operation(tables, op)
            }
            MountRequest::GetInformation { handle, node }
            | MountRequest::Read { handle, node, .. }
            | MountRequest::ReadDirectory { handle, node, .. } => {
                let handle = tables.check_handle(handle)?;
                check_extensions(extensions)?;
                let handle = handle.for_node(*node)?;
                if self.crossing.is_some() {
                    self.admission = Some(ClaimAuthority::Handle(handle.claim()));
                }
                self.handle_operation(handle, *node, &op)
            }
        }
    }

    fn caller_operation(
        &mut self,
        tables: &mut MountTables,
        operation: MountRequest<'_>,
    ) -> Result<Reply, VfsError> {
        match operation {
            MountRequest::Lookup { parent, name, .. } => self.lookup(tables, parent, name),
            MountRequest::GetAttributes { node, .. } => {
                let identity = tables.identity(node)?;
                let (_, status) = self.node_status(tables, identity)?;
                Ok(Reply::Attributes(attributes(node, status)?))
            }
            MountRequest::Access { node, mask, .. } => {
                let identity = tables.identity(node)?;
                let fid = identity.file;
                if mask.bits() & AccessMask::WRITE != 0 {
                    return Err(VfsError::ReadOnly);
                }
                if mask.bits() & AccessMask::READ != 0 {
                    return Err(VfsError::Access);
                }
                let operation = if mask.bits() & AccessMask::EXECUTE != 0 {
                    CrossingOperation::Search
                } else {
                    CrossingOperation::Access
                };
                if self.crossing.is_some() {
                    self.read_node(tables, identity, operation, |owner, read| {
                        read.mount_status(owner, fid, operation)
                    })?;
                } else {
                    self.read(false, |owner, request| {
                        owner.prepare_mount_status(request, Some(fid), operation, |_| Ok(()))
                    })?;
                }
                Ok(Reply::Done)
            }
            MountRequest::Open { open, .. } => self.open_file(tables, &open),
            MountRequest::OpenDirectory { node, .. } => {
                let kind = HandleKind::Directory;
                let identity = self.open_identity(tables, node, kind)?;
                let fid = identity.file;
                tables.check_open_room()?;
                let (status, locations) = if self.crossing.is_some() {
                    let ((_, status), values) = self.read_node(
                        tables,
                        identity,
                        CrossingOperation::OpenDirectory,
                        |owner, read| {
                            read.mount_status(owner, fid, CrossingOperation::OpenDirectory)
                        },
                    )?;
                    (status, Locations::new(values)?)
                } else {
                    let result = self.read(false, |owner, request| {
                        owner.prepare_mount_status(
                            request,
                            Some(fid),
                            CrossingOperation::OpenDirectory,
                            require_location,
                        )
                    })?;
                    (result.value.1, Locations::single(opened_location(&result))?)
                };
                if status.kind() != ObjectKind::Directory {
                    return Err(wrong_directory_kind(status.kind()));
                }
                let nonce = draw_nonce(self.random)?;
                let handle = tables.prepare_open(self.mint, node, kind, locations, nonce)?;
                Ok(Reply::DirectoryOpened(handle))
            }
            MountRequest::ReadLink { node, .. } => {
                let identity = tables.identity(node)?;
                let fid = identity.file;
                let target = if self.crossing.is_some() {
                    self.read_node(tables, identity, CrossingOperation::Link, |owner, read| {
                        read.link(owner, fid)
                    })?
                    .0
                } else {
                    self.read(false, |owner, request| {
                        owner.prepare_mount_link(request, fid)
                    })?
                    .value
                };
                Ok(Reply::LinkTarget(target))
            }
            MountRequest::GetInformation { .. }
            | MountRequest::Read { .. }
            | MountRequest::ReadDirectory { .. } => Err(VfsError::Protocol),
        }
    }

    fn lookup(
        &mut self,
        tables: &mut MountTables,
        parent: NodeId,
        name: Name,
    ) -> Result<Reply, VfsError> {
        let identity = tables.identity(parent)?;
        let fid = identity.file;
        let (child, status, edge) = if self.crossing.is_some() {
            let answer = self.read_node(
                tables,
                identity,
                CrossingOperation::Lookup,
                |owner, read| read.lookup_crossing(owner, fid, name.as_bytes()),
            );
            if let Some(ReadFence::Crossing(_, decision, _, _)) = &mut self.check.read {
                decision.component = Some(name);
            }
            answer?.0
        } else {
            let (child, status) = self
                .read(false, |owner, request| {
                    owner.prepare_lookup(request, fid, name.as_bytes(), true)
                })?
                .value
                .ok_or(VfsError::NotFound)?;
            (child, status, None)
        };
        let mut entry = attributes(parent, status)?;
        entry.node = if self.crossing.is_some() {
            tables.prepare_entry(identity.chain, child, edge.as_ref())?
        } else {
            tables.prepare_lookup(child)?
        };
        Ok(Reply::Entry(entry))
    }

    fn open_file(&mut self, tables: &mut MountTables, open: &Open) -> Result<Reply, VfsError> {
        let node = match &open.target {
            OpenTarget::Node(node) => *node,
            OpenTarget::Entry { parent, .. } => {
                tables.node(*parent)?;
                return Err(VfsError::NotSupported);
            }
        };
        let kind = HandleKind::File;
        let identity = self.open_identity(tables, node, kind)?;
        let fid = identity.file;
        tables.check_open_room()?;
        check_open(open)?;
        let (status, locations) = if self.crossing.is_some() {
            let ((_, status), values) = self.read_node(
                tables,
                identity,
                CrossingOperation::Read {
                    offset: 0,
                    length: 0,
                },
                |owner, read| {
                    let answer = read.file(
                        owner,
                        fid,
                        FileRead::Range {
                            offset: 0,
                            length: 0,
                        },
                    )?;
                    check_attributes(answer.1)?;
                    Ok(answer)
                },
            )?;
            (status, Locations::new(values)?)
        } else {
            let result = self.read(false, |owner, request| {
                owner.prepare_range_with_location(request, fid, (0, 0), true, require_location)
            })?;
            (result.value.1, Locations::single(opened_location(&result))?)
        };
        let entry = attributes(node, status)?;
        let nonce = draw_nonce(self.random)?;
        let handle = tables.prepare_open(self.mint, node, kind, locations, nonce)?;
        Ok(Reply::Opened {
            handle,
            entry,
            created: false,
        })
    }

    fn handle_operation(
        &mut self,
        mut handle: HandleUse<'_>,
        node: NodeId,
        operation: &MountRequest<'_>,
    ) -> Result<Reply, VfsError> {
        let fid = handle.file();
        match operation {
            MountRequest::GetInformation { .. } => {
                let kind = match handle.kind() {
                    HandleKind::File => ObjectKind::File,
                    HandleKind::Directory => ObjectKind::Directory,
                };
                let (_, status) = if self.crossing.is_some() {
                    self.read_handle(
                        &mut handle,
                        CrossingOperation::Information(kind),
                        |owner, read| {
                            read.mount_status(owner, fid, CrossingOperation::Information(kind))
                        },
                    )?
                } else {
                    self.read(true, |owner, request| {
                        owner.prepare_mount_status(
                            request,
                            Some(fid),
                            CrossingOperation::Status,
                            |evidence| compare_location(&mut handle, evidence),
                        )
                    })?
                    .value
                };
                if kind != status.kind() {
                    return Err(VfsError::Stale);
                }
                Ok(Reply::Attributes(attributes(node, status)?))
            }
            MountRequest::Read { range, .. } => {
                handle.check_right(KeptRight::Read)?;
                let (offset, length) = (range.offset(), u64::from(range.length()));
                let (bytes, _) = if self.crossing.is_some() {
                    self.read_handle(
                        &mut handle,
                        CrossingOperation::Read { offset, length },
                        |owner, read| read.file(owner, fid, FileRead::Range { offset, length }),
                    )?
                } else {
                    self.read(true, |owner, request| {
                        owner.prepare_range_with_location(
                            request,
                            fid,
                            (offset, length),
                            true,
                            |evidence| compare_location(&mut handle, evidence),
                        )
                    })?
                    .value
                };
                Ok(Reply::Data(ReadData::new(bytes, Extensions::new())?))
            }
            MountRequest::ReadDirectory { cookie, budget, .. } => {
                handle.check_cookie(*cookie)?;
                let (directory, status) = if self.crossing.is_some() {
                    let snapshot = handle.page_snapshot(*cookie)?;
                    self.read_handle(
                        &mut handle,
                        CrossingOperation::ReadDirectory(snapshot),
                        |owner, read| read.mount_directory(owner, fid),
                    )?
                } else {
                    self.read(true, |owner, request| {
                        owner.prepare_list_with_location(request, fid, true, |evidence| {
                            compare_location(&mut handle, evidence)
                        })
                    })?
                    .value
                };
                let (_, version) = extent(status)?;
                let (page, ids) = handle.prepare_page(*cookie, version, &directory, *budget)?;
                self.page = Some(ids);
                Ok(Reply::Listing(page))
            }
            MountRequest::Lookup { .. }
            | MountRequest::GetAttributes { .. }
            | MountRequest::Access { .. }
            | MountRequest::Open { .. }
            | MountRequest::OpenDirectory { .. }
            | MountRequest::ReadLink { .. } => Err(VfsError::Protocol),
        }
    }

    fn open_identity(
        &mut self,
        tables: &MountTables,
        node: NodeId,
        kind: HandleKind,
    ) -> Result<Identity, VfsError> {
        if let Some(ClaimAuthority::Caller(_, opened)) = &mut self.admission {
            let identity = tables.open_identity(node, kind)?;
            *opened = Some((node, identity, kind));
            Ok(identity)
        } else {
            tables.identity(node)
        }
    }

    fn node_status(
        &mut self,
        tables: &MountTables,
        identity: Identity,
    ) -> Result<(FileId, Status), VfsError> {
        let fid = identity.file;
        if self.crossing.is_some() {
            self.read_node(
                tables,
                identity,
                CrossingOperation::Status,
                |owner, read| read.mount_status(owner, fid, CrossingOperation::Status),
            )
            .map(|(status, _)| status)
        } else {
            self.read(false, |owner, request| {
                owner.prepare_mount_status(
                    request,
                    Some(fid),
                    CrossingOperation::Status,
                    |_| Ok(()),
                )
            })
            .map(|located| located.value)
        }
    }

    fn read_node<T>(
        &mut self,
        tables: &MountTables,
        identity: Identity,
        kind: CrossingOperation,
        operation: impl FnOnce(&mut Owner<'owner, D>, &mut VolumeRead<'_>) -> Result<T, ListingError>,
    ) -> Result<(T, [Option<LocationEvidence>; 2]), VfsError> {
        let (binding_root, second) = self.crossing.ok_or(VfsError::Protocol)?;
        let (opening, _) = self.admission.as_ref().ok_or(VfsError::Protocol)?.context();
        let input = CrossingInput {
            second,
            binding_root,
            file: identity.file,
            operation: kind,
            replay: tables.replay(identity.chain)?,
            opening,
            handle: None,
        };
        let outcome = self.owner.prepare_crossing(self.request, input, operation);
        self.crossing_answer(outcome, identity.file, kind)
    }

    fn read_handle<T>(
        &mut self,
        handle: &mut HandleUse<'_>,
        kind: CrossingOperation,
        operation: impl FnOnce(&mut Owner<'owner, D>, &mut VolumeRead<'_>) -> Result<T, ListingError>,
    ) -> Result<T, VfsError> {
        let (binding_root, second) = self.crossing.ok_or(VfsError::Protocol)?;
        let input = CrossingInput {
            second,
            binding_root,
            file: handle.file(),
            operation: kind,
            replay: handle.replay()?,
            opening: false,
            handle: Some(handle.locations()?),
        };
        let outcome = self.owner.prepare_crossing(self.request, input, operation);
        if outcome.finished {
            handle.finish();
        }
        self.crossing_answer(outcome, handle.file(), kind)
            .map(|(value, _)| value)
    }

    fn crossing_answer<T>(
        &mut self,
        outcome: CrossingOutcome<T>,
        file: FileId,
        operation: CrossingOperation,
    ) -> Result<(T, [Option<LocationEvidence>; 2]), VfsError> {
        let through_handle = matches!(self.admission, Some(ClaimAuthority::Handle(_)));
        self.check.crossing = true;
        if let Some(check) = outcome.check {
            let authority = self.admission.take().ok_or(VfsError::Protocol)?;
            let decision = CrossingDecision {
                file,
                operation,
                outcome: outcome.answer.as_ref().map(|_| ()).map_err(|error| *error),
                component: None,
            };
            self.check.read = Some(ReadFence::Crossing(
                check,
                decision,
                authority,
                outcome.finished,
            ));
        } else if outcome.answer.is_ok() {
            return Err(VfsError::Protocol);
        }
        outcome
            .answer
            .map(|value| (value, outcome.locations))
            .map_err(|error| {
                self.stop |= lasting_refusal(error);
                if through_handle {
                    handle_error(error)
                } else {
                    listing_error(error)
                }
            })
    }

    /// Preserve the authority even when building the VFS reply yields a refusal.
    fn read<T>(
        &mut self,
        through_handle: bool,
        prepare: impl FnOnce(
            &mut Owner<'owner, D>,
            &ListingRequest<'_>,
        ) -> Result<UncheckedRead<T>, LocatedError>,
    ) -> Result<Located<T>, VfsError> {
        self.check = AnswerCheck::from_read();
        let verdict = prepare(self.owner, self.request).and_then(|read| {
            let (result, check) = read.into_unchecked_parts();
            self.check.read_refusal = result.is_err();
            self.check.read = Some(ReadFence::Legacy(check));
            result
        });
        verdict.map_err(|failure| {
            self.stop |= lasting_refusal(failure.error);
            if through_handle {
                handle_error(failure.error)
            } else {
                listing_error(failure.error)
            }
        })
    }
}

fn check_extensions(extensions: &Extensions) -> Result<(), VfsError> {
    if extensions.first_unknown_critical(&[]).is_some() {
        return Err(VfsError::NotSupported);
    }
    Ok(())
}

fn check_open(open: &Open) -> Result<(), VfsError> {
    if open.stream.is_some() || open.share.bits() != ShareAccess::ALL {
        return Err(VfsError::NotSupported);
    }
    if matches!(open.access, AccessMode::Write | AccessMode::ReadWrite)
        || open.flags.bits() & (OpenFlags::TRUNCATE | OpenFlags::APPEND) != 0
    {
        return Err(VfsError::ReadOnly);
    }
    if let Some(error) = open.refusal() {
        return Err(error);
    }
    if open.access != AccessMode::Read || open.flags.bits() & OpenFlags::DIRECTORY != 0 {
        return Err(VfsError::NotSupported);
    }
    Ok(())
}

pub(super) fn draw_nonce(random: &dyn Rng) -> Result<u128, VfsError> {
    let mut bytes = [0; 16];
    random.fill(&mut bytes).map_err(|_| VfsError::Protocol)?;
    Ok(u128::from_be_bytes(bytes))
}

fn opened_location<T>(opened: &Located<T>) -> LocationEvidence {
    LocationEvidence {
        read_write_id: Some(opened.volume),
        read_only_id: opened.read_only_id,
        server: Some(opened.server),
    }
}

fn require_location(evidence: LocationEvidence) -> Result<(), ListingError> {
    evidence.require_complete().map_err(location_error)
}

fn compare_location(
    handle: &mut HandleUse<'_>,
    evidence: LocationEvidence,
) -> Result<(), ListingError> {
    handle.check_location(evidence).map_err(location_error)
}

fn location_error(error: VfsError) -> ListingError {
    match error {
        VfsError::Stale => ListingError::VolumeMismatch,
        _ => ListingError::Protocol(Error {
            procedure: Procedure::GetEntryByName,
            field: "incarnation evidence",
            kind: ErrorKind::Offline,
        }),
    }
}

pub(super) const fn wrong_directory_kind(kind: ObjectKind) -> VfsError {
    match kind {
        ObjectKind::Link => VfsError::NotSupported,
        ObjectKind::File => VfsError::NotADirectory,
        ObjectKind::Directory => VfsError::Protocol,
    }
}

fn extent(status: Status) -> Result<(u64, ironafs_proto::DataVersion), VfsError> {
    status.extent().ok_or(VfsError::Protocol)
}

fn node_kind(status: Status) -> Result<NodeKind, VfsError> {
    match status.kind() {
        ObjectKind::File => Ok(NodeKind::File),
        ObjectKind::Directory => Ok(NodeKind::Directory),
        ObjectKind::Link if status.link_kind(None) == Some(LinkKind::SymbolicLink) => {
            Ok(NodeKind::SymbolicLink)
        }
        ObjectKind::Link => Err(VfsError::NotSupported),
    }
}

fn attributes(node: NodeId, status: Status) -> Result<Attributes, VfsError> {
    let (length, version) = extent(status)?;
    Ok(Attributes {
        node,
        kind: node_kind(status)?,
        size: FileSize::new(length)?,
        links: status.link_count(),
        mode: Mode::new(status.permissions())?,
        owner: Displayed::Unmapped,
        group: Displayed::Unmapped,
        accessed: None,
        modified: status.client_mtime().map_err(|_| VfsError::Protocol)?,
        changed: None,
        created: None,
        data_version: version.0,
        status_change: StatusChange::None,
        promise: Promise::none(),
        extensions: Extensions::new(),
    })
}

#[cfg(test)]
mod tests;
