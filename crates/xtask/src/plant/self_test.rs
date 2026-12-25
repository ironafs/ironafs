// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `plant --self-test`: probes a small workspace through cargo and
//! nextest, by the same [`probe_copy`] as the repository, with plants that
//! end in different ways.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use super::record::Plant;
use super::{CHECK, RECORD, could_not_run, probe_copy};
use crate::fixture::{Fixture, git, write_file};
use crate::{Command, Error, refusals};

const CRATE: &str = "guarded";
/// Depends on [`CRATE`] and turns on its feature.
const USER: &str = "user";
const FILE: &str = "crates/guarded/src/lib.rs";
const UNBUILT: &str = "crates/guarded/src/unbuilt.rs";
const SOURCE: &str = "\
pub fn below(n: u32) -> bool {
    n < 8
}

pub fn same(n: u32) -> Result<u32, u32> {
    Ok(n)
}

pub fn pause() {
    std::thread::sleep(std::time::Duration::from_millis(1));
}

#[cfg(test)]
mod tests {
    #[test]
    fn eight_is_refused() {
        assert!(!super::below(8));
    }

    #[test]
    fn nine_is_refused() {
        assert!(!super::below(9));
    }

    #[test]
    #[should_panic]
    fn eight_panics() {
        assert!(super::below(8));
    }

