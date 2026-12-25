// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-input checks of the validator of what a wait on a route socket and
//! its wake reported, shared with the fuzz target.

use crate::bytes::Bytes;
use crate::route::{LINUX_POLL, PollRules, Ready, RouteError, judged};

/// The bits: sheet 23's Linux values if the first byte is even, else four
/// distinct single bits the input picks.
fn rules(bytes: &mut Bytes<'_>) -> PollRules {
    if bytes.byte().is_multiple_of(2) {
        return LINUX_POLL;
    }
    let bit = |shift: u8| 1_i16 << (shift % 16);
    let picked = PollRules {
        readable: bit(bytes.byte()),
        error: bit(bytes.byte()),
        hangup: bit(bytes.byte()),
        invalid: bit(bytes.byte()),
    };
    let all = [picked.readable, picked.error, picked.hangup, picked.invalid];
    if all.iter().fold(0, |sum, bit| sum | bit).count_ones() == 4 {
        picked
    } else {
        LINUX_POLL
    }
}

/// One run's outcome: the reports, or the values the error carried.
pub(super) type Outcome = Result<Ready, (i32, i16, i16)>;

/// Judges one input once.
#[track_caller]
fn check(input: &[u8]) -> Outcome {
    let mut bytes = Bytes(input);
    let rules = rules(&mut bytes);
    let count = bytes.int();
    let socket = i16::from_le_bytes(bytes.take());
    let wake = i16::from_le_bytes(bytes.take());
    let entries = i32::from(socket != 0) + i32::from(wake != 0);
    let named = rules.readable | rules.error | rules.hangup;
    let expected_ok = count >= 1
        && count == entries
        && socket & rules.invalid == 0
        && wake & rules.invalid == 0
        && socket & !named == 0
        && wake & !rules.readable == 0;

    let result = judged(rules, count, socket, wake);
    assert!(
        result.is_ok() == expected_ok,
        "a report sheet 23 refuses was accepted, or one it allows refused"
    );
    match result {
        Ok(ready) => {
            assert!(
                ready
                    == Ready {
                        readable: socket & rules.readable != 0,
                        error: socket & rules.error != 0,
                        hangup: socket & rules.hangup != 0,
                        woken: wake & rules.readable != 0,
                    },
                "a report was merged, dropped or invented"
            );
            Ok(ready)
        }
        Err(error) => {
            let carried = match error {
                RouteError::Readiness {
                    count: c,
                    socket: s,
                    wake: w,
                } => Some((c, s, w)),
                _ => None,
            };
            assert!(
                carried == Some((count, socket, wake)),
                "the validator returned another error, or one that carried other values"
            );
            Err((count, socket, wake))
        }
    }
}

/// Judges the fixture twice, checking each result, and returns it.
///
/// # Panics
///
/// Panics if the validator accepts what sheet 23 refuses or refuses what it
/// allows, changes a report or a carried value, or the two runs differ.
#[track_caller]
pub(super) fn check_input(input: &[u8]) -> Outcome {
    crate::determinism::check_twice(input, check)
}
