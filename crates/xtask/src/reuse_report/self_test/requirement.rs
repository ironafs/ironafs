// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pull requests with known verdicts and reports with one fault each.

use std::collections::BTreeSet;
use std::path::Path;

use super::{Error, Fixture, LIB, SKIP, commit, commit_with_parents, fixture, report, write_file};
use crate::reuse_report::{diff, require, tree};

const RECORD: &str = "docs/reviews/pass.md";
const OTHER: &str = "docs/reviews/other.md";
const FIRST: &str = "crates/alpha/src/lib.rs:1 - same\tfn\t0..12";
const SECOND: &str = "crates/alpha/src/lib.rs:1 - same\tfn\t13..25";
const STRANGER: &str = "crates/alpha/src/lib.rs:1 - other\tfn\t13..25";
const PAIR: &str = "fn same() {} fn same() {}\n";
const UPSTREAM: &str = "fn upstream() {}\n";

const TESTS: &str = "crates/alpha/tests/scores.rs";
const ORIGINALS: &str = "fn below() -> i32 { 1+2+3+4+5+6-7-8-9-10-11-12- -13 }
fn equal() -> i32 { 1+2+3+4+5+6-7-8-9-10-11-12- -13 }
fn above() -> i32 { 1+2+3+4+5+6-7-8-9-10-11-12- -13 }
const GIB2: u64 = 1 << 31;
impl Read for A { fn get(&self) -> u8 { 1 } }
impl Read for B { fn get(&self) -> u8 { 1 } }
";
/// The first eleven tokens give seven shared windows. The shorter bodies
/// have 21, 22 and 20 distinct windows respectively, with no inline match.
const SCORES: &str = "fn equal() -> i32 { 1+2+3+4+5+6+17+18+19+20+21+22+23 }
fn below() -> i32 { 1+2+3+4+5+6+27+28+29+30+31+32+ -33 }
struct Fresh;
fn above() -> i32 { 1+2+3+4+5+6+37+38+39+40+41+ -42 }
#[cfg(test)] const GIB2: u64 = 1 << 31; #[cfg(not(test))] const GIB2: u64 = 0;
impl Read for C { fn get(&self) -> u8 { 1 } }
";

/// Cases that share one chain of planted commits. Each group starts from a
/// repository of its own, so it can run alone or beside the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Group {
    /// Ranges that need no verdict beside ranges that do.
    Ranges,
    /// An edit on the line of an unchanged function.
    Edits,
    /// Reports with one fault each.
    Reports,
    /// Records with one fault in the section or its `Commit:` line.
    Sections,
    /// Records with one fault in the verdicts.
    Verdicts,
    /// Records before and after further commits, and split in two.
    Commits,
    /// `[new]` on each side of the threshold.
    Scores,
    /// Each other label at the threshold.
    Labels,
}

/// The groups that the self-test runs.
pub(super) const GROUPS: [Group; 8] = [
    Group::Ranges,
    Group::Edits,
    Group::Reports,
    Group::Sections,
    Group::Verdicts,
    Group::Commits,
    Group::Scores,
    Group::Labels,
];

/// The planted definitions around the threshold, and their verdicts in two
/// records.
struct Scored {
    base: String,
    code: String,
    early: String,
    late: String,
}

fn heading(code: &str) -> String {
    format!("## Consistency pass\nCommit: {code}\n")
}

/// The heading of a complete record on `code` and its verdict on each
/// function of [`PAIR`].
fn record_parts(code: &str) -> (String, String, String) {
    (
        heading(code),
        format!("- [new] {FIRST} | compared the other same\n"),
        format!("- [extends] {SECOND} | shares the first case\n"),
    )
}

struct Cases<'a> {
    root: &'a Path,
    scratch: &'a Path,
    failures: &'a mut Vec<String>,
    checked: BTreeSet<String>,
}

