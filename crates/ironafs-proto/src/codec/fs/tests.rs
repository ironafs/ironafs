// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Classification of the wire link kind.

use alloc::format;

use super::*;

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
        assert!(is_mount_point(text.as_bytes()), "{text}");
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
        assert!(!is_mount_point(text), "{text:?}");
    }
}
