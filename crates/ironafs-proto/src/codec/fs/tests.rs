// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Classification of the wire link kind.

use alloc::format;

use super::*;
use crate::{Uniquifier, Vnode, VolumeId};

#[test]
fn any_execute_bit_classifies_a_wire_link_without_text() {
    let mut status = Status {
        kind: ObjectKind::Link,
        links: 1,
        extent: None,
        owner: DisplayId(0),
        group: DisplayId(0),
        masks: [8, 8],
        mode: 0,
        mode_high_bits: 0,
        mtime: client_mtime(0),
    };
    for bit in [0o100, 0o010, 0o001] {
        status.mode = 0o644 | bit;
        assert_eq!(status.link_kind(None), Some(LinkKind::SymbolicLink));
        assert_eq!(
            status.link_kind(Some(b"#volume.")),
            Some(LinkKind::SymbolicLink)
        );
    }
    status.mode = 0o4644;
    assert_eq!(status.link_kind(None), None);
    assert_eq!(
        status.link_kind(Some(b"#volume.")),
        Some(LinkKind::MountPoint)
    );
    assert_eq!(
        status.link_kind(Some(b"./file")),
        Some(LinkKind::Unrecognized)
    );
    status.kind = ObjectKind::File;
    status.mode = 0o755;
    assert_eq!(status.link_kind(Some(b"#volume.")), None);
}

#[test]
fn mount_text_requires_a_marker_names_and_final_dot() {
    let label = "a".repeat(63);
    let cell = format!("{label}.{label}.{label}.{}", "b".repeat(61));
    assert_eq!(cell.len(), 253);
    let volume = "v".repeat(64);
    for text in [
        "#v.",
        "%v.",
        "#A-b.Example.:v.",
        &format!("%{cell}:{volume}."),
    ] {
        assert!(mount_target(text.as_bytes()).is_some(), "{text}");
    }
    for text in [
        b"".as_slice(),
        b"v.",
        b"#v",
        b"#.",
        b"#:v.",
        b"#cell:.",
        b"#cell::v.",
        b"#-cell:v.",
        b"#cell-:v.",
        b"#cell..:v.",
        b"#bad_cell:v.",
        b"#v/x.",
        b"#v\0.",
        b"#v\xff.",
        b"#v\n.",
        format!("#{volume}v.").as_bytes(),
        format!("#{label}a:v.").as_bytes(),
        format!("#{cell}b:v.").as_bytes(),
    ] {
        assert!(mount_target(text).is_none(), "{text:?}");
    }
}

#[test]
fn lab_mount_target_requires_read_write_and_no_cell() {
    assert_eq!(
        read_write_mount_target(b"%Exact."),
        Some(b"Exact".as_slice())
    );
    for text in [
        b"#Exact.".as_slice(),
        b"%cell:Exact.",
        b"%Exact",
        b"%Ex/act.",
        b"%Ex\0act.",
        b"%Ex act.",
    ] {
        assert_eq!(read_write_mount_target(text), None, "{text:?}");
    }
}

#[test]
fn mount_text_plan_checks_length_and_encodes_the_whole_text_count() {
    let mut reply = StatusReply {
        fid: FileId {
            volume: VolumeId(1),
            vnode: Vnode(2),
            uniquifier: Uniquifier(3),
        },
        status: Status {
            kind: ObjectKind::Link,
            links: 1,
            extent: None,
            owner: DisplayId(0),
            group: DisplayId(0),
            masks: [8, 8],
            mode: 0o644,
            mode_high_bits: 0,
            mtime: client_mtime(0),
        },
        callback: [0; PROMISE_SIZE],
        volume_sync: [0; SYNC_SIZE],
    };
    for length in [0, 4096] {
        reply.status.extent = Some((length, DataVersion(1)));
        let error = FetchPlan::for_mount_text(reply).unwrap_err();
        assert_eq!(error.kind, ErrorKind::ReplyInvalid);
    }
    reply.status.extent = Some((4095, DataVersion(1)));
    let plan = FetchPlan::for_mount_text(reply).unwrap();
    assert_eq!(plan.data_cap(), 4095);
    let bytes = plan.encode().unwrap();
    assert_eq!(&bytes[20..24], &0_u32.to_be_bytes());
    assert_eq!(&bytes[28..32], &999_999_999_u32.to_be_bytes());
    reply.status.mode |= 0o100;
    assert_eq!(
        FetchPlan::for_mount_text(reply).unwrap_err().kind,
        ErrorKind::FetchObjectMismatch
    );
}
