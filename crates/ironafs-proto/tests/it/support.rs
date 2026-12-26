// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared fixture loading and wire-word replacement.

use std::fs;
use std::path::Path;

#[track_caller]
pub(super) fn capture(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    let text = fs::read_to_string(path).unwrap_or_else(|error| panic!("{name}: {error}"));
    fixture(&text)
}

#[track_caller]
pub(super) fn fixture(text: &str) -> Vec<u8> {
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .flat_map(|line| {
            assert!(line.len().is_multiple_of(2));
            (0..line.len())
                .step_by(2)
                .map(|at| u8::from_str_radix(line.get(at..at + 2).unwrap(), 16).unwrap())
        })
        .collect()
}

pub(super) fn put_word(bytes: &mut [u8], word: usize, value: u32) {
    bytes[word * 4..][..4].copy_from_slice(&value.to_be_bytes());
}
