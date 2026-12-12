// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Diff coordinates and the evidence for each changed line.

use std::slice;

use ironafs_test_support::Property;

use super::parse;

#[test]
fn hunks_count_characters_and_check_both_payloads() {
    Property::new("replacement after a multibyte prefix").check(
        |source| (source.usize_in(0..=20), source.usize_in(1..=20)),
        |&(prefix, width)| {
            let common = "é\r\n".repeat(prefix);
            let edited = "ä".repeat(width);
            let old = format!("{common}old\n");
            let new = format!("{common}{edited}\n");
            let line = prefix + 1;
            let patch = format!("@@ -{line} +{line} @@\n-old\n+{edited}\n");
            let parsed = parse(&patch, &old, &new).unwrap();
            let start = 3 * prefix;
            assert_eq!(parsed.before.0, slice::from_ref(&(start..start + 4)));
            assert_eq!(parsed.after.0, slice::from_ref(&(start..start + width + 1)));
            assert!(parse(&patch.replace("-old", "-bad"), &old, &new).is_none());
            assert!(parse(&patch.replace("+ä", "+x"), &old, &new).is_none());
            assert!(parse("", &old, &new).is_none());
        },
    );
}

#[test]
fn hunks_check_empty_sides_and_unterminated_last_line() {
    let patch = "@@ -0,0 +1 @@\n+one\n@@ -2 +2,0 @@\n-last\n\\ No newline at end of file\n";
    let old = "two\nlast";
    let new = "one\ntwo\n";
    let parsed = parse(patch, old, new).unwrap();
    assert_eq!(parsed.before.0, slice::from_ref(&(4..8)));
    assert_eq!(parsed.after.0, slice::from_ref(&(0..4)));
    for invalid in [
        patch.replace("-2 ", "-0 "),
        patch.replace("-2 ", &format!("-{},2 ", usize::MAX)),
        patch.replace("2,0", "3,0"),
        patch.replace("\\ No newline at end of file\n", ""),
    ] {
        assert!(parse(&invalid, old, new).is_none(), "{invalid}");
    }
}
