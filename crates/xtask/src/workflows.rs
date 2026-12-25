// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inspects and lints the workflow inventory and evaluates the publisher's destination.

pub(crate) mod lint;
mod manifest;
mod matrix;
mod policy;
mod self_test;
mod yaml;

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::process::Stdio;

use crate::{Command, Error, cell::read_capped, fuzz::is_zero_id};

#[cfg(test)]
mod tests;

const CHECK: &str = "check-workflows";
const DIRECTORY: &str = ".github/workflows";
const MAX_FILES: usize = 32;
const LOCAL_ACTION_FILES: &[&str] = &["action.yml", "action.yaml", "Dockerfile"];

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Inspect,
    SelfTest,
    Admit(std::path::PathBuf),
}

#[derive(Clone)]
struct Workflow {
    name: String,
    text: String,
    oid: String,
}

impl Workflow {
    fn new(name: String, text: String) -> Result<Self, Error> {
        valid_name(&name)?;
        if text.len() > yaml::MAX_BYTES {
            return Err(refusal("workflow exceeds the byte limit"));
        }
        let oid = blob_id(&text)?;
        Ok(Self { name, text, oid })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Candidate,
    Merge,
    Prior,
    Base,
    Default,
    Other,
}

impl Role {
    fn name(self) -> &'static str {
        match self {
            Self::Candidate => "candidate",
            Self::Merge => "prospective merge",
            Self::Prior => "prior",
            Self::Base => "base",
            Self::Default => "default",
            Self::Other => "other",
        }
    }
}

#[derive(Clone)]
struct Inventory {
    role: Role,
    reference: String,
    tree: String,
    commit: String,
    files: Vec<Workflow>,
    local_actions: BTreeSet<String>,
}

#[derive(Clone)]
struct Destination {
    reference: String,
    head: String,
    base: String,
    tree: String,
    glm: bool,
    pr: Option<u64>,
}

#[derive(Clone, Copy, Debug, Ord, PartialOrd, PartialEq, Eq)]
enum Classification {
    Pr,
    Main,
    Parked,
    Measurement,
    RecognizedParked,
    RecognizedMeasurement,
    Refused,
}

impl Classification {
    fn name(self) -> &'static str {
        match self {
            Self::Pr => "PR CI definition inspected",
            Self::Main => "main-push CI definition",
            Self::Parked => "parked measurement, outside PR admission",
            Self::RecognizedParked => "recognized parked measurement, destination unverified",
            Self::RecognizedMeasurement => "recognized branch measurement, destination unverified",
            Self::Measurement => "clean branch measurement, outside PR admission",
            Self::Refused => "refused",
        }
    }
}

struct Report {
    classes: BTreeSet<Classification>,
    outcomes: Vec<String>,
    violations: Vec<String>,
}

impl Report {
    fn lines(&self) -> Vec<String> {
        self.outcomes
            .iter()
            .chain(&self.violations)
            .cloned()
            .collect()
    }
}

