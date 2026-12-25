// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Reads arbitrary bytes as what one wait on a route socket and its wake
//! returned (the count and the two `revents` values), and judges it with
//! the validator of ADR 0005, sheet 23's wait (point 6.5: invalid bits, a
//! count that disagrees with the entries, both entries ready), under
//! sheet 23's Linux bits or bits the input picks within their invariants.
//! It asserts: the validator returns; `Ok` comes exactly when the count is
//! the number of entries reported, at least 1, no `POLLNVAL` is on either
//! entry, the route socket holds only `POLLIN`, `POLLERR` and `POLLHUP`,
//! and the wake only `POLLIN`; each report is each bit as it came; an error
//! carries the values given; and the same input gives the same result.

use libfuzzer_sys::fuzz_target;

/// The validator, from the crate's own file: it uses the standard library
/// alone and holds no `unsafe`, so the target checks the code that ships.
#[path = "../../crates/ironafs-os/src/route.rs"]
// The workspace's `cargo fmt` formats the file; formatting it from here
// would follow its unit-test module to a path relative to this target.
#[rustfmt::skip]
#[expect(
    dead_code,
    unreachable_pub,
    reason = "the target drives the wait's validator; the send's, the receive's and the wake's \
              helpers are the site's, and the outcome and error types are public there"
)]
// The file expects its checks to be dead code off Linux, where no site calls
// them; this target calls them on every system.
#[cfg_attr(
    not(target_os = "linux"),
    expect(
        clippy::allow_attributes,
        reason = "an unfulfilled expectation cannot itself be expected"
    ),
    allow(unfulfilled_lint_expectations)
)]
mod route;

#[path = "../../crates/ironafs-os/src/tests/bytes.rs"]
#[expect(dead_code, reason = "no field of this fixture is a length")]
mod bytes;
#[path = "../../crates/ironafs-os/src/tests/determinism.rs"]
mod determinism;

/// The tests' per-input checks, from their own file.
#[path = "../../crates/ironafs-os/src/route/tests/revents.rs"]
mod invariants;

fuzz_target!(|input: &[u8]| {
    let _result = invariants::check_input(input);
});
