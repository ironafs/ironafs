// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the inventory reader: the repository's own copy and ADR, and
//! planted departures from them.

use std::path::Path;

use super::{AdrRow, BlockKind, Inventory, Status, adr_rows, parse, problems, split_cells};
use crate::fixture::{replace_once, repository_file};
use crate::os::{self, Violation};
use crate::{Error, fixture};

fn inventory_text() -> String {
    repository_file("crates/ironafs-os/sites.json")
}

fn adr_text() -> String {
    repository_file("docs/adr/0005-ironafs-os.md")
}

fn problems_of(inventory: &str) -> Vec<String> {
    problems(&parse(inventory).unwrap(), &adr_text())
}

#[test]
fn the_repository_copy_matches_the_adr_table_and_its_own_rules() {
    assert_eq!(problems_of(&inventory_text()), [] as [String; 0]);
}

#[test]
fn approved_linux_row_accepts_its_staged_headers() {
    let fixture = include_str!("../../../tests/fixtures/os-inventory/rtnetlink-staged.json.in");
    let (_, member) = fixture.split_once("\n\n").unwrap();
    let id = "      \"id\": \"linux-rtnetlink\",\n";
    let copy = replace_once(&inventory_text(), id, &format!("{id}{member}"));
    let adr = with_adr_headers(&adr_text(), "linux-rtnetlink", "`linux/rtnetlink.h`");
    let inventory = parse(&copy).unwrap();
    let rows = complete_rows(&adr, &inventory, EXPECTED).unwrap();
    let position = EXPECTED
        .iter()
        .position(|identity| *identity == ("23", "linux-rtnetlink"))
        .unwrap();
    assert_eq!(rows[position].number, "23");
    assert_eq!(rows[position].id, "linux-rtnetlink");
    let row = &inventory.rows[position];
    assert_eq!(row.status.len(), 4);
    for target in [
        "aarch64-unknown-linux-gnu",
        "aarch64-unknown-linux-musl",
        "x86_64-unknown-linux-gnu",
        "x86_64-unknown-linux-musl",
    ] {
        assert_eq!(row.status.get(target), Some(&Status::Approved));
    }
    assert!(row.code.is_none());
    let raw = crate::json::parse(&copy).unwrap();
    let raw_row = &raw.get("rows").unwrap().as_array().unwrap()[position];
    assert!(raw_row.get("code").is_none());
    assert_eq!(
        raw_row.get("approved_headers").unwrap().as_array().unwrap(),
        [crate::json::Value::String("linux/rtnetlink.h".to_owned())]
    );
    assert_eq!(problems(&inventory, &adr), [] as [String; 0]);
}

#[test]
fn checked_inventory_accepts_and_refuses_each_header_mirror_case() {
    let root = fixture::test_dir("header-mirror-cases").unwrap();
    let live = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for case in super::fixtures::cases(&live).unwrap() {
        case.check(&root).unwrap_or_else(|error| panic!("{error}"));
    }
    fixture::remove_dir(&root).unwrap();
}

#[test]
fn accepted_snapshot_rejects_coordinated_header_and_identity_drift() {
    let root = fixture::test_dir("header-mirror-snapshots").unwrap();
    let cases = super::fixtures::snapshot::cases(&root).unwrap();
    assert_eq!(cases.len(), 9);
    fixture::remove_dir(&root).unwrap();
}

#[test]
fn both_readers_refuse_mirrored_duplicate_identities() {
    let base = super::fixtures::shared(&[], true).unwrap();
    let pair = super::fixtures::duplicate_identity(&base, "mirrored duplicate identities").unwrap();
    assert_eq!(
        adr_rows(&pair.adr).unwrap_err(),
        [
            "docs/adr/0005-ironafs-os.md:9: malformed table row: duplicate row number 9002",
            "docs/adr/0005-ironafs-os.md:9: malformed table row: duplicate site id \"fixture-shared\"",
        ]
    );
    let root = fixture::test_dir("duplicate-adr-identity").unwrap();
    pair.write(&root).unwrap();
    for id in ["fixture-shared", "absent"] {
        let Error::Rules { check, violations } = super::adr_row_cells(&root, id).unwrap_err()
        else {
            panic!("expected no lookup result");
        };
        assert_eq!(check, os::CHECK);
        assert_eq!(violations, adr_rows(&pair.adr).unwrap_err());
    }
    fixture::remove_dir(&root).unwrap();
}

type Identity<'a> = (&'a str, &'a str);

/// Independent of both readers. An approved amendment changes these pairs
/// alongside the table and its copy.
const EXPECTED: &[Identity<'_>] = &[
    ("1", "linux-clock"),
    ("2", "darwin-clock"),
    ("3", "windows-tick"),
    ("4", "windows-awake"),
    ("5", "darwin-oslog"),
    ("6", "windows-dns"),
    ("7", "darwin-dns"),
    ("8", "linux-random"),
    ("9", "darwin-random"),
    ("10", "windows-random"),
    ("11", "unix-nodump"),
    ("12", "linux-dontdump"),
    ("13", "linux-peercred"),
    ("14", "linux-fdpass"),
    ("15", "linux-mount"),
    ("16", "darwin-peercred"),
    ("17", "windows-pipe-create"),
    ("18", "windows-pipe-io"),
    ("19", "windows-pipe-caller"),
    ("20", "windows-pipe-server"),
    ("21", "linux-udp6"),
    ("22", "linux-statvfs"),
    ("23", "linux-rtnetlink"),
    ("24", "mem-wipe"),
    ("25", "linux-role-ids"),
    ("26", "linux-capabilities"),
    ("29", "linux-userns-probe"),
    ("30", "linux-openat"),
    ("31", "linux-fstatat"),
    ("32", "linux-getdents"),
];

fn wipe_number() -> &'static str {
    EXPECTED.iter().find(|(_, id)| *id == "mem-wipe").unwrap().0
}

/// The same two inputs exercise the inventory and clause readers.
pub(in crate::os) struct Table {
    pub(in crate::os) adr: String,
    pub(in crate::os) inventory: Inventory,
    pub(in crate::os) expected: Vec<Identity<'static>>,
}

impl Table {
    pub(in crate::os) fn current() -> Self {
        Self {
            adr: adr_text(),
            inventory: parse(&inventory_text()).unwrap(),
            expected: EXPECTED.to_vec(),
        }
    }

    #[track_caller]
    pub(in crate::os) fn extended() -> Self {
        Self::extended_inputs(false).0
    }

    #[track_caller]
    pub(in crate::os) fn extended_with_staged_headers() -> Self {
        Self::extended_inputs(true).0
    }

    #[track_caller]
    fn extended_inputs(stage_headers: bool) -> (Self, String) {
        let (mut adr, _) = append_row(&adr_text(), EXTRA);
        let mut text = inventory_text();
        if stage_headers {
            adr = with_adr_headers(&adr, "linux-rtnetlink", "`linux/rtnetlink.h`");
            let fixture =
                include_str!("../../../tests/fixtures/os-inventory/rtnetlink-staged.json.in");
            let (_, member) = fixture.split_once("\n\n").unwrap();
            let id = "      \"id\": \"linux-rtnetlink\",\n";
            text = replace_once(&text, id, &format!("{id}{member}"));
        }
        let (rows, end) = text.rsplit_once(']').unwrap();
        let extra = r#"{
            "row": 9001,
            "id": "fixture-call",
            "targets": "`targets(macos)`",
            "foreign_item": "`decl(fixture_call)`",
            "linked_from": "`items(libSystem)`",
            "declared": "`items(C, unsafe)`",
            "blocks": "`call(fixture_call, 1)`",
            "status": {"aarch64-apple-darwin": "approved"}
        }"#;
        let text = format!("{rows},{extra}]{end}");
        let inventory = parse(&text).unwrap();
        let last = inventory.rows.last().unwrap();
        assert_eq!(
            (last.number.as_str(), last.id.as_str()),
            ("9001", "fixture-call")
        );
        assert_eq!(last.status.len(), 1);
        assert_eq!(
            last.status.get("aarch64-apple-darwin"),
            Some(&Status::Approved)
        );
        assert!(last.code.is_none());
        let mut expected = EXPECTED.to_vec();
        expected.push(("9001", "fixture-call"));
        (
            Self {
                adr,
                inventory,
                expected,
            },
            text,
        )
    }
}

