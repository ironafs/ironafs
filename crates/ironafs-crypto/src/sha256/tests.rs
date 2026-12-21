// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! State and padding invariants for SHA-256.

use super::{LengthError, State};

const MAX_MESSAGE_BYTES: u64 = (1 << 61) - 1;

#[test]
fn update_refuses_byte_over_limit_without_changing_state() {
    let mut state = State::new();
    state.byte_count = MAX_MESSAGE_BYTES.to_le_bytes();
    state.block.fill(0xa5);
    let (chaining, block, byte_count) = (state.chaining, state.block, state.byte_count);

    assert_eq!(state.update(&[0x5a]), Err(LengthError));
    assert_eq!(
        state.chaining, chaining,
        "refusal changed the chaining value"
    );
    assert_eq!(state.block, block, "refusal changed the block buffer");
    assert_eq!(state.byte_count, byte_count, "refusal changed the count");
}

#[test]
fn update_accepts_byte_that_reaches_limit() {
    let mut state = State::new();
    state.byte_count = (MAX_MESSAGE_BYTES - 1).to_le_bytes();

    assert_eq!(state.update(&[0x5a]), Ok(()));
    assert_eq!(state.byte_count, MAX_MESSAGE_BYTES.to_le_bytes());
    assert_eq!(state.block.last_chunk::<2>(), Some(&[0x5a, 0]));
}

#[test]
fn padding_encodes_the_full_big_endian_bit_count() {
    let mut state = State::new();
    state.byte_count = ((1_u64 << 32) + 5).to_le_bytes();
    state.block.fill(0xa5);

    let (first, second) = state.final_blocks();
    assert_eq!(first.last_chunk::<8>(), Some(&[0, 0, 0, 8, 0, 0, 0, 0x28]));
    assert_eq!(second, None);
}

#[test]
fn finalize_leaves_state_available_to_its_owner() {
    let mut state = State::new();
    state.update(b"AFS").unwrap();

    let digest = state.finalize();
    assert_eq!(state.chaining, digest);
    assert_eq!(state.byte_count, 3_u64.to_le_bytes());
    assert_eq!(state.block.first_chunk::<3>(), Some(b"AFS"));
}
