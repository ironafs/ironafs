// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The test inventory ratchet (`docs/specs/testing.md`, 5.4, point 5).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::Write;
use std::path::Path;

use crate::junit::Case;
use crate::{Error, fixture, metadata};

mod listing;
mod self_test;
mod source;

#[cfg(test)]
mod tests;

/// The targets an inventory line may name: those whose tests `cargo xtask
/// inventory` is run on. A line with no `target=` tag applies to each of
/// them; a run on any other target cannot be checked.
const TARGETS: &[&str] = &["aarch64-apple-darwin", "x86_64-unknown-linux-gnu"];

/// Where a test runs if its line says nothing else, and the only place whose
/// entries `cargo xtask inventory` compares: its run is the pull-request
/// tier's.
const HOSTED: Place = Place {
    tier: "pull-request",
    venue: "hosted",
};

/// Every tier and venue a line's `tier=` and `venue=` tags may name
/// together: the table in `docs/specs/testing.md`, 5.5, point 12.
const PLACES: &[Place] = &[
    HOSTED,
    Place {
        tier: "pull-request",
        venue: "hosted-setup",
    },
    Place {
        tier: "nightly",
        venue: "hosted",
    },
    Place {
        tier: "weekly",
        venue: "test-cell",
    },
    Place {
        tier: "phase-gate",
        venue: "test-cell",
    },
    Place {
        tier: "phase-gate",
        venue: "linux-guest",
    },
    Place {
        tier: "phase-gate",
        venue: "windows-guest",
    },
    Place {
        tier: "phase-gate",
        venue: "macos-guest",
    },
    Place {
        tier: "phase-gate",
        venue: "private-ci",
    },
    Place {
        tier: "phase-gate",
        venue: "lab",
    },
];

/// The feature sets a line may name. A line with no `features=` tag
/// belongs to the first, the one every run of `cargo xtask inventory` uses.
const FEATURE_SETS: &[&str] = &["default"];

/// Where the inventory lives, relative to the workspace root.
const DIR: &str = "tests/inventory";

/// The removal record's file name, beside the per-crate files.
const REMOVED: &str = "removed.txt";

/// What `cargo xtask inventory` does.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Mode {
    /// Runs the tests and checks the inventory against that run and against the inventory of
    /// `base` (by default, the merge base with `origin/main`).
    Check {
        base: Option<String>,
    },
    SelfTest,
    /// Adds a line for each test nextest lists here and the inventory lacks.
    Update,
}

/// The tier and the venue that run a test.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    tier: &'static str,
    venue: &'static str,
}

impl fmt::Display for Place {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "tier={} venue={}", self.tier, self.venue)
    }
}

/// The inventory files of one revision: each crate's file by crate name,
/// and the removal record if it exists.
#[derive(Debug, Default)]
pub(crate) struct Files {
    pub(crate) inventories: Vec<(String, String)>,
    pub(crate) removed: Option<String>,
}

/// One test nextest listed, ignored and filtered tests included.
#[derive(Clone, Debug)]
pub(crate) struct Listed {
    pub(crate) package: String,
    pub(crate) binary: String,
    pub(crate) name: String,
}

/// What one run listed and how each test it ran ended.
#[derive(Clone, Debug)]
pub(crate) struct Run {
    pub(crate) target: String,
    pub(crate) features: String,
    pub(crate) listed: Vec<Listed>,
    pub(crate) results: Vec<Case>,
    /// nextest called the run failed.
    pub(crate) failed: bool,
}

/// An inventory entry for one target and feature set.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Key {
    pub(crate) binary: String,
    pub(crate) name: String,
    pub(crate) target: String,
    pub(crate) features: String,
}

impl fmt::Display for Key {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} {} on {}, features {}",
            self.binary, self.name, self.target, self.features
        )
    }
}

/// A line's quarantine mark: absent, or present with its issue if it
/// cites one.
type Mark = Option<Option<u64>>;

/// What an entry's line says about its test.
#[derive(Clone, Copy, Debug)]
struct Status {
    place: Place,
    mark: Mark,
}