fn evaluate(destination: Option<&Destination>, inventories: &[Inventory]) -> Report {
    let mut report = Report {
        classes: BTreeSet::new(),
        outcomes: Vec::new(),
        violations: Vec::new(),
    };
    if let Some(destination) = destination
        && destination.glm
    {
        match destination.reference.as_str() {
            policy::MEASUREMENT_REF => report
                .violations
                .push("GLM-bearing push to the measurement ref".into()),
            "refs/heads/main" => report
                .violations
                .push("GLM-bearing direct main push".into()),
            _ if !inventories.iter().any(|source| source.role == Role::Merge) => report
                .violations
                .push("GLM-bearing destination requires a prospective PR merge inventory".into()),
            _ => {}
        }
    }
    let measurement_push = destination.filter(|destination| {
        inventories.iter().any(|inventory| {
            inventory.role == Role::Candidate
                && policy::measurement_baseline(inventory, destination)
        })
    });
    for inventory in inventories {
        let measurement_baseline = measurement_push
            .is_some_and(|destination| policy::measurement_baseline(inventory, destination));
        if !measurement_baseline
            && matches!(
                inventory.role,
                Role::Candidate | Role::Merge | Role::Base | Role::Default
            )
        {
            for needed in ["ci.yml", "ci-main.yml"] {
                if !inventory.files.iter().any(|file| file.name == needed) {
                    report
                        .violations
                        .push(format!("{}: missing {needed}", inventory.role.name()));
                }
            }
        }
        for file in &inventory.files {
            if measurement_baseline && file.name == "ci.yml" {
                report.outcomes.push(format!(
                    "{} {}:ci.yml: mixed CI, no route from this destination",
                    inventory.role.name(),
                    inventory.reference
                ));
                continue;
            }
            let location = if destination.is_some() {
                format!(
                    "{} {}:{}",
                    inventory.role.name(),
                    inventory.reference,
                    file.name
                )
            } else {
                file.name.clone()
            };
            match policy::classify(file, inventory, destination, inventories) {
                Ok(class) => {
                    report.classes.insert(class);
                    report
                        .outcomes
                        .push(format!("{location}: {}", class.name()));
                }
                Err(reason) => report.violations.push(format!("{location}: {reason}")),
            }
        }
    }
    if report.classes.is_empty() && report.violations.is_empty() {
        report.violations.push("empty workflow inventory".into());
    }
    if !report.violations.is_empty() {
        report.classes.insert(Classification::Refused);
    }
    report
}

/// Runs inspection, the planted self-test, or admission against sealed input.
///
/// # Errors
///
/// Returns a refusal on untrusted syntax, an unreviewed route or missing
/// evidence, or [`Error::Unverified`] if an input could not be read. A
/// passing inspection has no ref authority.
pub(super) fn run(mode: &Mode, output: &mut impl Write) -> Result<(), Error> {
    let mut admits_pr = false;
    let report = match mode {
        Mode::SelfTest => return self_test::run(output).map_err(Error::could_not_run(CHECK)),
        Mode::Inspect => {
            if std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true") {
                hosted_event(
                    &std::env::var("GITHUB_EVENT_NAME").unwrap_or_default(),
                    &std::env::var("GITHUB_REF").unwrap_or_default(),
                    &std::env::var("GITHUB_BASE_REF").unwrap_or_default(),
                    &std::env::var("GITHUB_SHA").unwrap_or_default(),
                )
                .map_err(refusal)?;
            }
            let local = inspect(Path::new(".")).map_err(Error::could_not_run(CHECK))?;
            evaluate(None, &[local])
        }
        Mode::Admit(path) => {
            let (destination, sources) =
                manifest::read(path).map_err(Error::could_not_run(CHECK))?;
            admits_pr = sources.iter().any(|source| source.role == Role::Merge);
            evaluate(Some(&destination), &sources)
        }
    };
    for outcome in report.outcomes {
        writeln!(output, "{CHECK}: {outcome}").map_err(Error::io("report check-workflows"))?;
    }
    if !report.violations.is_empty() {
        return Err(Error::Rules {
            check: CHECK,
            violations: report.violations,
        });
    }
    if admits_pr && !report.classes.contains(&Classification::Parked) {
        writeln!(output, "{CHECK}: admitted PR CI").map_err(Error::io("report check-workflows"))?;
    }
    Ok(())
}

/// The hosted lint's event hints can cause refusal. Only a manifest can
/// supply ref or provenance evidence for admission.
fn hosted_event(event: &str, reference: &str, base: &str, sha: &str) -> Result<(), &'static str> {
    if !is_oid(sha) || is_zero_id(sha) {
        return Err("hosted workflow event does not carry a commit ID");
    }
    let approved = match event {
        "push" => reference == manifest::MAIN,
        "pull_request" => {
            base == "main"
                && reference
                    .strip_prefix("refs/pull/")
                    .and_then(|reference| reference.strip_suffix("/merge"))
                    .is_some_and(|number| {
                        number.bytes().all(|byte| byte.is_ascii_digit())
                            && number.parse::<u64>().is_ok_and(|number| number > 0)
                    })
        }
        _ => false,
    };
    if approved {
        Ok(())
    } else {
        Err("hosted workflow event does not match the inspected PR or main route")
    }
}

