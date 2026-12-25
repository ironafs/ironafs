// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for reading the appendix and its supplements, and finding a decoder's anchor.

use std::path::Path;

use super::{APPENDIX_ADR, AppendixRow, Gap, SUPPLEMENT_ADRS, appendix, has_anchor, seed_gaps};
use crate::fuzz::registry::{Bound, SiteTarget};

const ADR: &str = "# 0008\n\n## Decision\n\n| Site ID | Not | The | Table |\n|---|---|---|---|\n\
                   | `skipped` | `none` | — | Before the appendix. |\n\n\
                   ## Appendix: site rows for #45\n\n\
                   | Site ID | Classification | Fixture bound | Reason for `none` and pinned code |\n\
                   |---|---|---|---|\n\
                   | `linux-clock` | `ironafs-os_clock` | `fixed_width 18` | |\n\
                   | `mem-wipe` | `none` | — | Writes zeros locally (`mem_wipe::wipe`, `zero`). |\n\
                   | `linux-fdpass` | `ironafs-os_fdpass` | `cap 63` | |\n\n\
                   ## After\n\n| `later` | `none` | — | After it. |\n";

#[test]
fn appendix_reads_each_row_of_its_own_section() {
    assert_eq!(
        appendix(ADR),
        Ok(vec![
            AppendixRow {
                id: "linux-clock".to_owned(),
                target: SiteTarget::Target("ironafs-os_clock".to_owned()),
                bound: Some(Bound::FixedWidth(18)),
            },
            AppendixRow {
                id: "mem-wipe".to_owned(),
                target: SiteTarget::None(
                    "Writes zeros locally (`mem_wipe::wipe`, `zero`).".to_owned()
                ),
                bound: None,
            },
            AppendixRow {
                id: "linux-fdpass".to_owned(),
                target: SiteTarget::Target("ironafs-os_fdpass".to_owned()),
                bound: Some(Bound::Cap(63)),
            },
        ])
    );
}

#[test]
fn appendix_reads_one_row_for_each_target_of_a_site() {
    let second = "| `linux-fdpass` | `ironafs-os_other` | `cap 2` | |";
    let adr = ADR.replace("\n\n## After", &format!("\n{second}\n\n## After"));
    let rows = appendix(&adr).unwrap();
    assert_eq!(
        rows.iter()
            .filter(|row| row.id == "linux-fdpass")
            .map(|row| (row.target.name(), row.bound))
            .collect::<Vec<_>>(),
        [
            ("ironafs-os_fdpass", Some(Bound::Cap(63))),
            ("ironafs-os_other", Some(Bound::Cap(2)))
        ]
    );
}

/// The repository's supplements, read as the check reads them while their
/// sites are dormant: each holds these rows and no other, and none of a
/// site the base appendix has.
#[test]
fn the_supplements_of_the_repository_hold_their_exact_rows() {
    let read = |file: &str| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        appendix(&std::fs::read_to_string(root.join(file)).unwrap()).unwrap()
    };
    let base = read(APPENDIX_ADR);
    let [roles, routes] = SUPPLEMENT_ADRS.map(read);
    for (rows, expected) in [
        (
            roles,
            [
                (
                    "linux-role-ids",
                    "ironafs-os_role_ids",
                    Bound::FixedWidth(32),
                ),
                (
                    "linux-capabilities",
                    "ironafs-os_capabilities",
                    Bound::FixedWidth(32),
                ),
            ],
        ),
        (
            routes,
            [
                ("linux-rtnetlink", "ironafs-os_revents", Bound::Cap(13)),
                ("linux-rtnetlink", "ironafs-os_sender", Bound::Cap(46)),
            ],
        ),
    ] {
        assert!(
            rows.iter()
                .all(|row| base.iter().all(|one| one.id != row.id))
        );
        let found: Vec<_> = rows
            .iter()
            .map(|row| (row.id.as_str(), row.target.name(), row.bound))
            .collect();
        assert_eq!(
            found,
            expected.map(|(id, target, bound)| (id, target, Some(bound)))
        );
    }
}

#[test]
fn appendix_requires_dashes_between_optional_alignment_marks() {
    let with = |rule| ADR.replace("pinned code |\n|---|", &format!("pinned code |\n|{rule}|"));
    for rule in ["-", ":-", "---:", ":---:"] {
        assert_eq!(appendix(&with(rule)), appendix(ADR));
    }
    for rule in [":", "::", "-:-", "::-", "-::"] {
        assert_eq!(
            appendix(&with(rule)),
            Err("line 12 is not the header's separator".to_owned()),
            "{rule}"
        );
    }
}

#[test]
fn appendix_refuses_a_row_after_the_table_ends() {
    for (after, gap, line) in [
        ("pinned code |", "", 13),
        ("pinned code |\n|---|---|---|---|", "Prose.", 14),
        ("`fixed_width 18` | |", "Prose.", 15),
    ] {
        let split = ADR.replace(after, &format!("{after}\n{gap}"));
        assert_eq!(
            appendix(&split),
            Err(format!("line {line}: a row after the table ended"))
        );
    }
}

