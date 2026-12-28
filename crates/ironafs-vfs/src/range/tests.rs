// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the caps of a read's byte range.

use super::{ByteRange, MAX_DATA_BYTES};
use crate::VfsError;

const MAX_OFFSET: u64 = 0x7fff_ffff_ffff_ffff;
const CAP: u64 = 1_048_576;

#[test]
fn byte_range_keeps_its_offset_and_length() {
    assert_eq!(u64::from(MAX_DATA_BYTES), CAP);
    for (offset, length) in [
        (0, 0),
        (0, 1),
        (7, 4096),
        (0, CAP),
        (MAX_OFFSET, 0),
        (MAX_OFFSET - 1, 1),
        (MAX_OFFSET - CAP, CAP),
    ] {
        let range = ByteRange::new(offset, length).unwrap();
        assert_eq!(
            (range.offset(), u64::from(range.length())),
            (offset, length)
        );
    }
}

#[test]
fn byte_range_refuses_a_length_over_the_cap() {
    for length in [
        CAP + 1,
        u64::from(u32::MAX),
        u64::from(u32::MAX) + 1,
        1 << 40,
    ] {
        assert_eq!(
            ByteRange::new(0, length),
            Err(VfsError::OutOfRange),
            "{length}"
        );
    }
}

#[test]
fn byte_range_refuses_an_offset_or_an_end_past_the_last_offset() {
    for (offset, length) in [
        (MAX_OFFSET + 1, 0),
        (MAX_OFFSET, 1),
        (MAX_OFFSET - CAP + 1, CAP),
        (u64::MAX, 0),
    ] {
        assert_eq!(
            ByteRange::new(offset, length),
            Err(VfsError::OutOfRange),
            "{offset} + {length}"
        );
    }
}

#[test]
fn byte_range_refuses_a_sum_that_overflows() {
    // Each sum wraps to a small value that a wrapping addition would take.
    for (offset, length) in [(u64::MAX, 1), (u64::MAX - 4095, 4096), (1, u64::MAX)] {
        assert_eq!(
            ByteRange::new(offset, length),
            Err(VfsError::OutOfRange),
            "{offset} + {length}"
        );
    }
}
