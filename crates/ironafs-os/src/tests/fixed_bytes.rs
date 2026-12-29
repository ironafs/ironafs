// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixed-width byte extraction shared by the fixed-width validator
//! fixtures and their fuzz targets.

/// Copies up to `WIDTH` bytes from `input` into a zero-filled array.
/// Bytes past `input.len()` read as zero; bytes past `WIDTH` are not read.
pub(crate) fn fixed_bytes<const WIDTH: usize>(input: &[u8]) -> [u8; WIDTH] {
    let mut bytes = [0; WIDTH];
    for (slot, byte) in bytes.iter_mut().zip(input) {
        *slot = *byte;
    }
    bytes
}
