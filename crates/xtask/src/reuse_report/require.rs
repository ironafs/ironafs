// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Check the pinned report and the verdicts on its ranked rows.

mod record;
mod rows;

use std::collections::BTreeSet;
use std::path::Path;

use super::{Error, Inventory, Rankings, Report, STRONG, diff, git_text, refusal, tree};
pub(crate) use record::heading;

fn merge_base(root: &Path, base: &str, head: &str) -> Result<String, Error> {
    let answer = git_text(root, &["merge-base", "--all", base, head])?;
    let id = answer.trim_end();
    if !crate::fuzz::is_git_id(id) {
        return Err(refusal(format!(
            "expected one merge base for {base} and {head}"
        )));
    }
    Ok(id.to_owned())
}

/// Require both endpoints of the reviewed diff to have the same scoped
/// trees as the pull request. That also proves the ranked rows at C are
/// identical, so the sections can share one set of required identities.
fn current(root: &Path, base: &str, start: &str, head: &str, commit: &str) -> Result<(), Error> {
    if commit == head {
        return Ok(());
    }
    if tree::resolve(root, commit)? != commit {
        return Err(refusal(format!("expected a commit ID for {commit}")));
    }
    tree::ancestor(root, commit, head)?;
    if let Some(path) = diff::paths(root, commit, head)?.scoped.first() {
        return Err(refusal(format!(
            "stale commit {commit}: {path} differs at {head}"
        )));
    }
    let then = merge_base(root, base, commit)?;
    if then != start
        && let Some(path) = diff::paths(root, &then, start)?.scoped.first()
    {
        return Err(refusal(format!(
            "stale merge base {then}: {path} differs at {start}"
        )));
    }
    Ok(())
}

/// Check text as delivered to the reviewer. The expected paths come from
/// name-status, and the expected sites from hunk intersections on each
/// side, before the report pairs, classifies or ranks anything.
pub(super) fn complete(
    inputs: &Inventory,
    paths: &diff::Paths,
    base: &str,
    head: &str,
    report: &Report,
) -> Result<Rankings, Error> {
    let mut rows = rows::read(&report.text, base, head)?;
    for path in &paths.scoped {
        if !rows.paths.contains(path) {
            return Err(refusal(format!("missing report path {path}")));
        }
        if crate::repository::rust(path) && !inputs.hunks.contains_key(path) {
            return Err(refusal(format!("missing diff hunks for {path}")));
        }
    }
    if let Some(path) = rows.paths.difference(&paths.scoped).next() {
        return Err(refusal(format!("unexpected report path {path}")));
    }
    if let Some(path) = inputs.paths.symmetric_difference(&paths.scoped).next() {
        return Err(refusal(format!("inconsistent diff input {path}")));
    }
    for (side, entries, unknown) in [
        ("base", &inputs.before, &mut rows.before),
        ("head", &inputs.after, &mut rows.after),
    ] {
        for entry in entries {
            let site = &entry.site;
            if !paths.scoped.contains(&site.path) {
                continue;
            }
            let hunks = inputs
                .hunks
                .get(&site.path)
                .ok_or_else(|| refusal(format!("missing diff hunks for {}", site.path)))?;
            let touched = if side == "base" {
                &hunks.before
            } else {
                &hunks.after
            };
            let id = site.identity();
            if !unknown.remove(&id) && touched.touches(site) && !rows.manual.contains(&site.path) {
                return Err(refusal(format!("missing {side} site {id}")));
            }
        }
        if let Some(id) = unknown.first() {
            return Err(refusal(format!("unexpected {side} site {id}")));
        }
    }
    rows.check_candidates(inputs)?;
    for id in report.ranked.keys().chain(rows.ranked.keys()) {
        if rows.ranked.get(id) != report.ranked.get(id) {
            return Err(refusal(format!("top candidate mismatch for {id}")));
        }
    }
    Ok(rows.ranked)
}

pub(super) fn check(root: &Path, scratch: &Path, base: &str, head: &str) -> Result<String, Error> {
    let base = tree::resolve(root, base)?;
    let head = tree::resolve(root, head)?;
    let start = merge_base(root, &base, &head)?;
    let paths = diff::paths(root, &start, &head)?;
    let inputs = tree::load(root, scratch, &start, Some(&head))?;
    let report = inputs.render(&start, &head)?;
    let wanted = complete(&inputs, &paths, &start, &head, &report)?;
    let prefix = format!("reuse-report --require: {start}..{head}");
    if wanted.is_empty() {
        return Ok(format!("{prefix}: no verdicts required\n"));
    }
    if paths.records.is_empty() {
        return Err(refusal("no added or modified docs/reviews/*.md record"));
    }
    let records = tree::reviews(root, scratch, &head, &paths.records)?;
    let mut commits = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for (path, contents) in &records {
        for section in record::sections(path, contents)? {
            if commits.insert(section.commit) {
                current(root, &base, &start, &head, section.commit)?;
            }
            for (label, id) in section.verdicts {
                let Some(top) = wanted.get(&id) else {
                    return Err(refusal(format!("{path}: unexpected verdict for {id}")));
                };
                if !seen.insert(id.clone()) {
                    return Err(refusal(format!("{path}: duplicate verdict for {id}")));
                }
                if label == "new"
                    && let Some((score, candidate)) = top
                    && *score >= STRONG
                {
                    return Err(refusal(format!(
                        "{path}: [new] for {id}: top candidate {candidate} scores {score} \
                         (threshold {STRONG}); use [reuses], [extends], [departure] or [finding]"
                    )));
                }
            }
        }
    }
    if commits.is_empty() {
        return Err(refusal(
            "missing Consistency pass section in changed review records",
        ));
    }
    if let Some(id) = wanted.keys().find(|id| !seen.contains(*id)) {
        return Err(refusal(format!("missing verdict for {id}")));
    }
    let count = seen.len();
    let suffix = if count == 1 { "" } else { "s" };
    Ok(format!("{prefix}: {count} verdict{suffix}\n"))
}