/// Check both ends of both comparisons, including any unmatched tail.
pub(in crate::os) fn complete_rows(
    adr: &str,
    inventory: &Inventory,
    expected: &[Identity<'_>],
) -> Result<Vec<AdrRow>, Vec<String>> {
    let rows = adr_rows(adr)?;
    if rows.is_empty() {
        return Err(vec!["empty ADR table".to_owned()]);
    }
    let identities: Vec<_> = rows
        .iter()
        .map(|row| (row.number.as_str(), row.id.as_str()))
        .collect();
    let copy: Vec<_> = inventory
        .rows
        .iter()
        .map(|row| (row.number.as_str(), row.id.as_str()))
        .collect();
    let mut found = Vec::new();
    for (source, other) in [("expected", expected), ("sites.json", copy.as_slice())] {
        for index in 0..identities.len().max(other.len()) {
            let actual = identities.get(index);
            let wanted = other.get(index);
            if actual != wanted {
                found.push(format!(
                    "position {}: ADR {actual:?}, {source} {wanted:?}",
                    index + 1
                ));
            }
        }
    }
    if found.is_empty() {
        Ok(rows)
    } else {
        Err(found)
    }
}

#[test]
fn adr_rows_match_expected_identities_and_copy() {
    for table in [
        Table::current(),
        Table::extended(),
        Table::extended_with_staged_headers(),
    ] {
        let rows = complete_rows(&table.adr, &table.inventory, &table.expected).unwrap();
        assert_eq!(problems(&table.inventory, &table.adr), [] as [String; 0]);
        assert_eq!(rows.first().map(|row| row.id.as_str()), Some("linux-clock"));
        assert!(
            rows.iter()
                .any(|row| row.id == "mem-wipe" && row.number == wipe_number())
        );
        let udp6 = rows.iter().find(|row| row.id == "linux-udp6").unwrap();
        assert!(udp6.columns[1].contains("`arg(socket, 1, bits(SOCK_DGRAM, SOCK_CLOEXEC))`"));
    }
}

#[test]
fn complete_rows_rejects_empty_tables() {
    let Table {
        adr, mut inventory, ..
    } = Table::current();
    let empty = replace_once(&adr, table_body(&adr), "");
    assert!(!inventory.rows.is_empty());
    inventory.rows.clear();
    assert_eq!(
        complete_rows(&empty, &inventory, EXPECTED).unwrap_err(),
        ["empty ADR table"]
    );
    assert_eq!(
        problems(&inventory, &empty),
        [format!(
            "{} has no table under \"{}\"",
            super::ADR,
            super::TABLE_SECTION
        )]
    );
}

#[test]
fn complete_rows_rejects_mirrored_addition() {
    let table = Table::extended();
    assert_eq!(
        complete_rows(&table.adr, &table.inventory, EXPECTED).unwrap_err(),
        [format!(
            "position {}: ADR Some((\"9001\", \"fixture-call\")), expected None",
            EXPECTED.len() + 1
        )]
    );
}

#[test]
fn complete_rows_rejects_mirrored_removal() {
    let Table {
        adr, mut inventory, ..
    } = Table::current();
    let body = table_body(&adr);
    let (kept, last) = body.rsplit_once('\n').unwrap();
    let pair = EXPECTED.last().unwrap();
    assert!(last.starts_with(&format!("| {} | `{}` |", pair.0, pair.1)));
    let changed = replace_once(&adr, body, kept);
    let removed = inventory.rows.pop().unwrap();
    assert_eq!((removed.number.as_str(), removed.id.as_str()), *pair);
    assert_eq!(
        complete_rows(&changed, &inventory, EXPECTED).unwrap_err(),
        [format!(
            "position {}: ADR None, expected Some({pair:?})",
            EXPECTED.len()
        )]
    );
}

#[test]
fn complete_rows_rejects_missing_adr_tail() {
    let table = Table::extended();
    let changed = replace_once(&table.adr, &format!("\n{EXTRA}"), "");
    assert_eq!(changed, adr_text());
    let position = table.expected.len();
    assert_eq!(
        complete_rows(&changed, &table.inventory, &table.expected).unwrap_err(),
        [
            format!("position {position}: ADR None, expected Some((\"9001\", \"fixture-call\"))"),
            format!("position {position}: ADR None, sites.json Some((\"9001\", \"fixture-call\"))"),
        ]
    );
}

#[test]
fn complete_rows_rejects_missing_copy_tail() {
    let mut table = Table::extended();
    let removed = table.inventory.rows.pop().unwrap();
    assert_eq!(removed.id, "fixture-call");
    assert_eq!(
        complete_rows(&table.adr, &table.inventory, &table.expected).unwrap_err(),
        [format!(
            "position {}: ADR Some((\"9001\", \"fixture-call\")), sites.json None",
            table.expected.len()
        )]
    );
}

#[test]
fn complete_rows_rejects_mirrored_reorder() {
    let Table {
        adr, mut inventory, ..
    } = Table::current();
    let mut lines = table_body(&adr).lines();
    let first = lines.next().unwrap();
    let second = lines.next().unwrap();
    assert!(first.starts_with("| 1 | `linux-clock` |"));
    assert!(second.starts_with("| 2 | `darwin-clock` |"));
    assert_eq!(inventory.rows[0].id, "linux-clock");
    assert_eq!(inventory.rows[1].id, "darwin-clock");
    inventory.rows.swap(0, 1);
    let changed = replace_once(
        &adr,
        &format!("{first}\n{second}"),
        &format!("{second}\n{first}"),
    );
    assert_eq!(inventory.rows[0].id, "darwin-clock");
    assert_eq!(inventory.rows.len(), EXPECTED.len());
    assert_eq!(
        complete_rows(&changed, &inventory, EXPECTED).unwrap_err(),
        [
            "position 1: ADR Some((\"2\", \"darwin-clock\")), expected Some((\"1\", \"linux-clock\"))",
            "position 2: ADR Some((\"1\", \"linux-clock\")), expected Some((\"2\", \"darwin-clock\"))",
        ]
    );
}

#[test]
fn complete_rows_rejects_mirrored_id_and_number_substitutions() {
    for (number, id) in [("1", "other-clock"), ("91", "linux-clock")] {
        let Table {
            adr, mut inventory, ..
        } = Table::current();
        let row = inventory.rows.first_mut().unwrap();
        assert_eq!((row.number.as_str(), row.id.as_str()), ("1", "linux-clock"));
        let changed = replace_once(
            &adr,
            "| 1 | `linux-clock` |",
            &format!("| {number} | `{id}` |"),
        );
        number.clone_into(&mut row.number);
        id.clone_into(&mut row.id);
        assert_eq!((row.number.as_str(), row.id.as_str()), (number, id));
        assert_eq!(inventory.rows.len(), EXPECTED.len());
        assert_eq!(
            complete_rows(&changed, &inventory, EXPECTED).unwrap_err(),
            [format!(
                "position 1: ADR Some(({number:?}, {id:?})), expected Some((\"1\", \"linux-clock\"))"
            )]
        );
    }
}

const HEADING: &str = "| # | Site id | Targets | Foreign items, calls and restrictions | Link | \
                       Declarations | Site counts | Linux ABI headers |";
const SEPARATOR: &str = "|---|---|---|---|---|---|---|---|";
const EXTRA: &str = "| 9001 | `fixture-call` | `targets(macos)` | `decl(fixture_call)` | \
                     `items(libSystem)` | `items(C, unsafe)` | `call(fixture_call, 1)` | `none` |";

#[track_caller]
fn split_unique<'a>(text: &'a str, marker: &str) -> (&'a str, &'a str) {
    assert_eq!(
        text.matches(marker).count(),
        1,
        "expected one match for {marker:?}"
    );
    text.split_once(marker).unwrap()
}

/// Locate the data independently of the reader and of the last row's identity.
#[track_caller]
fn table_body(adr: &str) -> &str {
    let header = format!("{HEADING}\n{SEPARATOR}\n");
    let (_, table) = split_unique(adr, &header);
    let (body, _) = table.split_once("\n\n").unwrap();
    assert_ne!(body, "");
    body
}

/// The one-based line where a unique marker starts, even if it spans lines.
#[track_caller]
fn line_at(text: &str, marker: &str) -> usize {
    let (prefix, _) = split_unique(text, marker);
    prefix.split('\n').count()
}

#[track_caller]
fn append_row(adr: &str, line: &str) -> (String, usize) {
    let body = table_body(adr);
    let (before, _) = adr.split_once(body).unwrap();
    let number = before.lines().count() + body.lines().count() + 1;
    let changed = replace_once(adr, body, &format!("{body}\n{line}"));
    assert_eq!(changed.lines().nth(number - 1), line.lines().next());
    (changed, number)
}

const DIGITS: &str = "row number must contain only ASCII digits";
const OUTSIDE: &str = "pipe outside the closed-list table";
const FENCE: &str = "fenced block in the closed-list section";
const EARLY_FENCE: &str = "fenced block before the closed-list section";
const LATE_FENCE: &str = "fenced block after the closed-list section";
const RAW_ANGLE: &str = "raw HTML or unproved code span in ADR 0005";
const LINK_REFERENCE: &str = "link reference definition syntax in ADR 0005";
const ATX: &str = "unsupported ATX heading syntax in ADR 0005";
const SETEXT: &str = "Setext heading syntax in ADR 0005";
const CELL: &str = "cell syntax can change when rendered";
const CONTROL: &str = "unsupported control in ADR 0005";
const CELL_WHITESPACE: &str = "unsupported cell whitespace in the closed-list table";
const TABLE_PLACEMENT: &str = "closed-list table header must follow a blank line";
const STRAY_SEPARATOR: &str = "table separator outside the closed-list table";
const ESCAPED_PIPE: &str = "escaped pipe in the closed-list table";
const HTML_TABLE: &str = "HTML table tag in the closed-list section";
const DUPLICATE: &str = "duplicate closed-list heading";
const NON_CANONICAL: &str = "non-canonical closed-list heading";

#[track_caller]
fn assert_malformed(adr: &str, first: usize, reasons: &[&str]) {
    assert_malformed_lines(adr, (first..).zip(reasons.iter().copied()));
}

/// An incomplete table must never produce a successful lookup, even for
/// an earlier row, or a comparison of just the rows that happened to read.
#[track_caller]
fn assert_malformed_lines<'a>(adr: &str, lines: impl IntoIterator<Item = (usize, &'a str)>) {
    let expected: Vec<_> = lines
        .into_iter()
        .map(|(line, reason)| {
            format!("docs/adr/0005-ironafs-os.md:{line}: malformed table row: {reason}")
        })
        .collect();
    let text = inventory_text();
    let inventory = parse(&text).unwrap();
    assert_eq!(problems(&inventory, adr), expected);
    assert_eq!(adr_rows(adr).unwrap_err(), expected);
    assert_eq!(
        complete_rows(adr, &inventory, EXPECTED).unwrap_err(),
        expected
    );
    assert_file_problems(adr, &text, expected);
}

#[track_caller]
fn assert_file_problems(adr: &str, text: &str, expected: Vec<String>) {
    let name = format!("inventory-{}", std::panic::Location::caller().line());
    let root = fixture::test_dir(&name).unwrap();
    let crate_dir = root.join("crates/ironafs-os");
    fixture::write_file(&root.join(super::ADR), adr).unwrap();
    fixture::write_file(&crate_dir.join(os::SITES), text).unwrap();
    let present = super::adr_row_cells(&root, "linux-udp6");
    let absent = super::adr_row_cells(&root, "absent");
    let read = os::read_inventory(&root, &crate_dir);
    fixture::remove_dir(&root).unwrap();
    for result in [present, absent] {
        let Error::Rules { check, violations } = result.unwrap_err() else {
            panic!("expected a rule failure");
        };
        assert_eq!(check, os::CHECK);
        assert_eq!(violations, expected);
    }
    assert_eq!(
        read.unwrap().unwrap_err(),
        expected
            .into_iter()
            .map(Violation::Inventory)
            .collect::<Vec<_>>()
    );
}

#[track_caller]
fn assert_extra(line: &str, reason: &str) {
    assert_ne!(line, EXTRA);
    let (adr, number) = append_row(&adr_text(), line);
    assert_malformed(&adr, number, &[reason]);
}

#[test]
fn malformed_missing_closing_pipe() {
    assert_extra(EXTRA.strip_suffix('|').unwrap(), "missing closing pipe");
}

#[test]
fn malformed_lone_pipe() {
    assert_extra("|", "missing closing pipe");
}

#[test]
fn malformed_missing_opening_pipe() {
    assert_extra(EXTRA.strip_prefix('|').unwrap(), "missing opening pipe");
}

