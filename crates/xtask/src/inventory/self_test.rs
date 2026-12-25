// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `inventory --self-test`: runs nextest on a fixture workspace (two tests
//! that pass, two ignored ones, and a test binary gated behind a feature
//! the run does not enable), reads its list and `JUnit` report, then commits
//! a base inventory in a git repository of the fixture and plants each
//! failure case in the working tree, proving the check fails on each and
//! passes on the clean inventory and on a recorded removal.

use std::io::Write;
use std::path::{Path, PathBuf};

use super::source::{self, Cargo};
use super::{CHECK, DIR, Outcome, REMOVED, Run, TARGETS, Violation, check_against, verdict};
use crate::Error;
use crate::fixture::{self, Fixture, write_file};
use crate::reuse_report::commit;

const CRATE: &str = "inv-demo";

const ALPHA: &str = "inv-demo tests::alpha";
const BETA: &str = "inv-demo tests::beta";
/// An ignored test that needs its job to set up the runner.
const GUEST: &str = "inv-demo tests::guest venue=hosted-setup";
/// A line whose test the fixture does not have.
const OLD: &str = "inv-demo tests::old";
/// An ignored test quarantined with its issue.
const QUIET: &str = "inv-demo tests::quiet quarantined=#1";
const CLEAN: &[&str] = &[ALPHA, BETA, GUEST, QUIET];
const WITH_OLD: &[&str] = &[ALPHA, BETA, GUEST, OLD, QUIET];

const OLD_REMOVED: &str = "inv-demo tests::old #1 merged into alpha";

fn fixture() -> Fixture {
    let mut fixture = Fixture::default();
    fixture.add_crate(CRATE, &[]);
    fixture.file(CRATE, "src/lib.rs", Some("#[cfg(test)]\nmod tests;\n"));
    fixture.file(
        CRATE,
        "src/tests.rs",
        Some(
            "#[test]\nfn alpha() {}\n\n#[test]\nfn beta() {}\n\n\
             #[test]\n#[ignore = \"needs a guest\"]\nfn guest() {}\n\n\
             #[test]\n#[ignore = \"quarantined\"]\nfn quiet() {}\n",
        ),
    );
    fixture.file(CRATE, "tests/gated.rs", Some("#[test]\nfn gated() {}\n"));
    fixture.manifest_tail(
        CRATE,
        "\n[features]\nextra = []\n\n[[test]]\nname = \"gated\"\nrequired-features = [\"extra\"]\n",
    );
    fixture.root_file(
        ".config/nextest.toml",
        "[profile.ci]\nretries = 0\nfail-fast = false\n\n[profile.ci.junit]\npath = \"junit.xml\"\n",
    );
    fixture
}

/// One revision's inventory: the lines of the crate's file and of the
/// removal record.
type Revision = (&'static [&'static str], &'static [&'static str]);

/// A planted case: the base revision's inventory, the working tree's, and
/// what the check must find.
struct Case {
    name: &'static str,
    base: Revision,
    current: Revision,
    expect: fn(&Outcome) -> bool,
}

/// Whether the check found something, and nothing but what `expect` names.
pub(super) fn only(outcome: &Outcome, expect: impl Fn(&Violation) -> bool) -> bool {
    !outcome.violations.is_empty() && outcome.violations.iter().all(expect)
}

