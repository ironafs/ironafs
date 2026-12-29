// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Reads 6 bytes as a non-`-1` `(status, revents)` result written by
//! single-descriptor `poll(2)` (ADR 0017, `fixed_width 6`), and checks it
//! with the validator of ADR 0005, sheet 30. It asserts the result matches
//! the exact outcome table (`TimedOut`, `Readable`, `Socket(PollFlags)`,
//! or `Unexpected`) and that the same input gives the same result. No
//! socket is polled.

use libfuzzer_sys::fuzz_target;

/// The validator, from the crate's own file: it uses the standard library
/// alone and holds no `unsafe`, so the target checks the code that ships.
#[path = "../../crates/ironafs-os/src/poll_read.rs"]
// The workspace's `cargo fmt` formats the file; formatting it from here
// would follow its unit-test module to a path relative to this target.
#[rustfmt::skip]
#[expect(
    dead_code,
    reason = "the target drives checked; classify_error is the wrapper's"
)]
#[expect(
    unreachable_pub,
    reason = "the result and error types are public in the crate they come from"
)]
// The file expects its validator to be dead code off Linux, where no site
// calls it; this target calls it on every system.
#[cfg_attr(
    not(target_os = "linux"),
    expect(
        clippy::allow_attributes,
        reason = "an unfulfilled expectation cannot itself be expected"
    ),
    allow(unfulfilled_lint_expectations)
)]
mod poll_read;

#[path = "../../crates/ironafs-os/src/tests/determinism.rs"]
mod determinism;
#[path = "../../crates/ironafs-os/src/tests/fixed_bytes.rs"]
mod fixed_bytes;

/// The tests' per-input checks, from their own file.
#[path = "../../crates/ironafs-os/src/poll_read/tests/invariants.rs"]
mod invariants;

fuzz_target!(|input: &[u8]| {
    let _result = invariants::check_input(input);
});