#[test]
fn appendix_counts_indented_headings() {
    for indent in [" ", "  ", "   "] {
        let indented = ADR.replace("## Appendix", &format!("{indent}## Appendix"));
        assert_eq!(appendix(&indented), appendix(ADR));
        let second = ADR.replace(
            "## After",
            &format!("{indent}## Appendix: site rows for #45"),
        );
        assert!(appendix(&second).unwrap_err().contains("a second"));
        let sub = ADR.replace("## After", &format!("{indent}### More"));
        assert!(appendix(&sub).unwrap_err().contains("a subheading"));
        let end = ADR.replace("## After", &format!("{indent}# After"));
        assert_eq!(appendix(&end), appendix(ADR));
    }
}

#[test]
fn appendix_refuses_a_table_it_cannot_read() {
    let with =
        |row: &str| ADR.replace("| `linux-fdpass` | `ironafs-os_fdpass` | `cap 63` | |", row);
    for row in [
        "| `linux-fdpass` | `ironafs-os_fdpass` | `cap 63` |",
        r"| `linux-fdpass` | `ironafs-os_fdpass` | `cap 63` \|",
        "| `linux-fdpass` | `ironafs-os_fdpass` | `cap 63` | | extra |",
        "| linux-fdpass | `ironafs-os_fdpass` | `cap 63` | |",
        "| `linux-clock` | `ironafs-os_clock` | `cap 63` | |",
        "| `mem-wipe` | `ironafs-os_fdpass` | `cap 63` | |",
        "| `linux-clock` | `none` | — | Reason. |",
        "| `mem-wipe` | `none` | — | Reason. |",
        "| `linux-fdpass` | `ironafs-os_fdpass` | `cap 63` | Reason. |",
        "| `linux-fdpass` | `ironafs-os_fdpass` | `cap 63` | | ",
        " | `linux-fdpass` | `ironafs-os_fdpass` | `cap 63` | |",
        r"| `linux-fdpass` | `none` | — | Reason. \|",
        "|---|---|---|---|",
        "### More",
        "| `linux-fdpass` | ironafs-os_fdpass | `cap 63` | |",
        "| `linux-fdpass` | `ironafs-os_fdpass` | — | |",
        "| `linux-fdpass` | `ironafs-os_fdpass` | `cap sixty` | |",
        "| `linux-fdpass` | `none` | `cap 63` | Reason. |",
        "| `linux-fdpass` | `none` | — | |",
    ] {
        assert!(appendix(&with(row)).is_err(), "{row}");
    }
    for (from, to) in [
        ("| Fixture bound |", "| Bound |"),
        (
            "| Site ID | Classification |",
            "| Classification | Site ID |",
        ),
        ("#45\n\n| Site ID", "#45\n\n|---|---|---|---|\n| Site ID"),
        ("pinned code |\n|---|---|---|---|\n", "pinned code |\n"),
        (
            "pinned code |\n|---|---|---|---|\n",
            "pinned code |\n|---|---|---|\n",
        ),
        (
            "pinned code |\n|---|---|---|---|\n",
            "pinned code |\n|---||---|---|\n",
        ),
        ("## After", "## Appendix: site rows for #45"),
    ] {
        let adr = ADR.replacen(from, to, 1);
        assert_ne!(adr, ADR, "{from:?}");
        assert!(appendix(&adr).is_err(), "{to:?}");
    }
    assert!(appendix("# 0008\n\n## Decision\n").is_err());
}

#[test]
fn has_anchor_finds_a_public_function_or_method_and_nothing_else() {
    let source = "trait Decode {\n    fn decode(bytes: &[u8]);\n}\n\
                  fn parse(input: &[u8]) {}\n\
                  impl Name {\n    pub fn new(input: &[u8]) -> Self {}\n}\n\
                  pub fn decode_traced<'a, T>(bytes: &'a [u8]) {}\n";
    assert!(has_anchor(source, "new"));
    assert!(has_anchor(source, "decode_traced"));
    assert!(!has_anchor(source, "decode"));
    assert!(!has_anchor(source, "parse"));
    assert!(!has_anchor(source, "decode_trace"));
    assert!(!has_anchor("// pub fn new(\n", "new"));
}

#[test]
fn seed_gaps_follow_d9_for_each_kind_of_bound() {
    let none: Vec<Gap> = Vec::new();
    assert_eq!(seed_gaps(Bound::Cap(4), &[0, 4, 5]), none);
    assert_eq!(seed_gaps(Bound::Cap(4), &[4]), [Gap::NoSeedOf(5)]);
    assert_eq!(seed_gaps(Bound::Cap(4), &[5]), [Gap::NoSeedOf(4)]);
    assert_eq!(seed_gaps(Bound::Cap(4), &[4, 5, 6]), [Gap::LongerThan(5)]);
    assert_eq!(
        seed_gaps(Bound::Cap(4), &[1]),
        [Gap::NoSeedOf(4), Gap::NoSeedOf(5)]
    );
    assert_eq!(seed_gaps(Bound::FixedWidth(4), &[0, 4]), none);
    assert_eq!(seed_gaps(Bound::FixedWidth(4), &[3]), [Gap::NoSeedOf(4)]);
    assert_eq!(
        seed_gaps(Bound::FixedWidth(4), &[4, 5]),
        [Gap::LongerThan(4)]
    );
}
