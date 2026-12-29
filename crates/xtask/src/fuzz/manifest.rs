// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `check-fuzz-manifest`: reconciles the fuzz registry, `fuzz/decoders.tsv`,
//! with the workspace members, the fuzz manifest's targets, the tracked
//! seeds, the OS site list and ADR 0008's appendix (testing.md D9 and 5.5,
//! point 5).
//!
//! Every member has one crate row; every `decoders` crate declares its
//! decoders, each anchored to a public function of a tracked source file;
//! every implemented OS site has one site row, as ADR 0008's appendix
//! classifies it; every declared decoder, fuzzed site and property pairs
//! with one registered target; every registered target pairs with one
//! `[[bin]]`, one tracked source and one non-empty seed directory, and
//! declares one input-length bound, which its seeds meet. The shared
//! registry parser checks the optional allocation limit and rejects
//! duplicate target rows. On success the check prints the census.
//!
//! It cannot discover an undeclared decoder, nor tell which decoder a
//! target drives within one crate: review accounts for both before merge
//! (5.5, point 5).

mod self_test;

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Component, Path};

use super::registry::{self, Bound, Classification, Refused, Registry, SiteTarget};
use super::{
    FUZZ_DIR, MANIFEST, SEEDS, bin_paths, git_ls_files, plan, seed_list, seed_size, seeds,
};
use crate::os::{self, inventory::split_cells};
use crate::{Error, metadata};

#[cfg(test)]
mod tests;

const CHECK: &str = "check-fuzz-manifest";

/// The ADR whose appendix classifies each OS site for the registry, named
/// once: a later ADR that changes a classification updates it here.
pub(crate) const APPENDIX_ADR: &str = "docs/adr/0008-os-validator-fuzz-targets.md";

/// The heading of the appendix's section.
const APPENDIX: &str = "## Appendix: site rows for #45";

/// ADR 0017's prospective appendix supplement for `linux-poll-read`.
pub(crate) const POLL_SUPPLEMENT_ADR: &str = "docs/adr/0017-poll-result-fuzz-target.md";

/// ADR 0018's appendix supplement for `linux-poll-mount`.
const POLL_MOUNT_SUPPLEMENT_ADR: &str = "docs/adr/0018-mount-poll-result-fuzz-target.md";

/// The common heading of the single-site appendix supplements.
pub(crate) const POLL_SUPPLEMENT_APPENDIX: &str = "## Appendix: site row for #45";

/// The site ID governed by ADR 0017's supplement.
const POLL_SITE_ID: &str = "linux-poll-read";

const SITE_SUPPLEMENTS: &[(&str, &str)] = &[
    (POLL_SITE_ID, POLL_SUPPLEMENT_ADR),
    ("linux-poll-mount", POLL_MOUNT_SUPPLEMENT_ADR),
];

/// The one crate classified `sites`: the crate whose directory holds the
/// OS site list.
const SITES_CRATE: &str = "ironafs-os";

/// Where each target's source lives, relative to the fuzz crate.
const TARGETS_DIR: &str = "fuzz_targets";

