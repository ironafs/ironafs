// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Clean controls isolating the two kinds of access.

use super::{Cases, KEYED, TABLE_PAIR, shared_fixture};
use crate::deps::purpose::Purposes;
use crate::fixture;

#[test]
fn shared_layout_accepts_both_named_targets() {
    let dir = fixture::test_dir("shared-purpose-layout").unwrap();
    let mut output = Vec::new();
    let mut fixture = shared_fixture();
    fixture.file("ironafs-crypto", KEYED, Some("pub(crate) struct Core;"));
    Cases {
        dir: &dir,
        output: &mut output,
    }
    .check("B01/shared", &fixture, &TABLE_PAIR, &[])
    .unwrap();
    fixture::remove_dir(&dir).unwrap();
}

#[test]
fn declared_private_prerequisite_is_available_to_its_algorithm_file() {
    let dir = fixture::test_dir("private-prerequisite").unwrap();
    let mut output = Vec::new();
    let mut fixture = shared_fixture();
    fixture.file("ironafs-crypto", "tests/it/helper.rs", Some(""));
    let table = Purposes {
        joint_tests: &[],
        ..TABLE_PAIR
    };
    Cases {
        dir: &dir,
        output: &mut output,
    }
    .check("B09/forward", &fixture, &table, &[])
    .unwrap();
    fixture::remove_dir(&dir).unwrap();
}
