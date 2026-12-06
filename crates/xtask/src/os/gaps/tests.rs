// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the pinned list of gaps: held equal to the gaps found, both
//! ways, on the targets built.

use std::collections::BTreeSet;

use super::{Found, Gap, PINNED, problems};
use crate::os::binding::EVIDENCE;

/// The gaps found if they are exactly `pinned`.
fn found_as(pinned: &[Gap]) -> Found {
    let mut found = Found::new();
    for gap in pinned {
        found
            .entry((gap.row.to_owned(), gap.clause.to_owned(), gap.reason))
            .or_default()
            .extend(gap.targets.iter().map(|target| (*target).to_owned()));
    }
    found
}

fn built() -> BTreeSet<&'static str> {
    crate::os::ALLOWLIST.iter().copied().collect()
}

#[test]
fn the_pinned_list_passes_the_gaps_it_holds() {
    assert_eq!(
        problems(&found_as(PINNED), PINNED, &built()),
        [] as [String; 0]
    );
}

#[test]
fn a_gap_the_list_does_not_hold_fails() {
    let mut found = found_as(PINNED);
    found.insert(
        (
            "linux-clock".to_owned(),
            "proof(new_obligation)".to_owned(),
            EVIDENCE,
        ),
        vec!["x86_64-unknown-linux-gnu".to_owned()],
    );
    assert_eq!(
        problems(&found, PINNED, &built()),
        [
            "x86_64-unknown-linux-gnu: `linux-clock` has `proof(new_obligation)` not yet checked \
          (evidence not yet checked), which the pinned list of gaps does not hold: a new gap is \
          a change of what check-os proves (os::gaps)"
        ]
    );
}

#[test]
fn an_entry_that_is_no_longer_a_gap_fails_on_the_targets_built() {
    let found = found_as(PINNED.get(1..).unwrap());
    let found_problems = problems(
        &found,
        PINNED,
        &BTreeSet::from(["x86_64-unknown-linux-gnu"]),
    );
    assert_eq!(
        found_problems,
        [
            "x86_64-unknown-linux-gnu: the pinned list of gaps holds `linux-clock` \
          `source_proof(clock_private_site)` (source rule not yet checked), which is no longer a \
          gap: remove it from os::gaps"
        ]
    );
    // A target this run did not build proves nothing either way.
    assert_eq!(
        problems(&found, PINNED, &BTreeSet::from(["aarch64-apple-darwin"])),
        [] as [String; 0]
    );
}
