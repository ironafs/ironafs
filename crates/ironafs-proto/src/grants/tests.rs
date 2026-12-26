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
            for unknown_bit in 7..32 {
                let decorated = mask | (1 << unknown_bit);
                for mode in [0, 0o400, 0o100, 0o777, 0o7777, u32::MAX] {
                    let equal = grants_from_afs3(kind, Afs3Rights(decorated, decorated), mode);
                    let bare = grants_from_afs3(kind, Afs3Rights(mask, mask), 0);
                    assert_eq!(equal, bare, "{kind:?}, {mask}, {unknown_bit}, {mode}");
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
                            Operation::Lookup | Operation::ReadDirectory,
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
    let report = rights_report(Afs3Rights(u32::MAX, u32::MAX)).unwrap();
    assert!(report.letters().eq(['r', 'w', 'i', 'l', 'd', 'k', 'a']));
    assert!(report.has_unknown_bits());
    assert_eq!(rights_report(Afs3Rights(8, 0)), None);
}

#[test]
fn directory_grants_ignore_every_mode_bit_and_require_raw_agreement() {
    for bit in 0..32 {
        let mode = 1 << bit;
        let qualified = grants_from_afs3(ObjectKind::Directory, Afs3Rights(8, 8), mode);
        assert_eq!(qualified.decision(Operation::Lookup), Decision::Granted);
        let denied = grants_from_afs3(ObjectKind::Directory, Afs3Rights(0, 0), mode);
        assert_eq!(denied.decision(Operation::Lookup), Decision::Denied);
    }
    let unequal = grants_from_afs3(ObjectKind::Directory, Afs3Rights(8, 8 | (1 << 31)), 0);
    assert_eq!(unequal.decision(Operation::Lookup), Decision::Undecided);
}
