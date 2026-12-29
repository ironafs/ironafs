// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Reads 16 bytes as the free blocks and fragment size one `statvfs`
//! query returned (ADR 0008, `fixed_width 16`), and multiplies them with
//! the arithmetic of ADR 0005, sheet 22. It asserts the result is the one
//! 128-bit arithmetic gives: the product, or `SpaceError::Overflow` with
//! the two figures when it does not fit 64 bits; and that the same input
//! gives the same result. No filesystem is queried.

use libfuzzer_sys::fuzz_target;

/// The arithmetic, from the crate's own file: it uses the standard library
/// alone and holds no `unsafe`, so the target checks the code that ships.
#[path = "../../crates/ironafs-os/src/space.rs"]
// The workspace's `cargo fmt` formats the file; formatting it from here
// would follow its unit-test module to a path relative to this target.
#[rustfmt::skip]
#[expect(
    dead_code,
    reason = "the target drives the arithmetic; the query's errors are the site's"
)]
#[expect(
    unreachable_pub,
    reason = "the error type is public in the crate it comes from"
)]
// The file expects its arithmetic to be dead code off Linux, where no site
// calls it yet; this target calls it on every system.
#[cfg_attr(
    not(target_os = "linux"),
    expect(
        clippy::allow_attributes,
        reason = "an unfulfilled expectation cannot itself be expected"
    ),
    allow(unfulfilled_lint_expectations)
)]
mod space;

#[path = "../../crates/ironafs-os/src/tests/determinism.rs"]
mod determinism;
#[path = "../../crates/ironafs-os/src/tests/fixed_bytes.rs"]
mod fixed_bytes;

/// The tests' per-input checks, from their own file.
#[path = "../../crates/ironafs-os/src/space/tests/invariants.rs"]
mod invariants;

fuzz_target!(|input: &[u8]| {
    let _result = invariants::check_input(input);
});