/// One way the registry and what it describes disagree.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Violation {
    /// A line of the registry this check cannot read.
    Registry(Refused),
    /// A file the check reads could not be read.
    Unreadable { file: String, error: String },
    /// The fuzz manifest's targets or a target's seeds, as `xtask fuzz`
    /// refuses them.
    Fuzz(super::Violation),
    /// The OS site list could not be read.
    SiteList(String),
    /// ADR 0008's appendix could not be read.
    Appendix(String),
    /// A supplement ADR's appendix could not be read or duplicated a site ID.
    SupplementAppendix { adr: &'static str, problem: String },
    /// A workspace member without a crate row.
    CrateWithoutRow { member: String },
    /// A crate row naming no workspace member.
    CrateNotMember { line: usize, name: String },
    /// A `decoders` crate without a decoder row.
    NoDecoder { krate: String },
    /// A decoder row whose crate is not classified `decoders`.
    DecoderCrate { line: usize, krate: String },
    /// A property row whose crate is not a classified workspace member.
    PropertyCrate { line: usize, krate: String },
    /// The crates classified `sites`, when they are not exactly the one.
    SitesCrate { found: Vec<String> },
    /// A decoder row whose source is not a tracked regular file under its
    /// crate's `src/`.
    DecoderPath { line: usize, path: String },
    /// A decoder row whose source has no line starting `pub fn <item>`.
    DecoderItem {
        line: usize,
        path: String,
        item: String,
    },
    /// An implemented site without a site row.
    SiteWithoutRow { id: String },
    /// A site row naming no implemented site.
    SiteNotImplemented { line: usize, id: String },
    /// A site row and ADR 0008's appendix disagree.
    AppendixMismatch { id: String, what: String },
    /// A decoder, site or property row whose target has no target row.
    UnregisteredTarget { line: usize, target: String },
    /// A decoder, site or property row whose target is not named for its crate.
    Misnamed {
        line: usize,
        target: String,
        prefix: String,
    },
    /// A `[[bin]]` without a target row.
    BinWithoutRow { target: String },
    /// A target row naming no `[[bin]]`.
    RowWithoutBin { line: usize, target: String },
    /// A target row named by no decoder, site or property row, or by more than one.
    Unpaired { target: String, rows: usize },
    /// A target's `[[bin]]` path that is not its own tracked source.
    BinPath { target: String, path: String },
    /// A directory under the seeds named for no registered target.
    StraySeeds { name: String },
    /// A target whose seeds do not meet its bound (D9).
    Bound { target: String, gap: Gap },
}

/// How a target's seeds miss its bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gap {
    /// No tracked seed of exactly this many bytes.
    NoSeedOf(u64),
    /// A tracked seed longer than this many bytes.
    LongerThan(u64),
}

impl fmt::Display for Violation {
    #[expect(
        clippy::too_many_lines,
        reason = "the match specifies one diagnostic for each manifest violation"
    )]
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let file = registry::FILE;
        match self {
            Self::Registry(refused) => write!(formatter, "{refused}"),
            Self::Unreadable { file, error } => write!(formatter, "{file}: cannot read: {error}"),
            Self::Fuzz(violation) => write!(formatter, "{violation}"),
            Self::SiteList(problem) => write!(formatter, "{problem}"),
            Self::Appendix(problem) => write!(
                formatter,
                "{APPENDIX_ADR}: its appendix cannot be read: {problem}"
            ),
            Self::SupplementAppendix { adr, problem } => {
                write!(formatter, "{adr}: its appendix cannot be read: {problem}")
            }
            Self::CrateWithoutRow { member } => write!(
                formatter,
                "{file}: the workspace member {member} has no crate row"
            ),
            Self::CrateNotMember { line, name } => write!(
                formatter,
                "{file}:{line}: the crate row {name} names no workspace member"
            ),
            Self::NoDecoder { krate } => write!(
                formatter,
                "{file}: {krate} is classified decoders but declares no decoder row"
            ),
            Self::DecoderCrate { line, krate } => write!(
                formatter,
                "{file}:{line}: a decoder row of {krate}, which is not classified decoders"
            ),
            Self::PropertyCrate { line, krate } => write!(
                formatter,
                "{file}:{line}: the property row's crate {krate} must be a workspace member with a crate row"
            ),
            Self::SitesCrate { found } => write!(
                formatter,
                "{file}: the crates classified sites are [{}], not {SITES_CRATE} alone",
                found.join(", ")
            ),
            Self::DecoderPath { line, path } => write!(
                formatter,
                "{file}:{line}: {path} is not a tracked regular file under its crate's src/"
            ),
            Self::DecoderItem { line, path, item } => write!(
                formatter,
                "{file}:{line}: {path} has no line starting pub fn {item}( or pub fn {item}<: \
                 a renamed or moved decoder needs its row updated"
            ),
            Self::SiteWithoutRow { id } => write!(
                formatter,
                "{file}: the implemented site {id} has no site row"
            ),
            Self::SiteNotImplemented { line, id } => write!(
                formatter,
                "{file}:{line}: the site row {id} names no implemented site"
            ),
            Self::AppendixMismatch { id, what } => write!(
                formatter,
                "{file}: the site {id} disagrees with {APPENDIX_ADR}'s appendix: {what}"
            ),
            Self::UnregisteredTarget { line, target } => write!(
                formatter,
                "{file}:{line}: the target {target} has no target row"
            ),
            Self::Misnamed {
                line,
                target,
                prefix,
            } => write!(
                formatter,
                "{file}:{line}: the target {target} needs the prefix {prefix} and a subject \
                 (coding standards rule 20)"
            ),
            Self::BinWithoutRow { target } => write!(
                formatter,
                "{FUZZ_DIR}/{MANIFEST}: the target {target} has no target row in {file}"
            ),
            Self::RowWithoutBin { line, target } => write!(
                formatter,
                "{file}:{line}: the target {target} is no [[bin]] of {FUZZ_DIR}/{MANIFEST}"
            ),
            Self::Unpaired { target, rows } => write!(
                formatter,
                "{file}: the target {target} is named by {rows} decoder, site or property rows, not one"
            ),
            Self::BinPath { target, path } => write!(
                formatter,
                "{FUZZ_DIR}/{MANIFEST}: the target {target}'s path {path} is not \
                 {TARGETS_DIR}/{target}.rs as a tracked regular file"
            ),
            Self::StraySeeds { name } => write!(
                formatter,
                "{FUZZ_DIR}/{SEEDS}/{name}: a seed directory named for no registered target"
            ),
            Self::Bound { target, gap } => match gap {
                Gap::NoSeedOf(n) => write!(
                    formatter,
                    "{target}: no tracked seed of exactly {n} bytes, which its bound needs \
                     (testing.md D9)"
                ),
                Gap::LongerThan(n) => write!(
                    formatter,
                    "{target}: a tracked seed longer than {n} bytes, which its bound allows \
                     (testing.md D9)"
                ),
            },
        }
    }
}

