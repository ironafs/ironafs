// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of `linux-random` (ADR 0005, sheet 8: buffers of 0, 1, 256, 257
//! and 4096 bytes), against the running kernel, and under Miri against
//! the system call's stand-in. The fill loop's handling of
//! short counts, `EINTR`, `ENOSYS`, zero and over-long counts is
//! `random`'s, with a stand-in; the classification of the call's errno is
//! tested here.

use std::io;

use super::abi::{EINTR, ENOSYS, EPERM};
use super::{MAX_LENGTH, arguments, classify, fill_random, getrandom};
use crate::random::{Piece, RandomError};

#[test]
fn fill_random_fills_buffers_of_each_size_the_sheet_names() {
    for length in [0_usize, 1, 256, 257, 4096] {
        let mut buffer = vec![0_u8; length];
        fill_random(&mut buffer).unwrap();
        // A single byte can be zero. A full block is all zero with
        // probability 2^-2048.
        let (blocks, _) = buffer.as_chunks::<256>();
        for (index, block) in blocks.iter().enumerate() {
            assert!(
                block.iter().any(|byte| *byte != 0),
                "{length}, block {index}"
            );
        }
        if cfg!(miri) {
            // The stand-in writes a nonzero byte at every position.
            assert!(buffer.iter().all(|byte| *byte != 0), "{length}");
        }
    }
}

#[test]
fn fill_random_draws_different_bytes_each_time() {
    let mut first = [0_u8; 64];
    let mut second = [0_u8; 64];
    fill_random(&mut first).unwrap();
    // A sibling thread can make the other 254 calls of a full cycle.
    #[cfg(miri)]
    std::thread::spawn(|| {
        for _ in 0..254 {
            fill_random(&mut [0]).unwrap();
        }
    })
    .join()
    .unwrap();
    fill_random(&mut second).unwrap();
    assert_ne!(first, second);
}

/// The stand-in's promise that each call's bytes differ from the last
/// call's holds past the 255th call, where a wrapping byte counter would
/// repeat itself.
#[cfg(miri)]
#[test]
fn stand_in_never_repeats_the_last_call_s_byte_or_writes_zero() {
    let mut last = [0_u8; 1];
    fill_random(&mut last).unwrap();
    for _ in 0..300 {
        let mut next = [0_u8; 1];
        fill_random(&mut next).unwrap();
        assert_ne!(next, [0]);
        assert_ne!(next, last);
        last = next;
    }
}

#[test]
fn getrandom_reports_a_full_piece_of_at_most_256_bytes() {
    let mut piece = [0_u8; 256];
    assert!(matches!(getrandom(&mut piece), Piece::Filled(256)));
}

// The stand-in refuses an empty piece without setting errno. A fresh
// thread keeps an earlier call's errno out of the classification.
#[cfg(miri)]
#[test]
fn getrandom_captures_the_os_error_on_a_negative_return() {
    std::thread::spawn(|| {
        let expected = io::Error::last_os_error().raw_os_error();
        let Piece::Failed(error) = getrandom(&mut []) else {
            panic!("expected a failed call");
        };
        assert_eq!(error.raw_os_error(), expected);
    })
    .join()
    .unwrap();
}

#[test]
fn getrandom_refuses_a_piece_over_256_bytes_before_the_call() {
    let mut piece = [0_u8; 257];
    let Piece::Failed(error) = getrandom(&mut piece) else {
        panic!("a 257-byte piece was not refused");
    };
    assert_eq!(
        error.to_string(),
        "a getrandom piece outside 0 to 256 bytes"
    );
    assert_eq!(piece, [0_u8; 257]);
}

#[test]
fn the_length_bound_is_the_fill_loop_s_largest_piece() {
    assert_eq!(usize::try_from(MAX_LENGTH), Ok(crate::random::MAX_PIECE));
}

#[test]
fn arguments_pass_the_buffer_address_and_length_and_zeros_each_as_a_long() {
    let mut piece = [0_u8; 200];
    let address = piece.as_mut_ptr().expose_provenance();
    let found: [core::ffi::c_long; 6] = arguments(&mut piece).unwrap();
    assert_eq!(found, [i64::try_from(address).unwrap(), 200, 0, 0, 0, 0]);
}

#[test]
fn classify_counts_a_non_negative_return_as_bytes_filled() {
    assert!(matches!(classify(0, None), Piece::Filled(0)));
    assert!(matches!(classify(256, None), Piece::Filled(256)));
}

#[test]
fn classify_retries_eintr_and_names_enosys_and_eperm_unavailable() {
    let errno = |value| Some(io::Error::from_raw_os_error(value));
    assert!(matches!(classify(-1, errno(EINTR)), Piece::Interrupted));
    for value in [ENOSYS, EPERM] {
        match classify(-1, errno(value)) {
            Piece::Unavailable(error) => assert_eq!(error.raw_os_error(), Some(value)),
            other => panic!("{value}: {other:?}"),
        }
    }
    for value in [14, 22, 11] {
        match classify(-1, errno(value)) {
            Piece::Failed(error) => assert_eq!(error.raw_os_error(), Some(value)),
            other => panic!("{value}: {other:?}"),
        }
    }
}

#[test]
fn random_errors_carry_the_real_errno() {
    let error = RandomError::Unavailable(io::Error::from_raw_os_error(ENOSYS));
    assert!(error.to_string().contains("os error 38"), "{error}");
}