/// One broken inventory rule.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Violation {
    Format {
        file: String,
        line: usize,
        reason: String,
    },
    QuarantineWithoutIssue {
        file: String,
        line: usize,
    },
    Unlisted {
        key: Key,
        file: String,
    },
    /// nextest called the run failed, whatever its report says.
    RunFailed,
    /// The entry's test did not run and pass.
    ListedNotRun {
        key: Key,
    },
    /// nextest lists no such test, not even as ignored or filtered out.
    NoSuchTest {
        key: Key,
    },
    UnrecordedRemoval {
        binary: String,
        name: String,
    },
    RemovalRecordDeleted {
        line: String,
    },
    DroppedQuarantine {
        key: Key,
        issue: u64,
    },
    QuarantineLifted {
        key: Key,
        issue: u64,
    },
}

impl fmt::Display for Violation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Format { file, line, reason } => {
                write!(formatter, "tests/inventory/{file}:{line}: {reason}")
            }
            Self::QuarantineWithoutIssue { file, line } => write!(
                formatter,
                "tests/inventory/{file}:{line}: a quarantine mark cites its issue, as \
                 `quarantined=#<issue>` (coding standards rule 15)"
            ),
            Self::Unlisted { key, file } => write!(
                formatter,
                "{key}: in the run but not in tests/inventory/{file}.txt; add the line \
                 `{} {} target={}`, without the tag if every target has the test",
                key.binary, key.name, key.target
            ),
            Self::RunFailed => write!(formatter, "cargo nextest run reported a failure"),
            Self::ListedNotRun { key } => write!(
                formatter,
                "{key}: listed but did not run and pass; fix it, tag it with the tier or \
                 venue that runs it, or quarantine it with its issue"
            ),
            Self::NoSuchTest { key } => write!(
                formatter,
                "{key}: listed but nextest finds no such test, ignored and filtered tests \
                 included; remove its line and record the removal in tests/inventory/{REMOVED}"
            ),
            Self::UnrecordedRemoval { binary, name } => write!(
                formatter,
                "{binary} {name}: removed from the base revision's inventory with no line in \
                 tests/inventory/{REMOVED} (`{binary} {name} #<pull request> <reason>`)"
            ),
            Self::RemovalRecordDeleted { line } => write!(
                formatter,
                "tests/inventory/{REMOVED}: the base revision's line `{line}` was deleted or \
                 changed; the record only grows"
            ),
            Self::DroppedQuarantine { key, issue } => write!(
                formatter,
                "{key}: quarantined in the base revision (#{issue}) and dropped from the \
                 inventory; a quarantined test stays listed and marked"
            ),
            Self::QuarantineLifted { key, issue } => write!(
                formatter,
                "{key}: the quarantine mark (#{issue}) was removed but the test did not run \
                 and pass in this run"
            ),
        }
    }
}

/// What a reconciliation found and what it prints.
#[derive(Debug, Default)]
pub(crate) struct Outcome {
    /// Names gone since the base revision, each with its record.
    pub(crate) removed: Vec<String>,
    /// Entries marked quarantined that the base revision did not mark.
    pub(crate) newly_quarantined: Vec<String>,
    /// Entries whose tier or venue is not the base revision's.
    pub(crate) moved: Vec<String>,
    /// Quarantined entries of this run that did not run.
    pub(crate) skipped: Vec<String>,
    /// One line per crate: its entries for this run and the change.
    pub(crate) counts: Vec<String>,
    /// How many entries that did not run here belong to each other place.
    left: BTreeMap<Place, usize>,
    /// How many entries of this run's target, feature set and place were
    /// compared.
    pub(crate) compared: usize,
    pub(crate) violations: Vec<Violation>,
}

/// One parsed line.
#[derive(Debug)]
struct Entry {
    binary: String,
    name: String,
    target: Option<String>,
    features: Option<String>,
    place: Place,
    mark: Mark,
}

/// The crate a binary id belongs to: `<crate>` or `<crate>::<kind>/<name>`.
fn crate_of(binary: &str) -> &str {
    binary.split_once("::").map_or(binary, |(name, _)| name)
}

