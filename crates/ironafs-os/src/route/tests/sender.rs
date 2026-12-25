// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-input checks of the sender check of a route-socket receive, shared
//! with the fuzz target.

use std::cell::Cell;
use std::mem::{Discriminant, discriminant};

use crate::bytes::Bytes;
use crate::route::{LINUX, Received, RouteError, Rules, checked};

/// The rules: sheet 23's Linux values if the first byte is even, else
/// rules the input picks within their invariants (a one-bit truncation
/// flag; any family and address length).
fn rules(bytes: &mut Bytes<'_>) -> Rules {
    if bytes.byte().is_multiple_of(2) {
        return LINUX;
    }
    Rules {
        family: u16::from_le_bytes(bytes.take()),
        name_length: bytes.length(),
        truncated: 1_i32 << (bytes.byte() % 32),
        ..LINUX
    }
}

/// What the receive returned: short addresses and wrong families are the
/// input's to pick, as every other field.
fn received(bytes: &mut Bytes<'_>) -> Received {
    Received {
        count: bytes.length(),
        capacity: bytes.length(),
        flags: bytes.int(),
        name_length: bytes.length(),
        family: u16::from_le_bytes(bytes.take()),
    }
}

/// One run's outcome: the length or the error's kind.
pub(super) type Outcome = Result<usize, Discriminant<RouteError>>;

/// Checks one input once.
#[track_caller]
fn check(input: &[u8]) -> Outcome {
    let mut bytes = Bytes(input);
    let rules = rules(&mut bytes);
    let received = received(&mut bytes);
    let port = u32::from_le_bytes(bytes.take());
    let address = received.name_length == rules.name_length && received.family == rules.family;
    let expected_ok = address
        && port == 0
        && received.flags & rules.truncated == 0
        && received.count != 0
        && received.count <= received.capacity;

    let reads = Cell::new(0_u32);
    let result = checked(rules, &received, || {
        reads.set(reads.get() + 1);
        port
    });
    assert!(
        reads.get() == u32::from(address),
        "the port was read before the address passed, or more than once"
    );
    assert!(
        result.is_ok() == expected_ok,
        "Ok for other than the kernel's whole, non-empty datagram, or an error for exactly that"
    );
    if let Ok(count) = &result {
        assert!(*count == received.count, "Ok carried another length");
    }
    if let Err(error) = &result {
        let truncated = received.flags & rules.truncated != 0 || received.count > received.capacity;
        let ordered = match error {
            RouteError::BadSender => !address,
            RouteError::NotKernel(from) => address && port != 0 && *from == port,
            RouteError::Truncated => address && port == 0 && truncated,
            RouteError::Empty => address && port == 0 && !truncated && received.count == 0,
            _ => false,
        };
        assert!(
            ordered,
            "the refusal does not follow sheet 23's order: address, port, truncation, empty"
        );
    }
    result.map_err(|error| discriminant(&error))
}

/// Checks the fixture twice, and returns the result.
///
/// # Panics
///
/// Panics if the check returns other than the kernel's whole datagram,
/// refuses out of the sheet's order, reads the port before the address has
/// passed, or the two runs differ.
#[track_caller]
pub(super) fn check_input(input: &[u8]) -> Outcome {
    crate::determinism::check_twice(input, check)
}
