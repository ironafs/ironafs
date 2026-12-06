// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the inventory reader: the repository's own copy and ADR, and
//! planted departures from them.

use std::path::Path;

use super::{BlockKind, Status, adr_rows, parse, problems, split_cells};

fn repository_file(path: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(path)).unwrap()
}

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
fn adr_rows_read_all_twenty_four_rows() {
    let rows = adr_rows(&adr_text());
    assert_eq!(rows.len(), 24);
    assert_eq!(rows.first().map(|row| row.id.as_str()), Some("linux-clock"));
    assert_eq!(rows.last().map(|row| row.id.as_str()), Some("mem-wipe"));
    let udp6 = rows.iter().find(|row| row.id == "linux-udp6").unwrap();
    assert!(udp6.columns[1].contains("`arg(socket, 1, bits(SOCK_DGRAM, SOCK_CLOEXEC))`"));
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
        let error = parse(&with(refused)).unwrap_err();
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
    let refused = parse(&with("[\"_POSIX_C_SOURCE 1\\n#include <x.h>\"]")).unwrap_err();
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
    let refused = parse(&both).unwrap_err();
    assert!(
        refused.contains("compared with its own C name"),
        "{refused}"
    );
    let refused = parse(&with("[\"SCM_PIDFD\"]")).unwrap_err();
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
            text.replacen(
                "one_of(CLOCK_BOOTTIME, CLOCK_MONOTONIC)",
                "one_of(CLOCK_REALTIME, CLOCK_MONOTONIC)",
                1,
            ),
            "differs from the ADR's row",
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

/// Each case's plant changes the copy, and the problems found include its
/// expected phrase.
#[track_caller]
fn assert_caught(text: &str, cases: &[(&str, String, &str)]) {
    for (name, planted, expected) in cases {
        assert_ne!(planted.as_str(), text, "{name}: the plant changed nothing");
        let found = match parse(planted) {
            Ok(inventory) => problems(&inventory, &adr_text()),
            Err(error) => vec![error],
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

fn with_adr_headers(adr: &str, site: &str, cell: &str) -> String {
    let row = adr
        .lines()
        .find(|line| line.starts_with("| ") && line.contains(&format!(" | `{site}` | ")))
        .unwrap();
    let (rest, _) = row.strip_suffix(" |").unwrap().rsplit_once(" | ").unwrap();
    adr.replacen(row, &format!("{rest} | {cell} |"), 1)
}

#[test]
fn adr_header_cells_require_the_exact_code_span_list_syntax() {
    let inventory = parse(&inventory_text()).unwrap();
    let adr = adr_text();
    for cell in [
        "",
        "none",
        "time.h",
        "``",
        "`time.h`,",
        "`time.h`, ",
        "`time.h`,`sys/types.h`",
        "`time.h`,  `sys/types.h`",
        "`/time.h`",
        "`sys//time.h`",
        "`../time.h`",
        "`sys/.time.h`",
        "`sys/time.h/`",
        "`sys/time.H`",
        "`tíme.h`",
        "`sys\\time.h`",
    ] {
        let changed = with_adr_headers(&adr, "linux-clock", cell);
        let found = problems(&inventory, &changed);
        assert!(
            found
                .iter()
                .any(|problem| problem.starts_with("ADR row 1 (linux-clock) Linux ABI headers:")),
            "{cell:?}: {found:?}"
        );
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
        assert_eq!(both, [only_mirror[0].clone(), only_adr[0].clone()]);

        inventory.rows[0].columns[2] = "a different library".to_owned();
        assert!(problems(&inventory, &adr)[0].contains("the copy keeps the table's text"));
    }
}

#[test]
fn none_means_an_empty_mirror_even_for_a_row_without_code() {
    let mut inventory = parse(&inventory_text()).unwrap();
    let adr = adr_text();
    let route = inventory
        .rows
        .iter()
        .find(|row| row.id == "linux-rtnetlink")
        .unwrap();
    assert!(route.code.is_none());
    let wipe = inventory
        .rows
        .iter_mut()
        .find(|row| row.id == "mem-wipe")
        .unwrap();
    let headers = &mut wipe.code.as_mut().unwrap().headers;
    assert_eq!(*headers, [] as [String; 0]);
    assert_eq!(problems(&inventory, &adr), [] as [String; 0]);

    let changed_adr = with_adr_headers(&adr, "linux-rtnetlink", "`linux/rtnetlink.h`");
    let found = problems(&inventory, &changed_adr);
    assert_eq!(found.len(), 1);
    assert!(found[0].contains("row 23 (linux-rtnetlink)"));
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
    assert!(found[0].contains("row 24 (mem-wipe)"));
    assert!(found[0].contains("expected [], found [\"string.h\"]"));

    let changed_adr = with_adr_headers(&adr, "mem-wipe", "`string.h`");
    let found = problems(&inventory, &changed_adr);
    assert_eq!(found.len(), 1);
    assert!(found[0].contains("row 24 (mem-wipe) Linux ABI headers: expected `none`"));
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
            .any(|problem| problem.contains("row 24 (mem-wipe) Linux ABI headers: expected `none`"))
    );
}

#[test]
fn statuses_cover_exactly_the_row_s_targets() {
    let text = inventory_text();
    let cases: [(&str, String, &str); 3] = [
        (
            "a status missing for a covered target",
            text.replacen(
                ",\n        \"aarch64-apple-darwin\": \"approved\"\n      },\n      \"code\": {\n        \"module\": \"unix_nodump\"",
                "\n      },\n      \"code\": {\n        \"module\": \"unix_nodump\"",
                1,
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
fn recorded_code_is_bound_to_the_items_and_writes_the_clauses_name() {
    let text = inventory_text();
    let cases: [(&str, String, &str); 3] = [
        (
            "a declaration and its call, both recorded, that the ADR does not name",
            text.replacen("\"name\": \"clock_gettime\"", "\"name\": \"clock_settime\"", 1)
                .replacen(
                    "\"operation\": \"abi::clock_gettime\"",
                    "\"operation\": \"abi::clock_settime\"",
                    1,
                ),
            "linux-clock: declares `clock_settime`, which the ADR's row does not name (point \
             7.1), on aarch64-unknown-linux-gnu",
        ),
        (
            "a same-named write of another path, recorded alike",
            text.replacen(
                "\"operation\": \"core::ptr::write_volatile\"",
                "\"operation\": \"crate::shadow::write_volatile\"",
                1,
            ),
            "mem-wipe: a block calls `crate::shadow::write_volatile`, which the ADR's row does \
             not name",
        ),
        (
            "an item declared only for another target of the row",
            text.replacen(
                "\"aarch64-apple-darwin\": \"approved\"\n      },\n      \"code\": {\n        \"module\": \"unix_nodump\"",
                "\"aarch64-apple-darwin\": \"implemented\"\n      },\n      \"code\": {\n        \"module\": \"unix_nodump\"",
                1,
            ),
            "unix-nodump: declares `prctl`, which the ADR's row does not name (point 7.1), on \
             aarch64-apple-darwin",
        ),
    ];
    assert_caught(&text, &cases);
}
