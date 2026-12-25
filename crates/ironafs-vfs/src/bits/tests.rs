// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests that each bit set holds exactly the bits the contract defines.

use super::{AccessMask, OpenFlags, ShareAccess};
use crate::VfsError;

/// Every value of the low eight bits and every single bit above them,
/// with whether a set whose defined bits are `all` must take it.
fn cases(all: u32) -> impl Iterator<Item = (u32, bool)> {
    (0..=0xff)
        .chain((8..32).map(|shift| 1 << shift))
        .chain((8..32).map(move |shift| all | (1 << shift)))
        .map(move |bits| (bits, (bits | all) == all))
}

/// Asserts that `from_bits` takes exactly the sets within `all`, and
/// keeps their bits.
#[track_caller]
fn assert_holds_exactly(all: u32, from_bits: fn(u32) -> Result<u32, VfsError>) {
    for (bits, good) in cases(all) {
        let expected = if good {
            Ok(bits)
        } else {
            Err(VfsError::OutOfRange)
        };
        assert_eq!(from_bits(bits), expected, "{bits:#x}");
    }
}

#[test]
fn access_mask_holds_exactly_read_write_and_execute() {
    assert_eq!(AccessMask::ALL, 0b111);
    assert_holds_exactly(AccessMask::ALL, |bits| {
        AccessMask::from_bits(bits).map(AccessMask::bits)
    });
}

#[test]
fn share_access_holds_exactly_read_write_and_delete() {
    assert_eq!(ShareAccess::ALL, 0b111);
    assert_holds_exactly(ShareAccess::ALL, |bits| {
        ShareAccess::from_bits(bits).map(ShareAccess::bits)
    });
}

#[test]
fn open_flags_hold_exactly_the_five_defined_flags() {
    assert_eq!(OpenFlags::ALL, 0b1_1111);
    assert_holds_exactly(OpenFlags::ALL, |bits| {
        OpenFlags::from_bits(bits).map(OpenFlags::bits)
    });
}

#[test]
fn bit_names_are_distinct_single_bits_that_make_up_the_set() {
    for (names, all) in [
        (
            &[AccessMask::READ, AccessMask::WRITE, AccessMask::EXECUTE][..],
            AccessMask::ALL,
        ),
        (
            &[ShareAccess::READ, ShareAccess::WRITE, ShareAccess::DELETE],
            ShareAccess::ALL,
        ),
        (
            &[
                OpenFlags::TRUNCATE,
                OpenFlags::APPEND,
                OpenFlags::WRITE_THROUGH,
                OpenFlags::DIRECTORY,
                OpenFlags::NON_DIRECTORY,
            ],
            OpenFlags::ALL,
        ),
    ] {
        let mut seen = 0_u32;
        for bit in names {
            assert_eq!(bit.count_ones(), 1, "{bit:#x}");
            assert_eq!(seen & bit, 0, "{bit:#x}");
            seen |= bit;
        }
        assert_eq!(seen, all);
    }
}
