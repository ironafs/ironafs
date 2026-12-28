// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared fixture loading and wire-word replacement.

use std::path::Path;

pub(super) use ironafs_test_support::wire::fixture;
use ironafs_test_support::wire::read_fixture;

#[track_caller]
pub(super) fn capture(name: &str) -> Vec<u8> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    read_fixture(&directory, name)
}

pub(super) use super::invariants::wire::put_word;
