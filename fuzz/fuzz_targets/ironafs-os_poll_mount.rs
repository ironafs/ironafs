// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Checks the owned mount poll result against ADR 0018's 13-byte fixture.

use libfuzzer_sys::fuzz_target;

// Both validators use the same Linux error bits.
#[path = "../../crates/ironafs-os/src/poll_read.rs"]
#[rustfmt::skip]
#[expect(dead_code, unreachable_pub, reason = "the mount validator uses only the poll flags")]
// The imported row-30 validator expects unused flags off Linux. This
// target uses those flags on every fuzzing host.
#[cfg_attr(
    not(target_os = "linux"),
    expect(
        clippy::allow_attributes,
        reason = "an unfulfilled expectation cannot itself be expected"
    ),
    allow(unfulfilled_lint_expectations)
)]
mod poll_read;

#[path = "../../crates/ironafs-os/src/poll_mount.rs"]
#[rustfmt::skip]
#[expect(dead_code, unreachable_pub, reason = "the target drives the owned validator alone")]
mod poll_mount;

#[path = "../../crates/ironafs-os/src/tests/determinism.rs"]
mod determinism;
#[path = "../../crates/ironafs-os/src/tests/fixed_bytes.rs"]
mod fixed_bytes;
#[path = "../../crates/ironafs-os/src/poll_mount/tests/invariants.rs"]
mod invariants;

fuzz_target!(|input: &[u8]| {
    let _result = invariants::check_input(input);
});
