// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Portable source and record transition controls.

use std::path::{Path, PathBuf};

use super::{LINUX, cases};
use crate::fixture;

#[test]
fn mirror_transitions_match_exactly_the_sources_on_each_target() {
    let live = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = fixture::test_dir("header-mirror-source").unwrap();
    let originals = super::super::read_crate(&live.join("crates/ironafs-os")).unwrap();
    let selections = LINUX
        .iter()
        .map(|target| {
            (
                (*target).to_owned(),
                [
                    "src/unix_nodump.rs",
                    "src/unix_nodump/abi.rs",
                    "src/unix_nodump/abi/foreign.rs",
                ]
                .into_iter()
                .map(PathBuf::from)
                .collect(),
            )
        })
        .collect();
    let cases =
        cases(&live, &dir, &originals, &selections).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(cases.len(), 21);
    fixture::remove_dir(&dir).unwrap();
}
