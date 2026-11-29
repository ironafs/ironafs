// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The one gate: the only module that reaches the fault entry points, and
//! only through `check`.

#[cfg(feature = "fault")]
mod entry;

use super::{Fired, Site};

/// The one gate.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "gate-only phase: no fault site yet")
)]
#[must_use]
pub(crate) fn check(site: Site) -> Option<Fired> {
    #[cfg(feature = "fault")]
    {
        entry::fire(site)
    }
    #[cfg(not(feature = "fault"))]
    {
        let _ = site;
        None
    }
}
