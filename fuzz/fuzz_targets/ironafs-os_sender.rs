// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Reads arbitrary bytes as what one route-socket receive returned, and
//! checks it with the netlink sender check of ADR 0005, sheet 23 (point
//! 6.5: short addresses, a wrong family), under sheet 23's Linux rules or
//! rules the input picks within their invariants. It asserts: the check
//! returns; the sender's port is read only after the address's length and
//! family have passed, and then exactly once; `Ok` comes exactly for an
//! address of the rules' length and family, port 0, no truncation flag
//! and a count from 1 to the buffer's size, and carries that count; an
//! error names the first check that fails, in the sheet's order (address,
//! port, truncation, empty); and the same input gives the same result.

use libfuzzer_sys::fuzz_target;

/// The checks, from the crate's own file: it uses the standard library
/// alone and holds no `unsafe`, so the target checks the code that ships.
#[path = "../../crates/ironafs-os/src/route.rs"]
// The workspace's `cargo fmt` formats the file; formatting it from here
// would follow its unit-test module to a path relative to this target.
#[rustfmt::skip]
#[expect(
    dead_code,
    unreachable_pub,
    reason = "the target drives the sender check; the send's, the wait's and the wake's \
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
mod bytes;
#[path = "../../crates/ironafs-os/src/tests/determinism.rs"]
mod determinism;

/// The tests' per-input checks, from their own file.
#[path = "../../crates/ironafs-os/src/route/tests/sender.rs"]
mod invariants;

fuzz_target!(|input: &[u8]| {
    let _result = invariants::check_input(input);
});
