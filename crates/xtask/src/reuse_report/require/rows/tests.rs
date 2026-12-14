// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Round trips from the report to the set of definitions requiring verdicts.

use ironafs_test_support::Property;

use super::read;
use crate::reuse_report::{Inventory, Sources};

#[test]
fn rows_keep_each_ranked_kind_and_ignore_bodyless_declarations() {
    Property::new("ranked identities with varied offsets").check(
        |source| source.usize_in(0..=40),
        |&offset| {
            let path = "a b.rs".to_owned();
            let source = format!(
                "{}const C: u8 = 0;\nstatic S: u8 = 0;\nstruct T;\n\
                 fn f() {{ let g = || f(); }}\ntrait A {{ fn d(); }}\n",
                " ".repeat(offset)
            );
            let head = Sources::from([(path.clone(), source)]);
            let inventory = Inventory::read(&Sources::new(), &head, &[path].into(), false).unwrap();
            let report = inventory.render("base", "head").unwrap();
            let found = read(&report.text, "base", "head").unwrap();
            let expected = inventory
                .after
                .iter()
                .filter(|item| item.site.name != "d")
                .map(|item| item.site.identity())
                .collect();
            assert_eq!(found.ranked, report.ranked);
            assert_eq!(
                found
                    .ranked
                    .keys()
                    .cloned()
                    .collect::<std::collections::BTreeSet<_>>(),
                expected
            );
            assert_eq!(found.ranked.len(), 5);
        },
    );
}

#[test]
fn rows_keep_the_first_maximum_and_reset_at_each_site() {
    Property::new("candidate order and tied scores").check(
        |source| source.usize_in(99..=140),
        |&best| {
            let header = format!("# base..head\n{}", crate::reuse_report::score::legend());
            let site = "a.rs:1 - f\tfn\t0..8";
            let other = "a.rs:1 - f\tfn\t9..17";
            let first = "b.rs:1 - f\tfn\t0..8";
            let second = "c.rs:1 - f\tfn\t0..8";
            let row = format!("added\t{site}\tfloor=40 cap=5 cut=0\n");
            let next = format!("added\t{other}\tfloor=40 cap=5 cut=0\n");
            let hits =
                format!("  50\t{other}\n  {best}\t{first}\n  {best}\t{second}\n  60\t{other}\n");
            let found = read(&format!("{header}{row}{hits}{next}"), "base", "head").unwrap();
            assert_eq!(
                found.ranked.get(site),
                Some(&Some((best, first.to_owned())))
            );
            assert_eq!(found.ranked.get(other), Some(&None));
            let detached = format!("{header}{row}manual\ttool.toml\n{hits}");
            let error = read(&detached, "base", "head").err().unwrap();
            assert!(
                error
                    .to_string()
                    .contains("invalid report row 3 after legend")
            );
        },
    );
}
