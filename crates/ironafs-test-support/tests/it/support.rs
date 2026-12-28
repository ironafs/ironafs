// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the scripted core's tests share: callers, nodes, a full scripted
//! tree (directories, files with per-context bytes, symbolic link, set-uid
//! file and special/device entry), envelopes, and assertion helpers.

use std::num::NonZeroU32;
use std::sync::Arc;

use ironafs_test_support::{Flag, ScriptedCore, SeededClock};
use ironafs_time::{AwakeInstant, BootInstant, Clock, Stamp, WallTime};
use ironafs_vfs::{
    AccessMask, AccessMode, Ack, Attestation, Attributes, BindingId, Completion, ContextId,
    Disposition, Effects, Envelope, Event, Extensions, FileSize, FsStatistics, Invalidation,
    LinkTarget, MAX_NAME_BYTES, Mode, Name, NodeId, NodeKind, Open, OpenFlags, OpenTarget,
    Overflow, Promise, PromiseScope, Reply, RequestId, Revision, ShareAccess, StatusChange,
    VfsError,
};

pub(crate) const ALICE: Attestation = Attestation::FuseUid { uid: 1000 };
pub(crate) const BOB: Attestation = Attestation::FuseUid { uid: 1001 };
pub(crate) const ALICE_CTX: ContextId = ContextId(1);
pub(crate) const BOB_CTX: ContextId = ContextId(2);

pub(crate) const ROOT: NodeId = NodeId(1);
pub(crate) const SUBDIR: NodeId = NodeId(2);
pub(crate) const FILE: NodeId = NodeId(10);
pub(crate) const SUID_FILE: NodeId = NodeId(11);
pub(crate) const SYMLINK: NodeId = NodeId(12);
pub(crate) const DEVICE: NodeId = NodeId(13);
pub(crate) const SECRET_FILE: NodeId = NodeId(14);
pub(crate) const NO_READ_FILE: NodeId = NodeId(15);

pub(crate) const ALICE_BYTES: &[u8] = b"alice-view-of-shared-file";
pub(crate) const BOB_BYTES: &[u8] = b"bob-bytes";
pub(crate) const SUID_BYTES: &[u8] = b"#!/bin/sh\n";
pub(crate) const LINK_TARGET: &[u8] = b"../target/file";

pub(crate) const DATA: Effects = Effects {
    data: true,
    ..Effects::NONE
};

#[track_caller]
pub(crate) fn name(bytes: &[u8]) -> Name {
    Name::new(bytes).unwrap()
}

#[track_caller]
pub(crate) fn stamp() -> Stamp {
    let clock = SeededClock::starting_at(
        BootInstant::from_nanos(100),
        AwakeInstant::from_nanos(100),
        WallTime::from_unix(1_700_000_000, 0).unwrap(),
    );
    clock.sample().unwrap()
}

pub(crate) fn envelope(binding: BindingId, request: u64) -> Envelope {
    envelope_with(binding, request, Extensions::new(), Flag::default())
}

pub(crate) fn envelope_with(
    binding: BindingId,
    request: u64,
    extensions: Extensions,
    cancel: Flag,
) -> Envelope {
    Envelope {
        binding,
        ingress: ironafs_vfs::Ingress {
            request: RequestId(request),
            arrival: stamp(),
            cancel: Arc::new(cancel),
        },
        extensions,
    }
}

pub(crate) fn attrs(node: NodeId, kind: NodeKind, mode_bits: u32, size: u64) -> Attributes {
    let time = WallTime::from_unix(1_700_000_000, 0).unwrap();
    Attributes {
        node,
        kind,
        size: FileSize::new(size).unwrap(),
        links: if kind == NodeKind::Directory { 2 } else { 1 },
        mode: Mode::new(mode_bits).unwrap(),
        owner: ironafs_vfs::Displayed::Posix(NonZeroU32::new(1000).unwrap()),
        group: ironafs_vfs::Displayed::Unmapped,
        accessed: Some(time),
        modified: time,
        changed: Some(time),
        created: Some(time),
        data_version: 1,
        status_change: StatusChange::None,
        promise: Promise::callback(PromiseScope::Status),
        extensions: Extensions::new(),
    }
}

pub(crate) fn sample_statistics() -> FsStatistics {
    FsStatistics {
        block_size: 4096,
        total_blocks: 100_000,
        free_blocks: 60_000,
        available_blocks: 50_000,
        total_files: 10_000,
        free_files: 8_000,
        name_bytes: u32::try_from(MAX_NAME_BYTES).unwrap(),
        extensions: Extensions::new(),
    }
}

pub(crate) fn open_read(target: OpenTarget) -> Open {
    Open {
        target,
        disposition: Disposition::Open,
        access: AccessMode::Read,
        share: ShareAccess::from_bits(ShareAccess::ALL).unwrap(),
        flags: OpenFlags::from_bits(0).unwrap(),
        mode: None,
        stream: None,
    }
}

