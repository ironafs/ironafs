// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The end-to-end cases of row 23 (`linux-rtnetlink`) through the whole
//! comparison: the historical source at `bcd0495`, held to the amended
//! row, and a conforming source written to a fixture contract that settles
//! the notify group set, with the regression plan's departures planted in
//! it. The sources are fixtures (`tests/fixtures/os/`), never compiled.

use std::path::{Path, PathBuf};

use super::super::inventory::{Status, parse, problems};
use super::super::self_test::clauses::{
    FixturePlant, HISTORICAL, SETTLED, adr_cells, fixture, record_of, row23_problems,
};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn repository(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap()
}

fn settled(plants: &[FixturePlant]) -> Vec<String> {
    super::super::self_test::clauses::settled(&root(), plants).unwrap()
}

#[test]
fn a_conforming_route_monitor_meets_the_settled_row() {
    assert_eq!(settled(&[]), [] as [String; 0]);
}

#[test]
fn the_real_adr_s_pending_group_set_refuses_the_same_source() {
    let files = fixture(&root(), "rtnetlink-settled", SETTLED, &[]).unwrap();
    let adr = repository("docs/adr/0005-ironafs-os.md");
    let mut inventory = parse(&repository("crates/ironafs-os/sites.json")).unwrap();
    let row = inventory
        .rows
        .iter_mut()
        .find(|row| row.id == "linux-rtnetlink")
        .unwrap();
    for status in row.status.values_mut() {
        *status = Status::Implemented;
    }
    let mut code = inventory
        .rows
        .iter()
        .find(|row| row.id == "linux-clock")
        .and_then(|row| row.code.clone())
        .unwrap();
    "linux_rtnetlink".clone_into(&mut code.module);
    code.headers.clear();
    let row = inventory
        .rows
        .iter_mut()
        .find(|row| row.id == "linux-rtnetlink")
        .unwrap();
    row.code = Some(record_of("linux-rtnetlink", &code, &files));
    let found = problems(&inventory, &adr);
    assert!(
        found.iter().any(|problem| problem.contains(
            "linux-rtnetlink: implemented on x86_64-unknown-linux-gnu, but \
             `pending(netlink_group_set)` leaves a prerequisite open"
        )),
        "{found:?}"
    );
}

/// The regression plan's departures planted in the conforming source:
/// name, plants, and a phrase the problems must include.
const DEPARTURES: &[(&str, &[FixturePlant], &str)] = &[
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
    let files = fixture(&root(), "rtnetlink-bcd0495", HISTORICAL, &[]).unwrap();
    let found = row23_problems(adr_cells(&root()).unwrap(), &files).unwrap();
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
