// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Planted git ranges, worktree changes and whole-file regression cases.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;

use crate::Error;
use crate::fixture::{self, Fixture, write_file};
use crate::fuzz::git_in;

use super::{CHECK, Sources, compare, report};

mod requirement;

#[cfg(test)]
mod tests;

const LIB: &str = "crates/alpha/src/lib.rs";
const BASE: &str = r#"fn original() { let sample = begin(); inspect(sample); finish(sample); }
fn convert(input: Packet) -> Result<Header, Fault> { decode(input) }
fn production() { acquire(); validate(); release(); }
fn edit() { label("before"); }
fn wander() { migrate(); }
fn obsolete() {}
fn text() { label("after"); }
fn check_port() { if state.ready() && !state.closed() && state.count() > LIMIT { start(); } }
const TABLE: &[u8] = &[1, 4, 7];
static RATE: u64 = 900;
enum State { Idle, Active }
type Units = (u16, Millis);
fn prefix_only() { measure(); }
fn near() { start(); load(); end(); }
pub union Bits { a: u8, b: u16 }
"#;

const NEW: &str = r"fn duplicate() { let sample = begin(); inspect(sample); finish(sample); }
fn renamed() { let other = begin(); inspect(other); finish(other); }
fn shortened() { let sample = begin(); finish(sample); }
fn build(p: Packet) -> Result<Header, Fault> { Err(Fault::Empty) }
extern fn exposed() { accept(); }
#[inline] fn decorated() { wrap(edit); }
fn prefix_unrelated() { expire(); }
fn dispatch() { prepare(); while state.ready() && !state.closed() && state.count() > LIMIT { consume(); } drain(); }
const VALUES: &[u8] = &[1, 4, 7];
static RATE: u64 = 900;
enum Phase { Idle, Active }
type Duration = (u16, Millis);
fn first() { let report = || send(1); }
fn second() { let report = || send(2); }
fn third() { let report = || send(3); }
fn apart() { start(); reject(); fail(); }
fn wander() { migrate(); }
trait Reader { fn read(&self); }
pub union U { a: u8, b: u16 }
";

const SKIP: &[&str] = &[
    "LICENSE",
    "LICENSES/example.txt",
    "Cargo.lock",
    "fuzz/Cargo.lock",
    "fuzz/seeds/one/raw.rs",
    "fuzz/corpus/two/raw.rs",
    "docs/guide.md",
];
const MANUAL: &[&str] = &[
    ".github/workflows/job.yml",
    ".claude/settings.json",
    "tool.toml",
    "support.sh",
];

/// The expected candidate identities, regardless of unequal scores. The cap
/// case also checks the order of equal scores.
const PAIRS: &[(&str, &[&str])] = &[
    ("duplicate", &["original", "renamed", "shortened"]),
    ("renamed", &["duplicate", "original", "shortened"]),
    ("shortened", &["duplicate", "original", "renamed"]),
    ("build", &["convert"]),
    ("fake", &["production"]),
    ("edit", &["text"]),
    ("exposed", &[]),
    ("decorated", &[]),
    ("prefix_unrelated", &[]),
    ("apart", &[]),
    ("dispatch", &["check_port"]),
    ("VALUES", &["TABLE"]),
    ("RATE", &["RATE"]),
    ("Phase", &["State"]),
    ("Duration", &["Units"]),
    ("U", &["Bits"]),
    ("Twin", &["StandIn"]),
    ("StandIn", &["Twin"]),
    ("first report", &["second report", "third report"]),
    ("second report", &["first report", "third report"]),
    ("third report", &["first report", "second report"]),
];

/// Reads only the published identity and bounds, so a lost or misattached
/// candidate in the rendered report fails the case.
#[derive(Default)]
struct Entries<'a> {
    rows: BTreeMap<&'a str, (&'a str, Vec<&'a str>)>,
    manual: BTreeSet<&'a str>,
}