fn inspect(root: &Path) -> Result<Inventory, Error> {
    let github = root.join(".github");
    let directory = root.join(DIRECTORY);
    for path in [&github, &directory] {
        let meta = path
            .symlink_metadata()
            .map_err(Error::path_io("inspect workflow directory", path))?;
        if !meta.is_dir() {
            return Err(refusal("workflow directory is not a regular directory"));
        }
    }
    let mut files = Vec::new();
    let entries = fs::read_dir(&directory).map_err(Error::path_io("list workflows", &directory))?;
    for entry in entries {
        if files.len() == MAX_FILES {
            return Err(refusal("workflow inventory exceeds the file limit"));
        }
        let entry = entry.map_err(Error::path_io("list workflows", &directory))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| refusal("invalid workflow path"))?;
        valid_name(&name)?;
        let text = read_text(&entry.path(), yaml::MAX_BYTES)?;
        files.push(Workflow::new(name, text)?);
    }
    files.sort_by(|first, second| first.name.cmp(&second.name));
    Ok(Inventory {
        role: Role::Candidate,
        reference: String::new(),
        tree: String::new(),
        commit: String::new(),
        files,
        local_actions: BTreeSet::new(),
    })
}

fn valid_name(name: &str) -> Result<(), Error> {
    let stem = name
        .strip_suffix(".yml")
        .or_else(|| name.strip_suffix(".yaml"));
    if stem.is_some_and(|stem| {
        !stem.is_empty()
            && stem.len() <= 80
            && stem.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
            })
    }) {
        Ok(())
    } else {
        Err(refusal("invalid workflow path or non-YAML entry"))
    }
}

fn read_text(path: &Path, cap: usize) -> Result<String, Error> {
    let metadata = path
        .symlink_metadata()
        .map_err(Error::path_io("inspect workflow input", path))?;
    if !metadata.is_file() {
        return Err(refusal("workflow input is not a regular file"));
    }
    let file = File::open(path).map_err(Error::path_io("open workflow input", path))?;
    let bytes = read_capped(Some(file), cap, || ())
        .map_err(Error::path_io("read workflow input", path))?
        .ok_or_else(|| refusal("workflow input exceeds the byte limit"))?;
    String::from_utf8(bytes).map_err(|_| refusal("workflow input is not UTF-8"))
}

pub(crate) fn is_oid(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

/// Hashes the same bytes the reader will inspect. Stdin and --no-filters
/// prevent path attributes, filters or line-ending conversion from affecting
/// the identity. Git runs without an object write or candidate command.
fn blob_id(text: &str) -> Result<String, Error> {
    let mut child = Command::new("git")
        .args(["hash-object", "--no-filters", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(Error::io("start workflow blob hash"))?;
    let written = child
        .stdin
        .take()
        .ok_or(Error::UnexpectedOutput("workflow blob hash"))
        .and_then(|mut input| {
            input
                .write_all(text.as_bytes())
                .map_err(Error::io("send workflow blob bytes"))
        });
    let output = child
        .wait_with_output()
        .map_err(Error::io("read workflow blob hash"))?;
    written?;
    Error::check_status("git hash-object", output.status)?;
    let id = std::str::from_utf8(&output.stdout)
        .ok()
        .and_then(|text| text.strip_suffix('\n'))
        .filter(|text| is_oid(text))
        .ok_or(Error::UnexpectedOutput("git hash-object"))?;
    Ok(id.to_owned())
}

fn refusal(reason: impl Into<String>) -> Error {
    Error::rule(CHECK, reason)
}