const CASES: &[Case] = &[
    Case {
        name: "the clean inventory, its quarantined test skipped and its guest test left",
        base: (CLEAN, &[]),
        current: (CLEAN, &[]),
        expect: |outcome| {
            outcome.violations.is_empty()
                && outcome.compared == 3
                && outcome.skipped.len() == 1
                && outcome.left.values().eq(&[1])
        },
    },
    Case {
        name: "a test removed without its line",
        base: (WITH_OLD, &[]),
        current: (WITH_OLD, &[]),
        expect: |outcome| {
            only(
                outcome,
                |found| matches!(found, Violation::NoSuchTest { key } if key.name == "tests::old"),
            )
        },
    },
    Case {
        name: "a test in the run missing from the inventory",
        base: (&[ALPHA, GUEST, QUIET], &[]),
        current: (&[ALPHA, GUEST, QUIET], &[]),
        expect: |outcome| {
            only(
                outcome,
                |found| matches!(found, Violation::Unlisted { key, .. } if key.name == "tests::beta"),
            )
        },
    },
    Case {
        name: "a test and its line removed together, with no removal record",
        base: (WITH_OLD, &[]),
        current: (CLEAN, &[]),
        expect: |outcome| {
            only(
                outcome,
                |found| matches!(found, Violation::UnrecordedRemoval { name, .. } if name == "tests::old"),
            )
        },
    },
    Case {
        name: "the same removal, recorded",
        base: (WITH_OLD, &[]),
        current: (CLEAN, &[OLD_REMOVED]),
        expect: |outcome| outcome.violations.is_empty() && outcome.removed.len() == 1,
    },
    Case {
        name: "a second removal of a test, excused only by its earlier record",
        base: (WITH_OLD, &[OLD_REMOVED]),
        current: (CLEAN, &[OLD_REMOVED]),
        expect: |outcome| {
            only(outcome, |found| {
                matches!(found, Violation::UnrecordedRemoval { .. })
            })
        },
    },
    Case {
        name: "a removal-record line deleted",
        base: (CLEAN, &[OLD_REMOVED]),
        current: (CLEAN, &[]),
        expect: |outcome| {
            only(outcome, |found| {
                matches!(found, Violation::RemovalRecordChanged { .. })
            })
        },
    },
    Case {
        name: "a quarantined test dropped from the inventory",
        base: (CLEAN, &[]),
        current: (
            &[ALPHA, BETA, GUEST],
            &["inv-demo tests::quiet #1 never runs"],
        ),
        expect: |outcome| {
            outcome
                .violations
                .iter()
                .any(|found| matches!(found, Violation::DroppedQuarantine { issue: 1, .. }))
        },
    },
    Case {
        name: "a quarantine mark removed while the test still does not run",
        base: (CLEAN, &[]),
        current: (&[ALPHA, BETA, GUEST, "inv-demo tests::quiet"], &[]),
        expect: |outcome| {
            outcome
                .violations
                .iter()
                .any(|found| matches!(found, Violation::QuarantineLifted { issue: 1, .. }))
        },
    },
    Case {
        name: "a quarantine mark with no issue",
        base: (CLEAN, &[]),
        current: (
            &[ALPHA, BETA, GUEST, "inv-demo tests::quiet quarantined"],
            &[],
        ),
        expect: |outcome| {
            only(outcome, |found| {
                matches!(found, Violation::QuarantineWithoutIssue { .. })
            })
        },
    },
    Case {
        name: "an ignored test with neither a mark nor a venue",
        base: (&[ALPHA, BETA, "inv-demo tests::guest", QUIET], &[]),
        current: (&[ALPHA, BETA, "inv-demo tests::guest", QUIET], &[]),
        expect: |outcome| {
            only(
                outcome,
                |found| matches!(found, Violation::ListedNotRun { key } if key.name == "tests::guest"),
            )
        },
    },
    Case {
        name: "a venue the test strategy does not name",
        base: (CLEAN, &[]),
        current: (
            &[ALPHA, BETA, "inv-demo tests::guest venue=desk", QUIET],
            &[],
        ),
        expect: |outcome| {
            outcome.violations.iter().any(
                |found| matches!(found, Violation::Format { reason, .. } if reason.contains("venue=desk")),
            )
        },
    },
    Case {
        name: "a feature-gated binary listed but never executed",
        base: (CLEAN, &[]),
        current: (&[ALPHA, BETA, GUEST, QUIET, "inv-demo::gated gated"], &[]),
        expect: |outcome| {
            only(
                outcome,
                |found| matches!(found, Violation::NoSuchTest { key } if key.binary == "inv-demo::gated"),
            )
        },
    },
    Case {
        name: "an inventory out of order",
        base: (CLEAN, &[]),
        current: (&[BETA, ALPHA, GUEST, QUIET], &[]),
        expect: |outcome| only(outcome, |found| matches!(found, Violation::Format { .. })),
    },
];

/// Replaces the fixture's inventory directory with `revision`; an empty
/// file is left out.
fn write_revision(root: &Path, (inventory, removed): Revision) -> Result<(), Error> {
    let dir = root.join(DIR);
    fixture::remove_dir(&dir)?;
    for (name, lines) in [(&*format!("{CRATE}.txt"), inventory), (REMOVED, removed)] {
        if !lines.is_empty() {
            write_file(&dir.join(name), &format!("{}\n", lines.join("\n")))?;
        }
    }
    Ok(())
}

/// Commits `base`, puts `current` in the working tree, and checks it
/// against `run`, with `scratch` as the check's own space.
fn check_case(
    root: &Path,
    scratch: &Path,
    run: &Run,
    base: Revision,
    current: Revision,
) -> Result<Outcome, Error> {
    write_revision(root, base)?;
    let base = commit(root, None)?;
    write_revision(root, current)?;
    check_against(root, scratch, &base, run).map(|(_, outcome)| outcome)
}

