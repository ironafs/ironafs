// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The gate's tests: the positive control and its pair, through `check`.

use super::{Site, check};

#[cfg(feature = "fault")]
#[test]
fn check_with_fault_reaches_the_probe_entry_point() {
    use super::Fired;
    assert_eq!(check(Site::Probe { armed: false }), None);
    assert_eq!(
        check(Site::Probe { armed: true }),
        Some(Fired::Probe { reached: 2 })
    );
    assert_eq!(
        check(Site::Probe { armed: true }),
        Some(Fired::Probe { reached: 3 })
    );
}

#[cfg(not(feature = "fault"))]
#[test]
fn check_without_fault_fires_nothing() {
    assert_eq!(check(Site::Probe { armed: true }), None);
}
