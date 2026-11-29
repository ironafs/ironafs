// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fault and crash-point entry points, compiled only with the feature
//! `fault` and reached only through the gate.

use super::super::{Fired, Site};

// No shipped build compiles `fault` (ADR 0004, C4, point 3): a build
// without debug assertions, such as the release profile's, that selects
// `fault` by any route fails here.
#[cfg(not(debug_assertions))]
compile_error!(
    "ironafs-disk: the feature `fault` is compiled without debug assertions, as in a release \
     build; no shipped build compiles it (ADR 0004, C4, point 3; test strategy, S4)"
);

/// Dispatches a site to its entry point.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "gate-only phase: no site until #99")
)]
pub(super) fn fire(site: Site) -> Option<Fired> {
    match site {
        #[cfg(test)]
        Site::Probe { armed } => probe(armed),
    }
}

/// The positive control's entry point.
#[cfg(test)]
fn probe(armed: bool) -> Option<Fired> {
    std::thread_local! {
        static REACHED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }
    let reached = REACHED.with(|count| {
        let next = count.get().saturating_add(1);
        count.set(next);
        next
    });
    armed.then_some(Fired::Probe { reached })
}