#[test]
fn malformed_missing_both_pipes() {
    assert_extra(EXTRA.trim_matches('|'), "missing opening and closing pipes");
}

#[track_caller]
fn assert_short_row(count: usize) {
    let end = EXTRA.match_indices('|').nth(count).unwrap().0;
    assert_extra(
        EXTRA.get(..=end).unwrap(),
        &format!("expected 8 cells, found {count}"),
    );
}

#[test]
fn malformed_one_cell() {
    assert_short_row(1);
}

#[test]
fn malformed_two_cells() {
    assert_short_row(2);
}

#[test]
fn malformed_three_cells() {
    assert_short_row(3);
}

#[test]
fn malformed_four_cells() {
    assert_short_row(4);
}

#[test]
fn malformed_five_cells() {
    assert_short_row(5);
}

#[test]
fn malformed_six_cells() {
    assert_short_row(6);
}

#[test]
fn malformed_seven_cells() {
    assert_short_row(7);
}

#[test]
fn malformed_nine_cells() {
    assert_extra(&format!("{EXTRA} extra |"), "expected 8 cells, found 9");
}

#[test]
fn malformed_empty_number() {
    assert_extra(&replace_once(EXTRA, "9001", ""), "empty row number");
}

#[test]
fn malformed_mixed_number() {
    assert_extra(&replace_once(EXTRA, "9001", "90a1"), DIGITS);
}

#[test]
fn malformed_non_ascii_digit() {
    assert_extra(&replace_once(EXTRA, "9001", "９"), DIGITS);
}

#[track_caller]
fn assert_bad_id(cell: &str, reason: &str) {
    assert_extra(&replace_once(EXTRA, "`fixture-call`", cell), reason);
}

#[test]
fn malformed_empty_id() {
    assert_bad_id("", "empty site id cell");
}

#[test]
fn malformed_bare_id() {
    assert_bad_id("fixture-call", "site id missing both backticks");
}

#[test]
fn malformed_closing_tick_only() {
    assert_bad_id("fixture-call`", "site id missing opening backtick");
}

#[test]
fn malformed_opening_tick_only() {
    assert_bad_id("`fixture-call", "site id missing closing backtick");
}

#[test]
fn malformed_empty_ticks() {
    assert_bad_id("``", "empty site id between backticks");
}

#[test]
fn malformed_blank_ticks() {
    assert_bad_id("` \t `", "empty site id between backticks");
}

#[test]
fn malformed_expected_row() {
    let adr = adr_text();
    let number = adr
        .lines()
        .position(|line| line.contains("| `mem-wipe` |"))
        .unwrap()
        + 1;
    let changed = replace_once(&adr, "| `mem-wipe` |", "| `mem-wipe |");
    assert_malformed(&changed, number, &["site id missing closing backtick"]);
}

#[test]
fn malformed_heading_in_data() {
    assert_extra(HEADING, DIGITS);
}

#[test]
fn malformed_separator_in_data() {
    assert_extra(SEPARATOR, DIGITS);
}

#[test]
fn malformed_header_pair_in_data() {
    let (adr, number) = append_row(&adr_text(), &format!("{HEADING}\n{SEPARATOR}"));
    assert_malformed(&adr, number, &[DIGITS, DIGITS]);
}

#[test]
fn malformed_pipe_after_body() {
    let (adr, number) = append_row(&adr_text(), "\n|");
    assert_malformed(&adr, number + 1, &[OUTSIDE]);
}

#[test]
fn unicode_space_does_not_end_the_table() {
    let line = EXTRA.strip_prefix('|').unwrap();
    for space in ['\u{a0}', '\u{2003}', '\u{3000}'] {
        let (adr, number) = append_row(&adr_text(), &format!("{space}\n{line}"));
        assert_malformed(
            &adr,
            number,
            &["missing opening and closing pipes", "missing opening pipe"],
        );
    }
}

#[test]
fn indented_pipe_after_the_table_is_checked() {
    for indent in [" ", "  ", "   ", "\t"] {
        let (adr, number) = append_row(&adr_text(), &format!("\n{indent}{EXTRA}"));
        assert_malformed(&adr, number + 1, &[OUTSIDE]);
    }
}

#[test]
fn unframed_delimiter_cannot_start_another_table() {
    for (heading, reason) in [("Number | Site id", OUTSIDE), ("# | Site id", ATX)] {
        let block = format!("\n{heading}\n:--- | ----:\n9001 | `fixture-call`");
        let (adr, number) = append_row(&adr_text(), &block);
        assert_malformed(&adr, number + 1, &[reason, OUTSIDE, OUTSIDE]);
    }
}

#[test]
fn short_delimiters_cannot_start_another_table() {
    for delimiter in ["- | -", "-- | --", ":- | -:", "--- | -", "- |"] {
        let block = format!("\nRow | Site id\n{delimiter}\n9001 | `fixture-call`");
        let (adr, number) = append_row(&adr_text(), &block);
        assert_malformed(&adr, number + 1, &[OUTSIDE; 3]);
    }
}

#[test]
fn blockquotes_cannot_hide_another_table() {
    for block in [
        "\n> | Row | Site id |\n> |---|---|\n> | 9001 | `fixture-call` |",
        "\n  > > Row | Site id\n  > > --- | ---\n  > > 9001 | `fixture-call`",
    ] {
        let (adr, number) = append_row(&adr_text(), block);
        assert_malformed(&adr, number + 1, &[OUTSIDE; 3]);
    }
}

#[test]
fn html_cannot_hide_a_second_table_behind_a_heading() {
    for (open, close) in [
        ("<!--", "-->"),
        (" <div>", "</div>"),
        ("   <pre>", "</pre>"),
    ] {
        let block = format!("\n{open}\n### end\n{close}\n\n{HEADING}\n{SEPARATOR}\n{EXTRA}");
        let (adr, number) = append_row(&adr_text(), &block);
        let findings = [(number + 1, RAW_ANGLE), (number + 3, RAW_ANGLE)];
        assert_malformed_lines(
            &adr,
            if close == "-->" {
                &findings[..1]
            } else {
                &findings
            }
            .iter()
            .copied(),
        );
    }
}

#[track_caller]
fn assert_commented_table(ending: &str) {
    let adr = adr_text();
    let line = line_at(&adr, HEADING);
    let hidden = replace_once(&adr, HEADING, &format!("<!--\n\n{HEADING}"));
    let (changed, _) = append_row(&hidden, ending);
    assert_malformed(&changed, line, &[RAW_ANGLE]);
}

#[test]
fn a_comment_cannot_hide_the_table() {
    assert_commented_table("\n-->");
}

#[test]
fn a_comment_cannot_replace_the_table() {
    assert_commented_table(&format!(
        "\n### end\n-->\n\n{HEADING}\n{SEPARATOR}\n{EXTRA}"
    ));
}

#[test]
fn only_a_complete_comment_can_start_with_a_less_than_sign() {
    let prefix = "<!--\n <style>\n  <?xml?>\n   <![CDATA[\n<!-- a --> text\n<!-- a --> <!-- b -->\n<!-- a -->\t";
    let adr = after_prologue(&adr_text(), prefix);
    assert_malformed(&adr, line_at(&adr, prefix), &[RAW_ANGLE; 7]);
}

#[test]
fn fences_before_the_closed_list_are_refused() {
    let prefix = "```text\n ````\n  ~~~text`\n   ~~~~";
    let adr = after_prologue(&adr_text(), prefix);
    assert_malformed(&adr, line_at(&adr, prefix), &[EARLY_FENCE; 4]);
}

#[test]
fn a_backtick_in_the_info_string_prevents_a_backtick_fence() {
    let prose = "```inline```\n   ````text `note";
    let (adr, _) = append_row(&adr_text(), &format!("\n{prose}"));
    let changed = after_prologue(&adr, prose);
    assert_eq!(
        problems(&parse(&inventory_text()).unwrap(), &changed),
        [] as [String; 0]
    );
}

#[test]
fn block_checks_cover_the_whole_document() {
    let prefix = "   <!-- comment -->   \n    <div>\n    ~~~";
    let suffix = "  <!-- ok -->  \n### End\n<pre>\n```";
    let (adr, _) = append_row(&adr_text(), &format!("\n{suffix}"));
    let changed = after_prologue(&adr, prefix);
    let early = line_at(&changed, prefix);
    let late = line_at(&changed, suffix);
    assert_malformed_lines(
        &changed,
        [
            (early, RAW_ANGLE),
            (early + 1, RAW_ANGLE),
            (early + 2, EARLY_FENCE),
            (late, RAW_ANGLE),
            (late + 2, RAW_ANGLE),
            (late + 3, LATE_FENCE),
        ],
    );
    let (suffix_table, _) = append_row(
        &adr_text(),
        &format!("\n### End\n\n{HEADING}\n{SEPARATOR}\n{EXTRA}"),
    );
    assert_eq!(
        problems(&parse(&inventory_text()).unwrap(), &suffix_table),
        [] as [String; 0]
    );
}

#[test]
fn closed_list_heading_variants_are_refused_anywhere() {
    let variants = [
        "### 2. The closed list ",
        " ### 2. The closed list",
        "   ### 2. The closed list",
        "###\t2. The closed list",
        "###  2. The closed list\t",
        "### 2. The closed list ###",
        "  ### \t2. The closed list  # \t",
        "# 2. The closed list",
        "## 2. The closed list",
        "#### 2. The closed list",
        "##### 2. The closed list",
        "###### 2. The closed list",
    ];
    let block = variants.join("\n");
    let adr = adr_text();
    let before = after_prologue(&adr, &block);
    let prefix = adr.trim_end_matches('\n');
    let after = format!("{prefix}\n{block}");
    let reasons = vec![NON_CANONICAL; variants.len()];
    assert_malformed(&before, line_at(&before, &block), &reasons);
    assert_malformed(&after, prefix.lines().count() + 1, &reasons);
}

#[test]
fn only_the_closed_list_title_is_reserved() {
    let prefix = "    ### 2. The closed list\n###2. The closed list\n### 2. The closed list#\n\
                  ####### 2. The closed list\n### 2. The closed list continued";
    let adr = after_prologue(&adr_text(), prefix);
    let first = line_at(&adr, prefix);
    assert_malformed_lines(&adr, [(first, NON_CANONICAL), (first + 2, ATX)]);
}

