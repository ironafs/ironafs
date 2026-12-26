// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Big-endian words for the test readers and encoders.

#![cfg_attr(
    not(test),
    expect(
        clippy::unwrap_used,
        reason = "callers check the frame extent before reading words"
    )
)]

pub(crate) fn word(bytes: &[u8], index: usize) -> u32 {
    u32::from_be_bytes(
        bytes
            .get(index * 4..)
            .unwrap()
            .first_chunk()
            .copied()
            .unwrap(),
    )
}

pub(crate) fn words(values: impl IntoIterator<Item = u32>) -> Vec<u8> {
    values.into_iter().flat_map(u32::to_be_bytes).collect()
}

pub(crate) fn put_word(bytes: &mut [u8], index: usize, value: u32) {
    bytes
        .get_mut(index * 4..)
        .unwrap()
        .first_chunk_mut::<4>()
        .unwrap()
        .copy_from_slice(&value.to_be_bytes());
}