/// One row of ADR 0008's appendix.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct AppendixRow {
    pub(crate) id: String,
    pub(crate) target: SiteTarget,
    pub(crate) bound: Option<Bound>,
}

/// The rows of ADR 0008's appendix: the table under its heading, four
/// columns (site ID, classification, fixture bound, reason), each ID and
/// classification a code span; a target's bound a code span such as
/// `` `cap 63` ``, a `none` site's `—` with its reason.
///
/// # Errors
///
/// Returns the first thing it cannot read, or a table with no row.
pub(crate) fn appendix(adr: &str) -> Result<Vec<AppendixRow>, String> {
    appendix_under(adr, APPENDIX)
}

/// Reads an appendix table under `heading` in the four-column format of
/// ADR 0008 and its supplements.
///
/// # Errors
///
/// Returns the first thing it cannot read, or a table with no row.
pub(crate) fn appendix_under(adr: &str, heading: &str) -> Result<Vec<AppendixRow>, String> {
    let mut rows: Vec<AppendixRow> = Vec::new();
    let mut inside = false;
    for (line, text) in (1..).zip(adr.lines()) {
        if text.starts_with("# ") || text.starts_with("## ") {
            inside = text == heading;
            continue;
        }
        if !inside || !text.starts_with('|') {
            continue;
        }
        let cells = split_cells(text);
        let separator = cells
            .iter()
            .all(|cell| !cell.is_empty() && cell.chars().all(|c| c == '-' || c == ':'));
        if separator || cells.first().is_some_and(|cell| cell == "Site ID") {
            continue;
        }
        let [id, class, bound, reason] = cells.as_slice() else {
            return Err(format!("line {line} has {} columns, not 4", cells.len()));
        };
        let span = |cell: &str| {
            cell.strip_prefix('`')
                .and_then(|inner| inner.strip_suffix('`'))
                .filter(|inner| !inner.is_empty() && !inner.contains('`'))
                .map(str::to_owned)
                .ok_or_else(|| format!("line {line}: {cell:?} is not a code span"))
        };
        let id = span(id)?;
        if rows.iter().any(|row| row.id == id) {
            return Err(format!("line {line}: the site {id} appears twice"));
        }
        let (target, bound) = match span(class)?.as_str() {
            "none" if bound == "—" && !reason.is_empty() => {
                (SiteTarget::None(reason.clone()), None)
            }
            "none" => {
                return Err(format!(
                    "line {line}: a none site needs the bound — and a reason"
                ));
            }
            target => {
                let spelled = span(bound)?;
                let parsed = spelled
                    .split_once(' ')
                    .and_then(|(kind, value)| registry::parse_bound(kind, value).ok())
                    .ok_or_else(|| format!("line {line}: {spelled:?} is not a bound"))?;
                (SiteTarget::Target(target.to_owned()), Some(parsed))
            }
        };
        rows.push(AppendixRow { id, target, bound });
    }
    if rows.is_empty() {
        return Err(format!("no table under \"{heading}\""));
    }
    Ok(rows)
}