#[test]
fn duplicate_closed_list_heading_after_the_section_is_refused() {
    let adr = adr_text();
    let prefix = adr.trim_end_matches('\n');
    let changed = format!("{prefix}\n{}", super::TABLE_SECTION);
    assert_malformed(&changed, prefix.lines().count() + 1, &[DUPLICATE]);
}

#[track_caller]
fn assert_hidden_copy(open: &str, close: &str, open_reason: &str, close_reason: Option<&str>) {
    let section = super::TABLE_SECTION;
    let adr = adr_text();
    let body = table_body(&adr);
    let hidden =
        format!("{open}\n{section}\n\n{HEADING}\n{SEPARATOR}\n{body}\n\n### end\n{close}\n");
    let changed = format!("{hidden}\n{section} \n\n{HEADING}\n{SEPARATOR}\n{EXTRA}");
    let last_hidden_line = hidden.lines().count();
    let mut findings = vec![(1, open_reason)];
    findings.extend(close_reason.map(|reason| (last_hidden_line, reason)));
    findings.push((last_hidden_line + 2, NON_CANONICAL));
    assert_malformed_lines(&changed, findings);
}

#[test]
fn an_earlier_comment_cannot_supply_the_table() {
    assert_hidden_copy("<!--", "-->", RAW_ANGLE, None);
}

#[test]
fn an_earlier_fence_cannot_supply_the_table() {
    assert_hidden_copy("```", "```", EARLY_FENCE, Some(LATE_FENCE));
}

#[track_caller]
fn assert_forged_table_refused(prefix: &str) {
    let block = format!("\n{prefix}{FORGED_HTML}`");
    let (adr, number) = append_row(&adr_text(), &block);
    let reasons: &[_] = if prefix.contains('\n') {
        &[RAW_ANGLE, HTML_TABLE]
    } else {
        &[HTML_TABLE]
    };
    assert_malformed(&adr, number + 1, reasons);
}

#[test]
fn inline_comment_cannot_mask_a_table() {
    assert_forged_table_refused("x <!--`-->");
}