/// The lines of a file that must end each line with a newline. A missing
/// final newline is reported against the last line.
fn lines<'a>(file: &str, text: &'a str, violations: &mut Vec<Violation>) -> Vec<&'a str> {
    let mut lines: Vec<&str> = text.split('\n').collect();
    if lines.pop() != Some("") {
        violations.push(Violation::Format {
            file: file.to_owned(),
            line: lines.len() + 1,
            reason: "the file does not end with a newline".to_owned(),
        });
        // Keep the unterminated line so it is still read.
        if let Some(last) = text.rsplit('\n').next() {
            lines.push(last);
        }
    }
    lines
}

/// Reads one crate's file into its entries, reporting each malformed line.
/// A line that cannot be read is left out; a quarantine mark without its
/// issue is reported and the entry kept as marked.
fn parse_inventory(crate_name: &str, text: &str, violations: &mut Vec<Violation>) -> Vec<Entry> {
    let file = format!("{crate_name}.txt");
    let mut entries = Vec::new();
    let mut previous: Option<&str> = None;
    for (index, line) in lines(&file, text, violations).into_iter().enumerate() {
        let number = index + 1;
        let mut format = |reason: String| {
            violations.push(Violation::Format {
                file: file.clone(),
                line: number,
                reason,
            });
        };
        if previous.is_some_and(|previous| previous >= line) {
            format("lines are sorted and each appears once".to_owned());
        }
        previous = Some(line);
        let fields: Vec<&str> = line.split(' ').collect();
        if fields.iter().any(|field| field.is_empty()) {
            format("fields are separated by one space, with no blank lines".to_owned());
            continue;
        }
        let (Some(binary), Some(name)) = (fields.first(), fields.get(1)) else {
            format("a line is `<binary id> <test name>`, then its tags".to_owned());
            continue;
        };
        if crate_of(binary) != crate_name {
            format(format!(
                "{binary} belongs in tests/inventory/{}.txt",
                crate_of(binary)
            ));
            continue;
        }
        let mut entry = Entry {
            binary: (*binary).to_owned(),
            name: (*name).to_owned(),
            target: None,
            features: None,
            place: HOSTED,
            mark: None,
        };
        let (mut tier, mut venue) = (HOSTED.tier, HOSTED.venue);
        let mut seen = BTreeSet::new();
        let mut bad = false;
        for tag in fields.iter().skip(2) {
            let (key, value) = tag.split_once('=').unwrap_or((tag, ""));
            let known = match key {
                "target" => {
                    entry.target = Some(value.to_owned());
                    TARGETS.contains(&value)
                }
                "features" => {
                    entry.features = Some(value.to_owned());
                    FEATURE_SETS.contains(&value)
                }
                "tier" => {
                    tier = value;
                    true
                }
                "venue" => {
                    venue = value;
                    true
                }
                "quarantined" => {
                    entry.mark = Some(issue(value));
                    true
                }
                _ => false,
            };
            if !known {
                format(format!(
                    "unknown tag `{tag}`; a tag is target=<{}>, features=<{}>, \
                     tier=<tier>, venue=<venue> or quarantined=#<issue>",
                    TARGETS.join("|"),
                    FEATURE_SETS.join("|")
                ));
                bad = true;
            }
            if !seen.insert(key) {
                format(format!("the tag {key} appears twice"));
                bad = true;
            }
        }
        if let Err(reason) = place(tier, venue).map(|found| entry.place = found) {
            format(reason);
            bad = true;
        }
        if bad {
            continue;
        }
        if entry.mark == Some(None) {
            violations.push(Violation::QuarantineWithoutIssue {
                file: file.clone(),
                line: number,
            });
        }
        entries.push(entry);
    }
    entries
}

/// The place of [`PLACES`] a line's tags name, or why there is none.
fn place(tier: &str, venue: &str) -> Result<Place, String> {
    let found = PLACES
        .iter()
        .find(|place| place.tier == tier && place.venue == venue);
    found.copied().ok_or_else(|| {
        let known: Vec<_> = PLACES.iter().map(ToString::to_string).collect();
        format!(
            "no job runs tests at tier={tier} venue={venue}; the places are: {}",
            known.join(", ")
        )
    })
}

