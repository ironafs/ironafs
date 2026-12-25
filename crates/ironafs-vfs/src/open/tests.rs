// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for what an open by node may ask.

use super::{AccessMode, Disposition, Open, OpenTarget};
use crate::{Mode, Name, NodeId, OpenFlags, ShareAccess, VfsError};

const DISPOSITIONS: [Disposition; 6] = [
    Disposition::Open,
    Disposition::Create,
    Disposition::CreateNew,
    Disposition::OpenOrCreate,
    Disposition::Overwrite,
    Disposition::OverwriteOrCreate,
];

fn open(target: OpenTarget, disposition: Disposition, flags: u32) -> Open {
    Open {
        target,
        disposition,
        access: AccessMode::Read,
        share: ShareAccess::from_bits(ShareAccess::ALL).unwrap(),
        flags: OpenFlags::from_bits(flags).unwrap(),
        mode: None,
        stream: None,
    }
}

#[test]
fn open_by_node_takes_only_the_disposition_open_without_truncate() {
    for disposition in DISPOSITIONS {
        for flags in 0..=OpenFlags::ALL {
            let refusal = open(OpenTarget::Node(NodeId(5)), disposition, flags).refusal();
            let opens_only = disposition == Disposition::Open && flags & OpenFlags::TRUNCATE == 0;
            let expected = if opens_only {
                None
            } else {
                Some(VfsError::OutOfRange)
            };
            assert_eq!(refusal, expected, "{disposition:?} {flags:#b}");
        }
    }
}

#[test]
fn open_by_node_is_not_refused_for_a_mode_or_a_stream() {
    let plain = open(OpenTarget::Node(NodeId(5)), Disposition::Open, 0);
    let with_mode = Open {
        mode: Some(Mode::new(0o644).unwrap()),
        ..plain.clone()
    };
    let with_stream = Open {
        stream: Some(Name::new(b"stream").unwrap()),
        ..plain
    };
    assert_eq!(with_mode.refusal(), None);
    assert_eq!(with_stream.refusal(), None);
}

#[test]
fn open_by_name_is_refused_for_no_disposition_or_flag() {
    for disposition in DISPOSITIONS {
        for flags in 0..=OpenFlags::ALL {
            let target = OpenTarget::Entry {
                parent: NodeId(1),
                name: Name::new(b"file").unwrap(),
            };
            assert_eq!(open(target, disposition, flags).refusal(), None);
        }
    }
}
