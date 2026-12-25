// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The one way to the driver's fault and crash-point entry points (fault
//! gate specification, 5.1). They are compiled only with the feature
//! `fault`, and only [`check`] reaches them.

#[cfg(feature = "fault")]
mod entry;
#[cfg(test)]
mod tests;

/// A place where a fault or a crash point may act.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Site {
    /// The tests' own, which only reports that it was reached.
    #[cfg(test)]
    Probe,
}

/// What an entry point did. Without `fault` there is no value of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fired {
    /// The probe was reached.
    #[cfg(test)]
    #[cfg(feature = "fault")]
    Probe,
}

/// Makes what is behind `site` act, or does nothing without `fault`.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the driver has no fault or crash point yet")
)]
pub(crate) fn check(site: Site) -> Option<Fired> {
    #[cfg(feature = "fault")]
    let fired = entry::fire(site);
    #[cfg(not(feature = "fault"))]
    let fired = {
        let _ = site;
        None
    };
    fired
}