#[test]
fn attribute_cannot_mask_a_table() {
    assert_forged_table_refused(r#"x <a title="`">"#);
}

#[test]
fn autolink_cannot_mask_a_table() {
    assert_forged_table_refused("x <http://a.b/`>");
}

#[test]
fn quoted_html_block_cannot_mask_a_table() {
    assert_forged_table_refused("> <div>\n> `");
}

#[test]
fn list_html_block_cannot_mask_a_table() {
    assert_forged_table_refused("- <div>\n  `");
}

fn after_prologue(adr: &str, plant: &str) -> String {
    let (prologue, rest) = adr.split_once("\n\n").unwrap();
    format!("{prologue}\n\n{plant}\n{rest}")
}

const POINT_THREE: &str = "### 3. DNS on macOS and Windows";
const TEMPLATE_CLOSE: &str = "x </template>";
const FORGED_HTML: &str = "<table><tr><td>forged</td></tr></table>";
const ALTERNATE_HEADINGS: [(&str, &str); 3] = [
    (r"### 2\. The closed list", ATX),
    ("### 2&#46; The closed list", ATX),
    ("2\\. The closed list\n------------------", SETEXT),
];

fn before(adr: &str, anchor: &str, plant: &str) -> String {
    replace_once(adr, anchor, &format!("{plant}\n\n{anchor}"))
}

fn close_template(adr: &str) -> String {
    before(adr, POINT_THREE, TEMPLATE_CLOSE)
}

#[test]
fn reference_title_cannot_hide_the_end_of_the_section() {
    let (adr, number) = append_row(&adr_text(), super::fixtures::REFERENCE_SECTION_END);
    assert_malformed(&adr, number + 1, &[LINK_REFERENCE]);
}

#[test]
fn reference_title_cannot_hide_the_closed_list_heading() {
    let plant = super::fixtures::REFERENCE_HEADING_TITLE;
    let adr = replace_once(&adr_text(), super::TABLE_SECTION, plant);
    assert_malformed(&adr, line_at(&adr, plant), &[LINK_REFERENCE]);
}

#[test]
fn reference_label_cannot_hide_the_closed_list_heading() {
    let plant = super::fixtures::REFERENCE_HEADING_LABEL;
    let adr = replace_once(&adr_text(), super::TABLE_SECTION, plant);
    let last_line = line_at(&adr, plant) + plant.lines().count() - 1;
    assert_malformed(&adr, last_line, &[LINK_REFERENCE]);
}

#[test]
fn reference_marker_needs_a_proved_code_span() {
    let adr = adr_text();
    let heading = super::TABLE_SECTION;
    let proved = before(&adr, heading, "literal `]:` and ``x ` ]: y``");
    assert_eq!(
        problems(&parse(&inventory_text()).unwrap(), &proved),
        [] as [String; 0]
    );
    let first_line = line_at(&adr, heading);
    for plant in ["`]:", r"\`]:`", "unmatched ``\n`]:`", "`a | ]:`"] {
        let last_line = first_line + plant.lines().count() - 1;
        assert_malformed(&before(&adr, heading, plant), last_line, &[LINK_REFERENCE]);
    }
}

#[test]
fn long_quote_prefix_with_trailing_spaces_is_accepted() {
    let line = format!("{}{}", ">".repeat(20_000), " ".repeat(20_000));
    let adr = before(&adr_text(), super::TABLE_SECTION, &line);
    assert_eq!(
        problems(&parse(&inventory_text()).unwrap(), &adr),
        [] as [String; 0]
    );
}

#[test]
fn long_list_prefix_without_a_separator_is_accepted() {
    let line = format!("\n{}x", "- ".repeat(20_000));
    let (adr, _) = append_row(&adr_text(), &line);
    assert_eq!(
        problems(&parse(&inventory_text()).unwrap(), &adr),
        [] as [String; 0]
    );
}

#[test]
fn malformed_spdx_prologue_is_refused() {
    let adr = adr_text();
    let (first, rest) = adr.split_once('\n').unwrap();
    let (second, rest) = rest.split_once('\n').unwrap();
    let (copyright_prefix, _) = first.split_once(": ").unwrap();
    let (license_prefix, _) = second.split_once(": ").unwrap();
    for (copyright, license) in [
        ("x --><template> -->", "GPL--3.0-or-later -->"),
        (" -->", " -->"),
        ("éditor -->", "GPL\t3.0 -->"),
        ("x --> ", "GPL-3.0-or-later-->"),
        ("x", "GPL-3.0-or-later ->"),
    ] {
        let changed =
            format!("{copyright_prefix}: {copyright}\n{license_prefix}: {license}\n{rest}");
        assert_malformed_lines(&changed, [(1, RAW_ANGLE), (2, RAW_ANGLE)]);
    }
    assert_malformed_lines(
        &format!("{second}\n{first}\n{rest}"),
        [(1, RAW_ANGLE), (2, RAW_ANGLE)],
    );
}

#[test]
fn early_comment_ends_cannot_hide_the_inventory() {
    for end in ["<!-->", "<!--->", "<!-- x --!>"] {
        let plant = format!("{end}`{FORGED_HTML}`<template><!-- -->");
        let adr = close_template(&before(&adr_text(), super::TABLE_SECTION, &plant));
        assert_malformed_lines(
            &adr,
            [
                (line_at(&adr, &plant), RAW_ANGLE),
                (line_at(&adr, TEMPLATE_CLOSE), RAW_ANGLE),
            ],
        );
    }
}

#[test]
fn inline_and_container_html_cannot_hide_the_inventory() {
    let adr = adr_text();
    for opening in ["text <template>", "> <template>", "- <template>"] {
        let changed = close_template(&before(&adr, HEADING, opening));
        assert_malformed_lines(
            &changed,
            [
                (line_at(&changed, opening), RAW_ANGLE),
                (line_at(&changed, TEMPLATE_CLOSE), RAW_ANGLE),
            ],
        );
    }
    let first_line = line_at(&adr, super::TABLE_SECTION);
    for plant in [
        r#"text <a title="`">"#,
        "</template>",
        "<?note?>",
        "<!DECLARATION>",
        "<![CDATA[example]]>",
        "<https://example.org>",
        "prose\n    <template>",
        "- item\n\n    <template>",
        "> paragraph\n>     <template>",
        "    <template>",
    ] {
        let last_line = first_line + plant.lines().count() - 1;
        assert_malformed(
            &before(&adr, super::TABLE_SECTION, plant),
            last_line,
            &[RAW_ANGLE],
        );
    }
    let proved = before(&adr, super::TABLE_SECTION, "    `<template>`");
    assert_eq!(
        problems(&parse(&inventory_text()).unwrap(), &proved),
        [] as [String; 0]
    );
}

#[test]
fn alternate_headings_cannot_select_a_different_inventory() {
    let adr = adr_text();
    for (heading, reason) in ALTERNATE_HEADINGS {
        let changed = format!("{adr}\n{heading}\n");
        let heading_lines = heading.lines().count();
        let last_line = adr.split('\n').count() + heading_lines;
        assert_malformed(&changed, last_line, &[reason]);
        let opening = "text <template>";
        let hidden = close_template(&before(&adr, super::TABLE_SECTION, opening));
        let mixed = format!(
            "{hidden}\n{heading}\n\n| # | Site id |\n|---|---|\n| 9001 | `fixture-call` |\n"
        );
        assert_malformed_lines(
            &mixed,
            [
                (line_at(&mixed, opening), RAW_ANGLE),
                (line_at(&mixed, TEMPLATE_CLOSE), RAW_ANGLE),
                (hidden.split('\n').count() + heading_lines, reason),
            ],
        );
    }
    for (heading, reason) in [
        ("### 2. The `closed` list", NON_CANONICAL),
        ("#### 2. The closed list", NON_CANONICAL),
        ("> - ### 2. The closed list", NON_CANONICAL),
        ("1. ### A nested heading", ATX),
        ("> 2\\. The closed list\n> ---", SETEXT),
        ("### Another *heading*", ATX),
    ] {
        let last_line = adr.split('\n').count() + heading.lines().count();
        assert_malformed(&format!("{adr}\n{heading}\n"), last_line, &[reason]);
    }
}

#[test]
fn unproved_spans_cannot_mask_raw_html() {
    let adr = adr_text();
    let first_line = line_at(&adr, super::TABLE_SECTION);
    for (plant, offset) in [
        ("`` earlier\n`<template>`", 1),
        ("[link](url `<template>`)", 0),
        (r"\`<template>`", 0),
        ("a | b `<template>`", 0),
        ("`a | <template>`\n---|---", 0),
        ("WWW.example.org `<template>`", 0),
        ("https://example.org `<template>`", 0),
        ("user@example.org `<template>`", 0),
        ("plain <`<template>`", 0),
    ] {
        assert_malformed(
            &before(&adr, super::TABLE_SECTION, plant),
            first_line + offset,
            &[RAW_ANGLE],
        );
    }
    let proved = before(
        &adr,
        HEADING,
        "`<code>` and ``a ` <tag>`` and <sys/random.h>",
    );
    assert_eq!(
        problems(&parse(&inventory_text()).unwrap(), &proved),
        [] as [String; 0]
    );
    let root = fixture::test_dir("inventory-proved-spans").unwrap();
    fixture::write_file(&root.join(super::ADR), &proved).unwrap();
    assert_eq!(
        super::adr_row_cells(&root, "linux-clock").unwrap().unwrap(),
        [
            "`targets(linux)`",
            concat!(
                r#"`decl(clock_gettime, "int(clockid_t, struct timespec *)")`, "#,
                "`arg(clock_gettime, 0, one_of(CLOCK_BOOTTIME, CLOCK_MONOTONIC))`, ",
                "`source_proof(clock_private_site)`",
            ),
            "`items(c_library)`",
            "`items(C, unsafe)`",
            "`call(clock_gettime, 1)`",
        ]
    );
    assert_eq!(super::adr_row_cells(&root, "absent").unwrap(), None);
    fixture::remove_dir(&root).unwrap();
}

#[test]
fn closed_list_table_rejects_unproved_layout() {
    let adr = adr_text();
    let bom = format!("\u{feff}{adr}");
    assert_malformed(&bom, line_at(&bom, "\u{feff}"), &[CONTROL]);
    let nul = adr.replacen("\n\n", "\n\0\n", 1);
    assert_malformed(&nul, line_at(&nul, "\0"), &[CONTROL]);

    let header_blank = format!("\n\n{HEADING}");
    for prefix in ["\n", "\nprose\n"] {
        let changed = replace_once(&adr, &header_blank, &format!("{prefix}{HEADING}"));
        assert_malformed(&changed, line_at(&changed, HEADING), &[TABLE_PLACEMENT]);
    }
    for delimiter in [":---", "> - :---", "1. :---"] {
        let (changed, number) = append_row(&adr, &format!("\n{delimiter}"));
        assert_malformed(&changed, number + 1, &[STRAY_SEPARATOR]);
    }

    for (from, to, reason) in [
        (
            "`decl(fixture_call)`",
            r"`decl(fixture\|call)`",
            ESCAPED_PIPE,
        ),
        ("`fixture-call`", "` fixture-call `", CELL),
        ("`fixture-call`", "``fixture-call``", CELL),
        (" 9001 ", "\u{a0}9001 ", CELL_WHITESPACE),
        ("`decl(fixture_call)`", "` decl(fixture_call) `", CELL),
        ("`decl(fixture_call)`", "`decl( fixture_call,  1)`", CELL),
        ("`decl(fixture_call)`", "``", CELL),
        ("`decl(fixture_call)`", "`decl(fixture_call)``other`", CELL),
        ("`decl(fixture_call)`", "*`decl(fixture_call)`*", CELL),
        (
            "`decl(fixture_call)`",
            "`decl(fixture_call)`,  `other`",
            CELL,
        ),
    ] {
        assert_extra(&replace_once(EXTRA, from, to), reason);
    }
    for (from, to) in [
        (HEADING, replace_once(HEADING, "| # |", "|\u{a0}# |")),
        (SEPARATOR, SEPARATOR.replacen("---", "\u{a0}---", 1)),
    ] {
        let changed = replace_once(&adr, from, &to);
        assert_malformed(&changed, line_at(&changed, &to), &[CELL_WHITESPACE]);
    }
}

#[test]
fn extended_tables_preserve_rendered_rows_and_lookup_cells() {
    let root = fixture::test_dir("inventory-rendered-extension").unwrap();
    let columns = [
        "`targets(macos)`",
        "`decl(fixture_call)`",
        "`items(libSystem)`",
        "`items(C, unsafe)`",
        "`call(fixture_call, 1)`",
    ];
    for staged in [false, true] {
        let (table, copy) = Table::extended_inputs(staged);
        let mut expected = EXPECTED.to_vec();
        expected.push(("9001", "fixture-call"));
        let rows = complete_rows(&table.adr, &table.inventory, &expected).unwrap();
        let extra = rows.last().unwrap();
        assert_eq!(extra.columns, columns);
        assert_eq!(extra.headers.as_ref().unwrap(), &[] as &[String]);
        let expected_headers: &[_] = if staged { &["linux/rtnetlink.h"] } else { &[] };
        let rtnetlink = rows.iter().find(|row| row.id == "linux-rtnetlink").unwrap();
        assert_eq!(rtnetlink.headers.as_ref().unwrap(), expected_headers);
        let pair = super::fixtures::Pair {
            adr: table.adr,
            copy,
        };
        let read = pair.read(&root).unwrap().unwrap();
        assert_eq!(read.rows.len(), expected.len());
        assert_eq!(
            super::adr_row_cells(&root, "fixture-call")
                .unwrap()
                .unwrap(),
            columns
        );
        assert_eq!(super::adr_row_cells(&root, "absent").unwrap(), None);
    }
    fixture::remove_dir(&root).unwrap();
}

#[test]
fn longer_names_inside_proved_code_spans_are_accepted() {
    let prose =
        "\n`<threads.h>` and `Arc<Thread>` and `Box<Trait>`\n`Arc<crate::windows_dns::QueryBlock>`";
    let (adr, _) = append_row(&adr_text(), prose);
    assert_eq!(
        problems(&parse(&inventory_text()).unwrap(), &adr),
        [] as [String; 0]
    );
}

#[test]
fn exposed_longer_html_names_are_refused() {
    let (adr, number) = append_row(&adr_text(), "\ntext <thread> <triple> <theader> <th`code`");
    assert_malformed(&adr, number + 1, &[RAW_ANGLE]);
}

#[test]
fn html_table_tags_in_cell_code_spans_are_refused() {
    assert_extra(&replace_once(EXTRA, "fixture-call", "<TABLE>"), HTML_TABLE);
}

#[test]
fn html_table_tags_are_refused_anywhere_in_the_section() {
    let block = "\n`<table>`\n``<th> ` <td/>``\n`<TR `\ntext <TaBlE class='sites'>\ntext <THEAD>\ntext <Tr>\ntext <th>\n\
                 text <Tbody\ntext <TD/>\ntext <th \ntext <tr\tid\n`<td>` <thread> <td>\nopen `<th>";
    let (adr, number) = append_row(&adr_text(), block);
    assert_malformed(&adr, number + 1, &[HTML_TABLE; 13]);
    assert_extra(
        &replace_once(EXTRA, "`fixture-call`", "<TABLE>"),
        HTML_TABLE,
    );
    let (adr, number) = append_row(&adr_text(), "\n<table>");
    assert_malformed(&adr, number + 1, &[HTML_TABLE]);
}

#[test]
fn a_fence_cannot_turn_the_table_into_code() {
    let adr = adr_text();
    let line = line_at(&adr, HEADING);
    for marker in ["```", " ````", "  ~~~", "   ~~~~"] {
        let changed = replace_once(&adr, HEADING, &format!("{marker}text\n\n{HEADING}"));
        let (closed, number) = append_row(&changed, &format!("\n{marker}"));
        assert_malformed_lines(&closed, [(line, FENCE), (number + 1, FENCE)]);
        assert_malformed(&changed, line, &[FENCE]);
    }
}

#[test]
fn fenced_headings_cannot_hide_a_following_row() {
    for marker in ["```", "   ~~~~"] {
        for heading in ["# comment", "## comment", "### comment"] {
            let block = format!("\n{marker}sh\n{heading}\n{marker}\n\n|");
            let (adr, number) = append_row(&adr_text(), &block);
            assert_malformed_lines(&adr, [(number + 1, FENCE), (number + 3, LATE_FENCE)]);
        }
    }
}

#[track_caller]
fn assert_detached_row(interruption: &str) {
    let adr = adr_text();
    let last = table_body(&adr).lines().last().unwrap();
    let position = adr.lines().position(|line| line == last).unwrap();
    let detached = format!(
        "{interruption}\n{last}\n{}",
        EXTRA.strip_prefix('|').unwrap()
    );
    let changed = replace_once(&adr, last, &detached);
    let number = position + 2 + interruption.matches('\n').count();
    if interruption == format!("### End\n{}", super::TABLE_SECTION) {
        assert_malformed(&changed, number - 1, &[DUPLICATE]);
    } else if interruption == super::TABLE_SECTION {
        assert_malformed(&changed, number - 1, &[DUPLICATE, OUTSIDE, OUTSIDE]);
    } else {
        assert_malformed(&changed, number, &[OUTSIDE; 2]);
    }
}

#[test]
fn detached_row_and_its_unframed_neighbor_are_refused() {
    assert_detached_row("");
}

#[test]
fn a_heading_cannot_restart_the_table() {
    assert_detached_row(super::TABLE_SECTION);
    assert_detached_row(&format!("### End\n{}", super::TABLE_SECTION));
    assert_detached_row("#### Sheet");
}

#[test]
fn only_closed_same_line_spans_protect_pipes() {
    let block = "\nprose | text\nopen `a | b\nc | d`\nshort ``a | b`\nlong `a | b``\n`a | b` then |\n\\`a | b`";
    let (adr, number) = append_row(&adr_text(), block);
    assert_malformed(&adr, number + 1, &[OUTSIDE; 7]);
}

#[test]
fn matching_backtick_runs_protect_pipes_before_and_after_the_table() {
    let prose = "`a | b` and ``a ` | b`` and ```a `` | b```\nunmatched `` then `a | b`\n`a | b\\`";
    let adr = replace_once(&adr_text(), HEADING, &format!("{prose}\n\n{HEADING}"));
    let (changed, _) = append_row(&adr, &format!("\n{prose}"));
    assert_eq!(
        problems(&parse(&inventory_text()).unwrap(), &changed),
        [] as [String; 0]
    );
}

#[test]
fn first_exposed_pipe_fixes_the_only_table_position() {
    let adr = format!(
        "{}\nprose | text\n\n{HEADING}\n{SEPARATOR}\n{EXTRA}",
        super::TABLE_SECTION
    );
    assert_malformed_lines(&adr, [2, 4, 5, 6].map(|line| (line, OUTSIDE)));
}

#[test]
fn data_rows_cannot_stand_in_for_the_header_pair() {
    let adr = adr_text();
    let line = line_at(&adr, HEADING);
    let changed = replace_once(&adr, &format!("{HEADING}\n{SEPARATOR}\n"), "");
    let mut reasons = vec![OUTSIDE; EXPECTED.len()];
    reasons[5] = RAW_ANGLE;
    assert_malformed(&changed, line, &reasons);
}

#[test]
fn bare_carriage_return_starts_a_new_line() {
    let (adr, number) = append_row(&adr_text(), "\nprose\r|");
    assert_malformed(&adr, number + 2, &[OUTSIDE]);
    assert_malformed(&adr.replace('\n', "\r\n"), number + 2, &[OUTSIDE]);
}

#[test]
fn escaped_last_pipe_does_not_close_a_row() {
    let adr = adr_text();
    let last = table_body(&adr).lines().last().unwrap();
    let position = adr.lines().position(|line| line == last).unwrap();
    let prefix = last.strip_suffix('|').unwrap();
    for slashes in [r"\", r"\\\"] {
        let changed = replace_once(&adr, last, &format!("{prefix}{slashes}|"));
        assert_malformed(&changed, position + 1, &["missing closing pipe"]);
    }
}

#[test]
fn inventory_requires_an_unescaped_closing_pipe() {
    assert_eq!(super::strip_closing_pipe(r"a \|"), None);
    assert_eq!(super::strip_closing_pipe(r"a \\\|"), None);
    assert_eq!(super::strip_closing_pipe(r"a \\|"), Some(r"a \\"));
}

#[test]
fn lookup_refuses_a_missing_or_empty_table() {
    let adr = adr_text();
    let empty = replace_once(&adr, table_body(&adr), "");
    let missing = replace_once(&empty, super::TABLE_SECTION, "### Renamed");
    assert_eq!(adr_rows(&missing).unwrap_err(), [super::no_table()]);
    for changed in [missing, empty] {
        assert_file_problems(
            &changed,
            r#"{"rows":[]}"#,
            vec![format!(
                "{} has no table under \"{}\"",
                super::ADR,
                super::TABLE_SECTION
            )],
        );
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert_eq!(super::adr_row_cells(&root, "absent").unwrap(), None);
}

#[test]
fn malformed_unframed_first_row() {
    let adr = adr_text();
    let first = table_body(&adr).lines().next().unwrap();
    assert!(first.starts_with("| 1 | `linux-clock` |") && first.ends_with('|'));
    let number = adr.lines().position(|line| line == first).unwrap() + 1;
    let changed = replace_once(&adr, first, first.trim_matches('|'));
    assert_malformed(&changed, number, &["missing opening and closing pipes"]);
}

#[test]
fn unmatched_heading_is_data_even_at_end_of_section() {
    let header = format!("preamble\n{}\n{HEADING}", super::TABLE_SECTION);
    for suffix in [
        "",
        "\n\nprose",
        "\nprose\nmore prose",
        "\n# End\n|",
        "\n## End\n|",
        "\n### End\n|",
    ] {
        let adr = format!("{header}{suffix}");
        assert_eq!(
            problems(&parse(&inventory_text()).unwrap(), &adr),
            [format!(
                "docs/adr/0005-ironafs-os.md:3: malformed table row: {DIGITS}"
            )]
        );
    }
}

#[test]
fn malformed_header_candidates_do_not_hide_the_body() {
    let adr = adr_text();
    let first = line_at(&adr, HEADING);
    for (from, to) in [
        ("Site counts", "Count"),
        (SEPARATOR, "|---|---|---|---|---|---|---|--|"),
    ] {
        let header = format!("{HEADING}\n{SEPARATOR}");
        let changed = replace_once(&header, from, to);
        let planted = replace_once(&adr, &header, &format!("{changed}\n|\nno outer pipes"));
        assert_malformed(
            &planted,
            first,
            &[
                DIGITS,
                DIGITS,
                "missing closing pipe",
                "missing opening and closing pipes",
            ],
        );
    }
}

#[test]
fn body_ends_at_whitespace_or_section_boundary() {
    let adr = adr_text();
    let inventory = parse(&inventory_text()).unwrap();
    for suffix in [
        " \t \nprose `with | a bar`\n- list\n#### Sheet".to_owned(),
        format!("# End\n{EXTRA}\n|"),
        format!("## End\n{EXTRA}\n|"),
        format!("### End\n{EXTRA}\n|"),
    ] {
        let (changed, _) = append_row(&adr, &suffix);
        assert_eq!(
            problems(&inventory, &changed),
            [] as [String; 0],
            "{suffix:?}"
        );
    }
}

#[test]
fn header_recognition_does_not_restart_after_a_blank() {
    let (adr, number) = append_row(&adr_text(), &format!("\n{HEADING}\n{SEPARATOR}"));
    assert_malformed(&adr, number + 1, &[OUTSIDE; 2]);
}

#[test]
fn adr_rows_keep_leading_zeroes_and_literal_id_text() {
    let line = "| 001 | `Fixture_call-1` | a | b | c | d | e | `none` |";
    let adr = format!("{}\n\n{HEADING}\n{SEPARATOR}\n{line}", super::TABLE_SECTION);
    let rows = adr_rows(&adr).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].number, "001");
    assert_eq!(rows[0].id, "Fixture_call-1");
    assert_eq!(rows[0].columns, ["a", "b", "c", "d", "e"]);
}

