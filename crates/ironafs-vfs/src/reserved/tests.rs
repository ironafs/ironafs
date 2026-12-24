// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the refusal of reserved operations.

use super::Reserved;
use crate::VfsError;

/// The kind's position. A new kind does not compile until it has one here,
/// and the test then needs a case for it.
const fn kind(reserved: Reserved) -> usize {
    match reserved {
        Reserved::CopyRange { .. } => 0,
        Reserved::Allocate => 1,
        Reserved::Punch => 2,
        Reserved::ExtendedAttributeWrite => 3,
        Reserved::NamedStream => 4,
        Reserved::RenameFlags { .. } => 5,
    }
}

#[test]
fn every_reserved_refused_as_not_supported() {
    let rename = |no_replace, exchange| Reserved::RenameFlags {
        no_replace,
        exchange,
    };
    let mut seen = [false; 6];
    for reserved in [
        Reserved::CopyRange { clone: false },
        Reserved::CopyRange { clone: true },
        Reserved::Allocate,
        Reserved::Punch,
        Reserved::ExtendedAttributeWrite,
        Reserved::NamedStream,
        rename(false, false),
        rename(true, false),
        rename(false, true),
        rename(true, true),
    ] {
        assert_eq!(reserved.refusal(), VfsError::NotSupported, "{reserved:?}");
        seen[kind(reserved)] = true;
    }
    assert_eq!(seen, [true; 6]);
}
