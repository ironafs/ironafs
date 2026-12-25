// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the row clause reader: every row of the repository's ADR, and
//! planted departures from the grammar and from the clauses' meaning.

use std::path::Path;

use super::super::inventory::tests::{Table, complete_rows};
use super::super::inventory::{AdrRow, adr_row_cells, problems};
use super::{Column, Contract};
use crate::fixture::replace_once;

fn row_cells(id: &str) -> [String; 5] {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    adr_row_cells(&root, id).unwrap().unwrap()
}

fn contract(id: &str) -> Contract {
    Contract::read(&row_cells(id)).unwrap()
}

fn read_clauses(rows: &[AdrRow]) -> Result<Vec<(&str, &str)>, Vec<String>> {
    let mut read = Vec::new();
    for row in rows {
        if let Err(found) = Contract::read(&row.columns) {
            return Err(found
                .into_iter()
                .map(|problem| format!("ADR row {} ({}) {problem}", row.number, row.id))
                .collect());
        }
        read.push((row.number.as_str(), row.id.as_str()));
    }
    Ok(read)
}

#[test]
fn every_row_of_the_adr_reads() {
    for table in [
        Table::current(),
        Table::extended(),
        Table::extended_with_staged_headers(),
    ] {
        let rows = complete_rows(&table.adr, &table.inventory, &table.expected).unwrap();
        assert_eq!(read_clauses(&rows).unwrap(), table.expected);
        assert_eq!(problems(&table.inventory, &table.adr), [] as [String; 0]);
    }
}

#[test]
fn mirrored_bad_final_clause_fails_both_readers() {
    let Table {
        mut adr,
        mut inventory,
        expected,
    } = Table::extended();
    let cell = &mut inventory.rows.last_mut().unwrap().columns[4];
    assert_eq!(cell, "`call(fixture_call, 1)`");
    let bad = "`calls(fixture_call, 1)`";
    adr = replace_once(&adr, cell, bad);
    bad.clone_into(cell);
    let rows = complete_rows(&adr, &inventory, &expected).unwrap();
    assert_eq!(rows.last().unwrap().columns[4], bad);
    assert_eq!(inventory.rows.last().unwrap().columns[4], bad);
    let refusal = [
        "ADR row 9001 (fixture-call) Site counts: `calls(fixture_call, 1)`: \
         `calls` is no clause of the Site counts column",
    ];
    assert_eq!(read_clauses(&rows).unwrap_err(), refusal);
    assert_eq!(problems(&inventory, &adr), refusal);
}

#[test]
fn targets_expand_to_the_point_5_3_triples_with_withheld_ones_apart() {
    let fdpass = contract("linux-fdpass");
    assert_eq!(
        fdpass.domain().into_iter().collect::<Vec<_>>(),
        [
            "aarch64-unknown-linux-gnu",
            "aarch64-unknown-linux-musl",
            "x86_64-unknown-linux-gnu",
            "x86_64-unknown-linux-musl",
        ]
    );
    assert_eq!(
        fdpass.withheld_by("x86_64-unknown-linux-musl"),
        Some("sheet14")
    );
    assert_eq!(fdpass.withheld_by("x86_64-unknown-linux-gnu"), None);
    assert_eq!(contract("mem-wipe").domain().len(), 7);
    assert_eq!(
        contract("unix-nodump")
            .domain()
            .into_iter()
            .collect::<Vec<_>>(),
        [
            "aarch64-apple-darwin",
            "aarch64-unknown-linux-gnu",
            "aarch64-unknown-linux-musl",
            "x86_64-unknown-linux-gnu",
            "x86_64-unknown-linux-musl",
        ]
    );
}