#[test]
fn implemented_row_requires_code() {
    let mut table = Table::current();
    let clock = table
        .inventory
        .rows
        .iter_mut()
        .find(|row| row.id == "linux-clock")
        .unwrap();
    assert_eq!(clock.code.take().unwrap().module, "linux_clock");
    assert!(
        clock
            .status
            .values()
            .any(|status| *status == Status::Implemented)
    );
    assert_eq!(
        problems(&table.inventory, &table.adr),
        [
            "sites.json row 1 (linux-clock) code.headers differs from the ADR's Linux ABI headers: \
             expected [\"time.h\"], found []",
            "linux-clock: implemented, but its code is not recorded",
        ]
    );
}

#[test]
fn approved_extension_refuses_code() {
    let mut table = Table::extended();
    let row = table.inventory.rows.last_mut().unwrap();
    row.code = Some(os::self_test::empty_fixture_code("fixture_call"));
    assert_eq!(row.code.as_ref().unwrap().module, "fixture_call");
    assert_eq!(
        problems(&table.inventory, &table.adr),
        ["fixture-call: code is recorded, but it is implemented nowhere"]
    );
}

#[test]
fn malformed_table_still_checks_copy_rules() {
    let mut table = Table::current();
    let (adr, number) = append_row(&table.adr, "|");
    let clock = table.inventory.rows.first_mut().unwrap();
    assert_eq!(clock.code.take().unwrap().module, "linux_clock");
    assert_eq!(
        problems(&table.inventory, &adr),
        [
            format!(
                "docs/adr/0005-ironafs-os.md:{number}: malformed table row: missing closing pipe"
            ),
            "linux-clock: implemented, but its code is not recorded".to_owned(),
        ]
    );
}

#[test]
fn split_cells_keeps_escaped_bars() {
    assert_eq!(split_cells("| a \\| b | c |"), ["a \\| b", "c"]);
}

#[test]
fn parse_reads_statuses_and_the_code_of_implemented_rows() {
    let inventory = parse(&inventory_text()).unwrap();
    let clock = inventory
        .rows
        .iter()
        .find(|row| row.id == "linux-clock")
        .unwrap();
    assert_eq!(
        clock.status.get("aarch64-unknown-linux-gnu"),
        Some(&Status::Implemented)
    );
    let code = clock.code.as_ref().unwrap();
    assert_eq!(code.module, "linux_clock");
    assert_eq!(
        code.blocks.first().map(|block| block.kind),
        Some(BlockKind::Call)
    );
    let pipe_io = inventory
        .rows
        .iter()
        .find(|row| row.id == "windows-pipe-io")
        .unwrap();
    assert!(pipe_io.code.is_none());
}

#[test]
fn parse_reads_a_row_s_c_expressions_and_refuses_any_outside_their_alphabet() {
    let text = inventory_text();
    let with = |expressions: &str| {
        text.replacen(
            "\"module\": \"linux_clock\",",
            &format!("\"module\": \"linux_clock\",\n      \"expressions\": {expressions},"),
            1,
        )
    };
    let clock = |inventory: &super::Inventory| {
        inventory
            .rows
            .iter()
            .find(|row| row.id == "linux-clock")
            .and_then(|row| row.code.clone())
            .unwrap()
    };
    assert_eq!(
        clock(&parse(&text).unwrap()).expressions,
        Vec::<(String, String)>::new()
    );
    assert_eq!(
        clock(&parse(&with("{\"CMSG_LEN_ONE\": \"CMSG_LEN(sizeof(int))\"}")).unwrap()).expressions,
        [(
            "CMSG_LEN_ONE".to_owned(),
            "CMSG_LEN(sizeof(int))".to_owned()
        )]
    );
    for refused in [
        "{\"X\": \"1) || (0\"}",
        "{\"X\": \"1) | (0\"}",
        "{\"X\": \"(1\"}",
        "{\"X\": \"1)\"}",
        "{\"X\": \")1(\"}",
        "{\"X\": \"1 || 0\"}",
        "{\"X\": \"1 < 2\"}",
        "{\"X\": \"1 > 2\"}",
        "{\"X\": \"1 <<< 2\"}",
        "{\"X\": \"A | (1 << (B - 1))\"}",
        "{\"X\": \"sizeof(int)) + (0\"}",
        "{\"X\": \"1 /* 2 */\"}",
        "{\"X\": \"1, 2\"}",
        "{\"X\": \"1; int y\"}",
        "{\"X\": \"\\\"s\\\"\"}",
        "{\"X\": \"1)\\n#include <x.h>\\n(1\"}",
        "{\"X\": \"\"}",
        "{\"x y\": \"1\"}",
        "{\"X\": \"4\"}",
        "{\"X\": \"(2 * 2) + 0x0\"}",
    ] {
        let error = parse(&with(refused)).unwrap_err().join("\n");
        assert!(error.contains("expressions"), "{refused}: {error}");
    }
}

