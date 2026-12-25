// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The report of the self-test's clean export. The self-test has each
//! refusal.

use super::super::self_test::{Planted, workspace};
use crate::fixture;

#[test]
fn report_gives_each_table_its_crates_with_target_and_no_branch_figure() {
    let dir = fixture::test_dir("coverage-report").unwrap();
    let workspace = workspace(&dir).unwrap();
    let mut planted = Planted::clean();
    let clean = planted.report(&workspace).unwrap();
    planted.generate();
    let generated = planted.report(&workspace).unwrap();
    fixture::remove_dir(&dir).unwrap();

    let header = "| Crate | Target | Lines | Regions | Functions | Branches |\n\
                  |---|---|---|---|---|---|\n";
    let row = |name: &str, cell: &str| {
        format!("| {name} | planted-target | {cell} | {cell} | {cell} | not available |\n")
    };
    let canary = "| ironafs-bans-canary | planted-target | not measured: it has no code without \
                  its `planted` feature | not measured | not measured | not available |\n";
    let expected = format!(
        "# Coverage of library code on planted-target\n\n\
         Measured by cargo-llvm-cov 0.9.1. Each figure is covered/total.\n\n\
         - Branch coverage is not available: it needs a nightly compiler.\n\
         - Doc-tests are not measured, for the same reason.\n\
         - Code that this target does not build is not measured, and is not in a total.\n\
         - No figure here passes or fails anything.\n\n\
         ## 1. Pure decoders and state machines, hand-written code\n\n{header}{}\n\
         ## 2. Generated codec files\n\nThe workspace has none yet.\n\n\
         ## 3. Client, drivers and operating-system layers\n\n{header}{}\n\
         ## 4. Everything else\n\n{header}{canary}{}",
        row("ironafs-xdr", "6/10 (4 uncovered)"),
        row("ironafs-client", "7/7 (0 uncovered)"),
        row("xtask", "8/9 (1 uncovered)"),
    );
    assert_eq!(clean, expected);

    let table = |cell| format!("{header}{}\n", row("ironafs-xdr", cell));
    let one = format!("hand-written code\n\n{}## 2", table("1/4 (3 uncovered)"));
    let two = format!(
        "Generated codec files\n\n{}## 3",
        table("5/6 (1 uncovered)")
    );
    assert!(generated.contains(&one), "{generated}");
    assert!(generated.contains(&two), "{generated}");
}