/// Scripts a tree with root, a subdirectory, a regular file with different
/// bytes per context, a set-uid file (`0o4755`), a symbolic link, a
/// special/device entry, a file Bob cannot read, and `FsStatistics`.
pub(crate) fn populate_tree(core: &ScriptedCore) {
    core.script_context(ALICE, ALICE_CTX);
    core.script_context(BOB, BOB_CTX);

    core.script_directory(attrs(ROOT, NodeKind::Directory, 0o755, 0))
        .unwrap();
    core.script_directory(attrs(SUBDIR, NodeKind::Directory, 0o755, 0))
        .unwrap();
    core.script_file(
        attrs(FILE, NodeKind::File, 0o644, 0),
        b"default-bytes".to_vec(),
    )
    .unwrap();
    core.script_file_bytes(FILE, ALICE_CTX, ALICE_BYTES.to_vec())
        .unwrap();
    core.script_file_bytes(FILE, BOB_CTX, BOB_BYTES.to_vec())
        .unwrap();
    core.script_file(
        attrs(SUID_FILE, NodeKind::File, 0o4755, 0),
        SUID_BYTES.to_vec(),
    )
    .unwrap();
    core.script_symlink(
        attrs(SYMLINK, NodeKind::SymbolicLink, 0o777, 0),
        LinkTarget::new(LINK_TARGET).unwrap(),
    )
    .unwrap();
    core.script_special(attrs(DEVICE, NodeKind::Special, 0o600, 0))
        .unwrap();
    core.script_file(
        attrs(SECRET_FILE, NodeKind::File, 0o600, 0),
        b"top-secret".to_vec(),
    )
    .unwrap();
    core.script_file(
        attrs(NO_READ_FILE, NodeKind::File, 0o600, 0),
        b"private".to_vec(),
    )
    .unwrap();

    core.script_link(ROOT, name(b"dir"), SUBDIR).unwrap();
    core.script_link(ROOT, name(b"file"), FILE).unwrap();
    core.script_link(ROOT, name(b"suid"), SUID_FILE).unwrap();
    core.script_link(ROOT, name(b"link"), SYMLINK).unwrap();
    core.script_link(ROOT, name(b"dev"), DEVICE).unwrap();
    core.script_link(ROOT, name(b"noread"), NO_READ_FILE)
        .unwrap();
    core.script_link(SUBDIR, name(b"secret"), SECRET_FILE)
        .unwrap();

    // Bob has no rights on SECRET_FILE, NO_READ_FILE or SUBDIR.
    core.script_access(SECRET_FILE, BOB_CTX, AccessMask::from_bits(0).unwrap());
    core.script_access(NO_READ_FILE, BOB_CTX, AccessMask::from_bits(0).unwrap());
    core.script_access(SUBDIR, BOB_CTX, AccessMask::from_bits(0).unwrap());

    core.script_statistics(sample_statistics());
}

#[track_caller]
pub(crate) fn node_event(core: &ScriptedCore, binding: BindingId) -> Invalidation {
    match core.next_event(binding) {
        Some(Event::Node(invalidation)) => invalidation,
        other => panic!("expected a node event, got {other:?}"),
    }
}

#[track_caller]
pub(crate) fn overflow_event(core: &ScriptedCore, binding: BindingId) -> Overflow {
    match core.next_event(binding) {
        Some(Event::Overflow(overflow)) => overflow,
        other => panic!("expected an overflow, got {other:?}"),
    }
}

pub(crate) fn ack_node(core: &ScriptedCore, binding: BindingId, node: NodeId, revision: Revision) {
    core.ack(binding, Ack::Node { node, revision });
}

pub(crate) fn ack_overflow(core: &ScriptedCore, binding: BindingId, revision: Revision) {
    core.ack(binding, Ack::Overflow { revision });
}

pub(crate) fn completions(
    core: &ScriptedCore,
) -> impl Fn(BindingId) -> Option<(RequestId, Completion)> {
    |binding| core.next_completion(binding)
}

#[track_caller]
pub(crate) fn take_ok(
    next: &dyn Fn(BindingId) -> Option<(RequestId, Completion)>,
    binding: BindingId,
    expected_request: u64,
) -> (Reply, Vec<u32>) {
    let (id, completion) = next(binding).expect("expected a completion");
    assert_eq!(id, RequestId(expected_request));
    let tags = completion.ignored_extensions.tags().to_vec();
    match completion.outcome {
        Ok(reply) => (reply, tags),
        Err(error) => panic!("expected Ok reply for req {expected_request}, got {error:?}"),
    }
}

#[track_caller]
pub(crate) fn take_err(
    next: &dyn Fn(BindingId) -> Option<(RequestId, Completion)>,
    binding: BindingId,
    expected_request: u64,
) -> (VfsError, Vec<u32>) {
    let (id, completion) = next(binding).expect("expected a completion");
    assert_eq!(id, RequestId(expected_request));
    let tags = completion.ignored_extensions.tags().to_vec();
    match completion.outcome {
        Err(error) => (error, tags),
        Ok(reply) => panic!("expected Err for req {expected_request}, got {reply:?}"),
    }
}