#[test]
fn parse_reads_a_row_s_feature_macros_and_refuses_any_but_gnu_source() {
    let text = inventory_text();
    let with = |defines: &str| {
        text.replacen(
            "\"module\": \"linux_clock\",",
            &format!("\"module\": \"linux_clock\",\n      \"defines\": {defines},"),
            1,
        )
    };
    let clock = |inventory: &super::Inventory| {
        inventory
            .rows
            .iter()
            .find(|row| row.id == "linux-clock")
            .and_then(|row| row.code.clone())
            .unwrap()
    };
    assert_eq!(clock(&parse(&text).unwrap()).defines, Vec::<String>::new());
    assert_eq!(
        clock(&parse(&with("[\"_GNU_SOURCE\"]")).unwrap()).defines,
        ["_GNU_SOURCE"]
    );
    let refused = parse(&with("[\"_POSIX_C_SOURCE 1\\n#include <x.h>\"]"))
        .unwrap_err()
        .join("\n");
    assert!(refused.contains("is not a feature macro"), "{refused}");
}

#[test]
fn parse_reads_a_row_s_qualified_constants_and_refuses_any_it_does_not_record() {
    let text = inventory_text();
    let with = |qualified: &str| {
        text.replacen(
            "\"module\": \"linux_clock\",",
            &format!("\"module\": \"linux_clock\",\n      \"qualified\": {qualified},"),
            1,
        )
    };
    let clock = |inventory: &super::Inventory| {
        inventory
            .rows
            .iter()
            .find(|row| row.id == "linux-clock")
            .and_then(|row| row.code.clone())
            .unwrap()
    };
    assert_eq!(
        clock(&parse(&text).unwrap()).qualified,
        Vec::<String>::new()
    );
    assert_eq!(
        clock(&parse(&with("[\"CLOCK_BOOTTIME\"]")).unwrap()).qualified,
        ["CLOCK_BOOTTIME"]
    );
    // A qualified constant proved through an expression would not be
    // compared with the name the probe found.
    let both = with("[\"CLOCK_BOOTTIME\"]").replacen(
        "\"module\": \"linux_clock\",",
        "\"module\": \"linux_clock\",\n      \"expressions\": {\"CLOCK_BOOTTIME\": \"CLOCK_MONOTONIC + 6\"},",
        1,
    );
    let refused = parse(&both).unwrap_err().join("\n");
    assert!(
        refused.contains("compared with its own C name"),
        "{refused}"
    );
    let refused = parse(&with("[\"SCM_PIDFD\"]")).unwrap_err().join("\n");
    assert!(
        refused.contains("not one of the row's constants"),
        "{refused}"
    );
}

#[test]
fn problems_name_each_planted_departure() {
    let text = inventory_text();
    let cases: [(&str, String, &str); 9] = [
        (
            "a text column changed",
            replace_once(
                &text,
                "one_of(CLOCK_BOOTTIME, CLOCK_MONOTONIC)",
                "one_of(CLOCK_REALTIME, CLOCK_MONOTONIC)",
            ),
            "sites.json row 1 (linux-clock) differs from the ADR's row 1 (linux-clock)",
        ),
        (
            "musl differing from glibc",
            text.replacen(
                "\"x86_64-unknown-linux-musl\": \"implemented\"",
                "\"x86_64-unknown-linux-musl\": \"approved\"",
                1,
            ),
            "a musl build compiles",
        ),
        (
            "a target outside the allowlist",
            text.replacen(
                "\"aarch64-apple-darwin\": \"implemented\"",
                "\"aarch64-apple-darwin\": \"implemented\",\n        \"x86_64-apple-darwin\": \"implemented\"",
                1,
            ),
            "is not a target of ADR 0005",
        ),
        (
            "an implemented row with no code",
            text.replacen(
                "\"aarch64-apple-darwin\": \"approved\"",
                "\"aarch64-apple-darwin\": \"implemented\"",
                1,
            ),
            "its code is not recorded",
        ),
        (
            "a row with an open prerequisite implemented",
            text.replacen(
                "`pending(pipe_completion_owner)`\",\n      \"status\": {\n        \"x86_64-pc-windows-msvc\": \"approved\"",
                "`pending(pipe_completion_owner)`\",\n      \"status\": {\n        \"x86_64-pc-windows-msvc\": \"implemented\"",
                1,
            ),
            "`pending(pipe_completion_owner)` leaves a prerequisite open",
        ),
        (
            "a call of a function the row does not declare",
            text.replacen(
                "\"operation\": \"abi::clock_gettime\"",
                "\"operation\": \"abi::clock_settime\"",
                1,
            ),
            "cannot hold `abi::clock_settime(id, out)`",
        ),
        (
            "a write that is not volatile",
            text.replacen(
                "\"operation\": \"core::ptr::write_volatile\"",
                "\"operation\": \"core::ptr::write\"",
                1,
            ),
            "cannot hold `core::ptr::write(byte, 0)`",
        ),
        (
            "an unknown block kind",
            text.replacen("\"kind\": \"write\"", "\"kind\": \"poke\"", 1),
            "block kind `poke`",
        ),
        (
            "a row removed",
            text.replacen("\"id\": \"darwin-clock\"", "\"id\": \"darwin-clocks\"", 1),
            "differs from the ADR's row",
        ),
    ];
    assert_caught(&text, &cases);
}

/// Each case's plant changes the copy, and the problems found contain its
/// expected phrase.
#[track_caller]
fn assert_caught(text: &str, cases: &[(&str, String, &str)]) {
    for (name, planted, expected) in cases {
        assert_ne!(planted.as_str(), text, "{name}: the plant changed nothing");
        let found = match parse(planted) {
            Ok(inventory) => problems(&inventory, &adr_text()),
            Err(found) => found,
        };
        assert!(
            found.iter().any(|problem| problem.contains(*expected)),
            "{name}: {found:?}"
        );
    }
}

#[test]
fn linux_abi_headers_match_the_adr_in_order_and_case() {
    let mut inventory = parse(&inventory_text()).unwrap();
    let index = inventory
        .rows
        .iter()
        .position(|row| row.id == "linux-random")
        .unwrap();
    let headers = inventory.rows[index].code.as_ref().unwrap().headers.clone();
    assert!(headers.iter().any(|header| header == "sys/syscall.h"));
    let adr = adr_text();
    assert_eq!(problems(&inventory, &adr), [] as [String; 0]);

    let mut missing = headers.clone();
    missing.retain(|header| header != "sys/syscall.h");
    let mut extra = headers.clone();
    extra.push("extra.h".to_owned());
    let mut reordered = headers.clone();
    reordered.reverse();
    let case_changed = headers
        .iter()
        .map(|header| header.replace("syscall.h", "Syscall.h"))
        .collect();
    for changed in [missing, extra, reordered, case_changed] {
        inventory.rows[index].code.as_mut().unwrap().headers = changed.clone();
        let found = problems(&inventory, &adr);
        assert!(
            found.iter().any(|problem| {
                problem.contains("row 8 (linux-random)")
                    && problem.contains("Linux ABI headers")
                    && problem.contains("sys/syscall.h")
            }),
            "{changed:?}: {found:?}"
        );
    }
}

#[track_caller]
fn adr_site_row<'a>(adr: &'a str, site: &str) -> &'a str {
    adr.lines()
        .find(|line| line.starts_with("| ") && line.contains(&format!(" | `{site}` | ")))
        .unwrap()
}

#[track_caller]
fn with_adr_headers(adr: &str, site: &str, cell: &str) -> String {
    let row = adr_site_row(adr, site);
    let (rest, _) = row.strip_suffix(" |").unwrap().rsplit_once(" | ").unwrap();
    replace_once(adr, row, &format!("{rest} | {cell} |"))
}

