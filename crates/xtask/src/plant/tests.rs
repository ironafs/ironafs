// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the order of a probe: what the copied files hold at each run
//! of the tests, and which verdicts fail the command. The runner is
//! scripted; `plant --self-test` covers the real one.

use std::fs;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use super::nextest::Ended;
use super::record::Plant;
#[cfg(unix)]
use super::{RECORD, recorded};
use super::{YEAR_2100, copy_working_files, probe};
use crate::files::tests::entries;
use crate::fixture::{git, remove_dir, test_dir, write_file};
use crate::{Error, repository};

const FILE: &str = "src/lib.rs";
const SOURCE: &str = "one two\n";

/// Whether the scripted test passes in a run.
#[derive(Clone, Copy, Debug)]
enum Run {
    Green,
    Red,
    Unbuilt,
    /// The named tests passed, but the run did not succeed.
    FailedElsewhere,
}

impl Run {
    fn ended(self, plants: &[&Plant]) -> Ended {
        let (code, event) = match self {
            Self::Green => (0, r#""event":"ok""#),
            Self::Red => (100, r#""event":"failed""#),
            Self::Unbuilt => (101, ""),
            Self::FailedElsewhere => (100, r#""event":"ok""#),
        };
        let line = |plant: &&Plant| {
            format!(
                "{{\"type\":\"test\",\"name\":\"a::a${}\",{event}}}\n",
                plant.test
            )
        };
        Ended {
            code: Some(code),
            // The harness's lines stand in every run; only a failed event
            // reads them.
            stdout: plants.iter().map(line).collect(),
            stderr: plants
                .iter()
                .map(|plant| format!("test {} ... FAILED\n", plant.test))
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
    let result = probe(
        &tree,
        plants,
        |tests| {
            let names: Vec<&str> = tests.iter().map(|plant| plant.test.as_str()).collect();
            let run = script[runs.len()];
            runs.push((names.join(" "), fs::read_to_string(&file).unwrap()));
            Ok(run.ended(tests))
        },
        &mut output,
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), SOURCE);
    remove_dir(&tree).unwrap();
    (result, String::from_utf8(output).unwrap(), runs)
}

#[track_caller]
fn assert_refused(result: Result<(), Error>, expected: &[&str]) {
    match result {
        Err(Error::Rules {
            check: "plant",
            violations,
        }) => assert_eq!(violations, expected),
        other => panic!("expected refused plants, got {other:?}"),
    }
}

fn run(tests: &str, text: &str) -> (String, String) {
    (tests.to_owned(), text.to_owned())
}

#[test]
fn probe_plants_each_defect_alone_between_two_green_runs() {
    let plants = [plant(1, "one", "ONE"), plant(2, "two", "TWO")];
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
         plant: caught: line 2: guard 2 (a t2): its test failed\n\
         plant: 2 plants caught\n"
    );
}

#[test]
fn probe_fails_on_a_plant_that_survives_or_does_not_build() {
    for (planted, verdict) in [
        (
            Run::Green,
            "survived: line 1: guard 1 (a t1): its test passed, or this build has no src/lib.rs",
        ),
        (
            Run::Unbuilt,
            "no result: line 1: guard 1 (a t1): the build failed: cargo failed with no error line",
        ),
    ] {
        let (result, report, _) = probed(
            "plant-not-caught",
            &[plant(1, "one", "ONE")],
            &[Run::Green, planted, Run::Green],
        );
        assert_refused(result, &[verdict]);
        assert_eq!(report, format!("plant: {verdict}\n"));
    }
}

#[test]
fn probe_plants_nothing_on_a_red_baseline() {
    let (result, _, runs) = probed("plant-red", &[plant(1, "one", "ONE")], &[Run::Red]);
    assert_refused(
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
            assert_refused(
                result,
                &["no result: the tests were not green after the plants were taken out"],
            );
            assert_eq!(report, "", "{planted:?} {last:?}");
        }
    }
}

#[test]
fn mutation_probe_not_applied_reports_no_result() {
    let plants = [
        plant(1, "one", "ONE"),
        plant(2, "three", "THREE"),
        plant(3, "o", "O"),
    ];
    let (result, report, runs) = probed("plant-stale", &plants, &[]);
    assert_refused(
        result,
        &[
            "no result: line 2: guard 2 (a t2): the anchor occurs 0 times in src/lib.rs, not once",
            "no result: line 3: guard 3 (a t3): the anchor occurs 2 times in src/lib.rs, not once",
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
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(newer, [true; 3], "two plants and the last original text");
    remove_dir(&tree).unwrap();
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
    let dir = test_dir("plant-copy").unwrap().canonicalize().unwrap();
    let (root, tree) = (dir.join("root"), dir.join("tree"));
    let put = |path: &str, text: &str| write_file(&root.join(path), text).unwrap();
    put(".gitignore", "target\n");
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
    assert_eq!(read(".gitignore"), "target\n");
    assert_eq!(read("tracked.rs"), "edited\n");
    assert_eq!(read("dir/untracked.rs"), "new\n");
    assert_eq!(entries(&tree), [".gitignore", "dir", "tracked.rs"]);
    let (present, untracked) = repository::working_paths("plant", &root, |_| true).unwrap();
    assert_eq!(present.len(), 3);
    assert_eq!(untracked, ["dir/untracked.rs".to_owned()].into());
    remove_dir(&dir).unwrap();
}
