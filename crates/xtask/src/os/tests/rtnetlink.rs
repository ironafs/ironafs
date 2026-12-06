// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The end-to-end cases of row 23 (`linux-rtnetlink`) through the whole
//! comparison: the historical source at `bcd0495`, held to the amended
//! row, and a conforming source written to a fixture contract that settles
//! the notify group set, with the regression plan's departures planted in
//! it. The sources are fixtures (`tests/fixtures/os/`), never compiled.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::super::inventory::{
    Block, BlockKind, Code, ExternBlock, Inventory, Row, Status, adr_rows, problems,
};
use super::super::scan::{ExternItem, SiteKind, place_of, scan};
use super::super::{CrateFile, Violation, compare};
use crate::rust_source::tokens_with_strings;

const LINUX: &str = "x86_64-unknown-linux-gnu";

fn repository(path: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(path)).unwrap()
}

/// Row 23's five cells as the repository's ADR writes them.
fn adr_cells() -> [String; 5] {
    adr_rows(&repository("docs/adr/0005-ironafs-os.md"))
        .into_iter()
        .find(|row| row.id == "linux-rtnetlink")
        .unwrap()
        .columns
}

/// The fixture contract: the ADR's row with the notify group set settled
/// (no `pending`, and the bound socket's groups zero or the exact union).
fn settled_cells() -> [String; 5] {
    let mut cells = adr_cells();
    cells[0] = cells[0].replace(", `pending(netlink_group_set)`", "");
    cells[1] = cells[1].replace(
        "`pointee(bind, 1, fields(nl_family, AF_NETLINK))`",
        "`pointee(bind, 1, fields(nl_family, AF_NETLINK, nl_groups, one_of(0, bits(RTMGRP_LINK, \
         RTMGRP_IPV4_IFADDR))))`",
    );
    assert_ne!(cells, adr_cells());
    cells
}

/// The fixture's files at the crate paths they stand for, `plants`
/// (file, from, to) applied.
fn fixture(dir: &str, files: &[(&str, &str)], plants: &[(&str, &str, &str)]) -> Vec<CrateFile> {
    files
        .iter()
        .map(|(fixture, path)| {
            let mut text = repository(&format!("crates/xtask/tests/fixtures/os/{dir}/{fixture}"));
            for (file, from, to) in plants {
                if file == path {
                    assert!(text.contains(from), "the plant changed nothing: {from}");
                    text = text.replacen(from, to, 1);
                }
            }
            let path = PathBuf::from(path);
            let scan = scan(&tokens_with_strings(&text).unwrap(), place_of(&path));
            CrateFile { path, text, scan }
        })
        .collect()
}

/// A record of exactly the sites the files hold, so the comparison of
/// code with the copy passes and only the clauses can fail.
fn record(files: &[CrateFile]) -> Code {
    let mut extern_blocks = Vec::new();
    let mut blocks = Vec::new();
    for site in files.iter().flat_map(|file| &file.scan.sites) {
        match &site.kind {
            SiteKind::Extern { abi, link, items } => extern_blocks.push(ExternBlock {
                abi: abi.clone(),
                link: link.clone(),
                items: items
                    .iter()
                    .map(|item| ExternItem {
                        name: item.name.clone(),
                        safe: item.safe,
                    })
                    .collect(),
            }),
            SiteKind::Block {
                operation,
                arguments,
            } => blocks.push(Block {
                kind: if operation.ends_with("from_raw_fd") {
                    BlockKind::Adopt
                } else {
                    BlockKind::Call
                },
                operation: operation.clone(),
                arguments: arguments.clone(),
            }),
            SiteKind::Impl { .. } | SiteKind::StandInFn => {}
        }
    }
    Code {
        module: "linux_rtnetlink".to_owned(),
        headers: Vec::new(),
        defines: Vec::new(),
        expressions: Vec::new(),
        qualified: Vec::new(),
        extern_blocks,
        blocks,
        impls: Vec::new(),
        structs: Vec::new(),
        constants: Vec::new(),
        aliases: Vec::new(),
        stand_in: None,
    }
}

