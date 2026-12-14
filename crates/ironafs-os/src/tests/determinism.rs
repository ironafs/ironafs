// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Repeatability of a validator's complete check, shared with the fuzz targets.

/// Runs the check twice on the same input and returns the first result.
///
/// # Panics
///
/// Panics if the two results differ.
#[track_caller]
pub(crate) fn check_twice<T: PartialEq>(input: &[u8], mut check: impl FnMut(&[u8]) -> T) -> T {
    let first = check(input);
    let second = check(input);
    assert!(first == second, "the same input gave another result");
    first
}
