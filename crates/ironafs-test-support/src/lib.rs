// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! IronAFS's own seeded generator and shrinker for property tests
//! (coding standards rules 15 and 21).
//!
//! A [`Property`] pairs a generator, which builds an input from the draws
//! of a [`Source`], with a test of one input. Inputs come from a seed that
//! every failure report prints; setting `IRONAFS_TEST_SEED` to it replays
//! the run. A failing input is shrunk through the choices its draws
//! recorded, so generators need no shrinking code of their own, and
//! shrinking always stops within its run budget and time limit. The seed is
//! printed when the first case fails, before shrinking starts. The report
//! also prints a `#[test]` that replays the minimal input through
//! [`Property::regression`]; failures are kept as such Rust tests in the
//! owning crate's `tests/it/regressions.rs`, never as data files the
//! runner writes.
//!
//! For generator reach, declare the minimum number of generated cases for
//! a label with [`Property::require_label`] and mark the branch with
//! [`Source::mark_label`]. Each generated case contributes at most one
//! count per label. The run reports every declared count, including zero,
//! and fails if any count is below its minimum.
//!
//! ```
//! use ironafs_test_support::{Property, Source};
//!
//! fn generate(source: &mut Source) -> u8 {
//!     let value = source.u8();
//!     if value != 0 {
//!         source.mark_label("nonzero");
//!     }
//!     value
//! }
//!
//! Property::new("bytes round-trip through u16")
//!     .require_label("nonzero", 1)
//!     .check(generate, |value| assert_eq!(u8::try_from(u16::from(*value)), Ok(*value)));
//! ```
//!
//! A [`Source`] can also read its choices from a byte string
//! ([`Source::from_bytes`]), so a fuzz target drives the same generators
//! from the fuzzer's input. That byte layout is a contract the fuzz
//! targets and their corpora depend on: each draw reads its choice as a
//! big-endian integer of as many bytes as its largest choice needs (none
//! when it has one possible value), reduces it modulo the number of
//! possible choices, and reads zero past the end of the input.
//! [`Source::choice_bytes`] writes a run's choices in that layout.
//!
//! For a domain small enough to enumerate, an [`Exhaustive`] sweep runs a
//! test on every input the same generators can give, up to a bound it
//! prints, and refuses a larger domain rather than sampling it. The
//! [`wire`] module gives variants of a known wire message for decoder
//! tests: single-bit flips, integers near a known one, and fields at all
//! zeros and all ones.
//!
//! [`SeededClock`] and [`SeededRng`] implement the `Clock` and `Rng`
//! interfaces of `ironafs-time` for tests and the simulator: virtual clocks
//! that move only when the test moves them, and random bytes from a seed.
//! Neither is ever a production source (coding standards rule 7). [`Flag`]
//! is a cancel token or signal that a test sets by hand.
//!
//! [`measure_awake`] times a benchmark operation through an injected clock.
//!
//! [`ScriptedCore`] is a core behind the `ironafs-vfs` contract whose state
//! a test scripts, so a layer is tested without the client (ADR 0004, C7).
//!
//! This crate is a dev-dependency only: no shipped crate depends on it.

mod capture;
mod clock;
mod flag;
mod locking;
pub mod mount_journal;
mod property;
mod rng;
mod scripted;
mod shrink;
mod source;
mod splitmix64;
mod sweep;
mod timing;
pub mod wipe;
pub mod wire;

pub use clock::{SeededClock, TimeOverflow};
pub use flag::Flag;
pub use locking::lock;
pub use property::{Counterexample, Property, Verdict};
pub use rng::SeededRng;
pub use scripted::{Evidence, ScriptedCore, SubmitOutcome};
pub use source::Source;
pub use splitmix64::SplitMix64;
pub use sweep::{Exhaustive, FailedInput, SweepFailure};
pub use timing::{TimingError, measure_awake};

/// Opens an existing test file for reading with all share modes permitted.
///
/// # Errors
/// Propagates any refusal of the fixture’s open flags.
pub fn read_only_open(
    target: ironafs_vfs::OpenTarget,
) -> Result<ironafs_vfs::Open, ironafs_vfs::VfsError> {
    use ironafs_vfs::{AccessMode, Disposition, Open, OpenFlags, ShareAccess};

    Ok(Open {
        target,
        disposition: Disposition::Open,
        access: AccessMode::Read,
        share: ShareAccess::from_bits(ShareAccess::ALL)?,
        flags: OpenFlags::from_bits(0)?,
        mode: None,
        stream: None,
    })
}

/// Returns the octet at a file offset in the nonzero, 251-octet test pattern.
#[must_use]
pub fn pattern_byte(offset: u64) -> u8 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "rule 2: the remainder plus one is at most 251"
    )]
    let byte = (1 + offset % 251) as u8;
    byte
}