fn entries(text: &str) -> Entries<'_> {
    let mut found = Entries::default();
    let mut row = None;
    for line in text.lines() {
        let Some((tag, rest)) = line.split_once('\t') else {
            continue;
        };
        let id = rest.split('\t').next().unwrap_or_default();
        if tag.starts_with("  ") {
            if let Some((_, items)) = row.and_then(|key| found.rows.get_mut(key)) {
                items.push(id);
            }
        } else if tag == "manual" {
            found.manual.insert(id);
        } else {
            found.rows.insert(id, (line, Vec::new()));
            row = Some(id);
        }
    }
    found
}

fn expected_sites() -> BTreeMap<&'static str, String> {
    let mut expected = BTreeMap::new();
    for (line, name) in [
        (1, "duplicate"),
        (2, "renamed"),
        (3, "shortened"),
        (4, "build"),
        (5, "exposed"),
        (6, "decorated"),
        (7, "prefix_unrelated"),
        (8, "dispatch"),
        (9, "VALUES"),
        (10, "RATE"),
        (11, "Phase"),
        (12, "Duration"),
        (13, "first"),
        (14, "second"),
        (15, "third"),
        (16, "apart"),
        (17, "wander"),
        (19, "U"),
    ] {
        expected.insert(name, format!("crates/alpha/src/new.rs:{line} - {name}"));
    }
    for (line, owner) in [(13, "first"), (14, "second"), (15, "third")] {
        expected.insert(
            match line {
                13 => "first report",
                14 => "second report",
                _ => "third report",
            },
            format!("crates/alpha/src/new.rs:{line} {owner} report"),
        );
    }
    for (name, site) in [
        ("edit", "crates/alpha/src/lib.rs:4 - edit"),
        ("obsolete", "crates/alpha/src/lib.rs:6 - obsolete"),
        ("read", "crates/alpha/src/new.rs:18 Reader read"),
        ("fake", "crates/alpha/tests/double.rs:1 - fake"),
        ("StandIn", "crates/alpha/tests/double.rs:2 - StandIn"),
        ("Twin", "fuzz/src/lib.rs:1 - Twin"),
        ("many", "crates/alpha/benches/limit.rs:1 - many"),
    ] {
        expected.insert(name, site.to_owned());
    }
    expected
}

fn synthetic(text: &str, failures: &mut Vec<String>) {
    let found = entries(text);
    let expected = expected_sites();
    let ids: BTreeSet<_> = expected.values().map(String::as_str).collect();
    let actual: BTreeSet<_> = found.rows.keys().copied().collect();
    if ids != actual {
        failures.push(format!(
            "site differences: {:?}",
            ids.symmetric_difference(&actual).collect::<Vec<_>>()
        ));
    }
    for (name, site) in &expected {
        let status = match *name {
            "edit" => "changed",
            "obsolete" => "removed",
            "wander" => "moved",
            "read" => "declaration",
            _ => "added",
        };
        let Some((line, candidates)) = found.rows.get(site.as_str()) else {
            failures.push(format!("missing {status} {site}"));
            continue;
        };
        if !line.starts_with(status)
            || !line.contains("floor=40 cap=5 cut=")
            || (matches!(status, "moved" | "removed" | "declaration") && !candidates.is_empty())
        {
            failures.push(format!(
                "expected {status} with bounds for {site}, got {line} {candidates:?}"
            ));
        }
        // The name alone reaches the floor. The equal initializer adds 60.
        if *name == "RATE" && !text.contains(&format!("{line}\n  100\t")) {
            failures.push(format!(
                "{site} expected score 100 for equal name and value"
            ));
        }
    }
    let originals = BTreeMap::from([
        ("original", 1),
        ("convert", 2),
        ("production", 3),
        ("text", 7),
        ("check_port", 8),
        ("TABLE", 9),
        ("RATE", 10),
        ("State", 11),
        ("Units", 12),
        ("Bits", 15),
    ]);
    for &(name, pairs) in PAIRS {
        let mut wanted = Vec::new();
        for pair in pairs {
            if let Some(number) = originals.get(pair) {
                wanted.push(format!("{LIB}:{number} - {pair}"));
            } else if let Some(id) = expected.get(pair) {
                wanted.push(id.clone());
            } else {
                failures.push(format!("unknown original {pair}"));
            }
        }
        wanted.sort();
        let actual = expected
            .get(name)
            .and_then(|key| found.rows.get(key.as_str()))
            .map(|(_, items)| {
                let mut items = items.clone();
                items.sort_unstable();
                items
            });
        if actual.as_ref().is_none_or(|items| *items != wanted) {
            failures.push(format!("{name} expected {wanted:?}, found {actual:?}"));
        }
    }
    let capped = expected
        .get("many")
        .and_then(|key| found.rows.get(key.as_str()));
    let five: Vec<_> = (1..=5)
        .map(|i| format!("crates/alpha/src/six.rs:{i} - copy{i}"))
        .collect();
    if capped.is_none_or(|(line, items)| !line.contains("cut=1") || *items != five) {
        failures.push(format!(
            "expected five in path order and cut=1, got {capped:?}"
        ));
    }
    if found.manual != MANUAL.iter().copied().collect()
        || SKIP.iter().any(|path| text.contains(path))
    {
        failures.push(format!(
            "manual comparisons or exclusions: {:?}",
            found.manual
        ));
    }
}

