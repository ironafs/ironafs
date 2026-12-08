// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Seeded protection checks across rooted and any-depth classes.

use std::{cell::Cell, rc::Rc};

use ironafs_test_support::Property;

use super::*;
use crate::intake::tests::{digest, digest_bytes};

#[test]
fn review_policy_matcher_folds_all_rule_classes_and_depths() {
    let attempt =
        Attempt::with_elapsed(&|data, _| Ok(digest_bytes(data)), Rc::new(Cell::default()));
    let listed = ["extra/check", "tools/hooks", "zz/run"];
    let data = listed.join("\n") + "\n-- inventory --\nsynthetic review";
    let review = Reviewed {
        data: &data,
        digest: digest(data.as_bytes()).into(),
    };
    let policy = Policy::load(&attempt, Some(review)).unwrap();
    let groups = [PREFIXES, COMPONENTS, EXACT, listed.as_slice()];
    Property::new("rooted and any-depth policy component boundaries").check(
        |source| {
            let selected = source.usize_in(0..=3);
            let rules = groups[selected];
            let rule = rules[source.usize_in(0..=rules.len() - 1)];
            let casing: String = rule
                .chars()
                .map(|ch| {
                    if source.usize_in(0..=1) == 0 {
                        ch.to_ascii_uppercase()
                    } else {
                        ch
                    }
                })
                .collect();
            (selected, casing, source.usize_in(0..=4))
        },
        |(class, rule, depth)| {
            let nested = "outer/".repeat(*depth);
            let rooted = format!("{rule}/child");
            let relocated = format!("{nested}{rooted}");
            assert!(policy.denies(rule), "{rule}");
            assert!(policy.denies(&rooted), "{rooted}");
            assert_eq!(
                policy.denies(&relocated),
                *depth == 0 || *class == 1,
                "{relocated}"
            );
            assert!(!policy.denies(&format!("{nested}x{rule}/child")));
            assert!(!policy.denies(&format!("{nested}{rule}-old/child")));
        },
    );
}