/// The issue number of a mark's value, `#<digits>`.
fn issue(value: &str) -> Option<u64> {
    let digits = value.strip_prefix('#')?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|issue| *issue > 0)
}

/// Every entry of a revision, expanded to one key per target and feature
/// set it applies to, with its status. A key two lines give is reported.
fn expand(files: &Files, violations: &mut Vec<Violation>) -> BTreeMap<Key, Status> {
    let mut keys = BTreeMap::new();
    for (crate_name, text) in &files.inventories {
        for entry in parse_inventory(crate_name, text, violations) {
            let targets: Vec<&str> = match &entry.target {
                Some(target) => vec![target.as_str()],
                None => TARGETS.to_vec(),
            };
            let features = entry
                .features
                .clone()
                .or_else(|| FEATURE_SETS.first().map(|set| (*set).to_owned()))
                .unwrap_or_default();
            for target in targets {
                let key = Key {
                    binary: entry.binary.clone(),
                    name: entry.name.clone(),
                    target: target.to_owned(),
                    features: features.clone(),
                };
                let status = Status {
                    place: entry.place,
                    mark: entry.mark,
                };
                if keys.insert(key.clone(), status).is_some() {
                    violations.push(Violation::Format {
                        file: format!("{crate_name}.txt"),
                        line: 0,
                        reason: format!("{key} is listed by two lines"),
                    });
                }
            }
        }
    }
    keys
}

/// One well-formed line of the removal record: the line, the name it
/// records and its pull request and reason.
type Record = (String, (String, String), String);

/// The removal record's lines, each checked as
/// `<binary id> <test name> #<pull request> <reason>`, and the well-formed
/// ones as records. A pull request records one removal of a name once, so an
/// old line respelled cannot excuse a new removal.
fn parse_removed(text: &str, violations: &mut Vec<Violation>) -> (Vec<String>, Vec<Record>) {
    let mut kept = Vec::new();
    let mut recorded = Vec::new();
    let mut seen = BTreeSet::new();
    for (index, line) in lines(REMOVED, text, violations).into_iter().enumerate() {
        kept.push(line.to_owned());
        let mut fields = line.splitn(4, ' ');
        let (Some(binary), Some(name), Some(pull), Some(reason)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            violations.push(removed_format(index + 1));
            continue;
        };
        let number = issue(pull);
        if binary.is_empty()
            || name.is_empty()
            || number.is_none()
            || reason.is_empty()
            || reason.trim() != reason
            || line.contains(char::is_control)
        {
            violations.push(removed_format(index + 1));
            continue;
        }
        if !seen.insert((binary, name, number)) {
            violations.push(Violation::Format {
                file: REMOVED.to_owned(),
                line: index + 1,
                reason: format!("{binary} {name} {pull} is recorded by an earlier line"),
            });
            continue;
        }
        recorded.push((
            line.to_owned(),
            (binary.to_owned(), name.to_owned()),
            format!("{pull} {reason}"),
        ));
    }
    (kept, recorded)
}

fn removed_format(line: usize) -> Violation {
    Violation::Format {
        file: REMOVED.to_owned(),
        line,
        reason: "a line is `<binary id> <test name> #<pull request> <reason>`".to_owned(),
    }
}

/// Reconciles the entries of [`HOSTED`] with the run and checks the removal
/// and quarantine rules against the base revision's inventory. Only entries
/// of the run's target and feature set are compared with the run; the base
/// rules cover every entry.
fn reconcile(current: &Files, base: &Files, run: &Run) -> Outcome {
    let mut outcome = Outcome::default();
    let keys = expand(current, &mut outcome.violations);
    let results = compare_run(&keys, run, &mut outcome);
    let base_keys = compare_base(current, &keys, base, run, &results, &mut outcome);
    count(&keys, &base_keys, run, &mut outcome);
    outcome
}

/// Whether an entry belongs to the run's target and feature set.
fn own(key: &Key, run: &Run) -> bool {
    key.target == run.target && key.features == run.features
}

