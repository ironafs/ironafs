// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the order of a probe: what the copied files hold at each run
//! of the tests, and which verdicts fail the command. The runner is
//! scripted; `plant --self-test` covers the real one.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use super::nextest::Ended;
#[cfg(unix)]
use super::probe_copy;
use super::record::Plant;
use super::{
    CHECK, RECORD, YEAR_2100, copy_working_files, could_not_run, probe, recorded, report,
    self_test, settle,
};
use crate::files::tests::entries;
use crate::fixture::{git, remove_dir, test_dir, write_file};
use crate::{Error, finding_lines, refusals, repository};

const FILE: &str = "src/lib.rs";
const SOURCE: &str = "one two\n";
const NOT_RESTORED: &str = "no result: the tests were not green after the plants were taken out";

/// Whether the scripted test passes in a run.
#[derive(Clone, Copy, Debug)]
enum Run {
    Green,
    Red,
    Unbuilt,
    /// The named tests passed, but the run did not succeed.
    FailedElsewhere,
    /// The run succeeded, but reported only the first of the named tests.
    GreenButOne,
}

impl Run {
    fn ended(self, plants: &[&Plant]) -> Ended {
        let (code, event) = match self {
            Self::Green | Self::GreenButOne => (0, r#""event":"ok""#),
            Self::Red => (100, r#""event":"failed""#),
            Self::Unbuilt => (101, ""),
            Self::FailedElsewhere => (100, r#""event":"ok""#),
        };
        let reported = match self {
            Self::GreenButOne => 1,
            _ => plants.len(),
        };
        let line = |Plant { package, test, .. }: &&Plant| {
            format!("{{\"type\":\"test\",\"name\":\"{package}::{package}${test}\",{event}}}\n")
        };
        Ended {
            code: Some(code),
            // The harness's lines stand in every run; only a failed event
            // reads them.
            stdout: plants
                .iter()
                .take(reported)
                .map(line)
                .collect::<String>()
                .into(),
            stderr: plants
                .iter()
                .map(|Plant { package, test, .. }| {
                    format!("FAIL [   0.010s] {package} {test}\ntest {test} ... FAILED\n")
                })
                .collect::<Vec<_>>()
                .concat(),
        }
    }
}

fn plant(line: usize, anchor: &str, change: &str) -> Plant {
    Plant {
        line,
        guard: format!("guard {line}"),
        file: FILE.to_owned(),
        anchor: anchor.to_owned(),
        change: change.to_owned(),
        package: "a".to_owned(),
        test: format!("t{line}"),
    }
}

/// Probes a tree holding [`SOURCE`] with one scripted run after another.
/// Returns the result, the report, and each run's tests with the text the
/// file then held.
fn probed(
    name: &str,
    plants: &[Plant],
    script: &[Run],
) -> (Result<(), Error>, String, Vec<(String, String)>) {
    let tree = test_dir(name).unwrap();
    let file = tree.join(FILE);
    write_file(&file, SOURCE).unwrap();
    let mut runs = Vec::new();
    let mut output = Vec::new();
    let result = probe(&tree, plants, |tests| {
        let names: Vec<&str> = tests.iter().map(|plant| plant.test.as_str()).collect();
        let run = script[runs.len()];
        runs.push((names.join(" "), fs::read_to_string(&file).unwrap()));
        Ok(run.ended(tests))
    })
    .and_then(|verdicts| report(verdicts, &mut output));
    assert_eq!(fs::read_to_string(&file).unwrap(), SOURCE);
    remove_dir(&tree).unwrap();
    (result, String::from_utf8(output).unwrap(), runs)
}

#[track_caller]
fn assert_refused(result: Result<(), Error>, expected: &[&str]) {
    assert_eq!(refusals(CHECK, result).unwrap(), expected);
}

#[track_caller]
fn assert_unverified(result: Result<(), Error>, expected: &[&str]) {
    match result {
        Err(Error::Unverified {
            check: "plant",
            reasons,
        }) => assert_eq!(reasons, expected),
        other => panic!("expected a probe without a verdict, got {other:?}"),
    }
}

fn run(tests: &str, text: &str) -> (String, String) {
    (tests.to_owned(), text.to_owned())
}

#[test]
fn probe_plants_each_defect_alone_between_two_green_runs() {
    let mut plants = [plant(1, "one", "ONE"), plant(2, "two", "TWO")];
    plants[1].package = "b".to_owned();
    let (result, report, runs) = probed(
        "plant-alone",
        &plants,
        &[Run::Green, Run::Red, Run::Red, Run::Green],
    );
    result.unwrap();
    assert_eq!(
        runs,
        [
            run("t1 t2", SOURCE),
            run("t1", "ONE two\n"),
            run("t2", "one TWO\n"),
            run("t1 t2", SOURCE),
        ]
    );
    assert_eq!(
        report,
        "plant: caught: line 1: guard 1 (a t1): its test failed\n\
         plant: caught: line 2: guard 2 (b t2): its test failed\n\
         plant: 2 plants caught\n"
    );
}

#[test]
fn probe_fails_on_a_plant_that_survives_or_does_not_build() {
    let survived =
        "survived: line 1: guard 1 (a t1): its test passed, or this build has no src/lib.rs";
    let unbuilt =
        "no result: line 2: guard 2 (a t2): the build failed: cargo failed with no error line";
    let caught = "caught: line 1: guard 1 (a t1): its test failed";
    for (first, verdicts, refused) in [
        (Run::Green, [survived, unbuilt], &[survived, unbuilt][..]),
        (Run::Red, [caught, unbuilt], &[unbuilt]),
    ] {
        let (result, report, _) = probed(
            "plant-not-caught",
            &[plant(1, "one", "ONE"), plant(2, "two", "TWO")],
            &[Run::Green, first, Run::Unbuilt, Run::Green],
        );
        assert_refused(result, refused);
        assert_eq!(
            report,
            verdicts.map(|line| format!("plant: {line}\n")).concat()
        );
    }
}

#[test]
fn probe_without_any_verdict_verified_nothing() {
    let unbuilt =
        "no result: line 1: guard 1 (a t1): the build failed: cargo failed with no error line";
    let (result, report, _) = probed(
        "plant-no-verdict",
        &[plant(1, "one", "ONE")],
        &[Run::Green, Run::Unbuilt, Run::Green],
    );
    assert_unverified(result, &[unbuilt]);
    assert_eq!(report, format!("plant: {unbuilt}\n"));
}

#[test]
fn report_that_cannot_be_written_hides_no_plant_that_was_not_caught() {
    let caught = "caught: line 1: guard 1 (a t1): its test failed";
    let unbuilt = "no result: line 2: guard 2 (a t2): the build failed: no";
    let reported = |verdicts: &[&str]| {
        let mut full: &mut [u8] = &mut [];
        report(finding_lines(verdicts), &mut full)
    };
    let error = reported(&[caught]).unwrap_err();
    assert!(
        matches!(
            &error,
            Error::Io {
                operation: "report plant",
                ..
            }
        ),
        "{error:?}"
    );
    assert_eq!(error.exit_code(), 1);
    assert_refused(reported(&[caught, unbuilt]), &[unbuilt]);
    assert_unverified(reported(&[unbuilt]), &[unbuilt]);
}

#[test]
fn settle_puts_the_error_of_the_run_before_that_of_the_scratch_directory() {
    let scratch = || Err(Error::rule("scratch", "not removed"));
    let nothing = || Error::unverified(CHECK, &["no result"]);
    let survived = || Error::rule(CHECK, "survived");

    settle(Some(Ok(())), Ok(())).unwrap();
    for removed in [Ok(()), scratch()] {
        assert_unverified(settle(Some(Err(nothing())), removed), &["no result"]);
    }
    assert_refused(settle(Some(Err(survived())), scratch()), &["survived"]);
    let kept = settle(Some(Ok(())), scratch()).unwrap_err();
    assert!(
        matches!(
            kept,
            Error::Rules {
                check: "scratch",
                ..
            }
        ),
        "{kept:?}"
    );

    let unmade = Error::io("make scratch")(ErrorKind::PermissionDenied.into());
    assert_unverified(
        settle(None, Err(unmade)),
        &["make scratch: permission denied"],
    );
    assert_unverified(settle(None, Ok(())), &["the run did not start"]);
}

#[test]
fn probe_names_the_failed_runner_and_restores_the_file_if_it_can() {
    for writable in [true, false] {
        let tree = test_dir("plant-runner").unwrap();
        let file = tree.join(FILE);
        write_file(&file, SOURCE).unwrap();
        let mut runs = 0;
        let result = probe(&tree, &[plant(1, "one", "ONE")], |tests| {
            runs += 1;
            if runs == 1 {
                return Ok(Run::Green.ended(tests));
            }
            if !writable {
                remove_dir(&tree)?;
            }
            Err(Error::UnexpectedOutput("the runner"))
        });
        assert!(
            matches!(result, Err(Error::UnexpectedOutput("the runner"))),
            "{result:?}"
        );
        assert_eq!(runs, 2);
        if writable {
            assert_eq!(fs::read_to_string(&file).unwrap(), SOURCE);
            remove_dir(&tree).unwrap();
        }
    }
}

#[test]
fn probe_ends_without_a_verdict_at_a_file_it_cannot_restore() {
    let tree = test_dir("plant-restore").unwrap();
    let file = tree.join(FILE);
    write_file(&file, SOURCE).unwrap();
    // The next plant is in a file of its own, which could still be written.
    let other = Plant {
        file: "src/other.rs".to_owned(),
        ..plant(2, "two", "TWO")
    };
    write_file(&tree.join(&other.file), SOURCE).unwrap();
    let plants = [plant(1, "one", "ONE"), other];
    let mut runs = Vec::new();
    let result = probe(&tree, &plants, |tests| {
        runs.push(tests.len());
        if runs.len() == 2 {
            fs::remove_file(&file).unwrap();
            fs::create_dir(&file).unwrap();
        }
        let run = if tests.len() == 2 {
            Run::Green
        } else {
            Run::Red
        };
        Ok(run.ended(tests))
    });
    assert!(
        matches!(&result, Err(Error::PathIo { operation: "write copied file", path, .. })
            if *path == file),
        "{result:?}"
    );
    assert_eq!(runs, [2, 1], "neither the next plant nor the last run");
    remove_dir(&tree).unwrap();
}

#[test]
fn self_test_verifies_nothing_if_it_cannot_write_its_fixture() {
    let dir = test_dir("plant-no-fixture").unwrap();
    let file = dir.join("file");
    write_file(&file, "").unwrap();
    let error = self_test::run(&file, &mut Vec::new()).unwrap_err();
    assert!(
        matches!(&error, Error::Unverified { reasons, .. }
            if matches!(reasons.as_slice(), [only] if only.starts_with("create fixture directory at "))),
        "{error:?}"
    );
    assert_eq!(error.exit_code(), 2);
    remove_dir(&dir).unwrap();

    let failed = could_not_run(Error::self_test(CHECK, "a case", Vec::new()));
    assert_eq!(failed.exit_code(), 1, "a case that failed is a result");
}

#[test]
fn self_test_tells_a_file_that_is_gone_from_one_it_cannot_read() {
    let dir = test_dir("plant-holds").unwrap();
    let file = dir.join("file");
    assert!(!self_test::holds(&file, SOURCE).unwrap(), "gone");
    write_file(&file, SOURCE).unwrap();
    assert!(self_test::holds(&file, SOURCE).unwrap(), "equal");
    write_file(&file, "one TWO\n").unwrap();
    assert!(!self_test::holds(&file, SOURCE).unwrap(), "changed");
    let error = self_test::holds(&dir, SOURCE).unwrap_err();
    assert!(
        matches!(&error, Error::Unverified { reasons, .. }
            if matches!(reasons.as_slice(), [only] if only.starts_with("read fixture file at "))),
        "{error:?}"
    );
    assert_eq!(error.exit_code(), 2);
    remove_dir(&dir).unwrap();
}

#[test]
fn probe_plants_nothing_on_a_red_baseline() {
    let (result, _, runs) = probed("plant-red", &[plant(1, "one", "ONE")], &[Run::Red]);
    assert_unverified(
        result,
        &["no result: line 1: guard 1 (a t1): red before the plant"],
    );
    assert_eq!(runs, [run("t1", SOURCE)]);
}

#[test]
fn probe_gives_no_verdict_when_the_last_unplanted_run_is_not_green() {
    for last in [Run::Red, Run::FailedElsewhere] {
        for planted in [Run::Red, Run::Green] {
            let (result, report, _) = probed(
                "plant-after",
                &[plant(1, "one", "ONE")],
                &[Run::Green, planted, last],
            );
            assert_unverified(result, &[NOT_RESTORED]);
            assert_eq!(report, "", "{planted:?} {last:?}");
        }
    }
}

#[test]
fn probe_gives_no_verdict_when_the_last_run_leaves_a_test_out() {
    let (result, report, _) = probed(
        "plant-after-one",
        &[plant(1, "one", "ONE"), plant(2, "two", "TWO")],
        &[Run::Green, Run::Red, Run::Red, Run::GreenButOne],
    );
    assert_unverified(result, &[NOT_RESTORED]);
    assert_eq!(report, "");
}

#[test]
fn mutation_probe_not_applied_reports_no_result() {
    let plants = [
        plant(1, "one", "ONE"),
        plant(2, "three", "THREE"),
        plant(3, "o", "O"),
        Plant {
            file: "src/gone.rs".to_owned(),
            ..plant(4, "one", "ONE")
        },
    ];
    let (result, report, runs) = probed("plant-stale", &plants, &[]);
    assert_refused(
        result,
        &[
            "no result: line 2: guard 2 (a t2): the anchor occurs 0 times in src/lib.rs, not once",
            "no result: line 3: guard 3 (a t3): the anchor occurs 2 times in src/lib.rs, not once",
            "no result: line 4: guard 4 (a t4): there is no src/gone.rs",
        ],
    );
    assert_eq!(report, "");
    assert_eq!(runs, [], "nothing runs while an anchor is stale");
}

/// Cargo builds a source again only if it is newer than the last build,
/// whose time each scripted run takes from a file it writes. That file is
/// dated a day before 2100, as if the clock had been set back since the
/// build.
#[test]
fn probe_dates_each_written_text_past_every_earlier_build() {
    let tree = test_dir("plant-dates").unwrap();
    let (source, build) = (tree.join(FILE), tree.join("build"));
    write_file(&source, SOURCE).unwrap();
    let dated = |path: &Path| fs::metadata(path).unwrap().modified().unwrap();
    let mut newer = Vec::new();
    let mut script = [Run::Green, Run::Red, Run::Red, Run::Green].into_iter();
    probe(
        &tree,
        &[plant(1, "one", "ONE"), plant(2, "two", "TWO")],
        |tests| {
            if build.exists() {
                newer.push(dated(&source) > dated(&build));
            }
            write_file(&build, "").unwrap();
            let file = fs::File::options().write(true).open(&build).unwrap();
            file.set_modified(UNIX_EPOCH + YEAR_2100 - Duration::from_hours(24))
                .unwrap();
            Ok(script.next().unwrap().ended(tests))
        },
    )
    .unwrap();
    assert_eq!(newer, [true; 3], "two plants and the last original text");
    remove_dir(&tree).unwrap();
}

#[cfg(unix)]
#[test]
fn a_working_file_that_cannot_be_copied_is_no_fault_of_the_record() {
    let dir = test_dir("plant-link").unwrap().canonicalize().unwrap();
    let root = dir.join("root");
    write_file(&root.join("file"), "").unwrap();
    std::os::unix::fs::symlink("file", root.join("link")).unwrap();
    git(&root, &["init", "-q"]).unwrap();
    // Tracked, so that no ignore rule of the user's own hides the link.
    git(&root, &["add", "-f", "--", "."]).unwrap();
    assert_unverified(
        probe_copy(&root, &dir, &[], Duration::from_secs(1), &mut Vec::new()),
        &["link: expected a regular repository file"],
    );
    remove_dir(&dir).unwrap();
}

#[test]
fn recorded_refuses_text_that_is_not_utf_8_but_not_a_missing_record() {
    let root = test_dir("plant-encoding").unwrap().canonicalize().unwrap();
    let missing = recorded(&root).unwrap_err();
    assert!(matches!(missing, Error::PathIo { .. }), "{missing:?}");
    assert_eq!(could_not_run(missing).exit_code(), 2);

    let record = root.join(RECORD);
    write_file(&record, "").unwrap();
    fs::write(&record, b"# don\x92t\n").unwrap();
    let malformed = could_not_run(recorded(&root).unwrap_err());
    assert_eq!(malformed.exit_code(), 1);
    assert_refused(
        Err(malformed),
        &["tests/planted-defects.txt: not UTF-8: invalid utf-8 sequence of 1 bytes from index 5"],
    );
    remove_dir(&root).unwrap();
}

#[cfg(unix)]
#[test]
fn recorded_refuses_a_record_behind_a_link() {
    let root = test_dir("plant-record").unwrap().canonicalize().unwrap();
    let record = root.join(RECORD);
    write_file(
        &record,
        "guard: g\nfile: crates/a/src/lib.rs\nanchor: x\nchange: y\npackage: a\ntest: t\n",
    )
    .unwrap();
    assert_eq!(recorded(&root).unwrap().len(), 1);

    let target = root.join("elsewhere.txt");
    fs::rename(&record, &target).unwrap();
    std::os::unix::fs::symlink(&target, &record).unwrap();
    assert_refused(
        recorded(&root).map(drop),
        &["tests/planted-defects.txt: expected a regular repository file"],
    );
    remove_dir(&root).unwrap();
}

#[test]
fn copy_holds_the_working_text_and_leaves_ignored_and_deleted_files_out() {
    const IGNORED: &str = "!*\ntarget\n";
    let dir = test_dir("plant-copy").unwrap().canonicalize().unwrap();
    let (root, tree) = (dir.join("root"), dir.join("tree"));
    let put = |path: &str, text: &str| write_file(&root.join(path), text).unwrap();
    // The first line stands over every ignore rule of the user's own.
    put(".gitignore", IGNORED);
    put("tracked.rs", "staged\n");
    put("deleted.rs", "");
    git(&root, &["init", "-q"]).unwrap();
    git(&root, &["add", "--", "."]).unwrap();
    put("tracked.rs", "edited\n");
    put("dir/untracked.rs", "new\n");
    put("target/built", "");
    fs::remove_file(root.join("deleted.rs")).unwrap();

    copy_working_files(&root, &tree).unwrap();

    let read = |path: &str| fs::read_to_string(tree.join(path)).unwrap();
    assert_eq!(read(".gitignore"), IGNORED);
    assert_eq!(read("tracked.rs"), "edited\n");
    assert_eq!(read("dir/untracked.rs"), "new\n");
    assert_eq!(entries(&tree), [".gitignore", "dir", "tracked.rs"]);
    let (present, untracked) = repository::working_paths("plant", &root, |_| true).unwrap();
    assert_eq!(present.len(), 3);
    assert_eq!(untracked, ["dir/untracked.rs".to_owned()].into());
    remove_dir(&dir).unwrap();
}
