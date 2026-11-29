// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The vocabulary of the fault gate: the sites where a fault or crash point
//! may act, and what an entry point makes a site do.

mod door;
#[cfg(test)]
mod tests;

#[cfg_attr(
    not(test),
    expect(unused_imports, reason = "gate-only phase: no fault site yet")
)]
pub(crate) use door::check;

/// A place in the driver where a fault or crash point may act.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "gate-only phase: no fault site yet")
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Site {
    /// The positive control's site.
    #[cfg(test)]
    Probe { armed: bool },
}

/// What an armed entry point makes a site do.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "gate-only phase: no fault site yet")
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fired {
    /// The probe's witness.
    #[cfg(all(test, feature = "fault"))]
    Probe { reached: u32 },
}