/// The fixture's real run must show what the cases rest on.
fn check_run(run: &Run) -> Vec<String> {
    if run.target.is_empty() {
        return vec!["the fixture's run named no target".to_owned()];
    }
    let mut listed: Vec<_> = run.listed.iter().map(|test| test.name.as_str()).collect();
    listed.sort_unstable();
    let mut passed: Vec<_> = run
        .results
        .iter()
        .filter(|case| case.passed)
        .map(|case| case.name.as_str())
        .collect();
    passed.sort_unstable();
    let all = [
        "tests::alpha",
        "tests::beta",
        "tests::guest",
        "tests::quiet",
    ];
    if listed == all && passed == ["tests::alpha", "tests::beta"] && run.results.len() == 2 {
        return Vec::new();
    }
    vec![format!(
        "listed {listed:?}, passed {passed:?} of {} that ran",
        run.results.len()
    )]
}

fn prepare(dir: &Path) -> Result<(PathBuf, Run), Error> {
    let manifest = fixture().write(dir)?;
    let root = manifest
        .parent()
        .ok_or(Error::UnexpectedOutput("the fixture's manifest path"))?;
    let root = root
        .canonicalize()
        .map_err(Error::path_io("locate planted repository", root))?;
    let run = source::run(&Cargo::Fixture {
        root: &root,
        target: &dir.join("target"),
    })?;
    fixture::git(&root, &["init", "-q"])?;
    Ok((root, run))
}

/// Checks the command's exit status in the fixture repository, which
/// has no merge base. Only the xtask executable can invoke itself here.
///
/// # Errors
///
/// Returns the first unexpected result, setup or reporting error.
pub(super) fn run(dir: &Path, output: &mut impl Write) -> Result<(), Error> {
    let root = cases(dir, output)?;
    let child = fixture::xtask_command(&root, &[CHECK])
        .and_then(|mut command| command.output().map_err(Error::io("run xtask inventory")))
        .map_err(Error::could_not_run(CHECK))?;
    fixture::expect_exit(CHECK, "no default base", &child, 2, "--base <rev>")
}

/// Runs every planted case against a fixture in `dir`. The fixture is built
/// in a target directory outside its workspace, as `CARGO_TARGET_DIR` can
/// ask for.
///
/// # Errors
///
/// Returns a self-test failure naming the first case that did not end as
/// planted, or an error if the fixture cannot be built or run.
pub(super) fn cases(dir: &Path, output: &mut impl Write) -> Result<PathBuf, Error> {
    let (root, mut run) = prepare(dir).map_err(Error::could_not_run(CHECK))?;
    let found = check_run(&run);
    if !found.is_empty() {
        return Err(Error::self_test(CHECK, "the fixture's run", found));
    }
    // No planted line names a target. Exercise the cases on a supported
    // target even when the fixture ran on another host.
    TARGETS
        .first()
        .copied()
        .unwrap_or_default()
        .clone_into(&mut run.target);
    let scratch = dir.join("scratch");
    for case in CASES {
        let outcome = check_case(&root, &scratch, &run, case.base, case.current)
            .map_err(Error::could_not_run(CHECK))?;
        if !(case.expect)(&outcome) {
            return Err(Error::self_test_findings(
                CHECK,
                case.name,
                &outcome.violations,
            ));
        }
        writeln!(output, "inventory --self-test: as planted: {}", case.name)
            .map_err(Error::io("report inventory --self-test"))?;
    }
    // A base with no inventory: a removal could not be seen.
    match check_case(&root, &scratch, &run, (&[], &[]), (CLEAN, &[])) {
        Err(Error::Unverified { reasons, .. })
            if reasons.iter().any(|reason| reason.contains(DIR)) => {}
        other => {
            return Err(Error::self_test(
                CHECK,
                "a base with no inventory",
                vec![format!("the check did not refuse it: {other:?}")],
            ));
        }
    }
    // A run that ran nothing, with only another place's test listed:
    // verified nothing.
    let elsewhere: Revision = (&[GUEST], &[]);
    let mut empty = run;
    empty.listed.retain(|test| test.name == "tests::guest");
    empty.results.clear();
    let outcome = check_case(&root, &scratch, &empty, elsewhere, elsewhere)
        .map_err(Error::could_not_run(CHECK))?;
    if !matches!(verdict(&outcome), Err(Error::Unverified { .. })) {
        return Err(Error::self_test(
            CHECK,
            "a run that compared no test",
            vec!["the check did not report that it verified nothing".to_owned()],
        ));
    }
    writeln!(
        output,
        "inventory --self-test: {} planted cases, the base with no inventory and the empty run ended as planted",
        CASES.len()
    )
    .map_err(Error::io("report inventory --self-test"))?;
    Ok(root)
}