#[test]
fn adr_header_cells_require_the_exact_code_span_list_syntax() {
    let inventory = parse(&inventory_text()).unwrap();
    let adr = adr_text();
    for (cell, suffix) in [
        ("", r#"expected a code span, found """#),
        ("none", r#"expected a code span, found "none""#),
        ("time.h", r#"expected a code span, found "time.h""#),
        ("`time.h`,", r#"expected a code span, found "`time.h`,""#),
        ("`time.h`, ", r#"expected a code span, found "`time.h`,""#),
        (
            "`time.h`,`sys/types.h`",
            r#"invalid header name "time.h`,`sys/types.h""#,
        ),
        ("`/time.h`", r#"invalid header name "/time.h""#),
        ("`sys//time.h`", r#"invalid header name "sys//time.h""#),
        ("`../time.h`", r#"invalid header name "../time.h""#),
        ("`sys/.time.h`", r#"invalid header name "sys/.time.h""#),
        ("`sys/time.h/`", r#"invalid header name "sys/time.h/""#),
        ("`sys/time.H`", r#"invalid header name "sys/time.H""#),
        (r"`sys\time.h`", r#"invalid header name "sys\\time.h""#),
    ] {
        let changed = with_adr_headers(&adr, "linux-clock", cell);
        assert_eq!(
            problems(&inventory, &changed),
            [format!(
                "ADR row 1 (linux-clock) Linux ABI headers: {suffix}"
            )],
            "{cell:?}"
        );
    }
    for cell in ["`tíme.h`", "``", "`time.h`,  `sys/types.h`", "`time.h` &"] {
        let changed = with_adr_headers(&adr, "linux-clock", cell);
        let row = adr_site_row(&changed, "linux-clock");
        assert_malformed(&changed, line_at(&changed, row), &[CELL]);
    }
    let valid = ["_linux-v2.1/abi-types.h".to_owned()];
    assert_eq!(
        super::parse_headers_cell("`_linux-v2.1/abi-types.h`"),
        Ok(valid.to_vec())
    );
}

#[test]
fn both_header_lists_are_validated_independently() {
    let adr = adr_text();
    for (headers, diagnostic) in [
        (vec!["time.h", "time.h"], "duplicate header"),
        (vec!["../time.h"], "invalid header name"),
    ] {
        let cell = headers
            .iter()
            .map(|header| format!("`{header}`"))
            .collect::<Vec<_>>()
            .join(", ");
        let changed_adr = with_adr_headers(&adr, "linux-clock", &cell);
        let mut inventory = parse(&inventory_text()).unwrap();
        let mut changed_inventory = inventory.clone();
        changed_inventory.rows[0].code.as_mut().unwrap().headers =
            headers.into_iter().map(str::to_owned).collect();

        let originals = problems(&inventory, &adr);
        let only_adr = problems(&inventory, &changed_adr);
        let only_mirror = problems(&changed_inventory, &adr);
        let both = problems(&changed_inventory, &changed_adr);
        assert_eq!(originals, [] as [String; 0]);
        assert_eq!(only_adr.len(), 1);
        assert_eq!(only_mirror.len(), 1);
        assert!(only_adr[0].starts_with("ADR row 1 (linux-clock) Linux ABI headers:"));
        assert!(only_mirror[0].starts_with("sites.json row 1 (linux-clock) code.headers:"));
        assert!(only_adr[0].contains(diagnostic));
        assert!(only_mirror[0].contains(diagnostic));
        assert_eq!(both, [only_adr[0].clone(), only_mirror[0].clone()]);

        inventory.rows[0].columns[2] = "a different library".to_owned();
        assert!(problems(&inventory, &adr)[0].contains("the copy keeps the table's text"));
    }
}

#[test]
fn none_omits_the_staged_mirror_and_keeps_an_implemented_empty_array() {
    let mut inventory = parse(&inventory_text()).unwrap();
    let adr = adr_text();
    let route = inventory
        .rows
        .iter()
        .find(|row| row.id == "linux-rtnetlink")
        .unwrap();
    assert!(route.code.is_none());
    assert!(route.approved_headers.is_none());
    let wipe = inventory
        .rows
        .iter_mut()
        .find(|row| row.id == "mem-wipe")
        .unwrap();
    let headers = &mut wipe.code.as_mut().unwrap().headers;
    assert_eq!(*headers, [] as [String; 0]);
    assert_eq!(problems(&inventory, &adr), [] as [String; 0]);

    let changed_adr = with_adr_headers(&adr, "linux-rtnetlink", "`linux/rtnetlink.h`");
    assert!(changed_adr.contains("| `linux/rtnetlink.h` |"));
    let found = problems(&inventory, &changed_adr);
    assert_eq!(found.len(), 1);
    assert!(found[0].contains("row 23 (linux-rtnetlink) approved_headers"));
    assert!(found[0].contains("expected [\"linux/rtnetlink.h\"], found []"));

    let wipe = inventory
        .rows
        .iter_mut()
        .find(|row| row.id == "mem-wipe")
        .unwrap();
    wipe.code
        .as_mut()
        .unwrap()
        .headers
        .push("string.h".to_owned());
    let found = problems(&inventory, &adr);
    assert_eq!(found.len(), 1);
    assert!(found[0].contains(&format!("row {} (mem-wipe)", wipe_number())));
    assert!(found[0].contains("expected [], found [\"string.h\"]"));

    let changed_adr = with_adr_headers(&adr, "mem-wipe", "`string.h`");
    let found = problems(&inventory, &changed_adr);
    assert_eq!(found.len(), 1);
    assert!(found[0].contains(&format!(
        "row {} (mem-wipe) Linux ABI headers: expected `none`",
        wipe_number()
    )));
}

#[test]
fn linux_header_eligibility_reads_the_parsed_targets_and_declarations() {
    let inventory = parse(&inventory_text()).unwrap();
    let adr = adr_text();
    for (id, column, from, to, eligible) in [
        (
            "linux-clock",
            0,
            "`targets(linux)`",
            "`targets(macos)`",
            false,
        ),
        (
            "unix-nodump",
            0,
            "`targets(linux, macos)`",
            "`targets(macos, linux)`",
            true,
        ),
    ] {
        let mut changed = inventory.clone();
        let row = changed.rows.iter_mut().find(|row| row.id == id).unwrap();
        let site = format!(
            "row {} ({id}) Linux ABI headers: expected `none`",
            row.number
        );
        let number = row.number.clone();
        let cell = &mut row.columns[column];
        let original = cell.clone();
        *cell = cell.replacen(from, to, 1);
        assert_ne!(*cell, original, "{from}");
        let changed_adr = adr.replacen(&original, cell, 1);
        let found = problems(&changed, &changed_adr);
        assert!(
            !found
                .iter()
                .any(|problem| problem.starts_with(&format!("ADR row {number} "))
                    && !problem.contains("Linux ABI headers")),
            "{to}: the plant must still read: {found:?}"
        );
        let refused = found.iter().any(|problem| problem.contains(&site));
        assert_eq!(refused, !eligible, "{to}: {found:?}");
    }
    // A row that declares nothing, here the wipe, names no headers.
    let changed_adr = with_adr_headers(&adr, "mem-wipe", "`string.h`");
    assert!(
        problems(&inventory, &changed_adr)
            .iter()
            .any(|problem| problem.contains(&format!(
                "row {} (mem-wipe) Linux ABI headers: expected `none`",
                wipe_number()
            )))
    );
}

#[test]
fn statuses_cover_exactly_the_row_s_targets() {
    let text = inventory_text();
    let cases: [(&str, String, &str); 3] = [
        (
            "a status missing for a covered target",
            replace_once(&text,
                ",\n        \"aarch64-apple-darwin\": \"approved\"\n      },\n      \"code\": {\n        \"module\": \"unix_nodump\"",
                "\n      },\n      \"code\": {\n        \"module\": \"unix_nodump\"",
            ),
            "unix-nodump: no status for aarch64-apple-darwin, which the ADR's row covers",
        ),
        (
            "a status outside the row's targets",
            text.replacen(
                "\"status\": {\n        \"aarch64-apple-darwin\": \"approved\"\n      }",
                "\"status\": {\n        \"aarch64-apple-darwin\": \"approved\",\n        \"x86_64-pc-windows-msvc\": \"approved\"\n      }",
                1,
            ),
            "darwin-clock: a status for x86_64-pc-windows-msvc, which the ADR's row does not cover",
        ),
        (
            "a withheld target implemented",
            text.replacen(
                "\"x86_64-unknown-linux-musl\": \"approved\",\n        \"aarch64-unknown-linux-musl\": \"approved\"",
                "\"x86_64-unknown-linux-musl\": \"implemented\",\n        \"aarch64-unknown-linux-musl\": \"approved\"",
                1,
            ),
            "linux-fdpass: implemented on x86_64-unknown-linux-musl, which the ADR's row withholds under sheet14",
        ),
    ];
    assert_caught(&text, &cases);
}

#[test]
fn a_clause_the_grammar_refuses_is_reported_from_the_adr_row() {
    let inventory = parse(&inventory_text()).unwrap();
    let adr = adr_text();
    let mut changed = inventory.clone();
    let row = changed
        .rows
        .iter_mut()
        .find(|row| row.id == "darwin-clock")
        .unwrap();
    let cell = &mut row.columns[4];
    assert_eq!(cell, "`none()`");
    *cell = "`calls(clock_gettime_nsec_np, 1)`".to_owned();
    let changed_adr = adr.replacen(
        "| `items(C, safe)` | `none()` | `none` |",
        "| `items(C, safe)` | `calls(clock_gettime_nsec_np, 1)` | `none` |",
        1,
    );
    assert_ne!(changed_adr, adr);
    let found = problems(&changed, &changed_adr);
    assert_eq!(
        found,
        [
            "ADR row 2 (darwin-clock) Site counts: `calls(clock_gettime_nsec_np, 1)`: `calls` is no \
          clause of the Site counts column"
        ]
    );
}

#[test]
fn a_misordered_row_does_not_get_compared_to_the_wrong_approved_headers() {
    let mut inventory = parse(&inventory_text()).unwrap();
    inventory.rows.swap(0, 1);
    let found = problems(&inventory, &adr_text());
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].contains("row 2 (darwin-clock) differs from the ADR's row 1"));
    assert!(found[1].contains("row 1 (linux-clock) differs from the ADR's row 2"));
}

#[test]
fn a_block_s_kind_comes_from_the_copy_s_own_lists() {
    use super::BlockKind;
    assert_eq!(BlockKind::of("core::ptr::write_volatile"), BlockKind::Write);
    assert_eq!(BlockKind::of("core::ptr::read_unaligned"), BlockKind::Read);
    assert_eq!(BlockKind::of("OwnedFd::from_raw_fd"), BlockKind::Adopt);
    assert_eq!(
        BlockKind::of("OwnedHandle::from_raw_handle"),
        BlockKind::Adopt
    );
    assert_eq!(BlockKind::of("Arc::from_raw"), BlockKind::Adopt);
    assert_eq!(BlockKind::of("abi::syscall"), BlockKind::Call);
    // A same-named write elsewhere is no write.
    assert_eq!(BlockKind::of("shadow::write_volatile"), BlockKind::Call);
}

#[test]
fn linux_descriptor_walk_rows_are_staged_with_approved_headers() {
    let adr = adr_text();
    let copy = inventory_text();
    let inventory = parse(&copy).unwrap();
    let rows = complete_rows(&adr, &inventory, EXPECTED).unwrap();
    assert_eq!(problems(&inventory, &adr), [] as [String; 0]);

    let raw = crate::json::parse(&copy).unwrap();
    let raw_rows = raw.get("rows").unwrap().as_array().unwrap();
    let linux_targets = [
        "aarch64-unknown-linux-gnu",
        "aarch64-unknown-linux-musl",
        "x86_64-unknown-linux-gnu",
        "x86_64-unknown-linux-musl",
    ];
    let cases: [(&str, &str, &[&str]); 3] = [
        ("30", "linux-openat", &["fcntl.h", "errno.h"]),
        (
            "31",
            "linux-fstatat",
            &["fcntl.h", "sys/stat.h", "unistd.h", "sys/syscall.h"],
        ),
        (
            "32",
            "linux-getdents",
            &["dirent.h", "unistd.h", "sys/syscall.h"],
        ),
    ];
    let msg = "approved_headers differs";
    for (number, id, headers) in cases {
        let position = EXPECTED
            .iter()
            .position(|identity| *identity == (number, id))
            .unwrap();
        assert_eq!(rows[position].number, number);
        assert_eq!(rows[position].id, id);
        let row = &inventory.rows[position];
        assert_eq!(row.status.len(), 4);
        for target in linux_targets {
            assert_eq!(row.status.get(target), Some(&Status::Approved));
        }
        assert!(row.code.is_none());
        assert!(raw_rows[position].get("code").is_none());
        let expected: Vec<_> = headers.iter().copied().map(str::to_owned).collect();
        assert_eq!(row.approved_headers.as_deref(), Some(expected.as_slice()));

        let mut drifted = inventory.clone();
        let mirror = &mut drifted.rows[position].approved_headers;
        mirror.as_mut().unwrap().reverse();
        let found = problems(&drifted, &adr);
        assert!(
            found.iter().any(|problem| problem.contains(msg)),
            "{id}: {found:?}"
        );
    }
}