/// Makes a commit only in the throwaway repository, with no user identity,
/// signing setup or branch needed.
fn commit(root: &Path, parent: Option<&str>) -> Result<String, Error> {
    commit_with_parents(root, parent)
}

fn commit_with_parents<'a>(
    root: &Path,
    parents: impl IntoIterator<Item = &'a str>,
) -> Result<String, Error> {
    fixture::git(root, &["add", "-f", "-A"])?;
    let tree = super::git_text(root, &["write-tree"])?;
    let mut cmd = git_in(root);
    cmd.args(["commit-tree", tree.trim(), "-m", "fixture"]);
    for parent in parents {
        cmd.args(["-p", parent]);
    }
    for who in ["AUTHOR", "COMMITTER"] {
        cmd.env(format!("GIT_{who}_NAME"), "Fixture")
            .env(format!("GIT_{who}_EMAIL"), "fixture@example.invalid");
    }
    Ok(crate::output_text(&mut cmd, "git commit-tree")?
        .trim()
        .to_owned())
}

fn warnings(text: &str, failures: &mut Vec<String>) {
    let lines: Vec<_> = text
        .lines()
        .filter(|line| line.starts_with("# caller ") || line.starts_with("# strong "))
        .collect();
    if !lines.is_sorted() || lines.iter().any(|line| line.contains('\t')) {
        failures.push("unsorted or tabbed worktree warnings".into());
    }
    let mut callers = Vec::new();
    let mut strong = Vec::new();
    for line in lines {
        if line.starts_with("# strong crates/alpha/src/new.rs:10 - RATE static ")
            && line.contains(" -> 100 crates/alpha/src/lib.rs:10 - RATE static ")
        {
            strong.push(line);
        } else if line.starts_with("# caller crates/alpha/src/lib.rs:4 - edit fn ")
            && let Some((_, hit)) = line.split_once(" <- crates/alpha/src/")
            && let Some((site, _)) = hit
                .split_once(" fn ")
                .or_else(|| hit.split_once(" closure "))
        {
            callers.push(site);
        } else {
            failures.push(format!("unexpected warning {line}"));
        }
    }
    let expected = [
        "callers.rs:4 in - direct",
        "callers.rs:5 in - path",
        "callers.rs:6 in - generic",
        "callers.rs:7 in - method",
        "callers.rs:8 in - value",
        "callers.rs:9 in inactive inner",
        "new.rs:6 in - decorated",
    ];
    if callers != expected || strong.len() != 1 {
        failures.push(format!(
            "expected edit callers and RATE match, got {callers:?} and {strong:?}"
        ));
    }
}