/// Compares the entries of the run's target and feature set with what the
/// run listed and how each test ended, and returns those endings. A result
/// never stands in for a listing: a test nextest does not list does not
/// exist. An entry of another place is left to that place's job, but its
/// test must exist, and must not have failed here.
fn compare_run(
    keys: &BTreeMap<Key, Status>,
    run: &Run,
    outcome: &mut Outcome,
) -> BTreeMap<Key, bool> {
    let key_of = |binary: &str, name: &str| Key {
        binary: binary.to_owned(),
        name: name.to_owned(),
        target: run.target.clone(),
        features: run.features.clone(),
    };
    if run.failed {
        outcome.violations.push(Violation::RunFailed);
    }
    let results: BTreeMap<Key, bool> = run
        .results
        .iter()
        .map(|case| (key_of(&case.binary, &case.name), case.passed))
        .collect();
    let listed: BTreeMap<Key, &str> = run
        .listed
        .iter()
        .map(|test| (key_of(&test.binary, &test.name), test.package.as_str()))
        .collect();
    let mut in_run = listed.clone();
    for case in &run.results {
        in_run
            .entry(key_of(&case.binary, &case.name))
            .or_insert(crate_of(&case.binary));
    }
    for (key, package) in in_run {
        if !keys.contains_key(&key) {
            outcome.violations.push(Violation::Unlisted {
                key,
                file: package.to_owned(),
            });
        }
    }
    for (key, status) in keys.iter().filter(|(key, _)| own(key, run)) {
        let ours = status.place == HOSTED;
        outcome.compared += usize::from(ours);
        match (results.get(key), status.mark) {
            _ if !listed.contains_key(key) => outcome
                .violations
                .push(Violation::NoSuchTest { key: key.clone() }),
            // A mark without its issue is reported with its line.
            (Some(true), _) | (None, Some(None)) => {}
            (None, _) if !ours => *outcome.left.entry(status.place).or_default() += 1,
            (None, Some(Some(issue))) => {
                outcome
                    .skipped
                    .push(format!("{key} (quarantined, #{issue})"));
            }
            _ => outcome
                .violations
                .push(Violation::ListedNotRun { key: key.clone() }),
        }
    }
    results
}

/// Checks the removal record and the quarantine marks against the base
/// revision's inventory, and returns the base's entries.
fn compare_base(
    current: &Files,
    keys: &BTreeMap<Key, Status>,
    base: &Files,
    run: &Run,
    results: &BTreeMap<Key, bool>,
    outcome: &mut Outcome,
) -> BTreeMap<Key, Status> {
    let violations = &mut outcome.violations;
    let (removed_lines, records) =
        parse_removed(current.removed.as_deref().unwrap_or_default(), violations);
    // The base revision's own format was checked when it landed.
    let mut ignored = Vec::new();
    let base_keys = expand(base, &mut ignored);
    let (base_lines, _) = parse_removed(base.removed.as_deref().unwrap_or_default(), &mut ignored);
    // Only a line this change adds records a removal it makes: a line the
    // base already holds recorded an earlier removal of the same name.
    let recorded: BTreeMap<(String, String), String> = records
        .into_iter()
        .filter(|(line, _, _)| !base_lines.contains(line))
        .map(|(_, name, record)| (name, record))
        .collect();
    for line in base_lines {
        if !removed_lines.contains(&line) {
            violations.push(Violation::RemovalRecordDeleted { line });
        }
    }
    // Keys are ordered by binary and name first, so one name's keys are
    // adjacent.
    let mut gone: Vec<(String, String)> = base_keys
        .keys()
        .filter(|key| !keys.contains_key(*key))
        .map(|key| (key.binary.clone(), key.name.clone()))
        .collect();
    gone.dedup();
    for (binary, name) in gone {
        if let Some(record) = recorded.get(&(binary.clone(), name.clone())) {
            outcome.removed.push(format!("{binary} {name} ({record})"));
        } else {
            outcome.removed.push(format!("{binary} {name} (no record)"));
            violations.push(Violation::UnrecordedRemoval { binary, name });
        }
    }
    for (key, before) in &base_keys {
        let now = keys.get(key);
        if let Some(now) = now.filter(|now| now.place != before.place) {
            outcome
                .moved
                .push(format!("{key}: from {} to {}", before.place, now.place));
        }
        let Some(Some(issue)) = before.mark else {
            continue;
        };
        match now {
            None => violations.push(Violation::DroppedQuarantine {
                key: key.clone(),
                issue,
            }),
            // An entry of another target, feature set or place is shown
            // running by that job's own run.
            Some(now)
                if now.mark.is_none()
                    && own(key, run)
                    && [before.place, now.place].contains(&HOSTED)
                    && results.get(key) != Some(&true) =>
            {
                violations.push(Violation::QuarantineLifted {
                    key: key.clone(),
                    issue,
                });
            }
            Some(_) => {}
        }
    }
    for (key, status) in keys {
        if let Some(Some(issue)) = status.mark
            && base_keys
                .get(key)
                .is_none_or(|before| before.mark.is_none())
        {
            outcome.newly_quarantined.push(format!("{key} (#{issue})"));
        }
    }
    base_keys
}

