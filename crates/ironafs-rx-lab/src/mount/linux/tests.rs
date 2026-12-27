// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Linux process and mount-table guards.

use super::*;

#[test]
fn child_status_refuses_any_retained_privilege() {
    let ids = ChildIds {
        uid: 12345,
        gid: 23456,
    };
    let status = [
        "Uid:\t12345\t12345\t12345\t12345",
        "Gid:\t23456\t23456\t23456\t23456",
        "Groups:\t",
        "CapInh:\t0000000000000000",
        "CapPrm:\t0000000000000000",
        "CapEff:\t0000000000000000",
        "CapBnd:\t0000000000000000",
        "CapAmb:\t0000000000000000",
        "NoNewPrivs:\t1",
    ];
    check_child_status(&status.join("\n"), ids).unwrap();
    for (line, original) in status.into_iter().enumerate() {
        let mut changed = status;
        let (name, _) = original.split_once(':').unwrap();
        let bad = format!("{name}: 0 0 0 0");
        changed[line] = &bad;
        assert_eq!(
            check_child_status(&changed.join("\n"), ids)
                .unwrap_err()
                .kind(),
            io::ErrorKind::PermissionDenied,
            "{name}"
        );
    }
}

#[test]
fn mountinfo_preserves_escaped_paths_and_detects_propagation() {
    let table = b"1 2 0:1 / /tmp/a\\040b rw,nosuid,nodev - tmpfs tmpfs rw\n2 1 0:2 / /other rw shared:8 - tmpfs tmpfs rw\n";
    let entries: Vec<_> = mount_entries(table).unwrap().collect();
    assert_eq!(
        entries,
        [
            MountEntry {
                id: 1,
                path: b"/tmp/a\\040b",
                options: b"rw,nosuid,nodev",
                filesystem: b"tmpfs",
                source: b"tmpfs",
                has_optional_fields: false
            },
            MountEntry {
                id: 2,
                path: b"/other",
                options: b"rw",
                filesystem: b"tmpfs",
                source: b"tmpfs",
                has_optional_fields: true
            }
        ]
    );
    assert_eq!(
        mount_entries(b"").err().unwrap().kind(),
        io::ErrorKind::InvalidData
    );
}

#[test]
fn zero_uid_or_gid_is_refused() {
    ChildIds {
        uid: 12345,
        gid: 23456,
    }
    .check()
    .unwrap();
    for ids in [
        ChildIds { uid: 0, gid: 23456 },
        ChildIds { uid: 12345, gid: 0 },
        ChildIds { uid: 0, gid: 0 },
    ] {
        assert_eq!(
            ids.check().unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
    }
}

#[test]
fn detach_requires_the_recorded_id_type_and_source() {
    let target = Path::new("/tmp/a b");
    let ours = b"12 1 0:2 / /tmp/a\\040b rw - fuse ironafs rw";
    assert!(mount_at_in(ours, target).unwrap().may_detach(12).unwrap());
    for table in [
        b"13 1 0:2 / /tmp/a\\040b rw - fuse ironafs rw".as_slice(),
        b"12 1 0:2 / /tmp/a\\040b rw - fuse other rw",
        b"12 1 0:2 / /tmp/a\\040b rw - tmpfs ironafs rw",
        b"12 1 0:2 / /tmp/a\\040b rw - fuse ironafs rw\n13 12 0:3 / /tmp/a\\040b rw - tmpfs tmpfs rw",
    ] {
        assert_eq!(
            mount_at_in(table, target).unwrap().may_detach(12).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
    }
    assert!(
        !mount_at_in(ours, Path::new("/other"))
            .unwrap()
            .may_detach(12)
            .unwrap()
    );
    for table in [
        b"id 1 0:2 / /tmp/a\\040b rw - fuse ironafs rw".as_slice(),
        b"12 1 0:2 / /tmp/a\\040b rw - fuse ironafs",
    ] {
        assert_eq!(
            mount_at_in(table, target).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }
}
