// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rule 10 on a planted index, including the file set and each refusal.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use super::{CHECK, scan};
use crate::fixture::{git, write_file};
use crate::fuzz::git_digest;
use crate::{Error, refusals};

const TEST: &str = "crates/sample/src/tests.rs";
const FUZZ: &str = "fuzz/fuzz_targets/sample.rs";
pub(super) const HEADER: &str = concat!(
    "// SPDX-",
    "FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>\n",
    "// SPDX-",
    "License-Identifier: GPL-3.0-or-later\n\n",
);
const NOTE: &str = "// Keep whole: One table defines all the cases.\n";

/// Write a fixed number of newline bytes independently of the check's counter.
fn source(opening: &str, lines: usize) -> String {
    let mut text = format!("{HEADER}{opening}");
    for _ in text.lines().count()..lines {
        text.push('\n');
    }
    text
}

/// Case name, source, expected newline count and exact refusal, if any.
type NoteCase = (&'static str, String, usize, Option<&'static str>);

fn note_cases() -> [NoteCase; 8] {
    let missing = "crates/sample/src/tests.rs: 3001 lines, missing opening // Keep whole: <reason>";
    [
        (
            "3001 lines without a note",
            source("", 3001),
            3001,
            Some(missing),
        ),
        ("3001 lines with a note", source(NOTE, 3001), 3001, None),
        (
            "unterminated last line",
            source("", 3000) + "fn last() {}",
            3000,
            None,
        ),
        (
            "stale note at 3000 lines",
            source(NOTE, 3000),
            3000,
            Some("crates/sample/src/tests.rs: 3000 lines, stale // Keep whole: note"),
        ),
        (
            "stale note in a short file",
            source(NOTE, 4),
            4,
            Some("crates/sample/src/tests.rs: 4 lines, stale // Keep whole: note"),
        ),
        (
            "marker without a reason",
            source("// Keep whole:  \t\n//! Module docs.\n", 3001),
            3001,
            Some("crates/sample/src/tests.rs: // Keep whole: needs a reason on the same line"),
        ),
        (
            "note below code",
            source(&format!("fn first() {{}}\n{NOTE}"), 3001),
            3001,
            Some(missing),
        ),
        (
            "marker in a string",
            source(&format!("const S: &str = r\"\n{NOTE}\";\n"), 3001),
            3001,
            Some(missing),
        ),
    ]
}

/// Exercise the same scan as a plain run. Each comparison includes every
/// scanned path and its count, even when a rule fails.
///
/// # Errors
///
/// Returns a fixture error or the cases whose results differed.
pub(super) fn run(dir: &Path, output: &mut impl Write) -> Result<(), Error> {
    let root = dir.join("repository");
    let scratch = dir.join("scratch");
    write_file(&root.join("other.txt"), &source("", 3001))?;
    git(&root, &["init", "-q"])?;
    git(&root, &["add", "-f", "--", "other.txt"])?;
    let mut failures = Vec::new();
    // A case that verifies nothing ends with its reasons, not violations.
    let mut probe =
        |case: &str, expected: &[(&str, usize)], violation: Option<&str>, verifies: bool| {
            let mut files = BTreeMap::new();
            let (verified, found) = match scan(&root, &scratch, &mut files) {
                Err(Error::Unverified {
                    check: CHECK,
                    reasons,
                }) => (false, reasons),
                result => (true, refusals(CHECK, result)?),
            };
            let wanted: BTreeMap<_, _> = expected.iter().map(|&(p, n)| (p.to_owned(), n)).collect();
            let reasons: Vec<_> = violation.into_iter().collect();
            if files != wanted || found != reasons || verified != verifies {
                failures.push(format!(
                    "{case}: expected {wanted:?} and {reasons:?} (verified: {verifies}), found \
                 {files:?} and {found:?} (verified: {verified})"
                ));
            } else {
                match violation {
                    Some(reason) => writeln!(output, "caught: {case}: {reason}"),
                    None => writeln!(output, "passed: {case}"),
                }
                .map_err(Error::io("report check-length self-test"))?;
            }
            Ok(())
        };
    probe(
        "no tracked Rust files",
        &[],
        Some("no Rust files in the git index"),
        false,
    )?;

    let test = root.join(TEST);
    for (case, text, lines, violation) in note_cases() {
        write_file(&test, &text)?;
        git(&root, &["add", "-f", "--", TEST])?;
        probe(case, &[(TEST, lines)], violation, true)?;
    }

    write_file(&test, "fn a() {}\n")?;
    git(&root, &["add", "-f", "--", TEST])?;
    write_file(&root.join(FUZZ), &source("", 3001))?;
    probe("untracked violation ignored", &[(TEST, 1)], None, true)?;
    git(&root, &["add", "-f", "--", FUZZ])?;
    probe(
        "staged fuzz file",
        &[(TEST, 1), (FUZZ, 3001)],
        Some("fuzz/fuzz_targets/sample.rs: 3001 lines, missing opening // Keep whole: <reason>"),
        true,
    )?;

    // Git's stat cache cannot prove byte equality.
    write_file(&root.join(FUZZ), "fn b() {}\n")?;
    git(&root, &["add", "--", FUZZ])?;
    git(&root, &["update-index", "--assume-unchanged", TEST])?;
    write_file(&test, "fn c() {}\n")?;
    probe(
        "working copy differs",
        &[(TEST, 1), (FUZZ, 1)],
        Some("crates/sample/src/tests.rs: working copy differs from staged blob"),
        true,
    )?;

    // Hash the working bytes without storing them. The index names a
    // missing object even though the working file is present and valid.
    let id = git_digest(&root, Path::new(TEST))
        .ok_or_else(|| Error::self_test(CHECK, "hash unstored blob", Vec::new()))?;
    git(&root, &["update-index", "--cacheinfo", "100644", &id, TEST])?;
    probe(
        "unreadable staged blob",
        &[],
        Some("crates/sample/src/tests.rs: cannot read staged blob"),
        false,
    )?;

    if !failures.is_empty() {
        return Err(Error::self_test(CHECK, "planted index", failures));
    }
    writeln!(output, "{CHECK} --self-test: all planted cases matched")
        .map_err(Error::io("report check-length self-test"))
}