/// One line per crate: its entries of the run's target and feature set,
/// and the change against the base.
fn count(
    keys: &BTreeMap<Key, Status>,
    base_keys: &BTreeMap<Key, Status>,
    run: &Run,
    outcome: &mut Outcome,
) {
    let crates: BTreeSet<&str> = keys
        .keys()
        .chain(base_keys.keys())
        .map(|key| crate_of(&key.binary))
        .collect();
    for name in crates {
        let mine = |key: &&Key| own(key, run) && crate_of(&key.binary) == name;
        let now: BTreeSet<&Key> = keys.keys().filter(mine).collect();
        let before: BTreeSet<&Key> = base_keys.keys().filter(mine).collect();
        outcome.counts.push(format!(
            "{name}: {} tests on {} (base {}, +{} -{})",
            now.len(),
            run.target,
            before.len(),
            now.difference(&before).count(),
            before.difference(&now).count()
        ));
    }
}

/// Adds a line for every test of the run that has no entry for the run's
/// target and feature set, keeping every existing line, and returns each
/// file that changed with its new text. A test with no line at all gets an
/// untagged line; one listed for another target gets one for this target.
fn update(current: &Files, run: &Run) -> Vec<(String, String)> {
    let mut ignored = Vec::new();
    let keys = expand(current, &mut ignored);
    let mut added: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for listed in &run.listed {
        let same = |key: &&Key| key.binary == listed.binary && key.name == listed.name;
        if keys.keys().filter(same).any(|key| own(key, run)) {
            continue;
        }
        let mut line = format!("{} {}", listed.binary, listed.name);
        if keys.keys().any(|key| same(&key)) {
            line = format!("{line} target={}", run.target);
        }
        added.entry(&listed.package).or_default().insert(line);
    }
    added
        .into_iter()
        .map(|(name, mut lines)| {
            let existing = current.inventories.iter().find(|(file, _)| file == name);
            if let Some((_, text)) = existing {
                lines.extend(text.lines().map(str::to_owned));
            }
            let lines: Vec<_> = lines.into_iter().collect();
            (name.to_owned(), lines.join("\n") + "\n")
        })
        .collect()
}

const CHECK: &str = "inventory";

/// Keeps a found violation or a self-test failure as it is (exit status 1)
/// and turns every other error into "could not run" (exit status 2).
fn could_not_run(error: Error) -> Error {
    match error {
        Error::Rules { .. } | Error::SelfTest { .. } | Error::CouldNotRun { .. } => error,
        other => Error::CouldNotRun {
            check: CHECK,
            reason: other.to_string(),
        },
    }
}

/// Violations fail (exit status 1); a run that compared no entry verified
/// nothing (exit status 2).
///
/// # Errors
///
/// Returns the violations, or that nothing was compared.
fn verdict(outcome: &Outcome) -> Result<(), Error> {
    if !outcome.violations.is_empty() {
        return Err(Error::rules(CHECK, &outcome.violations));
    }
    if outcome.compared == 0 {
        return Err(Error::CouldNotRun {
            check: CHECK,
            reason:
                "no inventory entry of this run's target and feature set at tier=pull-request venue=hosted was compared"
                    .to_owned(),
        });
    }
    Ok(())
}