fn planted(dir: &Path, failures: &mut Vec<String>) -> Result<(), Error> {
    let mut fixture = Fixture::default();
    fixture.add_crate("alpha", &[]);
    fixture.file("alpha", "src/lib.rs", Some(BASE));
    fixture.file(
        "alpha",
        "src/callers.rs",
        Some(
            r#"pub use crate::{edit as renamed_edit, edit as _, self as support};
pub use renamed_edit as indirect;
use indirect as edit;
fn direct() { edit(); }
fn path() { crate::edit(); }
fn generic() { edit::<u8>(); }
fn method() { x.edit(); }
fn value() { take(edit); }
#[cfg(any())] fn inactive() { let inner = || indirect(); }
fn quiet() { let _ = "edit"; /* edit */ support(); }
trait Only { fn edit(); }
"#,
        ),
    );
    let mut six = String::new();
    for i in 1..=6 {
        let _ = writeln!(six, "fn copy{i}() {{ reserve(); transmit(); close(); }}");
    }
    fixture.file("alpha", "src/six.rs", Some(&six));
    fixture.root_file(
        "fuzz/Cargo.toml",
        "[package]\nname='fuzzer'\nversion='0.0.0'\nedition='2024'\n[workspace]\n",
    );
    fixture.root_file("fuzz/src/lib.rs", "");
    fixture.root_file(".gitignore", "ignored.rs\n");
    let manifest = fixture.write(dir)?;
    let root = manifest
        .parent()
        .ok_or(Error::UnexpectedOutput("fixture root"))?;
    fixture::git(root, &["init", "-q"])?;
    let base = commit(root, None)?;
    let changed = BASE
        .replace("before", "after")
        .replace("fn wander() { migrate(); }\nfn obsolete() {}\n", "\n\n");
    for (path, source) in [
        (LIB, changed.as_str()),
        ("crates/alpha/src/new.rs", NEW),
        (
            "crates/alpha/tests/double.rs",
            "fn fake() { acquire(); validate(); release(); }\nstruct StandIn(i32);",
        ),
        ("fuzz/src/lib.rs", "struct Twin(i32);"),
        (
            "crates/alpha/benches/limit.rs",
            "fn many() { reserve(); transmit(); close(); }",
        ),
    ] {
        write_file(&root.join(path), source)?;
    }
    for path in MANUAL.iter().chain(SKIP) {
        write_file(
            &root.join(path),
            if path.starts_with(".github/workflows/") {
                "jobs:\n  test:\n    steps:\n      - run: cargo test\n"
            } else {
                "{}"
            },
        )?;
    }
    let scratch = dir.join("snapshots");
    write_file(&root.join("ignored.rs"), "/*")?;
    let worktree = report(root, &scratch, &base, None)?;
    synthetic(&worktree, failures);
    warnings(&worktree, failures);
    std::fs::remove_file(root.join("ignored.rs")).map_err(Error::io("remove ignored source"))?;
    let head = commit(root, Some(&base))?;
    write_file(&root.join(LIB), "/*")?;
    let first = report(root, &scratch, &base, Some(&head))?;
    synthetic(&first, failures);
    if first
        .lines()
        .any(|line| line.starts_with("# caller ") || line.starts_with("# strong "))
    {
        failures.push("worktree warnings in a committed range".into());
    }
    if !first.contains(&base)
        || !first.contains(&head)
        || first != report(root, &scratch, &base, Some(&head))?
    {
        failures.push("pinned range missing or unstable".into());
    }
    let refused = commit(root, Some(&head))?;
    write_file(&manifest, "[workspace]\nmembers=[]\n")?;
    write_file(&root.join(LIB), "")?;
    let empty = commit(root, Some(&head))?;
    for (from, to, reason) in [
        (&head, &base, "ancestor"),
        (&head, &refused, "unterminated block comment"),
        (&head, &empty, "empty workspace"),
    ] {
        match report(root, &scratch, from, Some(to)) {
            Err(error) if error.exit_code() != 0 && error.to_string().contains(reason) => {}
            Err(error) => failures.push(format!("expected {reason}, got {error}")),
            Ok(_) => failures.push(format!("expected nonzero exit for {reason}")),
        }
    }
    Ok(())
}