#[test]
fn on_limits_a_clause_to_its_group() {
    let nodump = contract("unix-nodump");
    assert_eq!(
        nodump.declarations("x86_64-unknown-linux-gnu"),
        ["setrlimit", "prctl"]
    );
    assert_eq!(nodump.declarations("aarch64-apple-darwin"), ["setrlimit"]);
    let link = |target| {
        nodump
            .on(Column::Link, target)
            .into_iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(link("x86_64-unknown-linux-musl"), ["items(c_library)"]);
    assert_eq!(link("aarch64-apple-darwin"), ["items(libSystem)"]);
}

#[test]
fn pending_names_the_prerequisites_that_refuse_implementation() {
    let target = "x86_64-unknown-linux-gnu";
    assert_eq!(
        contract("linux-rtnetlink").pending(target),
        ["netlink_group_set"]
    );
    assert_eq!(
        contract("windows-pipe-io").pending("x86_64-pc-windows-msvc"),
        ["windows_link_5_4", "pipe_completion_owner"]
    );
    assert_eq!(contract("linux-clock").pending(target), [] as [&str; 0]);
}

#[test]
fn only_rows_declaring_on_linux_may_name_linux_headers() {
    assert!(contract("linux-clock").declares_on_linux());
    assert!(contract("linux-fdpass").declares_on_linux());
    assert!(!contract("mem-wipe").declares_on_linux());
    assert!(!contract("darwin-clock").declares_on_linux());
}

/// Replaces `from` with `to` in column `column` of row `id`, and returns
/// the problems the reader finds; the plant must change the cell.
#[track_caller]
fn planted(id: &str, column: usize, from: &str, to: &str) -> Vec<String> {
    let mut cells = row_cells(id);
    let cell = cells.get_mut(column).unwrap();
    let changed = cell.replacen(from, to, 1);
    assert_ne!(*cell, changed, "the plant changed nothing: {from}");
    *cell = changed;
    // A plant the reader accepts gives no problem, and fails its case.
    Contract::read(&cells).err().unwrap_or_default()
}

/// Each plant: its name, the row, the column, the text it replaces, the
/// replacement and a phrase the problems found must contain.
const PLANTS: &[(&str, &str, usize, &str, &str, &str)] = &[
    (
        "an unknown clause",
        "linux-clock",
        1,
        "`source_proof(clock_private_site)`",
        "`source_proof(clock_private_site)`, `frobnicate(clock_gettime)`",
        "`frobnicate` is no clause",
    ),
    (
        "an unknown clause on an approved-only row",
        "darwin-clock",
        4,
        "`none()`",
        "`calls(clock_gettime_nsec_np, 1)`",
        "`calls` is no clause",
    ),
    (
        "text left over after a span",
        "linux-clock",
        4,
        "`call(clock_gettime, 1)`",
        "`call(clock_gettime, 1)` only",
        "text left over",
    ),
    (
        "a comma without its space between spans",
        "linux-clock",
        1,
        "`, `arg(",
        "`,`arg(",
        "text left over",
    ),
    (
        "two clauses in one span",
        "linux-clock",
        4,
        "`call(clock_gettime, 1)`",
        "`call(clock_gettime, 1), call(clock_gettime, 1)`",
        "text left over",
    ),
    (
        "a second space between operands",
        "linux-clock",
        4,
        "call(clock_gettime, 1)",
        "call(clock_gettime,  1)",
        "expected a name",
    ),
    (
        "a duplicate clause",
        "linux-clock",
        4,
        "`call(clock_gettime, 1)`",
        "`call(clock_gettime, 1)`, `call(clock_gettime, 1)`",
        "is given twice",
    ),
    (
        "a wrong operand kind",
        "linux-clock",
        4,
        "call(clock_gettime, 1)",
        "call(clock_gettime, one)",
        "is a count",
    ),
    (
        "a zero count",
        "linux-clock",
        4,
        "call(clock_gettime, 1)",
        "call(clock_gettime, 0)",
        "count of at least one",
    ),
    (
        "an unknown target group",
        "linux-clock",
        0,
        "targets(linux)",
        "targets(unix)",
        "target group of point 5.3",
    ),
    (
        "two targets clauses",
        "linux-clock",
        0,
        "`targets(linux)`",
        "`targets(linux_gnu)`, `targets(linux_musl)`",
        "exactly one `targets` clause",
    ),
    (
        "a group named twice",
        "linux-fdpass",
        0,
        "withheld(linux_musl, sheet14)",
        "withheld(linux, sheet14)",
        "a second time",
    ),
    (
        "an on outside the row's targets",
        "unix-nodump",
        2,
        "on(macos, items(libSystem))",
        "on(windows, items(libSystem))",
        "outside the row's targets",
    ),
    (
        "two link origins on one target",
        "linux-clock",
        2,
        "`items(c_library)`",
        "`items(c_library)`, `on(linux_gnu, items(libSystem))`",
        "exactly one `items` or `pending` clause",
    ),
    (
        "a declaration default with none",
        "linux-clock",
        3,
        "`items(C, unsafe)`",
        "`items(C, unsafe)`, `none()`",
        "exactly one `items` or `unsafe_items` clause",
    ),
    (
        "a link for a row that declares nothing",
        "mem-wipe",
        2,
        "none()",
        "items(c_library)",
        "only `none()`",
    ),
    (
        "an unknown calling convention",
        "linux-clock",
        3,
        "items(C, unsafe)",
        "items(stdcall, unsafe)",
        "is one of C, system",
    ),
    (
        "a call of an item not declared",
        "linux-clock",
        4,
        "call(clock_gettime, 1)",
        "call(clock_settime, 1)",
        "does not declare on",
    ),
    (
        "a restriction on nothing the row defines",
        "linux-clock",
        1,
        "arg(clock_gettime, 0,",
        "arg(clock_settime, 0,",
        "restricts an operation the row neither",
    ),
    (
        "two exact predicates on one operand",
        "linux-random",
        1,
        "`arg(syscall, 3, eq(0))`",
        "`arg(syscall, 3, eq(0))`, `arg(syscall, 3, eq(1))`",
        "conflicts with",
    ),
    (
        "bounds that leave no value, in their own clauses",
        "linux-random",
        1,
        "`arg(syscall, 2, at_least(0))`",
        "`arg(syscall, 2, at_least(512))`",
        "leave no value",
    ),
    (
        "a role named twice",
        "linux-peercred",
        4,
        "call(getsockopt, peer_credentials, 1)",
        "call(getsockopt, stream_type, 2)",
        "already names",
    ),
    (
        "a safe call of an item declared unsafe",
        "darwin-clock",
        3,
        "items(C, safe)",
        "items(C, unsafe)",
        "does not declare safe",
    ),
    (
        "a reviewed origin with no proof",
        "linux-fdpass",
        4,
        "reviewed(fdpass_message_and_adoption)",
        "reviewed(fdpass_messages)",
        "names nothing the row defines",
    ),
    (
        "eq in a fields value slot",
        "linux-udp6",
        1,
        "fields(sin6_family, AF_INET6,",
        "fields(sin6_family, eq(AF_INET6),",
        "bare number or constant",
    ),
    (
        "eq among one_of's alternatives",
        "windows-pipe-caller",
        1,
        "arg(caller_length, 1, one_of(TokenUser,",
        "arg(caller_length, 1, one_of(eq(TokenUser),",
        "bare number or constant",
    ),
    (
        "a field given twice",
        "linux-rtnetlink",
        1,
        "fields(nl_family, AF_NETLINK, nl_pid, 0, nl_groups, 0)",
        "fields(nl_family, AF_NETLINK, nl_pid, 0, nl_pid, 0)",
        "one plain name given once",
    ),
    (
        "a negative bound",
        "linux-rtnetlink",
        1,
        "at_least(0)",
        "at_least(-1)",
        "expected a name",
    ),
    (
        "an adoption into a type other than its method's",
        "linux-fdpass",
        4,
        "std::os::fd::OwnedFd, reviewed(",
        "std::fs::File, reviewed(",
        "adopts into `std::fs::File` with a method of `std::os::fd::OwnedFd`",
    ),
    (
        "a clause of another column",
        "linux-clock",
        2,
        "items(c_library)",
        "decl(clock_gettime)",
        "is no clause of the Link column",
    ),
    (
        "a restriction scoped to a target that does not declare its operation",
        "unix-nodump",
        1,
        "`on(linux, arity(get_dumpable, 5))`",
        "`on(macos, arity(get_dumpable, 5))`",
        "on aarch64-apple-darwin, `arity(get_dumpable, 5)` restricts an operation",
    ),
    (
        "a lower bound given twice",
        "linux-random",
        1,
        "`arg(syscall, 2, at_least(0))`",
        "`arg(syscall, 2, at_least(512))`, `arg(syscall, 2, at_least(0))`",
        "bounds operand 2 of `syscall` from below twice",
    ),
    (
        "an exact value outside the operand's bounds",
        "linux-random",
        1,
        "`arg(syscall, 3, eq(0))`",
        "`arg(syscall, 3, eq(0))`, `arg(syscall, 2, eq(300))`",
        "leave no value",
    ),
    (
        "one restriction given twice",
        "linux-random",
        1,
        "`arg(syscall, 3, eq(0))`",
        "`arg(syscall, 3, eq(0))`, `on(linux, arg(syscall, 3, eq(0)))`",
        "is given twice",
    ),
    (
        "a target with no Site counts",
        "unix-nodump",
        4,
        "`call(setrlimit, 1)`",
        "`on(linux, call(setrlimit, 1))`",
        "on aarch64-apple-darwin, the row gives no Site counts",
    ),
    (
        "a write counted twice",
        "mem-wipe",
        4,
        "`write(core::ptr::write_volatile, 1)`",
        "`write(core::ptr::write_volatile, 1)`, `write(core::ptr::write_volatile, 2)`",
        "counts `core::ptr::write_volatile` twice",
    ),
    (
        "a declaration refined safe twice",
        "windows-pipe-caller",
        3,
        "`safe(GetCurrentThread, system)`",
        "`safe(GetCurrentThread, system)`, `safe(GetCurrentThread, C)`",
        "refines `GetCurrentThread` twice",
    ),
    (
        "an arity given twice",
        "linux-random",
        1,
        "`arity(syscall, 7)`",
        "`arity(syscall, 7)`, `arity(syscall, 8)`",
        "gives `syscall` an arity twice",
    ),
    (
        "a row declaring nothing with `none()` twice",
        "mem-wipe",
        2,
        "`none()`",
        "`none()`, `none()`",
        "is given twice",
    ),
    (
        "a field name with a generic",
        "linux-rtnetlink",
        1,
        "fields(nl_family, AF_NETLINK, nl_pid",
        "fields(nl_family<u16>, AF_NETLINK, nl_pid",
        "one plain name",
    ),
    (
        "a read whose origin is its own role",
        "windows-pipe-caller",
        4,
        "sid_byte, u8, reviewed(caller_token_reads)",
        "sid_byte, u8, from_read(sid_byte)",
        "names nothing the row defines",
    ),
];

#[test]
fn the_grammar_refuses_each_planted_departure() {
    let missed: Vec<String> = PLANTS
        .iter()
        .filter_map(|(name, id, column, from, to, expected)| {
            let found = planted(id, *column, from, to);
            (!found.iter().any(|problem| problem.contains(expected)))
                .then(|| format!("{name}: {found:?}"))
        })
        .collect();
    assert!(missed.is_empty(), "{missed:#?}");
}

#[test]
fn the_settled_group_union_and_bare_alternatives_read() {
    let mut cells = row_cells("linux-rtnetlink");
    let foreign = cells.get_mut(1).unwrap();
    *foreign = foreign.replacen(
        "nl_groups, 0)",
        "nl_groups, one_of(0, bits(RTMGRP_LINK, RTMGRP_IPV4_IFADDR)))",
        1,
    );
    assert!(Contract::read(&cells).is_ok());
    let foreign = cells.get_mut(1).unwrap();
    *foreign = foreign.replacen("one_of(0, bits(", "one_of(eq(0), bits(", 1);
    let found = Contract::read(&cells).unwrap_err();
    assert!(
        found
            .iter()
            .any(|problem| problem.contains("bare number or constant")),
        "{found:?}"
    );
}

/// Clause forms the grammar refuses: name, row, column, the text replaced,
/// its replacement, and the diagnostic the problems must hold.
const CLAUSE_FORMS: &[(&str, &str, usize, &str, &str, &str)] = &[
    (
        "an unknown link origin",
        "linux-clock",
        2,
        "`items(c_library)`",
        "`items(dylib(\"x\"))`",
        "`dylib` is no link origin",
    ),
    (
        "a static shim on another system",
        "linux-clock",
        2,
        "`items(c_library)`",
        "`items(static_shim(\"x\", libc))`",
        "operand 1 of `static_shim` is one of libSystem",
    ),
    (
        "a raw DLL with no text",
        "linux-clock",
        2,
        "`items(c_library)`",
        "`items(raw_dylib(x))`",
        "operand 0 of `raw_dylib` is a quoted text",
    ),
    (
        "a framework with no text",
        "linux-clock",
        2,
        "`items(c_library)`",
        "`items(framework())`",
        "`framework` takes 1 operands, found 0",
    ),
    (
        "a static shim with no text",
        "linux-clock",
        2,
        "`items(c_library)`",
        "`items(static_shim(x, libSystem))`",
        "operand 0 of `static_shim` is a quoted text",
    ),
    (
        "abi_names with no constant",
        "linux-clock",
        1,
        "`source_proof(clock_private_site)`",
        "`source_proof(clock_private_site)`, `abi_names()`",
        "`abi_names` names at least one constant",
    ),
    (
        "an operand_type selector that is no number, every or after(n)",
        "linux-clock",
        1,
        "`source_proof(clock_private_site)`",
        "`source_proof(clock_private_site)`, `operand_type(clock_gettime, sideways, u8)`",
        "the selector is an index, `every` or `after(index)`",
    ),
    (
        "an unknown origin",
        "linux-udp6",
        4,
        "guarded_return(socket, at_least(0))",
        "unknown(socket)",
        "`unknown` is no origin",
    ),
    (
        "all_origins with one origin",
        "linux-udp6",
        4,
        "guarded_return(socket, at_least(0))",
        "all_origins(guarded_return(socket, at_least(0)))",
        "`all_origins` names at least two origins",
    ),
    (
        "all_origins holding another all_origins",
        "linux-udp6",
        4,
        "guarded_return(socket, at_least(0))",
        "all_origins(guarded_return(socket, at_least(0)), all_origins(guarded_return(socket, \
         at_least(0)), guarded_return(socket, at_least(0))))",
        "`all_origins` holds no other `all_origins`",
    ),
    (
        "reviewed with a second operand other than at(function)",
        "linux-fdpass",
        4,
        "reviewed(fdpass_message_and_adoption)",
        "reviewed(fdpass_message_and_adoption, here(adopt))",
        "`reviewed`'s second operand is `at(function)`",
    ),
    (
        "a read type that is neither a path nor abi_type or abi_integer",
        "windows-dns",
        4,
        "abi_type(DNS_QUERY_RESULT)",
        "sized(DNS_QUERY_RESULT)",
        "a read's type is a path, `abi_type(name)` or `abi_integer(name)`",
    ),
    (
        "a call role that is no name",
        "linux-clock",
        4,
        "`call(clock_gettime, 1)`",
        "`call(clock_gettime, 2, 1)`",
        "operand 1 of `call` is one plain name",
    ),
    (
        "a write with a role",
        "mem-wipe",
        4,
        "`write(core::ptr::write_volatile, 1)`",
        "`write(core::ptr::write_volatile, zero, 1)`",
        "`write` takes 2 operands, found 3",
    ),
];

#[test]
fn clause_forms_this_check_does_not_read_are_refused() {
    for (name, id, column, from, to, expected) in CLAUSE_FORMS {
        let found = planted(id, *column, from, to);
        assert!(
            found.iter().any(|problem| problem.contains(expected)),
            "{name}: {found:?}"
        );
    }
}

#[test]
fn a_clause_nested_too_deep_is_refused() {
    let deep = format!("`source_proof({}x{})`", "a(".repeat(64), ")".repeat(64));
    let found = planted(
        "linux-clock",
        1,
        "`source_proof(clock_private_site)`",
        &deep,
    );
    assert!(
        found
            .iter()
            .any(|problem| problem.contains("nested more than 32 deep")),
        "{found:?}"
    );
}

#[test]
fn an_arity_of_zero_reads() {
    let found = planted(
        "linux-random",
        1,
        "`arity(syscall, 7)`",
        "`arity(syscall, 0)`",
    );
    assert!(
        !found.iter().any(|problem| problem.contains("arity")),
        "{found:?}"
    );
}

#[test]
fn an_operation_counted_on_two_targets_by_separate_on_clauses_reads() {
    let read = Contract::read(&[
        "`targets(linux, macos)`".to_owned(),
        "`on(linux, decl(close))`, `on(macos, decl(close))`".to_owned(),
        "`on(linux, items(c_library))`, `on(macos, items(libSystem))`".to_owned(),
        "`items(C, unsafe)`".to_owned(),
        "`on(linux, call(close, 1))`, `on(macos, call(close, 1))`".to_owned(),
    ]);
    assert!(read.is_ok(), "{:?}", read.err());
    // On one target, twice, still fails.
    let twice = Contract::read(&[
        "`targets(linux)`".to_owned(),
        "`decl(close)`, `on(linux, decl(close))`".to_owned(),
        "`items(c_library)`".to_owned(),
        "`items(C, unsafe)`".to_owned(),
        "`call(close, 1)`".to_owned(),
    ]);
    assert!(
        twice
            .err()
            .unwrap_or_default()
            .iter()
            .any(|problem| problem.contains("`close` is declared twice")),
    );
}

#[test]
fn bounds_beside_an_exact_predicate_the_check_cannot_evaluate_fail() {
    let found = planted(
        "linux-random",
        1,
        "`arg(syscall, 2, at_most(256))`",
        "`arg(syscall, 2, at_most(256))`, `arg(syscall, 2, ne(0))`",
    );
    assert!(
        found
            .iter()
            .any(|problem| problem.contains("meet an exact predicate this check cannot evaluate")),
        "{found:?}"
    );
}

#[test]
fn linux_descriptor_walk_contracts_read_and_enforce_restrictions() {
    let target = "x86_64-unknown-linux-gnu";
    let expected_domain = [
        "aarch64-unknown-linux-gnu",
        "aarch64-unknown-linux-musl",
        "x86_64-unknown-linux-gnu",
        "x86_64-unknown-linux-musl",
    ];
    for (id, decl) in [
        ("linux-openat", "openat"),
        ("linux-fstatat", "syscall"),
        ("linux-getdents", "syscall"),
    ] {
        let row = contract(id);
        assert!(row.declares_on_linux());
        let domain: Vec<_> = row.domain().into_iter().collect();
        assert_eq!(domain, expected_domain);
        assert_eq!(row.declarations(target), [decl]);
        assert_eq!(row.pending(target), [] as [&str; 0]);
    }

    let found = planted(
        "linux-openat",
        1,
        "`arg(open_dir, 2, bits(O_RDONLY, O_NOFOLLOW, O_DIRECTORY, O_CLOEXEC))`",
        "`arg(open_dir, 2, bits(O_RDONLY, O_NOFOLLOW, O_DIRECTORY, O_CLOEXEC))`, \
         `arg(open_dir, 2, eq(O_RDONLY))`",
    );
    assert!(
        found.iter().any(|p| p.contains("conflicts with")),
        "{found:?}"
    );

    let found = planted(
        "linux-openat",
        1,
        "`decl(openat, \"int(int, const char *, int, ...)\")`, ",
        "",
    );
    assert!(
        found.iter().any(|p| p.contains("does not declare")),
        "{found:?}"
    );

    let found = planted(
        "linux-getdents",
        1,
        "`arg(read_dir, 3, at_most(8192))`",
        "`arg(read_dir, 3, at_most(0))`",
    );
    assert!(
        found.iter().any(|p| p.contains("leave no value")),
        "{found:?}"
    );
}
