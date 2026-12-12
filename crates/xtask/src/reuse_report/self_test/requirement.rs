// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pull requests with known verdicts and reports with one fault each.

use std::path::Path;

use super::{Error, Fixture, LIB, SKIP, commit, commit_with_parents, fixture, report, write_file};
use crate::reuse_report::{diff, require, tree};

const RECORD: &str = "docs/reviews/pass.md";
const OTHER: &str = "docs/reviews/other.md";
const FIRST: &str = "crates/alpha/src/lib.rs:1 - same\tfn\t0..12";
const SECOND: &str = "crates/alpha/src/lib.rs:1 - same\tfn\t13..25";
const STRANGER: &str = "crates/alpha/src/lib.rs:1 - other\tfn\t13..25";
const PAIR: &str = "fn same() {} fn same() {}\n";

struct Cases<'a> {
    root: &'a Path,
    scratch: &'a Path,
    failures: &'a mut Vec<String>,
}

impl Cases<'_> {
    fn change(&self, parent: &str, path: &str, text: &str) -> Result<String, Error> {
        write_file(&self.root.join(path), text)?;
        commit(self.root, Some(parent))
    }

    fn check(&mut self, case: &str, base: &str, head: &str, expected: Result<&str, &str>) {
        let actual = require::check(self.root, self.scratch, base, head);
        match (&actual, expected) {
            (Ok(message), Ok(want)) if message.ends_with(&format!("{want}\n")) => {}
            (Err(error), Err(want))
                if error.exit_code() != 0 && error.to_string().contains(want) => {}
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
        for &(name, input, diagnostic) in reports {
            match require::complete(&inputs, &paths, base, head, input) {
                Err(e) if e.exit_code() != 0 && e.to_string().contains(diagnostic) => {}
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

    fn doctored(&mut self, base: &str, head: &str, text: &str) -> Result<(), Error> {
        let (kept, _) = text
            .split_once(&format!("added\t{SECOND}\t"))
            .ok_or(Error::UnexpectedOutput("second planted function"))?;
        if !kept.contains(&format!("added\t{FIRST}\t")) {
            return Err(Error::UnexpectedOutput("first planted function"));
        }
        let missing = format!("missing head site {SECOND}");
        let substituted = text.replace(&format!("added\t{SECOND}"), &format!("added\t{STRANGER}"));
        let wrong = report(self.root, self.scratch, base, Some(base))?;
        self.check_reports(
            base,
            head,
            &[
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

    fn refusals(
        &mut self,
        base: &str,
        code: &str,
        main: &str,
        heading: &str,
        a: &str,
        full: &str,
    ) -> Result<(), Error> {
        let first = format!("{heading}{a}");
        let text = report(self.root, self.scratch, base, Some(code))?;
        self.doctored(base, code, &text)?;
        let raw = text
            .lines()
            .find(|line| line.starts_with("added\t"))
            .ok_or(Error::UnexpectedOutput("added row"))?;
        let missing = format!("missing verdict for {SECOND}");
        let short = code
            .get(..8)
            .ok_or(Error::UnexpectedOutput("fixture commit"))?;
        for (case, contents, reason) in [
            (
                "no section",
                "## Consistency pass backfill\n".to_owned(),
                "missing Consistency pass section",
            ),
            (
                "abbreviated commit",
                full.replace(code, short),
                "40 lowercase hex",
            ),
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
            ("same name and line", first.clone(), missing.as_str()),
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
                "duplicate commit",
                format!("{full}Commit: {code}\n"),
                "duplicate Commit:",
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
            (
                "fenced example",
                format!("~~~md\n{full}~~~\n"),
                "missing Consistency pass section",
            ),
            (
                "section boundary",
                format!("{first}## Findings\n- [extends] {SECOND} | too late\n"),
                &missing,
            ),
            (
                "unrelated commit",
                full.replace(code, main),
                "not an ancestor",
            ),
        ] {
            let head = self.change(code, RECORD, &contents)?;
            self.check(case, base, &head, Err(reason));
        }
        Ok(())
    }

    fn records(&mut self, base: &str, code: &str, main: &str) -> Result<(), Error> {
        let heading = format!("## Consistency pass\nCommit: {code}\n");
        let a = format!("- [new] {FIRST} | compared the other same\n");
        let b = format!("- [extends] {SECOND} | shares the first case\n");
        let full = format!("{heading}{a}{b}");
        self.refusals(base, code, main, &heading, &a, &full)?;

        let saved = self.change(code, RECORD, &full)?;
        write_file(&self.root.join(RECORD), "dirty\n")?;
        let success = format!("{base}..{saved}: 2 verdicts");
        self.check("complete section from head", base, &saved, Ok(&success));
        self.check("advanced base", main, &saved, Ok(&success));
        let merged = commit_with_parents(self.root, [code, main])?;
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
}

pub(super) fn run(dir: &Path, failures: &mut Vec<String>) -> Result<(), Error> {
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
    };
    let base = commit(root, None)?;
    let main = cases.change(&base, LIB, "fn upstream() {}\n")?;
    let code = cases.change(&base, LIB, PAIR)?;
    cases.check(
        "no record",
        &base,
        &code,
        Err("no added or modified docs/reviews/*.md"),
    );
    let removed = cases.change(&code, LIB, "")?;
    cases.check("only removals", &code, &removed, Ok("no verdicts required"));
    let prose = cases.change(&removed, "notes.md", "text\n")?;
    cases.check(
        "no scoped path",
        &removed,
        &prose,
        Ok("no verdicts required"),
    );
    for path in SKIP {
        write_file(&root.join(path), "excluded\n")?;
    }
    let excluded = commit(root, Some(&prose))?;
    cases.check(
        "only excluded paths",
        &prose,
        &excluded,
        Ok("no verdicts required"),
    );
    let manual = cases.change(&excluded, "tool.toml", "test = true\n")?;
    cases.check(
        "only manual",
        &excluded,
        &manual,
        Ok("no verdicts required"),
    );
    let empty = report(root, cases.scratch, &prose, Some(&excluded))?.replace(&excluded, &manual);
    cases.check_reports(
        &prose,
        &manual,
        &[(
            "missing manual path",
            &empty,
            "missing report path tool.toml",
        )],
    )?;
    let fuzz = cases.change(&manual, "fuzz/target.rs", "const LIMIT: u8 = 3;\n")?;
    cases.check(
        "fuzz constant",
        &manual,
        &fuzz,
        Err("no added or modified docs/reviews/*.md"),
    );
    for path in SKIP
        .iter()
        .copied()
        .chain(["tool.toml", "fuzz/target.rs", "notes.md"])
    {
        std::fs::remove_file(root.join(path)).map_err(Error::io("remove fixture file"))?;
    }
    let old = cases.change(&base, LIB, "fn same() {a()} fn kept() {}\n")?;
    let new = cases.change(&old, LIB, "fn same() {bb()} fn kept() {}\n")?;
    let mixed = report(root, cases.scratch, &old, Some(&new))?;
    cases.check_reports(
        &old,
        &new,
        &[(
            "substituted origin",
            &mixed.replace("0..15", "0..14"),
            "missing base site crates/alpha/src/lib.rs:1 - same\tfn\t0..15",
        )],
    )?;
    for fragment in [
        "from=crates/alpha/src/lib.rs:1 - same\tfn\t0..15",
        "context\tcrates/alpha/src/lib.rs:1 - kept\tfn\t17..29",
    ] {
        if !mixed.contains(fragment) {
            cases
                .failures
                .push(format!("mixed edit missing {fragment}"));
        }
    }
    let verified = cases.change(
        &new,
        RECORD,
        &format!(
            "## Consistency pass\nCommit: {new}\n- [reuses] {LIB}:1 - same\tfn\t0..16 | calls bb\n"
        ),
    )?;
    cases.check(
        "edit beside unchanged item",
        &old,
        &verified,
        Ok("1 verdict"),
    );
    write_file(&root.join(LIB), PAIR)?;
    cases.records(&base, &code, &main)
}
