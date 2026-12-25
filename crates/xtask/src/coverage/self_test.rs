// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `coverage --self-test`: a planted workspace and export that must give a
//! report, then one change at a time that must be refused with exactly the
//! planted violation. The tool itself is never run.

use std::io::Write;
use std::path::Path;

use super::report::{TOOL_VERSION, report};
use super::scope::{LIST, Scope};
use super::{CHECK, JOB_VARIABLE};
use crate::deps::Kind;
use crate::fixture::{self, Fixture};
use crate::metadata::Workspace;
use crate::{Error, bans};

/// Where the planted export says the workspace is.
pub(super) const ROOT: &str = "/planted";
pub(super) const TARGET: &str = "planted-target";

const DECODE: &str = "crates/ironafs-xdr/src/decode.rs";
/// The planted module that is compiled for tests only.
const VECTORS: &str = "crates/ironafs-xdr/src/decode/vectors.rs";

const CRATES: &[(&str, Kind)] = &[
    ("ironafs-xdr", Kind::Pure),
    ("ironafs-client", Kind::Composition),
    ("xtask", Kind::Automation),
    (bans::CANARY, Kind::TestOnly),
];

/// What one case reads.
pub(super) struct Planted {
    crates: Vec<(&'static str, Kind)>,
    list: String,
    generated: &'static [&'static str],
    export: String,
}

/// A file of the export, whose three measures are each `covered` of `count`.
fn file(path: &str, covered: u64, count: u64) -> String {
    let counts = format!(r#"{{"count": {count}, "covered": {covered}, "percent": 0}}"#);
    format!(
        r#"{{"filename": "{ROOT}/{path}", "summary":
            {{"lines": {counts}, "regions": {counts}, "functions": {counts}}}}}"#
    )
}

impl Planted {
    pub(super) fn clean() -> Self {
        let files = [
            file("crates/ironafs-xdr/src/lib.rs", 1, 4),
            file(DECODE, 5, 6),
            file("crates/ironafs-client/src/lib.rs", 7, 7),
            file("crates/xtask/src/lib.rs", 8, 9),
            file("crates/xtask/src/bin/xtask/main.rs", 0, 100),
        ];
        Self {
            crates: CRATES.to_vec(),
            list: format!("{VECTORS} # planted\n"),
            generated: &[],
            export: format!(
                r#"{{"data": [{{"files": [{}], "totals": {{}}}}],
                    "type": "llvm.coverage.json.export",
                    "cargo_llvm_cov": {{"version": "{TOOL_VERSION}"}}}}"#,
                files.join(", ")
            ),
        }
    }

    /// Adds a file to the export.
    fn add(&mut self, path: &str, covered: u64, count: u64) {
        let more = format!("\"files\": [{}, ", file(path, covered, count));
        self.export = self.export.replacen("\"files\": [", &more, 1);
    }

    /// Moves a file of `ironafs-xdr` to a directory of generated files.
    pub(super) fn generate(&mut self) {
        self.generated = &["crates/ironafs-xdr/src/generated/"];
        self.change("src/decode.rs", "src/generated/fs.rs");
    }

    fn change(&mut self, from: &str, to: &str) {
        self.export = self.export.replace(from, to);
    }

    pub(super) fn report(&self, workspace: &Workspace) -> Result<String, Error> {
        let scope = Scope::read(workspace, &self.crates, self.generated, &self.list)?;
        report(&scope, ROOT, TARGET, &self.export)
    }
}

/// The planted workspace, written under `dir`.
///
/// # Errors
///
/// Returns an error if it cannot be written or read back.
pub(super) fn workspace(dir: &Path) -> Result<Workspace, Error> {
    let mut fixture = Fixture::default();
    for (name, _) in CRATES {
        fixture.add_crate(name, &[]);
    }
    fixture.file("ironafs-xdr", "src/lib.rs", Some("mod decode;\n"));
    let gated = "#[cfg(test)]\n#[cfg(unix)]\npub(crate) mod vectors;\n\
                 #[cfg(test)]\nmod tests;\n#[cfg(test)]\nfn unit() {}\nmod inner {}\n";
    fixture.file("ironafs-xdr", "src/decode.rs", Some(gated));
    fixture.file("ironafs-xdr", "src/decode/vectors.rs", Some(""));
    fixture.file("ironafs-xdr", "src/decode/tests.rs", Some(""));
    fixture.load(dir, CHECK, "the planted workspace")
}

