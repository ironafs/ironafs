// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for reading ADR 0008's appendix and finding a decoder's anchor.

use super::{
    AppendixRow, Gap, POLL_SUPPLEMENT_APPENDIX, appendix, appendix_under, has_anchor, seed_gaps,
};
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
fn appendix_reads_a_row_ending_in_an_escaped_bar() {
    let adr = ADR.replace("`cap 63` | |", r"`cap 63` | \|");
    assert_ne!(adr, ADR);
    assert_eq!(appendix(&adr), appendix(ADR));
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
        "| `linux-clock` | `ironafs-os_fdpass` | `cap 63` | |",
        "| `linux-fdpass` | ironafs-os_fdpass | `cap 63` | |",
        "| `linux-fdpass` | `ironafs-os_fdpass` | — | |",
        "| `linux-fdpass` | `ironafs-os_fdpass` | `cap sixty` | |",
        "| `linux-fdpass` | `none` | `cap 63` | Reason. |",
        "| `linux-fdpass` | `none` | — | |",
    ] {
        assert!(appendix(&with(row)).is_err(), "{row}");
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

#[test]
fn appendix_under_reads_adr_0017_supplement_heading() {
    let supplement = "# 0017\n\n## Appendix: site row for #45\n\n\
                      | Site ID | Classification | Fixture bound | Reason for `none` and pinned code |\n\
                      |---|---|---|---|\n\
                      | `linux-poll-read` | `ironafs-os_poll_read` | `fixed_width 6` | |\n";
    assert_eq!(
        appendix_under(supplement, POLL_SUPPLEMENT_APPENDIX),
        Ok(vec![AppendixRow {
            id: "linux-poll-read".to_owned(),
            target: SiteTarget::Target("ironafs-os_poll_read".to_owned()),
            bound: Some(Bound::FixedWidth(6)),
        }])
    );
}
