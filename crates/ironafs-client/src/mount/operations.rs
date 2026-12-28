// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Admission and request-local reply construction for mount operations.

use ironafs_proto::{
    Error, ErrorKind, ObjectKind, Procedure,
    fs::{FetchPlan, LinkKind, Status},
};
use ironafs_time::Rng;
use ironafs_vfs::{
    AccessMask, AccessMode, Attributes, Displayed, Extensions, FileSize, Mode, NodeId, NodeKind,
    Open, OpenFlags, OpenTarget, Promise, ReadData, Reply, ShareAccess, StatusChange, VfsError,
};

use crate::{
    Datagram, ListingError, ListingRequest, Located, LocatedError, LocationEvidence, Owner,
    ReadCheck, UncheckedRead,
    mount_tables::{
        MountTables,
        handles::{HandleUse, KeptRight},
    },
    owner::check_mount_link_length,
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
    pub(super) check: AnswerCheck,
    pub(super) stop: bool,
}

/// The path that decided the answer and any authority it obtained.
#[derive(Default)]
pub(super) struct AnswerCheck {
    from_read: bool,
    read: Option<ReadCheck>,
}

impl AnswerCheck {
    pub(super) const fn from_read() -> Self {
        Self {
            from_read: true,
            read: None,
        }
    }

    /// Refuse to publish an object answer without the authority to check it.
    pub(super) fn hold(
        self,
        outcome: Result<Reply, VfsError>,
        tables: &mut MountTables,
    ) -> (Result<Reply, VfsError>, Option<ReadCheck>) {
        if !needs_read_check(&outcome) || !self.from_read && outcome.is_err() {
            return (outcome, None);
        }
        if self.read.is_some() {
            return (outcome, self.read);
        }
        let _ = tables.settle(None);
        (Err(VfsError::Protocol), None)
    }
}

impl<'a, 'owner, D: Datagram> Operations<'a, 'owner, D> {
    pub(super) fn new(
        owner: &'a mut Owner<'owner, D>,
        request: &'a ListingRequest<'a>,
        mint: &'a ironafs_vfs::Mint,
        random: &'a dyn Rng,
    ) -> Self {
        Self {
            owner,
            request,
            mint,
            random,
            check: AnswerCheck::default(),
            stop: false,
        }
    }

    pub(super) fn answer(
        &mut self,
        tables: &mut MountTables,
        extensions: &Extensions,
        op: MountRequest<'_>,
    ) -> Result<Reply, VfsError> {
        match op {
            MountRequest::Lookup { caller, .. }
            | MountRequest::GetAttributes { caller, .. }
            | MountRequest::Access { caller, .. }
            | MountRequest::Open { caller, .. }
            | MountRequest::OpenDirectory { caller, .. }
            | MountRequest::ReadLink { caller, .. } => {
                tables.check_caller(caller)?;
                check_extensions(extensions)?;
                self.caller_operation(tables, op)
            }
            MountRequest::GetInformation { handle, node }
            | MountRequest::Read { handle, node, .. }
            | MountRequest::ReadDirectory { handle, node, .. } => {
                let handle = tables.check_handle(handle)?;
                check_extensions(extensions)?;
                self.handle_operation(handle.for_node(node)?, node, &op)
            }
        }
    }