/// Case name, the change planted, and the one violation it must give.
type Case = (&'static str, fn(&mut Planted), String);

fn cases() -> Vec<Case> {
    let mut cases = Vec::from(scope_cases());
    cases.extend(export_cases());
    cases.extend(file_cases());
    cases
}

/// Changes to the crates' tables and the exclusion list.
fn scope_cases() -> [Case; 5] {
    [
        (
            "a crate in no table",
            |it| it.crates.retain(|(name, _)| *name != "ironafs-client"),
            "crate `ironafs-client` is in 0 coverage tables".into(),
        ),
        (
            "a crate in two tables",
            |it| it.crates.push(("ironafs-client", Kind::Pure)),
            "crate `ironafs-client` is in 2 coverage tables".into(),
        ),
        (
            "an exclusion without a reason",
            |it| it.list = it.list.replace("planted", ""),
            format!("{LIST}: {VECTORS} has no reason"),
        ),
        (
            "an exclusion that names no source file",
            |it| {
                it.list
                    .push_str("crates/ironafs-xdr/src/gone.rs # planted\n");
            },
            format!("{LIST}: crates/ironafs-xdr/src/gone.rs is not a library source file"),
        ),
        (
            "a test-only module that is not excluded",
            |it| it.list.clear(),
            format!("{VECTORS} is test code that {LIST} does not name"),
        ),
    ]
}

/// Changes to the export as a whole.
fn export_cases() -> [Case; 10] {
    [
        (
            "no export",
            |it| it.export.clear(),
            "the export is not JSON: expected a value at byte 0".into(),
        ),
        (
            "an export of another type",
            |it| it.change("llvm.coverage", "other"),
            r#"the export's type is Some("other.json.export"), not llvm.coverage.json.export"#
                .into(),
        ),
        (
            "an export from another tool version",
            |it| it.change(TOOL_VERSION, "0.0.0"),
            format!(r#"the export is from tool version Some("0.0.0"), not {TOOL_VERSION}"#),
        ),
        (
            "two exports in one",
            |it| it.change("\"data\": [", "\"data\": [{}, "),
            "the export's `data` is not one item".into(),
        ),
        (
            "an export with function records",
            |it| it.change("\"totals\"", "\"functions\""),
            "the export has function records, so it is not summary-only".into(),
        ),
        (
            "an export without a file list",
            |it| it.change("\"files\"", "\"other\""),
            "the export has no `files`".into(),
        ),
        (
            "an empty export",
            |it| it.change("\"files\"", "\"files\": [], \"other\""),
            "the export is empty: no file was measured".into(),
        ),
        (
            "a file without a name",
            |it| it.export = it.export.replacen("filename", "other", 1),
            "the export has a file without a name".into(),
        ),
        (
            "a count that is not one",
            |it| it.change("\"covered\": 5", "\"covered\": -5"),
            format!("{ROOT}/{DECODE}: `lines` is not a part of a count"),
        ),
        (
            "more covered than there is",
            |it| it.change("\"covered\": 5", "\"covered\": 7"),
            format!("{ROOT}/{DECODE}: `lines` is not a part of a count"),
        ),
    ]
}

/// Changes to the files that the export names.
fn file_cases() -> [Case; 9] {
    [
        (
            "a path with a parent part",
            |it| it.add("crates/ironafs-xdr/src/../../outside.rs", 1, 1),
            format!(
                "\"{ROOT}/crates/ironafs-xdr/src/../../outside.rs\" is not a plain absolute path"
            ),
        ),
        (
            "a second spelling of a file",
            |it| it.add("crates/ironafs-xdr/src/./decode.rs", 1, 1),
            format!("\"{ROOT}/crates/ironafs-xdr/src/./decode.rs\" is not a plain absolute path"),
        ),
        (
            "a file twice",
            |it| it.add(DECODE, 1, 1),
            format!("{DECODE} is in the export twice"),
        ),
        (
            "a test file",
            |it| it.add("crates/ironafs-xdr/src/decode/tests.rs", 1, 1),
            "test file crates/ironafs-xdr/src/decode/tests.rs is counted as covered code".into(),
        ),
        (
            "an excluded file",
            |it| it.add(VECTORS, 1, 1),
            format!("excluded file {VECTORS} is in the export"),
        ),
        (
            "a file of no crate",
            |it| it.add("shared/lib.rs", 1, 1),
            "shared/lib.rs belongs to no workspace crate".into(),
        ),
        (
            "counts whose sum is out of range",
            |it| it.add("crates/xtask/src/args.rs", 0, u64::MAX),
            "crates/xtask/src/lib.rs: a sum of its crate is out of range".into(),
        ),
        (
            "an export that lacks a crate",
            |it| {
                it.change(
                    "crates/ironafs-client/src/lib.rs",
                    "crates/xtask/src/args.rs",
                );
            },
            "crate `ironafs-client` has no hand-written line in the export".into(),
        ),
        (
            "a crate whose only lines are generated",
            |it| {
                it.generate();
                it.change(
                    "\"count\": 4, \"covered\": 1",
                    "\"count\": 0, \"covered\": 0",
                );
            },
            "crate `ironafs-xdr` has no hand-written line in the export".into(),
        ),
    ]
}

/// Runs every case on the planted workspace.
///
/// # Errors
///
/// Returns the first case that did not end as planted, or why the planted
/// workspace could not be made.
pub(super) fn run(target_dir: &Path, output: &mut impl Write) -> Result<(), Error> {
    fixture::with_fresh_dir(target_dir, CHECK, |dir| {
        let workspace = workspace(dir)?;
        let mut say = |line: String| {
            writeln!(output, "{line}").map_err(Error::io("report coverage self-test"))
        };
        say("passed: the repository's crates and exclusion list".to_owned())?;
        Planted::clean().report(&workspace)?;
        say("passed: the clean export".to_owned())?;
        let cases = cases();
        for &(name, plant, ref expected) in &cases {
            let mut planted = Planted::clean();
            plant(&mut planted);
            let mut found = refusal(planted.report(&workspace).map(drop))?;
            // A sum is out of range once for each measure.
            found.dedup();
            if found != [expected.as_str()] {
                return Err(Error::self_test(CHECK, name, found));
            }
            say(format!("caught: {name}: {expected}"))?;
        }
        let outside = refusal(super::check_job(None))?;
        if outside.is_empty() {
            return Err(Error::self_test(CHECK, "a run outside the job", outside));
        }
        say(format!("caught: a run without {JOB_VARIABLE}"))?;
        say(format!(
            "{CHECK} --self-test: {} planted cases failed as planted",
            cases.len() + 1
        ))
    })
}

/// The violations a planted case gave, none if it passed.
fn refusal(result: Result<(), Error>) -> Result<Vec<String>, Error> {
    match result {
        Ok(()) => Ok(Vec::new()),
        Err(Error::Rules {
            check: CHECK,
            violations,
        }) => Ok(violations),
        Err(error) => Err(error),
    }
}
