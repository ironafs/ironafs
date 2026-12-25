// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The gate with the feature and without it (fault gate specification, 5.2).

use super::{Site, check};

#[cfg(feature = "fault")]
#[test]
fn check_with_fault_reaches_the_entry_point() {
    assert_eq!(check(Site::Probe), Some(super::Fired::Probe));
}

/// The site after `site`, from the first one on. A site left out does not
/// compile.
#[cfg(not(feature = "fault"))]
fn next(site: Option<Site>) -> Option<Site> {
    match site {
        None => Some(Site::Probe),
        Some(Site::Probe) => None,
    }
}

#[cfg(not(feature = "fault"))]
#[test]
fn check_without_fault_fires_nothing() {
    let sites: Vec<Site> = std::iter::successors(next(None), |site| next(Some(*site))).collect();
    assert_eq!(sites, [Site::Probe]);
    for site in sites {
        assert_eq!(check(site), None, "{site:?}");
    }
}
