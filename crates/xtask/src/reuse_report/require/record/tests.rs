// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Only verdicts in the named section count, even beside examples.

use ironafs_test_support::Property;

use super::sections;

#[test]
fn sections_preserve_identity_and_stop_at_a_peer_or_parent() {
    Property::new("verdict labels and heading levels").check(
        |source| (source.usize_in(2..=3), source.usize_in(1..=50)),
        |&(level, line)| {
            let id = format!("a | b.rs:{line} impl(T) method\tfn\t10..23");
            let commit = "a".repeat(40);
            let heading = "#".repeat(level);
            for label in ["reuses", "extends", "new", "departure", "finding"] {
                let section = format!(
                    "  {heading} Consistency pass ###\nCommit: {commit}\n\
                     #### Inspected\n- [{label}] {id} | text\n"
                );
                let text = format!(
                    "<!--\n{section}-->\n~~~\n{section}~~~\n\
                     {section}{heading} Other\nCommit: bad\n{section}# End\nCommit: bad\n"
                );
                let found = sections("review.md", &text).unwrap();
                assert_eq!(found.len(), 2);
                for item in found {
                    assert_eq!(item.commit, commit);
                    assert_eq!(item.verdicts, [(label, id.clone())]);
                }
            }
        },
    );
}
