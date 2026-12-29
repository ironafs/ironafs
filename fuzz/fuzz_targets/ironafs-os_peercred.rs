// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Reads 41 bytes as what the two reads of one peer-credential query
//! returned (ADR 0008, `fixed_width 41`): which calls failed, the
//! credential read's lengths and ids, and the type read's length and type.
//! It runs both checks of ADR 0005, sheet 13, on every input: the type
//! read's (a failed call, then a length other than an `int`'s, then a type
//! other than `SOCK_STREAM`) and the credential read's (a failed call, then
//! a length other than the expected one, then an id of -1). It asserts each
//! result is the one the checks give, stated afresh, and that the same
//! input gives the same result. No socket is made.

use libfuzzer_sys::fuzz_target;

/// The checks, from the crate's own file: it uses the standard library
/// alone and holds no `unsafe`, so the target checks the code that ships.
#[path = "../../crates/ironafs-os/src/peer.rs"]
// The workspace's `cargo fmt` formats the file; formatting it from here
// would follow its unit-test module to a path relative to this target.
#[rustfmt::skip]
#[expect(
    dead_code,
    reason = "the target drives the two reads' checks; the peer check's error is the site's"
)]
#[expect(
    unreachable_pub,
    reason = "the credentials and the error are public in the crate they come from"
)]
// The file expects its checks to be dead code off Linux, where no site
// calls them yet; this target calls them on every system.
#[cfg_attr(
    not(target_os = "linux"),
    expect(
        clippy::allow_attributes,
        reason = "an unfulfilled expectation cannot itself be expected"
    ),
    allow(unfulfilled_lint_expectations)
)]
mod peer;

#[path = "../../crates/ironafs-os/src/tests/determinism.rs"]
mod determinism;
#[path = "../../crates/ironafs-os/src/tests/fixed_bytes.rs"]
mod fixed_bytes;

/// The tests' per-input checks, from their own file.
#[path = "../../crates/ironafs-os/src/peer/tests/invariants.rs"]
mod invariants;

fuzz_target!(|input: &[u8]| {
    let _result = invariants::check_input(input);
});
