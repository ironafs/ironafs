// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Reads 18 bytes as what one clock read returned (ADR 0008,
//! `fixed_width 18`): the clock, success or an errno, and the seconds and
//! nanoseconds, and converts it with the checks of ADR 0005, sheet 1. It
//! asserts the result is the one 128-bit arithmetic gives: the nanoseconds,
//! `Invalid` for a negative second count or a nanosecond field outside one
//! second, `Overflow` past 64 bits, or `Failed` with the read's errno; and
//! that the same input gives the same result. No clock is read.

use libfuzzer_sys::fuzz_target;

/// The conversion, from the crate's own file: it uses the standard library
/// alone and holds no `unsafe`, so the target checks the code that ships.
#[path = "../../crates/ironafs-os/src/clock.rs"]
// The workspace's `cargo fmt` formats the file; formatting it from here
// would follow its unit-test module to a path relative to this target.
#[rustfmt::skip]
#[expect(
    unreachable_pub,
    reason = "the conversion's types are public in the crate it comes from"
)]
// The file expects its conversion to be dead code off Linux, where no site
// calls it yet; this target calls it on every system.
#[cfg_attr(
    not(target_os = "linux"),
    expect(
        clippy::allow_attributes,
        reason = "an unfulfilled expectation cannot itself be expected"
    ),
    allow(unfulfilled_lint_expectations)
)]
mod clock;

#[path = "../../crates/ironafs-os/src/tests/determinism.rs"]
mod determinism;
#[path = "../../crates/ironafs-os/src/tests/fixed_bytes.rs"]
mod fixed_bytes;

/// The tests' per-input checks, from their own file.
#[path = "../../crates/ironafs-os/src/clock/tests/invariants.rs"]
mod invariants;

fuzz_target!(|input: &[u8]| {
    let _result = invariants::check_input(input);
});
