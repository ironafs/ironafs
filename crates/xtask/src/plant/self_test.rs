// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `plant --self-test`: probes a small crate through cargo and nextest,
//! exactly as the repository is probed, with one plant for each way a
//! plant can end.

use std::fs;
use std::io::Write;
use std::path::Path;

use super::record::Plant;
use super::{CHECK, probe_copy};
use crate::Error;
use crate::fixture::{Fixture, git};

const CRATE: &str = "guarded";
const FILE: &str = "crates/guarded/src/lib.rs";
const UNBUILT: &str = "crates/guarded/src/unbuilt.rs";
const SOURCE: &str = "\
pub fn below(n: u32) -> bool {
    n < 8
}

pub fn same(n: u32) -> Result<u32, u32> {
    Ok(n)
}

pub fn count_down(mut n: u32) {
    while n > 0 {
        n -= 1;
    }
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
    fn count_down_ends() {
        super::count_down(3);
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

/// A short time limit, for the plant that never ends.
const NEXTEST: &str =
    "[profile.default]\nslow-timeout = { period = \"1s\", terminate-after = 1 }\n";

/// One way a plant can end.
struct Case {
    name: &'static str,
    file: &'static str,
    anchor: &'static str,
    change: &'static str,
    test: &'static str,
    verdict: &'static str,
    /// How the verdict's line ends.
    end: &'static str,
}

const CASES: [Case; 9] = [
    Case {
        name: "its test fails",
        file: FILE,
        anchor: "n < 8",
        change: "n <= 8",
        test: "tests::eight_is_refused",
        verdict: "caught",
        end: "panicked at crates/guarded/src/lib.rs:19:9",
    },
    Case {
        name: "only another test would fail",
        file: FILE,
        anchor: "n < 8",
        change: "n <= 8",
        test: "tests::nine_is_refused",
        verdict: "survived",
        end: "its test passed, or this build has no crates/guarded/src/lib.rs",
    },
    Case {
        name: "its file is not in the build",
        file: UNBUILT,
        anchor: "n < 8",
        change: "n <= 8",
        test: "tests::eight_is_refused",
        verdict: "survived",
        end: "its test passed, or this build has no crates/guarded/src/unbuilt.rs",
    },
    Case {
        name: "it does not build",
        file: FILE,
        anchor: "n < 8",
        change: "n < eight",
        test: "tests::eight_is_refused",
        verdict: "no result",
        end: "the build failed: error[E0425]: cannot find value `eight` in this scope",
    },
    Case {
        name: "its test never ends",
        file: FILE,
        anchor: "n -= 1;",
        change: "n -= 0;",
        test: "tests::count_down_ends",
        verdict: "no result",
        end: "the test was stopped: time limit exceeded",
    },
    Case {
        name: "its test exits without a panic",
        file: FILE,
        anchor: "n < 8",
        change: "{ drop(std::panic::catch_unwind(|| panic!())); std::process::exit(7) }",
        test: "tests::eight_is_refused",
        verdict: "no result",
        end: "the test ended its own process",
    },
    Case {
        name: "its test returns an error after a caught panic",
        file: FILE,
        anchor: "Ok(n)",
        change: "{ drop(std::panic::catch_unwind(|| panic!())); Err(n) }",
        test: "tests::seven_is_returned",
        verdict: "no result",
        end: "the test failed without a panic",
    },
    Case {
        name: "its test does not exist",
        file: FILE,
        anchor: "n < 8",
        change: "n <= 8",
        test: "tests::missing",
        verdict: "no result",
        end: "before the plant, no test of this name ran",
    },
    Case {
        name: "its test is red already",
        file: FILE,
        anchor: "n < 8",
        change: "n <= 8",
        test: "tests::red_already",
        verdict: "no result",
        end: "red before the plant, panicked at crates/guarded/src/lib.rs:34:9",
    },
];

impl Case {
    fn plant(&self, line: usize) -> Plant {
        Plant {
            line,
            guard: self.name.to_owned(),
            file: self.file.to_owned(),
            anchor: self.anchor.to_owned(),
            change: self.change.to_owned(),
            package: CRATE.to_owned(),
            test: self.test.to_owned(),
        }
    }
}

/// Probes the crate and compares every verdict, then checks that a stale
/// anchor is refused and that the crate itself was never written.
///
/// # Errors
///
/// Returns a fixture error or the first case that did not end as planted.
pub(super) fn run(scratch: &Path, output: &mut impl Write) -> Result<(), Error> {
    let mut fixture = Fixture::default();
    fixture.add_crate(CRATE, &[]);
    fixture.file(CRATE, "src/lib.rs", Some(SOURCE));
    fixture.file(CRATE, "src/unbuilt.rs", Some(SOURCE));
    fixture.root_file(".config/nextest.toml", NEXTEST);
    let root = fixture
        .load(&scratch.join("fixture"), CHECK, "the guarded crate")?
        .root;
    let root = root
        .canonicalize()
        .map_err(Error::path_io("locate fixture", &root))?;
    git(&root, &["init", "-q"])?;
    // Tracked, so that no ignore rule of the user's own hides a file.
    git(&root, &["add", "-f", "--", "."])?;
    let path = root.join(FILE);
    let last_written = || {
        fs::metadata(&path)
            .and_then(|data| data.modified())
            .map_err(Error::path_io("inspect fixture file", &path))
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
    let failures = refusals(probe_copy(&root, scratch, &plants, &mut report))?;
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
        test: "tests::eight_is_refused",
        verdict: "no result",
        end: "the anchor occurs 0 times in crates/guarded/src/lib.rs, not once",
    };
    let found = refusals(probe_copy(
        &root,
        scratch,
        &[stale.plant(1)],
        &mut Vec::new(),
    ))?;
    match found.as_slice() {
        [one] if one.starts_with(stale.verdict) && one.ends_with(stale.end) => {
            pass(format!("{}: {}", stale.name, stale.verdict))?;
        }
        _ => return Err(Error::self_test(CHECK, stale.name, found)),
    }

    // A plant put in and taken out again leaves the text as it was.
    let case = "the working files are never written";
    let after = fs::read_to_string(&path).map_err(Error::path_io("read fixture file", &path))?;
    if after != SOURCE || last_written()? != written {
        return Err(Error::self_test(CHECK, case, vec![after]));
    }
    pass(case.to_owned())
}

/// The violations of a probe that found some, none for one that passed.
fn refusals(result: Result<(), Error>) -> Result<Vec<String>, Error> {
    match result {
        Ok(()) => Ok(Vec::new()),
        Err(Error::Rules {
            check: CHECK,
            violations,
        }) => Ok(violations),
        Err(error) => Err(error),
    }
}