/// The clause problems the comparison finds for row 23 on Linux.
fn clause_problems(cells: [String; 5], files: &[CrateFile]) -> Vec<String> {
    let inventory = Inventory {
        rows: vec![Row {
            number: "23".to_owned(),
            id: "linux-rtnetlink".to_owned(),
            columns: cells,
            status: BTreeMap::from([(LINUX.to_owned(), Status::Implemented)]),
            code: Some(record(files)),
        }],
    };
    let read: BTreeSet<PathBuf> = files.iter().map(|file| file.path.clone()).collect();
    let found = compare(
        &inventory,
        files,
        &BTreeMap::from([(LINUX.to_owned(), read)]),
    );
    let mut what = Vec::new();
    for violation in found {
        match violation {
            Violation::Binding {
                target,
                id,
                what: problem,
            } if target == LINUX && id == "linux-rtnetlink" => {
                what.push(problem);
            }
            other => panic!("not a clause problem: {other}"),
        }
    }
    what
}

const SETTLED: &[(&str, &str)] = &[
    ("linux_rtnetlink.rs.txt", "src/linux_rtnetlink.rs"),
    ("abi.rs.txt", "src/linux_rtnetlink/abi.rs"),
];

fn settled(plants: &[(&str, &str, &str)]) -> Vec<String> {
    let files = fixture("rtnetlink-settled", SETTLED, plants);
    // The fixture's record states its own C facts.
    let mut problems = clause_problems(settled_cells(), &files);
    problems.retain(|problem| !problem.contains("which no ABI assertion of the row proves here"));
    problems
}

#[test]
fn a_conforming_route_monitor_meets_the_settled_row() {
    assert_eq!(settled(&[]), [] as [String; 0]);
}

#[test]
fn the_real_adr_s_pending_group_set_refuses_the_same_source() {
    let files = fixture("rtnetlink-settled", SETTLED, &[]);
    let adr = repository("docs/adr/0005-ironafs-os.md");
    let mut inventory =
        super::super::inventory::parse(&repository("crates/ironafs-os/sites.json")).unwrap();
    let row = inventory
        .rows
        .iter_mut()
        .find(|row| row.id == "linux-rtnetlink")
        .unwrap();
    for status in row.status.values_mut() {
        *status = Status::Implemented;
    }
    row.code = Some(record(&files));
    let found = problems(&inventory, &adr);
    assert!(
        found.iter().any(|problem| problem.contains(
            "linux-rtnetlink: implemented on x86_64-unknown-linux-gnu, but `pending(netlink_group_set)` leaves a prerequisite open"
        )),
        "{found:?}"
    );
}