    fn caller_operation(
        &mut self,
        tables: &mut MountTables,
        operation: MountRequest<'_>,
    ) -> Result<Reply, VfsError> {
        match operation {
            MountRequest::Lookup { parent, name, .. } => {
                let fid = tables.node(parent)?;
                let (child, status) = self
                    .read(false, |owner, request| {
                        owner.prepare_lookup(request, fid, name.as_bytes(), true)
                    })?
                    .value
                    .ok_or(VfsError::NotFound)?;
                let mut entry = attributes(parent, status)?;
                entry.node = tables.prepare_lookup(child)?;
                Ok(Reply::Entry(entry))
            }
            MountRequest::GetAttributes { node, .. } => {
                let fid = tables.node(node)?;
                let (_, status) = self
                    .read(false, |owner, request| {
                        owner.prepare_mount_status(request, Some(fid), false, |_| Ok(()))
                    })?
                    .value;
                Ok(Reply::Attributes(attributes(node, status)?))
            }
            MountRequest::Access { node, mask, .. } => {
                let fid = tables.node(node)?;
                if mask.bits() & AccessMask::WRITE != 0 {
                    return Err(VfsError::ReadOnly);
                }
                if mask.bits() != 0 {
                    return Err(VfsError::Access);
                }
                let (_, status) = self
                    .read(false, |owner, request| {
                        owner.prepare_mount_status(request, Some(fid), false, |_| Ok(()))
                    })?
                    .value;
                let (length, _) = extent(status)?;
                let plan = if node_kind(status)? == NodeKind::SymbolicLink {
                    check_mount_link_length(length)
                } else {
                    FetchPlan::new(fid, status.kind(), length, 0).map(|_| ())
                };
                plan.map_err(|error| listing_error(ListingError::Plan(error)))?;
                Ok(Reply::Done)
            }
            MountRequest::Open { open, .. } => {
                let node = match &open.target {
                    OpenTarget::Node(node) => *node,
                    OpenTarget::Entry { parent, .. } => {
                        tables.node(*parent)?;
                        return Err(VfsError::NotSupported);
                    }
                };
                let fid = tables.node(node)?;
                tables.check_open_room()?;
                check_open(&open)?;
                let result = self.read(false, |owner, request| {
                    owner.prepare_range_with_location(request, fid, (0, 0), true, require_location)
                })?;
                let entry = attributes(node, result.value.1)?;
                let evidence = opened_location(&result);
                let nonce = draw_nonce(self.random)?;
                let handle =
                    tables.prepare_handle(self.mint, node, HandleKind::File, evidence, nonce)?;
                Ok(Reply::Opened {
                    handle,
                    entry,
                    created: false,
                })
            }
            MountRequest::OpenDirectory { node, .. } => {
                let fid = tables.node(node)?;
                tables.check_open_room()?;
                let result = self.read(false, |owner, request| {
                    owner.prepare_mount_status(request, Some(fid), true, require_location)
                })?;
                let (_, status) = result.value;
                if status.kind() != ObjectKind::Directory {
                    return Err(wrong_directory_kind(status.kind()));
                }
                let nonce = draw_nonce(self.random)?;
                let handle = tables.prepare_handle(
                    self.mint,
                    node,
                    HandleKind::Directory,
                    opened_location(&result),
                    nonce,
                )?;
                Ok(Reply::DirectoryOpened(handle))
            }
            MountRequest::ReadLink { node, .. } => {
                let fid = tables.node(node)?;
                let target = self.read(false, |owner, request| {
                    owner.prepare_mount_link(request, fid)
                })?;
                Ok(Reply::LinkTarget(target.value))
            }
            MountRequest::GetInformation { .. }
            | MountRequest::Read { .. }
            | MountRequest::ReadDirectory { .. } => Err(VfsError::Protocol),
        }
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
                let (_, status) = self
                    .read(true, |owner, request| {
                        owner.prepare_mount_status(request, Some(fid), false, |evidence| {
                            compare_location(&mut handle, evidence)
                        })
                    })?
                    .value;
                let kind = match handle.kind() {
                    HandleKind::File => ObjectKind::File,
                    HandleKind::Directory => ObjectKind::Directory,
                };
                if kind != status.kind() {
                    return Err(VfsError::Stale);
                }
                Ok(Reply::Attributes(attributes(node, status)?))
            }
            MountRequest::Read { range, .. } => {
                handle.check_right(KeptRight::Read)?;
                let (bytes, _) = self
                    .read(true, |owner, request| {
                        owner.prepare_range_with_location(
                            request,
                            fid,
                            (range.offset(), u64::from(range.length())),
                            true,
                            |evidence| compare_location(&mut handle, evidence),
                        )
                    })?
                    .value;
                Ok(Reply::Data(ReadData::new(bytes, Extensions::new())?))
            }
            MountRequest::ReadDirectory { cookie, budget, .. } => {
                handle.check_cookie(*cookie)?;
                let (directory, status) = self
                    .read(true, |owner, request| {
                        owner.prepare_list_with_location(request, fid, true, |evidence| {
                            compare_location(&mut handle, evidence)
                        })
                    })?
                    .value;
                let (_, version) = extent(status)?;
                Ok(Reply::Listing(
                    handle.prepare_page(*cookie, version, &directory, *budget)?,
                ))
            }
            MountRequest::Lookup { .. }
            | MountRequest::GetAttributes { .. }
            | MountRequest::Access { .. }
            | MountRequest::Open { .. }
            | MountRequest::OpenDirectory { .. }
            | MountRequest::ReadLink { .. } => Err(VfsError::Protocol),
        }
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
            self.check.read = Some(check);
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
