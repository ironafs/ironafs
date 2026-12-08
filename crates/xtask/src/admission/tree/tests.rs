// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Quarantine tree walk budget and collision fixtures.

use std::fmt::Write as _;

use super::*;
use crate::quarantine::{Entry as Child, Kind, tests::Fixture};

#[test]
fn review_tree_walk_caps_are_inclusive() {
    let fixture = Fixture::new("admission-tree-caps");
    let git = fixture.store();
    let id = git.hash_blob(b"fixture\n").unwrap();
    let build = |count, width, extra| {
        let mut listing = String::new();
        for n in 0..count {
            let suffix = if n == 0 && extra { "x" } else { "" };
            writeln!(listing, "100644 blob {}\t{n:0width$}{suffix}", id.as_str()).unwrap();
        }
        fixture.mktree(&listing)
    };
    let accepted = fixture.accepted();
    let at = build(ENTRIES, 5, false);
    assert_eq!(read(&git, &at, &mut Aliases::new()).unwrap().len(), ENTRIES);
    let over = build(ENTRIES + 1, 5, false);
    assert!(matches!(
        read(&git, &over, &mut Aliases::new()),
        Err(Refusal::TreeLimit)
    ));
    // The default entry cap makes 8 MiB unreachable with valid path lengths.
    // Isolate the listing cap with more 128-byte listing records.
    let count = LISTING / 128;
    let walk = |root: &Oid| {
        read_with(root, &mut Aliases::new(), count, LISTING, |id, bytes| {
            git.tree_entries(id, bytes)
        })
    };
    assert_eq!(walk(&build(count, 74, false)).unwrap().len(), count);
    assert!(matches!(
        walk(&build(count, 74, true)),
        Err(Refusal::TreeLimit)
    ));
    assert!(matches!(
        read_with(&at, &mut Aliases::new(), ENTRIES, 1, |id, cap| git
            .tree_entries(id, cap)),
        Err(Refusal::TreeLimit)
    ));
    assert_eq!(fixture.accepted(), accepted);
}

#[test]
fn review_walk_refuses_duplicate_literal_path_even_if_reader_supplies_one() {
    let oid = Oid::parse(&"1".repeat(40)).unwrap();
    let entry = |mode| Child {
        path: b"notes".to_vec(),
        mode,
        id: oid.clone(),
        kind: Kind::Blob,
    };
    let result = read_with(&oid, &mut Aliases::new(), ENTRIES, LISTING, |_, _| {
        Ok(vec![entry(Mode::Executable), entry(Mode::Regular)])
    });
    assert!(matches!(result, Err(Refusal::Alias)), "{result:?}");
}
