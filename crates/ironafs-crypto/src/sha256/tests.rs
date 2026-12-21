// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! State and padding invariants for SHA-256.

use super::{BLOCK_LEN, LENGTH_OFFSET, LengthError, State};

const MAX_MESSAGE_BYTES: u64 = (1 << 61) - 1;

#[test]
fn update_refuses_byte_over_limit_without_changing_state() {
    let mut state = State::new();
    state.set_test_count(MAX_MESSAGE_BYTES);
    state.block.fill(0xa5);
    let mut control = State::new();
    control.set_test_count(MAX_MESSAGE_BYTES);
    control.block.fill(0xa5);

    assert_eq!(state.update(&[0x5a]), Err(LengthError));
    assert_eq!(
        &state.chaining, &control.chaining,
        "refusal changed the chaining value"
    );
    assert_eq!(
        &state.block, &control.block,
        "refusal changed the block buffer"
    );
    assert_eq!(
        &state.byte_count, &control.byte_count,
        "refusal changed the count"
    );
    assert_eq!(state.update(&[]), Ok(()), "empty update at the limit");
    assert_eq!(&state.block, &control.block);
    assert_eq!(&state.byte_count, &control.byte_count);
}

#[test]
fn update_accepts_byte_that_reaches_limit() {
    let mut state = State::new();
    state.set_test_count(MAX_MESSAGE_BYTES - 1);

    assert_eq!(state.update(&[0x5a]), Ok(()));
    assert_eq!(state.byte_count, MAX_MESSAGE_BYTES.to_le_bytes());
    assert_eq!(state.block.last_chunk::<2>(), Some(&[0x5a, 0]));
}

#[test]
fn padding_encodes_the_full_big_endian_bit_count() {
    for pending in [0, 5, 55, 56, 63] {
        let mut state = State::new();
        let pending_bytes = u64::try_from(pending).unwrap();
        state.byte_count = ((1_u64 << 32) + pending_bytes).to_le_bytes();
        state.block.fill(0xa5);

        let _ = state.finalize();
        let (prefix, length) = state.block.split_at(LENGTH_OFFSET);
        let mut expected_prefix = [0; LENGTH_OFFSET];
        if pending < LENGTH_OFFSET {
            expected_prefix[..pending].fill(0xa5);
            expected_prefix[pending] = 0x80;
        }
        assert_eq!(
            prefix, expected_prefix,
            "{pending} pending bytes: wrong retained prefix, marker or zero tail"
        );
        let expected_bits = (1_u64 << 35) + 8 * pending_bytes;
        assert_eq!(
            length,
            expected_bits.to_be_bytes(),
            "{pending} pending bytes: wrong retained bit count"
        );
    }
}

#[test]
fn finalize_clears_tail_of_a_previously_used_block() {
    let mut state = State::new();
    state.update(&[0xa5; BLOCK_LEN - 1]).unwrap();
    state.update(&[0xa5, 0x5a, 0xe1]).unwrap();
    assert_eq!(state.block.last(), Some(&0xa5));

    let _ = state.finalize();
    let (prefix, length) = state.block.split_at(LENGTH_OFFSET);
    let mut expected_prefix = [0; LENGTH_OFFSET];
    expected_prefix[..3].copy_from_slice(&[0x5a, 0xe1, 0x80]);
    assert_eq!(
        prefix, expected_prefix,
        "reused block kept stale tail bytes"
    );
    assert_eq!(length, 528_u64.to_be_bytes());
}

#[test]
fn finalize_leaves_state_available_to_its_owner() {
    let mut state = State::new();
    state.update(b"AFS").unwrap();
    let chaining = state.chaining.as_ptr();
    let block = state.block.as_ptr();
    let count = state.byte_count.as_ptr();

    let digest = state.finalize();
    assert_eq!(
        digest.as_ptr(),
        chaining,
        "digest must borrow the chaining array"
    );

    assert_eq!(state.byte_count, 3_u64.to_le_bytes());
    assert_eq!(state.block.first_chunk::<3>(), Some(b"AFS"));
    assert_eq!(state.chaining.as_ptr(), chaining);
    assert_eq!(state.block.as_ptr(), block);
    assert_eq!(state.byte_count.as_ptr(), count);
}