/// Whether `source` has a line that, trimmed, starts `pub fn <item>`
/// followed by `(` or `<`: a text anchor, not proof the target calls it.
pub(crate) fn has_anchor(source: &str, item: &str) -> bool {
    let start = format!("pub fn {item}");
    source.lines().any(|line| {
        line.trim()
            .strip_prefix(&start)
            .is_some_and(|rest| rest.starts_with('(') || rest.starts_with('<'))
    })
}

/// How seeds of the lengths `sizes` miss `bound` (D9): for `cap N`, seeds
/// of N and N+1 bytes and none longer; for `fixed_width N`, a seed of N
/// bytes and none longer.
pub(crate) fn seed_gaps(bound: Bound, sizes: &[u64]) -> Vec<Gap> {
    let (needed, longest): (Vec<u64>, u64) = match bound {
        Bound::Cap(n) => {
            let above = n.saturating_add(1);
            (vec![n, above], above)
        }
        Bound::FixedWidth(n) => (vec![n], n),
    };
    let mut gaps: Vec<Gap> = needed
        .into_iter()
        .filter(|size| !sizes.contains(size))
        .map(Gap::NoSeedOf)
        .collect();
    if sizes.iter().any(|size| *size > longest) {
        gaps.push(Gap::LongerThan(longest));
    }
    gaps
}

/// One target's line of the census.
#[derive(Debug)]
struct TargetCensus {
    name: String,
    bound: Bound,
    seeds: usize,
}