    #[test]
    fn feature_is_on() {
        assert!(cfg!(feature = \"wide\"));
    }

    #[test]
    fn pause_ends() {
        super::pause();
    }

    #[test]
    fn red_already() {
        assert!(super::below(8));
    }

    #[test]
    fn seven_is_returned() -> Result<(), u32> {
        super::same(7).map(drop)
    }
}
";

const USER_SOURCE: &str = "\
#[cfg(test)]
mod tests {
    #[test]
    fn eight_is_refused_here() {
        assert!(!guarded::below(8));
    }
}
";

/// A short time limit, for the plant whose test waits far longer. That wait
/// ends by itself, so a probe that sets no limit fails the case and does not
/// hang.
const LIMIT: Duration = Duration::from_secs(1);

/// The workspace's own nextest file. If the probe left it in the copy, a
/// plant that is caught would survive, since the harness leaves its test out,
/// and the plant that waits would only bring a warning.
const NEXTEST: &str = "\
[[profile.default.overrides]]
filter = 'test(=tests::eight_is_refused)'
run-extra-args = ['--skip', 'tests::eight_is_refused']

[[profile.default.overrides]]
filter = 'test(=tests::pause_ends)'
slow-timeout = '1s'
";

/// One way a plant can end.
struct Case {
    name: &'static str,
    file: &'static str,
    anchor: &'static str,
    change: &'static str,
    package: &'static str,
    test: &'static str,
    verdict: &'static str,
    /// How the verdict's line ends.
    end: &'static str,
}

const CASES: [Case; 12] = [
    Case {
        name: "its test fails",
        file: FILE,
        anchor: "n < 8",
        change: "n <= 8",
        package: CRATE,
        test: "tests::eight_is_refused",
        verdict: "caught",
        end: "its test failed",
    },
    Case {
        name: "a test of another package fails",
        file: FILE,
        anchor: "n < 8",
        change: "n <= 8",
        package: USER,
        test: "tests::eight_is_refused_here",
        verdict: "caught",
        end: "its test failed",
    },
    Case {
        name: "its test no longer panics as it should",
        file: FILE,
        anchor: "n < 8",
        change: "n <= 8",
        package: CRATE,
        test: "tests::eight_panics",
        verdict: "caught",
        end: "its test failed",
    },
    Case {
        name: "its test needs a feature that another package turns on",
        file: FILE,
        anchor: "n < 8",
        change: "n <= 8",
        package: CRATE,
        test: "tests::feature_is_on",
        verdict: "survived",
        end: "its test passed, or this build has no crates/guarded/src/lib.rs",
    },
    Case {
        name: "only another test would fail",
        file: FILE,
        anchor: "n < 8",
        change: "n <= 8",
        package: CRATE,
        test: "tests::nine_is_refused",
        verdict: "survived",
        end: "its test passed, or this build has no crates/guarded/src/lib.rs",
    },
    Case {
        name: "its file is not in the build",
        file: UNBUILT,
        anchor: "n < 8",
        change: "n <= 8",
        package: CRATE,
        test: "tests::eight_is_refused",
        verdict: "survived",
        end: "its test passed, or this build has no crates/guarded/src/unbuilt.rs",
    },
    Case {
        name: "it does not build",
        file: FILE,
        anchor: "n < 8",
        change: "n < eight",
        package: CRATE,
        test: "tests::eight_is_refused",
        verdict: "no result",
        end: "the build failed: error[E0425]: cannot find value `eight` in this scope",
    },
    Case {
        name: "its test runs past the time limit",
        file: FILE,
        anchor: "from_millis(1)",
        change: "from_secs(20)",
        package: CRATE,
        test: "tests::pause_ends",
        verdict: "no result",
        end: "the test was stopped: time limit exceeded",
    },
    Case {
        name: "its test exits",
        file: FILE,
        anchor: "n < 8",
        change: "std::process::exit(7)",
        package: CRATE,
        test: "tests::eight_is_refused",
        verdict: "no result",
        end: "the harness did not report its failure on one line",
    },
    Case {
        name: "its test returns an error",
        file: FILE,
        anchor: "Ok(n)",
        change: "Err(n)",
        package: CRATE,
        test: "tests::seven_is_returned",
        verdict: "caught",
        end: "its test failed",
    },
    Case {
        name: "its test does not exist",
        file: FILE,
        anchor: "n < 8",
        change: "n <= 8",
        package: CRATE,
        test: "tests::missing",
        verdict: "no result",
        end: "before the plant, no test of this name ran",
    },
    Case {
        name: "its test is red already",
        file: FILE,
        anchor: "n < 8",
        change: "n <= 8",
        package: CRATE,
        test: "tests::red_already",
        verdict: "no result",
        end: "red before the plant",
    },
];

/// One way the whole command can end.
struct Exit {
    name: &'static str,
    /// The change of the one plant recorded, or no record at all.
    change: Option<&'static str>,
    /// The command cargo runs in place of nextest.
    nextest: Option<&'static str>,
    /// Whether the report has a reader.
    read: bool,
    /// Whether the command is asked for its self-test.
    self_test: bool,
    status: i32,
    /// Part of what the command prints.
    says: &'static str,
}

const EXITS: [Exit; 5] = [
    Exit {
        name: "a record whose plant is caught",
        change: Some("n <= 8"),
        nextest: None,
        read: true,
        self_test: false,
        status: 0,
        says: "plant: 1 plants caught",
    },
    Exit {
        name: "a record whose plant survives",
        change: Some("n < 7"),
        nextest: None,
        read: true,
        self_test: false,
        status: 1,
        says: "xtask: plant found 1 violations:",
    },
    Exit {
        name: "a caught plant whose report cannot be written",
        change: Some("n <= 8"),
        nextest: None,
        read: false,
        self_test: false,
        status: 1,
        says: "xtask: report plant: ",
    },
    Exit {
        name: "a probe without nextest",
        change: Some("n <= 8"),
        nextest: Some("no-such-command"),
        read: true,
        self_test: false,
        status: 2,
        says: "the build failed: error: no such command: `no-such-command`",
    },
    Exit {
        name: "a repository without a record",
        change: None,
        nextest: None,
        read: true,
        self_test: false,
        status: 2,
        says: "xtask: plant verified nothing, for 1 reasons:\n  inspect source at ",
    },
];

/// Run where git finds no repository, so before any scratch space is made.
const OUTSIDE: [Exit; 2] = [
    Exit {
        name: "a directory outside any repository",
        change: Some("n <= 8"),
        nextest: None,
        read: true,
        self_test: false,
        status: 2,
        says: "xtask: plant verified nothing, for 1 reasons:\n  git failed with ",
    },
    Exit {
        name: "the self-test outside any repository",
        change: Some("n <= 8"),
        nextest: None,
        read: true,
        self_test: true,
        status: 2,
        says: "xtask: plant verified nothing, for 1 reasons:\n  git failed with ",
    },
];

/// Writes the record of `case` below `root`, or removes it, and runs this
/// executable's `plant` there, as a user would.
///
/// # Errors
///
/// Returns a self-test failure if the exit status or the text is another, or
/// why the command could not be run.
fn exit_status(root: &Path, case: &Exit) -> Result<(), Error> {
    let record = root.join(RECORD);
    if let Some(change) = case.change {
        let entry = format!(
            "guard: below\nfile: {FILE}\nanchor: n < 8\nchange: {change}\n\
             package: {CRATE}\ntest: tests::eight_is_refused\n"
        );
        write_file(&record, &entry)?;
    } else {
        fs::remove_file(&record).map_err(Error::path_io("remove fixture record", &record))?;
    }
    let executable = std::env::current_exe().map_err(Error::io("locate xtask"))?;
    let mut command = Command::new(executable);
    command
        .arg("plant")
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if case.self_test {
        command.arg("--self-test");
    }
    if let Some(other) = case.nextest {
        // Cargo takes an alias before an installed subcommand.
        command.env("CARGO_ALIAS_NEXTEST", other);
    }
    let mut child = command.spawn().map_err(Error::io("run xtask plant"))?;
    if !case.read {
        // With its reader gone, a write to the pipe fails.
        drop(child.stdout.take());
    }
    let output = child
        .wait_with_output()
        .map_err(Error::io("run xtask plant"))?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    if output.status.code() != Some(case.status) || !text.contains(case.says) {
        let found = vec![output.status.to_string(), text];
        return Err(Error::self_test(CHECK, case.name, found));
    }
    Ok(())
}

impl Case {
    fn plant(&self, line: usize) -> Plant {
        Plant {
            line,
            guard: self.name.to_owned(),
            file: self.file.to_owned(),
            anchor: self.anchor.to_owned(),
            change: self.change.to_owned(),
            package: self.package.to_owned(),
            test: self.test.to_owned(),
        }
    }
}

/// Writes the crates below `scratch` as a repository and returns its root.
fn planted_repository(scratch: &Path) -> Result<PathBuf, Error> {
    let mut fixture = Fixture::default();
    fixture.add_crate(CRATE, &[]);
    fixture.file(CRATE, "src/lib.rs", Some(SOURCE));
    fixture.file(CRATE, "src/unbuilt.rs", Some(SOURCE));
    fixture.manifest_tail(CRATE, "\n[features]\nwide = []\n");
    fixture.add_crate(USER, &[]);
    fixture.dependency_line(
        USER,
        "guarded = { path = \"../guarded\", features = [\"wide\"] }",
    );
    fixture.file(USER, "src/lib.rs", Some(USER_SOURCE));
    fixture.root_file(".config/nextest.toml", NEXTEST);
    let root = fixture
        .load(
            &scratch.join("fixture"),
            CHECK,
            "the guarded crate and its user",
        )?
        .root;
    let root = root
        .canonicalize()
        .map_err(Error::path_io("locate fixture", &root))?;
    git(&root, &["init", "-q"])?;
    // Tracked, so that no ignore rule of the user's own hides a file.
    git(&root, &["add", "-f", "--", "."])?;
    Ok(root)
}

/// Probes the crates and compares every verdict, then checks that a stale
/// anchor is refused, that the command's exit status tells the endings
/// apart, and that the guarded file itself was not written.
///
/// # Errors
///
/// Returns the first case that did not end as planted,
/// [`Error::Unverified`] if a case could not be set up or run, or why the
/// report could not be written.
pub(super) fn run(scratch: &Path, output: &mut impl Write) -> Result<(), Error> {
    let root = planted_repository(scratch).map_err(could_not_run)?;
    let path = root.join(FILE);
    let last_written = || {
        fs::metadata(&path)
            .and_then(|data| data.modified())
            .map_err(Error::path_io("inspect fixture file", &path))
            .map_err(could_not_run)
    };
    let written = last_written()?;
    let mut pass = |line: String| {
        writeln!(output, "{CHECK} --self-test: {line}").map_err(Error::io("report plant self-test"))
    };

    let plants: Vec<Plant> = (1..)
        .zip(&CASES)
        .map(|(line, case)| case.plant(line))
        .collect();
    let mut report = Vec::new();
    let failures = refusals(
        CHECK,
        probe_copy(&root, scratch, &plants, LIMIT, &mut report),
    )?;
    let report = String::from_utf8_lossy(&report);
    let mut verdicts = report.lines();
    let mut expected = Vec::new();
    for (plant, case) in plants.iter().zip(&CASES) {
        let line = verdicts.next().unwrap_or_default();
        let start = format!("{CHECK}: {}: {plant}", case.verdict);
        if !line.starts_with(&start) || !line.ends_with(case.end) {
            return Err(Error::self_test(CHECK, case.name, vec![line.to_owned()]));
        }
        if case.verdict != "caught" {
            expected.extend(line.strip_prefix("plant: "));
        }
        pass(format!("{}: {}", case.name, case.verdict))?;
    }
    if failures != expected {
        let case = "every plant not caught fails the command";
        return Err(Error::self_test(CHECK, case, failures));
    }
    let more: Vec<_> = verdicts.map(str::to_owned).collect();
    if !more.is_empty() {
        let case = "one verdict for each plant and no more";
        return Err(Error::self_test(CHECK, case, more));
    }

    let stale = Case {
        name: "its anchor is stale",
        file: FILE,
        anchor: "n < 9",
        change: "n <= 9",
        package: CRATE,
        test: "tests::eight_is_refused",
        verdict: "no result",
        end: "the anchor occurs 0 times in crates/guarded/src/lib.rs, not once",
    };
    let found = refusals(
        CHECK,
        probe_copy(&root, scratch, &[stale.plant(1)], LIMIT, &mut Vec::new()),
    )?;
    match found.as_slice() {
        [one] if one.starts_with(stale.verdict) && one.ends_with(stale.end) => {
            pass(format!("{}: {}", stale.name, stale.verdict))?;
        }
        _ => return Err(Error::self_test(CHECK, stale.name, found)),
    }

    let outside = scratch.join("outside");
    // Git stops at a `.git` that leads nowhere, and looks no further up.
    write_file(&outside.join(".git"), "gitdir: missing\n").map_err(could_not_run)?;
    let exits = EXITS.iter().map(|case| (root.as_path(), case));
    for (dir, case) in exits.chain(OUTSIDE.iter().map(|case| (outside.as_path(), case))) {
        exit_status(dir, case).map_err(could_not_run)?;
        pass(format!("{}: exit status {}", case.name, case.status))?;
    }

    // The text alone would not show a plant put in and taken out again.
    let case = "the guarded file itself is not written";
    if !holds(&path, SOURCE)? || last_written()? != written {
        let found = "it is gone, or its text or its date is another";
        return Err(Error::self_test(CHECK, case, vec![found.to_owned()]));
    }
    pass(case.to_owned())
}

/// Whether the file at `path` holds `text` and nothing else. A file that is
/// gone does not.
///
/// # Errors
///
/// Returns [`Error::Unverified`] if the file is there but cannot be read.
pub(super) fn holds(path: &Path, text: &str) -> Result<bool, Error> {
    match fs::read(path) {
        Ok(found) => Ok(found == text.as_bytes()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(could_not_run(Error::path_io("read fixture file", path)(
            error,
        ))),
    }
}
