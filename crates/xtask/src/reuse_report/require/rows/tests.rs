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
            let inventory = Inventory::read(&Sources::new(), &head, &[path].into()).unwrap();
            let report = inventory.render("base", "head").unwrap();
            let found = read(&report, "base", "head").unwrap();
            let expected = inventory
                .after
                .iter()
                .filter(|item| item.site.name != "d")
                .map(|item| item.site.identity())
                .collect();
            assert_eq!(found.ranked, expected);
            assert_eq!(found.ranked.len(), 5);
        },
    );
}