impl Cases<'_> {
    fn change(&self, parent: &str, path: &str, text: &str) -> Result<String, Error> {
        write_file(&self.root.join(path), text)?;
        commit(self.root, Some(parent))
    }

    fn check(&mut self, case: &str, base: &str, head: &str, expected: Result<&str, &str>) {
        self.checked.insert(case.to_owned());
        let actual = require::check(self.root, self.scratch, base, head);
        match (&actual, expected) {
            (Ok(message), Ok(want)) if message.ends_with(&format!("{want}\n")) => {}
            (Err(error), Err(want))
                if error.exit_code() == 1 && error.to_string().contains(want) => {}
            _ => self
                .failures
                .push(format!("{case}: expected {expected:?}, got {actual:?}")),
        }
    }

    fn check_reports(
        &mut self,
        base: &str,
        head: &str,
        reports: &[(&str, &str, &str)],
    ) -> Result<(), Error> {
        let inputs = tree::load(self.root, self.scratch, base, Some(head))?;
        let paths = diff::paths(self.root, base, head)?;
        let mut report = inputs.render(base, head)?;
        for &(name, input, diagnostic) in reports {
            self.checked.insert(name.to_owned());
            input.clone_into(&mut report.text);
            match require::complete(&inputs, &paths, base, head, &report) {
                Err(e) if e.exit_code() == 1 && e.to_string().contains(diagnostic) => {}
                Err(e) => self
                    .failures
                    .push(format!("{name}: expected {diagnostic}, got {e}")),
                Ok(_) => self
                    .failures
                    .push(format!("{name}: expected {diagnostic}, passed")),
            }
        }
        Ok(())
    }

    fn reports(&mut self, base: &str) -> Result<(), Error> {
        let head = &self.change(base, LIB, PAIR)?;
        let text = &report(self.root, self.scratch, base, Some(head))?;
        let (kept, _) = text
            .split_once(&format!("added\t{SECOND}\t"))
            .ok_or(Error::UnexpectedOutput("second planted function"))?;
        if !kept.contains(&format!("added\t{FIRST}\t")) {
            return Err(Error::UnexpectedOutput("first planted function"));
        }
        let top = format!("  40\t{SECOND}\n");
        let other = format!("  40\t{FIRST}\n");
        let detached = text
            .replacen(&top, "", 1)
            .replacen("added\t", &format!("{top}added\t"), 1);
        let swapped = text
            .replace(&top, "@")
            .replace(&other, &top)
            .replace('@', &other);
        let mismatch = format!("top candidate mismatch for {FIRST}");
        let missing = format!("missing head site {SECOND}");
        let substituted = text.replace(&format!("added\t{SECOND}"), &format!("added\t{STRANGER}"));
        let wrong = report(self.root, self.scratch, base, Some(base))?;
        self.check_reports(
            base,
            head,
            &[
                (
                    "detached top",
                    &detached,
                    "invalid report row 1 after legend",
                ),
                ("dropped top", &text.replace(&top, ""), &mismatch),
                ("swapped tops", &swapped, &mismatch),
                (
                    "malformed score",
                    &text.replace("  40\t", "  bad\t"),
                    "invalid report row 2",
                ),
                ("omitted site", kept, missing.as_str()),
                ("same-count substitution", &substituted, &missing),
                ("wrong range", &wrong, "expected report range"),
                (
                    "malformed row",
                    &format!("{text}junk\n"),
                    "invalid report row",
                ),
                (
                    "excluded path",
                    &format!("{text}manual\tLICENSE\n"),
                    "unexpected report path LICENSE",
                ),
            ],
        )
    }

    /// Commits definitions on each side of the threshold, and gives a
    /// complete set of verdicts split between two records.
    fn scored(&self, parent: &str) -> Result<Scored, Error> {
        write_file(&self.root.join(LIB), ORIGINALS)?;
        // Both records exist at the base, so the verdicts modify them.
        for path in [RECORD, OTHER] {
            write_file(&self.root.join(path), "Earlier notes.\n")?;
        }
        let base = self.change(parent, TESTS, "fn equal() -> i32 { 0 }\n")?;
        let code = self.change(&base, TESTS, SCORES)?;
        let heading = heading(&code);
        // Reverse the order across records. Only the span distinguishes the
        // two constants, and only the first has an equal initializer.
        let early = format!(
            "{heading}\
             - [departure] {TESTS}:6 impl(Read,for,C) get\tfn\t277..302 | separate receiver\n\
             - [new] {TESTS}:5 - GIB2\tconst\t220..258 | compared the nonzero limit\n\
             - [departure] {TESTS}:5 - GIB2\tconst\t180..219 | separate test binary\n\
             - [extends] {TESTS}:4 - above\tfn\t126..179 | extends the original above\n\
             - [new] {TESTS}:3 - Fresh\tstruct\t112..125 | compared the library types\n"
        );
        let late = format!(
            "{heading}\
             - [new] {TESTS}:2 - below\tfn\t55..111 | compared the original below\n\
             - [extends] {TESTS}:1 - equal\tfn\t0..54 | extends the original equal\n"
        );
        Ok(Scored {
            base,
            code,
            early,
            late,
        })
    }

    fn scores(&mut self, parent: &str) -> Result<(), Error> {
        let Scored {
            base,
            code,
            early,
            late,
        } = self.scored(parent)?;
        let text = report(self.root, self.scratch, &base, Some(&code))?;
        self.tops(&text);
        let lowered = text.replace("  100\t", "  99\t");
        self.check_reports(
            &base,
            &code,
            &[(
                "lowered score",
                &lowered,
                &format!("top candidate mismatch for {TESTS}:1 - equal\tfn\t0..54"),
            )],
        )?;
        write_file(&self.root.join(OTHER), &early)?;
        let pass = self.change(&code, RECORD, &late)?;
        self.check("below threshold", &base, &pass, Ok("7 verdicts"));
        for (case, site, score, candidate) in [
            (
                "at threshold",
                "1 - equal\tfn\t0..54",
                100,
                "2 - equal\tfn\t54..107",
            ),
            (
                "above threshold",
                "4 - above\tfn\t126..179",
                101,
                "3 - above\tfn\t108..161",
            ),
            (
                "test constant",
                "5 - GIB2\tconst\t180..219",
                100,
                "4 - GIB2\tconst\t162..188",
            ),
            (
                "sibling methods",
                "6 impl(Read,for,C) get\tfn\t277..302",
                140,
                "5 impl(Read,for,A) get\tfn\t207..232",
            ),
        ] {
            let id = format!("{TESTS}:{site}");
            let (path, contents) = if late.contains(&id) {
                (RECORD, &late)
            } else {
                (OTHER, &early)
            };
            let original = contents
                .lines()
                .find(|line| line.contains(&id))
                .ok_or(Error::UnexpectedOutput("planted verdict"))?;
            let refused =
                contents.replace(original, &format!("- [new] {id} | compared the library"));
            let head = self.change(&code, path, &refused)?;
            let diagnostic = format!(
                "{path}: [new] for {id}: top candidate {LIB}:{candidate} scores {score} (threshold 100); use [reuses], [extends], [departure] or [finding]"
            );
            self.check(case, &base, &head, Err(&diagnostic));
            write_file(&self.root.join(path), contents)?;
        }
        Ok(())
    }

    fn labels(&mut self, parent: &str) -> Result<(), Error> {
        let Scored {
            base,
            code,
            early,
            late,
        } = self.scored(parent)?;
        write_file(&self.root.join(OTHER), &early)?;
        for (label, reason) in [
            ("reuses", "calls the original equal"),
            ("extends", "extends the original equal"),
            ("departure", "separate test binary"),
            ("finding", "reuse the original equal"),
        ] {
            let contents = late
                .replace("[extends]", &format!("[{label}]"))
                .replace("extends the original equal", reason);
            let head = self.change(&code, RECORD, &contents)?;
            self.check(label, &base, &head, Ok("7 verdicts"));
        }
        Ok(())
    }

    fn tops(&mut self, text: &str) {
        for (status, site, top) in [
            (
                "changed",
                "1 - equal\tfn\t0..54",
                "  100\tcrates/alpha/src/lib.rs:2 - equal\tfn\t54..107",
            ),
            (
                "added",
                "2 - below\tfn\t55..111",
                "  99\tcrates/alpha/src/lib.rs:1 - below\tfn\t0..53",
            ),
            ("added", "3 - Fresh\tstruct\t112..125", ""),
            (
                "added",
                "4 - above\tfn\t126..179",
                "  101\tcrates/alpha/src/lib.rs:3 - above\tfn\t108..161",
            ),
            (
                "added",
                "5 - GIB2\tconst\t180..219",
                "  100\tcrates/alpha/src/lib.rs:4 - GIB2\tconst\t162..188",
            ),
            (
                "added",
                "5 - GIB2\tconst\t220..258",
                "  40\tcrates/alpha/src/lib.rs:4 - GIB2\tconst\t162..188",
            ),
            (
                "added",
                "6 impl(Read,for,C) get\tfn\t277..302",
                "  140\tcrates/alpha/src/lib.rs:5 impl(Read,for,A) get\tfn\t207..232",
            ),
        ] {
            let prefix = format!("{status}\t{TESTS}:{site}\t");
            let mut lines = text.lines();
            let found = lines.any(|line| line.starts_with(&prefix));
            let actual = lines
                .next()
                .filter(|line| line.starts_with("  "))
                .unwrap_or_default();
            if !found || actual != top {
                self.failures
                    .push(format!("{prefix}: expected top {top:?}, got {actual:?}"));
            }
        }
    }

    /// Commits each record on `code`, where the check must refuse it.
    fn refuse(
        &mut self,
        base: &str,
        code: &str,
        records: &[(&str, String, &str)],
    ) -> Result<(), Error> {
        for &(case, ref contents, reason) in records {
            let head = self.change(code, RECORD, contents)?;
            self.check(case, base, &head, Err(reason));
        }
        Ok(())
    }

    fn sections(&mut self, base: &str) -> Result<(), Error> {
        let main = self.change(base, LIB, UPSTREAM)?;
        let code = self.change(base, LIB, PAIR)?;
        let (heading, first, second) = record_parts(&code);
        let full = format!("{heading}{first}{second}");
        let missing = format!("missing verdict for {SECOND}");
        let short = code
            .get(..8)
            .ok_or(Error::UnexpectedOutput("fixture commit"))?;
        let records = [
            (
                "no section",
                "## Consistency pass backfill\n".to_owned(),
                "missing Consistency pass section",
            ),
            (
                "abbreviated commit",
                full.replace(&code, short),
                "40 lowercase hex",
            ),
            (
                "duplicate commit",
                format!("{full}Commit: {code}\n"),
                "duplicate Commit:",
            ),
            (
                "fenced example",
                format!("~~~md\n{full}~~~\n"),
                "missing Consistency pass section",
            ),
            (
                "section boundary",
                format!("{heading}{first}## Findings\n- [extends] {SECOND} | too late\n"),
                &missing,
            ),
            (
                "unrelated commit",
                full.replace(&code, &main),
                "not an ancestor",
            ),
        ];
        self.refuse(base, &code, &records)
    }

    fn verdicts(&mut self, base: &str) -> Result<(), Error> {
        let code = self.change(base, LIB, PAIR)?;
        let (heading, first, second) = record_parts(&code);
        let full = format!("{heading}{first}{second}");
        let text = report(self.root, self.scratch, base, Some(&code))?;
        let raw = text
            .lines()
            .find(|line| line.starts_with("added\t"))
            .ok_or(Error::UnexpectedOutput("added row"))?;
        let missing = format!("missing verdict for {SECOND}");
        let records = [
            (
                "raw report rows",
                format!("{heading}{raw}"),
                "report row without a verdict",
            ),
            (
                "whole pasted report",
                format!("{heading}{text}"),
                &format!("missing verdict for {FIRST}"),
            ),
            (
                "same name and line",
                format!("{heading}{first}"),
                missing.as_str(),
            ),
            (
                "unknown site",
                full.replace(SECOND, STRANGER),
                "unexpected verdict for",
            ),
            (
                "duplicate verdict",
                format!("{full}- [new] {FIRST} | again\n"),
                "duplicate verdict for",
            ),
            (
                "unknown label",
                full.replace("[new]", "[reuse]"),
                "invalid verdict label",
            ),
            (
                "empty explanation",
                full.replace("shares the first case", " "),
                "missing verdict text",
            ),
        ];
        self.refuse(base, &code, &records)
    }

    fn commits(&mut self, base: &str) -> Result<(), Error> {
        let main = &self.change(base, LIB, UPSTREAM)?;
        let code = &self.change(base, LIB, PAIR)?;
        let (heading, a, b) = record_parts(code);
        let full = format!("{heading}{a}{b}");
        let saved = self.change(code, RECORD, &full)?;
        write_file(&self.root.join(RECORD), "dirty\n")?;
        let success = format!("{base}..{saved}: 2 verdicts");
        self.check("complete section from head", base, &saved, Ok(&success));
        self.check("advanced base", main, &saved, Ok(&success));
        let merged = commit_with_parents(self.root, [code.as_str(), main])?;
        let stale_base = self.change(&merged, RECORD, &full)?;
        self.check(
            "changed merge base",
            main,
            &stale_base,
            Err("stale merge base"),
        );
        let later = self.change(&saved, RECORD, &format!("{full}\nMore notes.\n"))?;
        self.check("ancestor then record edits", base, &later, Ok("2 verdicts"));
        let backfill = self.change(
            code,
            RECORD,
            &format!("{full}## Consistency pass backfill\nCommit: bad\n{a}"),
        )?;
        self.check("ignore backfill", base, &backfill, Ok("2 verdicts"));
        write_file(&self.root.join(RECORD), &full)?;
        let stale = self.change(&saved, LIB, "fn same() { run(); } fn same() {}\n")?;
        self.check("stale code", base, &stale, Err("stale commit"));
        write_file(&self.root.join(LIB), PAIR)?;
        let config = self.change(&saved, "tool.toml", "enabled = true\n")?;
        self.check("stale configuration", base, &config, Err("stale commit"));
        std::fs::remove_file(self.root.join("tool.toml"))
            .map_err(Error::io("remove fixture configuration"))?;
        write_file(&self.root.join(RECORD), &format!("{heading}{a}"))?;
        let split = self.change(code, OTHER, &format!("#{heading}{b}"))?;
        self.check("two records", base, &split, Ok("2 verdicts"));
        let stale = self.change(
            code,
            OTHER,
            &format!("### Consistency pass\nCommit: {base}\n{b}"),
        )?;
        self.check("second record stale", base, &stale, Err("stale commit"));
        Ok(())
    }

    fn ranges(&mut self, base: &str) -> Result<(), Error> {
        let code = self.change(base, LIB, PAIR)?;
        self.check(
            "no record",
            base,
            &code,
            Err("no added or modified docs/reviews/*.md"),
        );
        let removed = self.change(&code, LIB, "")?;
        self.check("only removals", &code, &removed, Ok("no verdicts required"));
        let prose = self.change(&removed, "notes.md", "text\n")?;
        self.check(
            "no scoped path",
            &removed,
            &prose,
            Ok("no verdicts required"),
        );
        for path in SKIP {
            write_file(&self.root.join(path), "excluded\n")?;
        }
        let excluded = commit(self.root, Some(&prose))?;
        self.check(
            "only excluded paths",
            &prose,
            &excluded,
            Ok("no verdicts required"),
        );
        let manual = self.change(&excluded, "tool.toml", "test = true\n")?;
        self.check(
            "only manual",
            &excluded,
            &manual,
            Ok("no verdicts required"),
        );
        let empty =
            report(self.root, self.scratch, &prose, Some(&excluded))?.replace(&excluded, &manual);
        self.check_reports(
            &prose,
            &manual,
            &[(
                "missing manual path",
                &empty,
                "missing report path tool.toml",
            )],
        )?;
        let fuzz = self.change(&manual, "fuzz/target.rs", "const LIMIT: u8 = 3;\n")?;
        self.check(
            "fuzz constant",
            &manual,
            &fuzz,
            Err("no added or modified docs/reviews/*.md"),
        );
        Ok(())
    }

    fn edits(&mut self, base: &str) -> Result<(), Error> {
        let old = self.change(base, LIB, "fn same() {a()} fn kept() {}\n")?;
        let new = self.change(&old, LIB, "fn same() {bb()} fn kept() {}\n")?;
        let mixed = report(self.root, self.scratch, &old, Some(&new))?;
        self.check_reports(
            &old,
            &new,
            &[(
                "substituted origin",
                &mixed.replace("\tfn\t0..15\n", "\tfn\t0..14\n"),
                "missing base site crates/alpha/src/lib.rs:1 - same\tfn\t0..15",
            )],
        )?;
        for fragment in [
            "from=crates/alpha/src/lib.rs:1 - same\tfn\t0..15",
            "context\tcrates/alpha/src/lib.rs:1 - kept\tfn\t17..29",
        ] {
            if !mixed.contains(fragment) {
                self.failures.push(format!("mixed edit missing {fragment}"));
            }
        }
        let verified = self.change(
            &new,
            RECORD,
            &format!(
                "{}- [reuses] {LIB}:1 - same\tfn\t0..16 | calls bb\n",
                heading(&new)
            ),
        )?;
        self.check(
            "edit beside unchanged item",
            &old,
            &verified,
            Ok("1 verdict"),
        );
        Ok(())
    }
}

/// Runs one group in `dir` and names the cases that it checked.
pub(super) fn run(
    group: Group,
    dir: &Path,
    failures: &mut Vec<String>,
) -> Result<BTreeSet<String>, Error> {
    let mut fixture = Fixture::default();
    fixture.add_crate("alpha", &[]);
    let manifest = fixture.write(dir)?;
    let root = manifest
        .parent()
        .ok_or(Error::UnexpectedOutput("fixture root"))?;
    fixture::git(root, &["init", "-q", "--object-format=sha1"])?;
    let mut cases = Cases {
        root,
        scratch: &dir.join("snapshots"),
        failures,
        checked: BTreeSet::new(),
    };
    let base = commit(root, None)?;
    match group {
        Group::Ranges => cases.ranges(&base),
        Group::Edits => cases.edits(&base),
        Group::Reports => cases.reports(&base),
        Group::Sections => cases.sections(&base),
        Group::Verdicts => cases.verdicts(&base),
        Group::Commits => cases.commits(&base),
        Group::Scores => cases.scores(&base),
        Group::Labels => cases.labels(&base),
    }?;
    Ok(cases.checked)
}