/// Prints the removed, newly quarantined and moved names first, then the
/// quarantined tests skipped, the per-crate counts and what was left.
fn report(base: &str, run: &Run, outcome: &Outcome, output: &mut impl Write) -> Result<(), Error> {
    let mut lines = vec![format!(
        "inventory: target {}, features {}, {HOSTED}, base {base}",
        run.target, run.features
    )];
    for (title, names) in [
        ("removed since the base", &outcome.removed),
        ("newly quarantined", &outcome.newly_quarantined),
        ("moved to another tier or venue", &outcome.moved),
        ("skipped while quarantined", &outcome.skipped),
    ] {
        lines.push(format!("inventory: {title}: {}", names.len()));
        lines.extend(names.iter().map(|name| format!("  {name}")));
    }
    lines.extend(
        outcome
            .counts
            .iter()
            .map(|line| format!("inventory: {line}")),
    );
    lines.extend(outcome.left.iter().map(|(place, count)| {
        format!("inventory: {count} entries of {place}, which this command does not check")
    }));
    lines.push(format!(
        "inventory: {} entries compared with the run",
        outcome.compared
    ));
    lines.push(String::new());
    output
        .write_all(lines.join("\n").as_bytes())
        .map_err(Error::io("report inventory"))
}

/// Refuses a run on a target the inventory keeps no entries for.
fn check_target(run: &Run) -> Result<(), Error> {
    if !TARGETS.contains(&run.target.as_str()) {
        return Err(Error::CouldNotRun {
            check: CHECK,
            reason: format!(
                "the inventory keeps no entries for target {}; its targets are {}",
                run.target,
                TARGETS.join(", ")
            ),
        });
    }
    Ok(())
}

/// Reads the inventory at `root`, and at `base` through git, reconciles
/// them with `run` and prints the report. `scratch` is space for git's
/// answers.
///
/// # Errors
///
/// Returns why the check could not run: an input could not be read, the
/// base has no inventory, or the run's target is one it does not keep.
fn check_against(
    root: &Path,
    scratch: &Path,
    base: &str,
    run: &Run,
    output: &mut impl Write,
) -> Result<Outcome, Error> {
    check_target(run)?;
    let current = source::read_files(&root.join(DIR))?;
    let (shown, base_files) = source::base_files(root, scratch, base)?;
    let outcome = reconcile(&current, &base_files, run);
    report(&shown, run, &outcome, output)?;
    Ok(outcome)
}

/// Runs `cargo xtask inventory` in `mode` on this repository.
///
/// # Errors
///
/// Returns the violations (exit status 1), or why it could not run (exit
/// status 2).
pub(super) fn run(mode: &Mode, output: &mut impl Write) -> Result<(), Error> {
    run_mode(mode, output).map_err(could_not_run)
}

fn run_mode(mode: &Mode, output: &mut impl Write) -> Result<(), Error> {
    let workspace = metadata::load(None, &[])?;
    let root = &workspace.root;
    let cargo = source::Cargo::Repository(root);
    match mode {
        Mode::SelfTest => fixture::with_fresh_dir(&workspace.target_dir, CHECK, |dir| {
            self_test::run(dir, output)
        }),
        Mode::Update => {
            let run = source::list(&cargo)?;
            check_target(&run)?;
            let dir = root.join(DIR);
            let changed = update(&source::read_files(&dir)?, &run);
            source::write_files(&dir, &changed)?;
            for (name, _) in &changed {
                writeln!(output, "inventory update: wrote {DIR}/{name}.txt")
                    .map_err(Error::io("report inventory update"))?;
            }
            writeln!(
                output,
                "inventory update: {} files changed for {}; removals are recorded by hand in \
                 {DIR}/{REMOVED}",
                changed.len(),
                run.target
            )
            .map_err(Error::io("report inventory update"))
        }
        Mode::Check { base } => {
            let base = match base {
                Some(base) => base.clone(),
                None => source::default_base(root)?,
            };
            let run = source::run(&cargo)?;
            let outcome = fixture::with_fresh_dir(&workspace.target_dir, CHECK, |scratch| {
                check_against(root, scratch, &base, &run, output)
            })?;
            verdict(&outcome)
        }
    }
}
