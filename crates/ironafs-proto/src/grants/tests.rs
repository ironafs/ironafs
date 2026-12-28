// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Grant decisions over every standard mask and varied unknown bits and modes.

use super::{Afs3Rights, Decision, ObjectKind, Operation, grants_from_afs3, rights_report};

const OPERATIONS: [Operation; 6] = [
    Operation::Lookup,
    Operation::ReadDirectory,
    Operation::Search,
    Operation::Read,
    Operation::Execute,
    Operation::ReadLink,
];

#[test]
fn unknown_bits_grant_nothing() {
    for kind in [ObjectKind::File, ObjectKind::Directory, ObjectKind::Link] {
        for mask in 0..128 {
            for unknown in (7..32).map(|bit| 1 << bit).chain([!0x7f]) {
                let decorated = mask | unknown;
                for mode in [0, 0o400, 0o100, 0o777, 0o7777, u32::MAX] {
                    let bare = grants_from_afs3(kind, Afs3Rights(mask, mask), mode);
                    let equal = grants_from_afs3(kind, Afs3Rights(decorated, decorated), mode);
                    assert_eq!(equal, bare, "{kind:?}, {mask:#x}, {unknown:#x}, {mode:#o}");
                }
            }
        }
    }
}

#[test]
fn only_equal_anonymous_lookup_bit_decides_directory_operations() {
    for kind in [ObjectKind::File, ObjectKind::Directory, ObjectKind::Link] {
        for a in 0..128 {
            for b in 0..128 {
                let grants = grants_from_afs3(kind, Afs3Rights(a, b), u32::MAX);
                for operation in OPERATIONS {
                    let expected = match (kind, a == b, operation) {
                        (
                            ObjectKind::Directory,
                            true,
                            Operation::Lookup | Operation::ReadDirectory | Operation::Search,
                        ) => {
                            if a & 8 == 0 {
                                Decision::Denied
                            } else {
                                Decision::Granted
                            }
                        }
                        _ => Decision::Undecided,
                    };
                    assert_eq!(
                        grants.decision(operation),
                        expected,
                        "{kind:?}, {a}, {b}, {operation:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn rights_report_names_exactly_the_standard_rights_in_an_agreed_mask() {
    for (bit, letter) in ['r', 'w', 'i', 'l', 'd', 'k', 'a'].into_iter().enumerate() {
        let mask = 1 << bit;
        let report = rights_report(Afs3Rights(mask, mask)).unwrap();
        assert!(report.letters().eq([letter]));
        assert!(!report.has_unknown_bits());
    }
    for bit in 7..32 {
        let mask = 1 << bit;
        let report = rights_report(Afs3Rights(mask, mask)).unwrap();
        assert!(report.letters().eq([]));
        assert!(report.has_unknown_bits(), "bit {bit}");
        assert_eq!(rights_report(Afs3Rights(8, 8 | mask)), None, "bit {bit}");
    }
    let report = rights_report(Afs3Rights(u32::MAX, u32::MAX)).unwrap();
    assert!(report.letters().eq(['r', 'w', 'i', 'l', 'd', 'k', 'a']));
    assert!(report.has_unknown_bits());
    assert_eq!(rights_report(Afs3Rights(8, 0)), None);
}

#[test]
fn directory_grants_ignore_every_mode_bit_and_require_raw_agreement() {
    let kind = ObjectKind::Directory;
    let unknown = (1 << 7) | (1 << 19) | (1 << 31);
    let alternate = (1 << 9) | (1 << 19) | (1 << 31);
    for (a, b, expected) in [
        (8, 8, Decision::Granted),
        (0, 0, Decision::Denied),
        (7, 7, Decision::Denied),
        (8 | unknown, 8 | unknown, Decision::Granted),
        (unknown, unknown, Decision::Denied),
        (8, 8 | unknown, Decision::Undecided),
        (8 | unknown, 8, Decision::Undecided),
        (8 | unknown, 8 | alternate, Decision::Undecided),
    ] {
        for mode in (0..=0o7777).chain((12..32).map(|bit| 1 << bit)) {
            let grants = grants_from_afs3(kind, Afs3Rights(a, b), mode);
            for operation in [
                Operation::Lookup,
                Operation::ReadDirectory,
                Operation::Search,
            ] {
                assert_eq!(
                    grants.decision(operation),
                    expected,
                    "{a:#x}, {b:#x}, {mode:#o}"
                );
            }
        }
    }
    assert_eq!(rights_report(Afs3Rights(8 | unknown, 8 | alternate)), None);
}

#[test]
fn granted_operations_with_any_mode_are_a_subset_of_full_mode() {
    for kind in [ObjectKind::File, ObjectKind::Directory, ObjectKind::Link] {
        for masks in [
            Afs3Rights(9, 9),
            Afs3Rights(0, 0),
            Afs3Rights(9, 0),
            Afs3Rights(u32::MAX, u32::MAX),
        ] {
            let full = grants_from_afs3(kind, masks, 0o7777);
            for mode in (0..=0o7777)
                .chain((12..32).map(|bit| 1 << bit))
                .chain([u32::MAX])
            {
                let grants = grants_from_afs3(kind, masks, mode);
                for operation in OPERATIONS {
                    if grants.decision(operation) == Decision::Granted {
                        assert_eq!(
                            full.decision(operation),
                            Decision::Granted,
                            "{kind:?}, {masks:?}, {mode:#o}, {operation:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn mount_text_denial_requires_a_no_execute_link_and_agreed_masks() {
    for (kind, masks, mode, expected) in [
        (ObjectKind::Link, Afs3Rights(0, 0), 0o644, Decision::Denied),
        (
            ObjectKind::Link,
            Afs3Rights(8, 8),
            0o644,
            Decision::Undecided,
        ),
        (
            ObjectKind::Link,
            Afs3Rights(0, 8),
            0o644,
            Decision::Undecided,
        ),
        (
            ObjectKind::Link,
            Afs3Rights(8, 0),
            0o644,
            Decision::Undecided,
        ),
        (
            ObjectKind::Link,
            Afs3Rights(0, 0),
            0o645,
            Decision::Undecided,
        ),
        (
            ObjectKind::File,
            Afs3Rights(0, 0),
            0o644,
            Decision::Undecided,
        ),
        (
            ObjectKind::Directory,
            Afs3Rights(0, 0),
            0o644,
            Decision::Undecided,
        ),
    ] {
        assert_eq!(
            grants_from_afs3(kind, masks, mode).decision(Operation::ReadMountText),
            expected,
            "{kind:?}, {masks:?}, {mode:#o}"
        );
    }
}