/// The regression plan's departures planted in the conforming source:
/// name, plants, and a phrase the problems must include.
/// One planted source change: file, from, to.
type Plant = (&'static str, &'static str, &'static str);

const DEPARTURES: &[(&str, &[Plant], &str)] = &[
    (
        "an excluded extra flag",
        &[(
            "src/linux_rtnetlink.rs",
            "const SEND_FLAGS: c_int = MSG_DONTWAIT;",
            "const SEND_FLAGS: c_int = MSG_DONTWAIT | MSG_TRUNC;",
        )],
        "does not meet `arg(sendto, 3, eq(MSG_DONTWAIT))`",
    ),
    (
        "a wrong initializer",
        &[(
            "src/linux_rtnetlink.rs",
            "    let initial: c_uint = 0;",
            "    let initial: c_uint = 1;",
        )],
        "does not meet `arg(eventfd, 0, eq(0))`",
    ),
    (
        "a timeout outside the range",
        &[(
            "src/linux_rtnetlink.rs",
            "    let timeout: c_int = WAIT_MS;",
            "    let timeout: c_int = -1;",
        )],
        "does not meet `arg(poll, 2, at_least(0))`",
    ),
    (
        "an unknown timeout",
        &[(
            "src/linux_rtnetlink.rs",
            "    let timeout: c_int = WAIT_MS;",
            "    let timeout: c_int = route.wrapping_sub(wake);",
        )],
        "the bound could not be established",
    ),
    (
        "three entries and a count of three",
        &[
            (
                "src/linux_rtnetlink.rs",
                "    ];\n    let pointer",
                "        pollfd {\n            fd: wake,\n            events: POLLIN,\n            revents: 0,\n        },\n    ];\n    let pointer",
            ),
            (
                "src/linux_rtnetlink.rs",
                "    let count: nfds_t = 2;",
                "    let count: nfds_t = 3;",
            ),
        ],
        "holds 3 entries, not 2",
    ),
    (
        "two entries and a count of one",
        &[(
            "src/linux_rtnetlink.rs",
            "    let count: nfds_t = 2;",
            "    let count: nfds_t = 1;",
        )],
        "does not meet `arg(poll, 1, eq(2))`",
    ),
    (
        "an entry not polled for input",
        &[(
            "src/linux_rtnetlink.rs",
            "            fd: wake,\n            events: POLLIN,",
            "            fd: wake,\n            events: 4,",
        )],
        "does not meet `pointee(poll, 0, every_field(events, eq(POLLIN)))`",
    ),
    (
        "the wake descriptor's edge to the shared adoption removed",
        &[(
            "src/linux_rtnetlink.rs",
            "        return Err(abi::last_error());\n    }\n    Ok(adopt(descriptor))\n}\n\nfn adopt",
            "        return Err(abi::last_error());\n    }\n    Ok(OwnedFd::from(std::fs::File::from(descriptor)))\n}\n\nfn adopt",
        )],
        "adopts no value of origin `guarded_return(eventfd, at_least(0))`",
    ),
    (
        "a group bit outside the settled union",
        &[(
            "src/linux_rtnetlink.rs",
            "const GROUPS: u32 = RTMGRP_LINK | RTMGRP_IPV4_IFADDR;",
            "const GROUPS: u32 = RTMGRP_LINK | RTMGRP_IPV4_IFADDR | 4;",
        )],
        "field `nl_groups`",
    ),
    (
        "a request addressed to a multicast group",
        &[(
            "src/linux_rtnetlink.rs",
            "        nl_groups: 0,\n    }\n}\n\nfn open",
            "        nl_groups: 1,\n    }\n}\n\nfn open",
        )],
        "does not meet `pointee(sendto, 4, fields(nl_family, AF_NETLINK, nl_pid, 0, nl_groups, 0))`",
    ),
    (
        "a missing call",
        &[(
            "src/linux_rtnetlink.rs",
            "    #[expect(unsafe_code, reason = \"linux-rtnetlink\")]\n    let ready = unsafe { abi::poll(pointer, count, timeout) };\n    Ok(ready)",
            "    Ok(0)",
        )],
        "holds 0 call blocks of `poll` where the row requires 1",
    ),
];

#[test]
fn each_departure_from_the_settled_row_is_named() {
    for (name, plants, expected) in DEPARTURES {
        let found = settled(plants);
        assert!(
            found.iter().any(|problem| problem.contains(expected)),
            "{name}: {found:?}"
        );
    }
}

#[test]
fn the_historical_route_monitor_misses_two_calls_and_both_flags() {
    let files = fixture(
        "rtnetlink-bcd0495",
        &[
            ("linux_rtnetlink.rs.txt", "src/linux_rtnetlink.rs"),
            ("abi.rs.txt", "src/linux_rtnetlink/abi.rs"),
            ("abi/foreign.rs.txt", "src/linux_rtnetlink/abi/foreign.rs"),
            ("abi/gnu.rs.txt", "src/linux_rtnetlink/abi/gnu.rs"),
        ],
        &[],
    );
    let found = clause_problems(adr_cells(), &files);
    for expected in [
        "does not declare `eventfd`, which the row requires here",
        "does not declare `poll`, which the row requires here",
        "holds 0 call blocks of `eventfd` where the row requires 1",
        "holds 0 call blocks of `poll` where the row requires 1",
        "does not meet `arg(sendto, 3, eq(MSG_DONTWAIT))`",
        "does not meet `arg(recvmsg, 2, eq(MSG_DONTWAIT))`",
    ] {
        assert!(
            found.iter().any(|problem| problem.contains(expected)),
            "{expected}: {found:#?}"
        );
    }
    let flags: Vec<&String> = found
        .iter()
        .filter(|problem| problem.contains("eq(MSG_DONTWAIT))` at line"))
        .collect();
    assert_eq!(flags.len(), 2, "{flags:#?}");
    assert!(
        flags
            .iter()
            .all(|problem| problem.ends_with("the operand is 0")),
        "{flags:#?}"
    );
}
