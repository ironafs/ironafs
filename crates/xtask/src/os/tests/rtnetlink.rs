// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The end-to-end cases of row 23 (`linux-rtnetlink`) through the whole
//! comparison: the historical source at `bcd0495`, held to the row in
//! force, and a conforming source, with the regression plan's departures
//! this check establishes planted in it. The sources are fixtures (`tests/fixtures/os/`), never compiled.

use std::path::{Path, PathBuf};

use super::super::inventory::{ADR, Status, parse, problems};
use super::super::self_test::clauses::{SETTLED, empty_code, fixture, historical, record_of};
use super::super::self_test::{Edit, add, replace};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn repository(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap()
}

fn settled(plants: &[Edit]) -> Vec<String> {
    super::super::self_test::clauses::settled(&root(), plants).unwrap()
}

#[test]
fn a_conforming_route_monitor_meets_the_row() {
    assert_eq!(settled(&[]), [] as [String; 0]);
}

#[test]
fn a_prerequisite_left_pending_refuses_the_same_source() {
    let files = fixture(&root(), "rtnetlink-settled", SETTLED, &[]).unwrap();
    let mut inventory = parse(&repository("crates/ironafs-os/sites.json")).unwrap();
    let row = inventory
        .rows
        .iter_mut()
        .find(|row| row.id == "linux-rtnetlink")
        .unwrap();
    // The row's first text cell, in the ADR and in its copy.
    let pending = "`targets(linux)`, `pending(fixture_prerequisite)`";
    assert_eq!(row.columns[0], "`targets(linux)`");
    pending.clone_into(&mut row.columns[0]);
    let start = "| 23 | `linux-rtnetlink` | ";
    let adr = repository(ADR);
    assert_eq!(adr.matches(start).count(), 1);
    let adr = adr.replace(
        &format!("{start}`targets(linux)` |"),
        &format!("{start}{pending} |"),
    );
    for status in row.status.values_mut() {
        *status = Status::Implemented;
    }
    let code = empty_code("linux_rtnetlink");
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
             `pending(fixture_prerequisite)` leaves a prerequisite open"
        )),
        "{found:?}"
    );
}

/// The regression plan's departures this check establishes, planted in
/// the conforming source: name, plants, and a phrase the problems must
/// contain. The operand predicates' departures are the operand check's
/// (#348).
const DEPARTURES: &[(&str, &[Edit], &str)] = &[(
    "a missing call",
    &[replace(
        "src/linux_rtnetlink.rs",
        "    #[expect(unsafe_code, reason = \"linux-rtnetlink\")]\n    let ready = unsafe { abi::poll(pointer, count, timeout) };\n    Ok(ready)",
        "    Ok(0)",
    )],
    "holds 0 call blocks of `poll` where the row requires 1",
)];

#[test]
fn each_departure_from_the_row_is_named() {
    for (name, plants, expected) in DEPARTURES {
        let found = settled(plants);
        assert!(
            found.iter().any(|problem| problem.contains(expected)),
            "{name}: {found:?}"
        );
    }
}

#[test]
fn the_historical_route_monitor_misses_two_calls() {
    historical(&root()).unwrap();
}

#[test]
fn a_fixture_plant_that_names_no_file_fails() {
    let plants: &[Edit] = &[replace("linux_rtnetlink/missing.rs", "poll", "pol")];
    assert!(fixture(&root(), "rtnetlink-settled", SETTLED, plants).is_err());
}

#[test]
fn a_fixture_plant_that_adds_a_file_the_fixture_lacks_fails() {
    let plants: &[Edit] = &[add("src/linux_rtnetlink/missing.rs", "fn f() {}\n", &[])];
    assert!(fixture(&root(), "rtnetlink-settled", SETTLED, plants).is_err());
}

#[test]
fn a_plant_whose_text_is_there_twice_fails() {
    let plants: &[Edit] = &[replace("src/linux_rtnetlink.rs", "fn ", "fn  ")];
    assert!(fixture(&root(), "rtnetlink-settled", SETTLED, plants).is_err());
}