/// What the registry declares, once every check passed.
#[derive(Debug)]
pub(crate) struct Census {
    crates: Vec<(String, &'static str)>,
    decoders: Vec<(String, String, String)>,
    properties: Vec<(String, String, String)>,
    sites: Vec<(String, String)>,
    targets: Vec<TargetCensus>,
}

impl Census {
    fn write(&self, output: &mut impl Write) -> std::io::Result<()> {
        for (name, class) in &self.crates {
            writeln!(output, "{CHECK}: crate {name}: {class}")?;
        }
        for (krate, item, target) in &self.decoders {
            writeln!(output, "{CHECK}: decoder {krate} {item}: {target}")?;
        }
        for (krate, target, reason) in &self.properties {
            writeln!(output, "{CHECK}: property {krate}: {target} ({reason})")?;
        }
        for (id, target) in &self.sites {
            writeln!(output, "{CHECK}: site {id}: {target}")?;
        }
        for target in &self.targets {
            writeln!(
                output,
                "{CHECK}: target {}: {}, {} tracked seeds",
                target.name, target.bound, target.seeds
            )?;
        }
        let seeds: usize = self.targets.iter().map(|target| target.seeds).sum();
        writeln!(
            output,
            "{CHECK}: {} crates, {} decoders, {} properties, {} sites, {} targets with {seeds} tracked seeds \
             reconcile with {}",
            self.crates.len(),
            self.decoders.len(),
            self.properties.len(),
            self.sites.len(),
            self.targets.len(),
            registry::FILE
        )
    }
}

/// Reads `path` under `root`, or records why it cannot.
fn read(root: &Path, path: &str, violations: &mut Vec<Violation>) -> Option<String> {
    match fs::read_to_string(root.join(path)) {
        Ok(text) => Some(text),
        Err(error) => {
            violations.push(Violation::Unreadable {
                file: path.to_owned(),
                error: error.to_string(),
            });
            None
        }
    }
}

/// Whether `path`, relative to `dir`, is one regular file git's index holds
/// as the working tree has it.
fn tracked_regular(dir: &Path, path: &Path) -> Result<bool, Error> {
    let tracked = git_ls_files(dir, &["--stage"], path)?;
    let stray = git_ls_files(dir, &["--others", "--modified"], path)?;
    Ok(seed_list("", &tracked, &stray).is_ok_and(|files| files == [path]))
}

/// Whether `path` is a plain relative path: no root, no `..`, no `.`.
fn plain(path: &Path) -> bool {
    path.components()
        .all(|component| matches!(component, Component::Normal(_)))
}

/// The registry's judgement of the repository under `root`, whose workspace
/// members are `members`: the census, or every violation. The planted
/// self-test and the real run both come here.
///
/// # Errors
///
/// Returns an error if git cannot run or a seed's size cannot be read.
pub(crate) fn check(
    root: &Path,
    members: &[String],
) -> Result<Result<Census, Vec<Violation>>, Error> {
    let mut violations = Vec::new();
    let Some(text) = read(root, registry::FILE, &mut violations) else {
        return Ok(Err(violations));
    };
    let registry = match registry::parse(&text) {
        Ok(registry) => registry,
        Err(refused) => {
            return Ok(Err(refused.into_iter().map(Violation::Registry).collect()));
        }
    };
    check_crates(&registry, members, &mut violations);
    check_decoders(root, &registry, &mut violations)?;
    check_sites(root, &registry, &mut violations)?;
    check_pairs(&registry, &mut violations);
    let fuzz_dir = root.join(FUZZ_DIR);
    check_bins(root, &fuzz_dir, &registry, &mut violations)?;
    let targets = check_seeds(&fuzz_dir, &registry, &mut violations)?;
    if !violations.is_empty() {
        return Ok(Err(violations));
    }
    Ok(Ok(Census {
        crates: registry
            .crates
            .iter()
            .map(|row| (row.name.clone(), row.class.name()))
            .collect(),
        decoders: registry
            .decoders
            .iter()
            .map(|row| (row.krate.clone(), row.item.clone(), row.target.clone()))
            .collect(),
        properties: registry
            .properties
            .iter()
            .map(|row| (row.krate.clone(), row.target.clone(), row.reason.clone()))
            .collect(),
        sites: registry
            .sites
            .iter()
            .map(|row| {
                let target = match &row.target {
                    SiteTarget::Target(target) => target.clone(),
                    SiteTarget::None(_) => "none".to_owned(),
                };
                (row.id.clone(), target)
            })
            .collect(),
        targets,
    }))
}

/// Items 1 and 2: the crate rows against the members, and the decoder and
/// site classifications.
fn check_crates(registry: &Registry, members: &[String], violations: &mut Vec<Violation>) {
    for member in members {
        if !registry.crates.iter().any(|row| row.name == *member) {
            violations.push(Violation::CrateWithoutRow {
                member: member.clone(),
            });
        }
    }
    for row in &registry.crates {
        if !members.contains(&row.name) {
            violations.push(Violation::CrateNotMember {
                line: row.line,
                name: row.name.clone(),
            });
        }
        if row.class == Classification::Decoders
            && !registry
                .decoders
                .iter()
                .any(|decoder| decoder.krate == row.name)
        {
            violations.push(Violation::NoDecoder {
                krate: row.name.clone(),
            });
        }
    }
    for decoder in &registry.decoders {
        let decoders = registry
            .crates
            .iter()
            .any(|row| row.name == decoder.krate && row.class == Classification::Decoders);
        if !decoders {
            violations.push(Violation::DecoderCrate {
                line: decoder.line,
                krate: decoder.krate.clone(),
            });
        }
    }
    for property in &registry.properties {
        if !(members.contains(&property.krate)
            && registry.crates.iter().any(|row| row.name == property.krate))
        {
            violations.push(Violation::PropertyCrate {
                line: property.line,
                krate: property.krate.clone(),
            });
        }
    }
    let sites: Vec<String> = registry
        .crates
        .iter()
        .filter(|row| row.class == Classification::Sites)
        .map(|row| row.name.clone())
        .collect();
    if sites != [SITES_CRATE] {
        violations.push(Violation::SitesCrate { found: sites });
    }
}

/// Item 3: each decoder row's source and anchor.
fn check_decoders(
    root: &Path,
    registry: &Registry,
    violations: &mut Vec<Violation>,
) -> Result<(), Error> {
    for decoder in &registry.decoders {
        let path = Path::new(&decoder.path);
        let under = path.starts_with(Path::new("crates").join(&decoder.krate).join("src"));
        if !(under && plain(path) && tracked_regular(root, path)?) {
            violations.push(Violation::DecoderPath {
                line: decoder.line,
                path: decoder.path.clone(),
            });
            continue;
        }
        let Some(source) = read(root, &decoder.path, violations) else {
            continue;
        };
        if !has_anchor(&source, &decoder.item) {
            violations.push(Violation::DecoderItem {
                line: decoder.line,
                path: decoder.path.clone(),
                item: decoder.item.clone(),
            });
        }
    }
    Ok(())
}

/// Items 4 and 4a: the site rows against the implemented sites and
/// against ADR 0008's appendix and the supplements of implemented sites.
fn check_sites(
    root: &Path,
    registry: &Registry,
    violations: &mut Vec<Violation>,
) -> Result<(), Error> {
    let implemented = check_implemented_sites(root, registry, violations)?;
    let Some(adr) = read(root, APPENDIX_ADR, violations) else {
        return Ok(());
    };
    let mut rows = match appendix(&adr) {
        Ok(rows) => rows,
        Err(problem) => {
            violations.push(Violation::Appendix(problem));
            return Ok(());
        }
    };
    for &(site, adr) in SITE_SUPPLEMENTS {
        if implemented.iter().any(|id| id == site)
            && !merge_supplement(root, site, adr, &mut rows, violations)
        {
            return Ok(());
        }
    }
    let mismatch = |id: &str, what: String| Violation::AppendixMismatch {
        id: id.to_owned(),
        what,
    };
    for row in &rows {
        if !registry.sites.iter().any(|site| site.id == row.id) {
            violations.push(mismatch(&row.id, "it has no site row".to_owned()));
        }
    }
    for site in &registry.sites {
        let Some(row) = rows.iter().find(|row| row.id == site.id) else {
            violations.push(mismatch(&site.id, "it is not in the appendix".to_owned()));
            continue;
        };
        match (&site.target, &row.target) {
            (SiteTarget::None(found), SiteTarget::None(expected)) => {
                if found != expected {
                    violations.push(mismatch(
                        &site.id,
                        format!("its reason is {found:?}, the appendix's is {expected:?}"),
                    ));
                }
            }
            (SiteTarget::Target(found), SiteTarget::Target(expected)) if found == expected => {
                let registered = registry.bound(found);
                if registered.is_some() && registered != row.bound {
                    violations.push(mismatch(
                        &site.id,
                        format!(
                            "{found}'s bound is {}, the appendix's is {}",
                            shown(registered),
                            shown(row.bound)
                        ),
                    ));
                }
            }
            (found, expected) => violations.push(mismatch(
                &site.id,
                format!(
                    "it is classified {}, the appendix says {}",
                    classification(found),
                    classification(expected)
                ),
            )),
        }
    }
    Ok(())
}

fn check_implemented_sites(
    root: &Path,
    registry: &Registry,
    violations: &mut Vec<Violation>,
) -> Result<Vec<String>, Error> {
    let crate_dir = root.join("crates").join(SITES_CRATE);
    match os::read_inventory(root, &crate_dir) {
        Ok(Ok(sites)) => {
            let implemented: Vec<&str> = sites
                .rows
                .iter()
                .filter(|row| row.implemented())
                .map(|row| row.id.as_str())
                .collect();
            for id in &implemented {
                if !registry.sites.iter().any(|row| row.id == *id) {
                    violations.push(Violation::SiteWithoutRow {
                        id: (*id).to_owned(),
                    });
                }
            }
            for row in &registry.sites {
                if !implemented.contains(&row.id.as_str()) {
                    violations.push(Violation::SiteNotImplemented {
                        line: row.line,
                        id: row.id.clone(),
                    });
                }
            }
            Ok(implemented.into_iter().map(str::to_owned).collect())
        }
        Ok(Err(found)) => {
            violations.extend(
                found
                    .into_iter()
                    .map(|problem| Violation::SiteList(problem.to_string())),
            );
            Ok(Vec::new())
        }
        Err(Error::PathIo { path, source, .. }) => {
            violations.push(Violation::Unreadable {
                file: path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .display()
                    .to_string(),
                error: source.to_string(),
            });
            Ok(Vec::new())
        }
        Err(error) => Err(error),
    }
}

fn merge_supplement(
    root: &Path,
    site: &str,
    adr: &'static str,
    rows: &mut Vec<AppendixRow>,
    violations: &mut Vec<Violation>,
) -> bool {
    let Some(supplement) = read(root, adr, violations) else {
        return false;
    };
    match appendix_under(&supplement, POLL_SUPPLEMENT_APPENDIX) {
        Ok(extra) => {
            let mut saw_site = false;
            for row in extra {
                if row.id != site {
                    violations.push(Violation::SupplementAppendix {
                        adr,
                        problem: format!("the supplement must hold only {site}, found {}", row.id),
                    });
                    continue;
                }
                saw_site = true;
                if rows.iter().any(|existing| existing.id == row.id) {
                    violations.push(Violation::SupplementAppendix {
                        adr,
                        problem: format!(
                            "the site {} appears in both {APPENDIX_ADR} and {adr}",
                            row.id
                        ),
                    });
                } else {
                    rows.push(row);
                }
            }
            if !saw_site {
                violations.push(Violation::SupplementAppendix {
                    adr,
                    problem: format!("the supplement is missing {site}"),
                });
            }
            true
        }
        Err(problem) => {
            violations.push(Violation::SupplementAppendix { adr, problem });
            false
        }
    }
}

fn classification(target: &SiteTarget) -> &str {
    match target {
        SiteTarget::Target(target) => target,
        SiteTarget::None(_) => "none",
    }
}

fn shown(bound: Option<Bound>) -> String {
    bound.map_or_else(|| "none".to_owned(), |bound| bound.to_string())
}

/// Items 5 and 6 (the pairing half): each decoder, site and property row's
/// target is registered and named for its crate, and each target row is
/// named by exactly one of them.
fn check_pairs(registry: &Registry, violations: &mut Vec<Violation>) {
    let site_prefix = format!("{SITES_CRATE}_");
    let named = registry
        .decoders
        .iter()
        .map(|row| (row.line, &row.target, format!("{}_", row.krate)))
        .chain(
            registry
                .properties
                .iter()
                .map(|row| (row.line, &row.target, format!("{}_", row.krate))),
        )
        .chain(registry.sites.iter().filter_map(|row| match &row.target {
            SiteTarget::Target(target) => Some((row.line, target, site_prefix.clone())),
            SiteTarget::None(_) => None,
        }));
    let mut uses: Vec<&String> = Vec::new();
    for (line, target, prefix) in named {
        uses.push(target);
        if registry.bound(target).is_none() {
            violations.push(Violation::UnregisteredTarget {
                line,
                target: target.clone(),
            });
        }
        if target.strip_prefix(&prefix).is_none_or(str::is_empty) {
            violations.push(Violation::Misnamed {
                line,
                target: target.clone(),
                prefix,
            });
        }
    }
    for row in &registry.targets {
        let rows = uses.iter().filter(|target| ***target == row.name).count();
        if rows != 1 {
            violations.push(Violation::Unpaired {
                target: row.name.clone(),
                rows,
            });
        }
    }
}

/// Items 6 (the binary half) and 7 (the sources): each `[[bin]]` against
/// the target rows, and each registered target's source.
fn check_bins(
    root: &Path,
    fuzz_dir: &Path,
    registry: &Registry,
    violations: &mut Vec<Violation>,
) -> Result<(), Error> {
    let Some(manifest) = read(root, &format!("{FUZZ_DIR}/{MANIFEST}"), violations) else {
        return Ok(());
    };
    let bins = match plan(&manifest).and_then(|_| bin_paths(&manifest)) {
        Ok(bins) => bins,
        Err(violation) => {
            violations.push(Violation::Fuzz(violation));
            return Ok(());
        }
    };
    for (name, _) in &bins {
        if registry.bound(name).is_none() {
            violations.push(Violation::BinWithoutRow {
                target: name.clone(),
            });
        }
    }
    for row in &registry.targets {
        let Some((_, path)) = bins.iter().find(|(name, _)| *name == row.name) else {
            violations.push(Violation::RowWithoutBin {
                line: row.line,
                target: row.name.clone(),
            });
            continue;
        };
        let expected = format!("{TARGETS_DIR}/{}.rs", row.name);
        if *path != expected || !tracked_regular(fuzz_dir, Path::new(path))? {
            violations.push(Violation::BinPath {
                target: row.name.clone(),
                path: path.clone(),
            });
        }
    }
    Ok(())
}

/// Items 7 (the seeds) and 8: each registered target's tracked seeds,
/// against its bound, and the seed directories named for no target.
/// Returns each target's census line.
fn check_seeds(
    fuzz_dir: &Path,
    registry: &Registry,
    violations: &mut Vec<Violation>,
) -> Result<Vec<TargetCensus>, Error> {
    let mut census = Vec::new();
    for row in &registry.targets {
        let found = match seeds(fuzz_dir, &row.name)? {
            Ok(found) if found.is_empty() => {
                violations.push(Violation::Fuzz(super::Violation::NoSeeds {
                    target: row.name.clone(),
                }));
                continue;
            }
            Ok(found) => found,
            Err(violation) => {
                violations.push(Violation::Fuzz(violation));
                continue;
            }
        };
        let mut sizes = Vec::new();
        for seed in &found {
            sizes.push(seed_size(fuzz_dir, seed)?);
        }
        violations.extend(
            seed_gaps(row.bound, &sizes)
                .into_iter()
                .map(|gap| Violation::Bound {
                    target: row.name.clone(),
                    gap,
                }),
        );
        census.push(TargetCensus {
            name: row.name.clone(),
            bound: row.bound,
            seeds: found.len(),
        });
    }
    for name in seed_dirs(fuzz_dir)? {
        if registry.bound(&name).is_none() {
            violations.push(Violation::StraySeeds { name });
        }
    }
    Ok(census)
}

/// The names under the seed directory, in the working tree or in git's
/// index.
fn seed_dirs(fuzz_dir: &Path) -> Result<BTreeSet<String>, Error> {
    let mut names = BTreeSet::new();
    let dir = fuzz_dir.join(SEEDS);
    if dir.is_dir() {
        for entry in fs::read_dir(&dir).map_err(Error::path_io("read seed directory", &dir))? {
            let entry = entry.map_err(Error::path_io("read seed directory", &dir))?;
            names.insert(entry.file_name().to_string_lossy().into_owned());
        }
    }
    let tracked = git_ls_files(fuzz_dir, &[], Path::new(SEEDS))?;
    for entry in tracked.split(|byte| *byte == 0) {
        let entry = String::from_utf8_lossy(entry);
        let name = Path::new(entry.as_ref())
            .strip_prefix(SEEDS)
            .ok()
            .and_then(|rest| rest.components().next())
            .map(|first| first.as_os_str().to_string_lossy().into_owned());
        names.extend(name);
    }
    Ok(names)
}

/// Checks this repository's registry, or with `self_test` proves on
/// planted repositories that each violation is caught.
///
/// # Errors
///
/// Returns every violation, or why the check could not run.
pub(crate) fn run(self_test: bool, output: &mut impl Write) -> Result<(), Error> {
    let workspace = metadata::load(None, &[])?;
    if self_test {
        return self_test::run(&workspace.target_dir, output);
    }
    let members: Vec<String> = workspace
        .members
        .iter()
        .map(|member| member.name.clone())
        .collect();
    match check(&workspace.root, &members)? {
        Ok(census) => census
            .write(output)
            .map_err(Error::io("report check-fuzz-manifest")),
        Err(violations) => Err(Error::rules(CHECK, &violations)),
    }
}
