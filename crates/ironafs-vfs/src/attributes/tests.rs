// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for which mode bits, sizes and promises cross the contract.

use super::{FileSize, Mode, Promise, PromiseKind, PromiseScope};
use crate::VfsError;

#[test]
fn mode_keeps_the_twelve_permission_and_set_id_bits() {
    for bits in [0, 0o644, 0o1777, 0o4755, 0o2755, 0o7777] {
        assert_eq!(Mode::new(bits).map(|mode| u32::from(mode.bits())), Ok(bits));
    }
}

#[test]
fn mode_refuses_any_bit_above_the_twelve() {
    // Each single bit above the twelve, alone and with bits that are
    // allowed.
    for bit in (12..32).map(|shift| 1 << shift) {
        for bits in [bit, bit | 0o644] {
            assert_eq!(Mode::new(bits), Err(VfsError::OutOfRange), "{bits:o}");
        }
    }
    assert_eq!(Mode::new(u32::MAX), Err(VfsError::OutOfRange));
}

#[test]
fn file_size_is_at_most_the_last_offset() {
    let most = i64::MAX.unsigned_abs();
    for bytes in [0, 1, most] {
        assert_eq!(FileSize::new(bytes).map(FileSize::bytes), Ok(bytes));
    }
    for bytes in [most + 1, u64::MAX] {
        assert_eq!(FileSize::new(bytes), Err(VfsError::Protocol), "{bytes}");
    }
}

#[test]
fn promise_has_a_scope_unless_there_is_none() {
    let none = Promise::none();
    assert_eq!((none.kind(), none.scope()), (PromiseKind::None, None));
    for scope in [PromiseScope::Status, PromiseScope::Data] {
        for (promise, kind) in [
            (Promise::callback(scope), PromiseKind::Callback),
            (Promise::lease(scope), PromiseKind::Lease),
        ] {
            assert_eq!((promise.kind(), promise.scope()), (kind, Some(scope)));
        }
    }
}