/// Each revision is a separate candidate pool. Keep every competing item
/// in each file, including those never named in the manifest.
fn historical(root: &Path, failures: &mut Vec<String>) -> Result<(), Error> {
    let dir = root.join("crates/xtask/tests/fixtures/reuse-report");
    let read = |path: &Path| {
        std::fs::read_to_string(path).map_err(Error::path_io("read reuse fixture", path))
    };
    let mut cases = BTreeMap::new();
    let manifest = read(&dir.join("cases.tsv"))?;
    for line in manifest.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<_> = line.split('\t').collect();
        let [fix, revision, finding, copy, original] = fields.as_slice() else {
            return Err(Error::UnexpectedOutput("reuse fixture manifest"));
        };
        let short = revision
            .get(..8)
            .filter(|_| crate::workflows::is_oid(revision))
            .ok_or(Error::UnexpectedOutput("fixture revision"))?;
        let (sources, pairs) = cases
            .entry(short)
            .or_insert_with(|| (Sources::new(), Vec::new()));
        for site in [copy, original] {
            let (path, _) = site
                .split_once(':')
                .ok_or(Error::UnexpectedOutput("fixture identity"))?;
            super::tree::checked(path)?;
            sources.insert(
                path.to_owned(),
                read(&dir.join(short).join(format!("{path}.in")))?,
            );
        }
        pairs.push((*fix, *finding, *copy, *original));
    }
    if cases.is_empty() {
        failures.push("empty historical manifest".into());
    }
    for (revision, (sources, pairs)) in cases {
        let text = compare(
            &Sources::new(),
            &sources,
            &sources.keys().cloned().collect(),
        )?;
        let rows = entries(&text);
        for (fix, finding, copy, original) in pairs {
            if rows.rows.get(copy).is_none_or(|(line, others)| {
                !line.contains("floor=40 cap=5") || !others.contains(&original)
            }) {
                failures.push(format!(
                    "{revision} ({fix} {finding}): {copy} missing {original}, got {:?}",
                    rows.rows.get(copy)
                ));
            }
        }
    }
    let clean = Sources::from([("clean.rs".into(), read(&dir.join("clean.rs.in"))?)]);
    let text = compare(&Sources::new(), &clean, &clean.keys().cloned().collect())?;
    let found = entries(&text);
    if found.rows.keys().copied().collect::<Vec<_>>()
        != [
            "clean.rs:6 - total_volume",
            "clean.rs:7 - reserve_slot",
            "clean.rs:8 - Handle",
            "clean.rs:9 - Colour",
        ]
        || found.rows.values().any(|(_, items)| !items.is_empty())
    {
        failures.push(format!(
            "clean fixture expected four independent items, got {text}"
        ));
    }
    Ok(())
}

/// Checks the report through the same tree reader, comparison and renderer
/// as the command, including refusals and the shipped ranking bounds.
pub(super) fn run(root: &Path, target: &Path, output: &mut impl Write) -> Result<(), Error> {
    let dir = fixture::fresh_dir(target, CHECK)?;
    let mut failures = Vec::new();
    let result = planted(&dir, &mut failures).and_then(|()| {
        requirement::GROUPS.into_iter().try_for_each(|group| {
            let dir = dir.join(format!("require-{group:?}"));
            requirement::run(group, &dir, &mut failures).map(|_| ())
        })
    });
    fixture::remove_dir(&dir)?;
    result?;
    historical(root, &mut failures)?;
    if !failures.is_empty() {
        return Err(Error::self_test(
            CHECK,
            "reuse inventory and pairs",
            failures,
        ));
    }
    writeln!(
        output,
        "{CHECK} --self-test: ranges, worktree, refusals, historical pairs, clean fixture, report completeness and review verdicts passed"
    )
    .map_err(Error::io("report reuse self-test"))
}
