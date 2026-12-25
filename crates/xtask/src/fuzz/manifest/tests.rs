// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for reading ADR 0008's appendix and finding a decoder's anchor.

use super::{AppendixRow, Gap, appendix, has_anchor, seed_gaps};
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
fn settle_verifies_nothing_on_an_unreadable_file_alone() {
    use super::Violation;

    let unreadable = || Violation::Unreadable {
        file: super::APPENDIX_ADR.to_owned(),
        error: "No such file or directory (os error 2)".to_owned(),
    };
    let error = super::settle(vec![unreadable()]).unwrap_err();
    assert!(
        matches!(&error, crate::Error::Unverified { reasons, .. }
            if *reasons == [unreadable().to_string()]),
        "{error:?}"
    );
    assert_eq!(error.exit_code(), 2);

    let missing = Violation::CrateWithoutRow {
        member: "ironafs-time".to_owned(),
    };
    let shown = missing.to_string();
    let error = super::settle(vec![unreadable(), missing]).unwrap_err();
    assert!(
        matches!(&error, crate::Error::Rules { violations, .. }
            if *violations == [shown.clone(), unreadable().to_string()]),
        "{error:?}"
    );
    assert_eq!(error.exit_code(), 1);
}
