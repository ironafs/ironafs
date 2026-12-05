// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-input checks of the free-space arithmetic, shared with the fuzz target.

use crate::space::{SpaceError, available};

/// The fixture's width (ADR 0008, `fixed_width 16`): `f_bavail`, then
/// `f_frsize`, each a little-endian `u64`.
pub(super) const WIDTH: usize = 16;

/// The result in a form two runs can be compared in: the bytes, or the
/// figures an overflow reports, or none for any other error.
pub(super) type Outcome = Result<u64, Option<(u64, u64)>>;

/// Reads the fixture's two figures. Bytes past its end read as zero; bytes
/// past the width are not read.
fn figures(input: &[u8]) -> (u64, u64) {
    let mut bytes = [0; WIDTH];
    for (slot, byte) in bytes.iter_mut().zip(input) {
        *slot = *byte;
    }
    let mut blocks = [0; 8];
    let mut fragment = [0; 8];
    let (head, tail) = bytes.split_at(8);
    blocks.copy_from_slice(head);
    fragment.copy_from_slice(tail);
    (u64::from_le_bytes(blocks), u64::from_le_bytes(fragment))
}

/// Multiplies the fixture's figures once and checks the result against
/// the product stated afresh in 128-bit arithmetic, which cannot overflow
/// for two `u64`s.
#[track_caller]
fn check(input: &[u8]) -> Outcome {
    let (blocks, fragment) = figures(input);
    let product = u128::from(blocks) * u128::from(fragment);
    let wanted = u64::try_from(product).map_err(|_| Some((blocks, fragment)));
    let got = match available(blocks, fragment) {
        Ok(bytes) => Ok(bytes),
        Err(SpaceError::Overflow { blocks, fragment }) => Err(Some((blocks, fragment))),
        // The arithmetic's one error is the overflow; any other fails below.
        Err(_) => Err(None),
    };
    assert!(
        got == wanted,
        "the arithmetic returned {got:?} where the product gives {wanted:?}"
    );
    got
}

/// Multiplies the fixture's figures twice, checking each result, and
/// returns it.
///
/// # Panics
///
/// Panics if a result differs from the product stated afresh, an overflow
/// reports other figures, or the two runs differ.
#[track_caller]
pub(super) fn check_input(input: &[u8]) -> Outcome {
    let first = check(input);
    let second = check(input);
    assert!(first == second, "the same input gave another result");
    first
}
