// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read the published report. Candidate lines never supply a changed site.

use std::collections::BTreeSet;

use super::{Error, refusal};
use crate::reuse_report::{CAP, FLOOR, Rankings, score, tree};

#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct Rows {
    pub(super) paths: BTreeSet<String>,
    pub(super) manual: BTreeSet<String>,
    pub(super) before: BTreeSet<String>,
    pub(super) after: BTreeSet<String>,
    pub(super) ranked: Rankings,
    candidates: BTreeSet<String>,
}

/// Read the same three fields in an item, an origin, a candidate or a verdict.
pub(super) fn identity<'a>(location: &'a str, kind: &str, span: &str) -> Option<(&'a str, String)> {
    let (binding, name) = location.rsplit_once(' ')?;
    let (position, owner) = binding.rsplit_once(' ')?;
    let (path, line) = position.rsplit_once(':')?;
    let (start, end) = span.split_once("..")?;
    if name.is_empty()
        || owner.is_empty()
        || kind.is_empty()
        || line.parse::<usize>().ok()? == 0
        || start.parse::<usize>().ok()? >= end.parse::<usize>().ok()?
    {
        return None;
    }
    Some((path, format!("{location}\t{kind}\t{span}")))
}

impl Rows {
    fn row(&mut self, line: &str, ranking: &mut Option<String>) -> Option<()> {
        let fields: Vec<_> = line.split('\t').collect();
        if let [score, location, kind, span] = fields.as_slice() {
            let top = self.ranked.get_mut(ranking.as_ref()?)?;
            let score = score.strip_prefix("  ")?.parse::<usize>().ok()?;
            let (_, id) = identity(location, kind, span)?;
            if top.as_ref().is_none_or(|(best, _)| score > *best) {
                *top = Some((score, id.clone()));
            }
            self.candidates.insert(id);
            return Some(());
        }

        *ranking = None;
        if let ["manual", path] = fields.as_slice() {
            let path = tree::checked(path).ok()?;
            if !self.paths.insert(path.to_owned()) {
                return None;
            }
            self.manual.insert(path.to_owned());
            return Some(());
        }

        let [status, location, kind, span, bounds, origin @ ..] = fields.as_slice() else {
            return None;
        };
        let (path, id) = identity(location, kind, span)?;
        if self.manual.contains(path) {
            return None;
        }
        self.paths.insert(path.to_owned());
        bounds
            .strip_prefix(&format!("floor={FLOOR} cap={CAP} cut="))?
            .parse::<usize>()
            .ok()?;
        match (*status, origin) {
            ("added" | "removed" | "declaration", []) => {}
            ("moved" | "changed" | "declaration" | "context", [old, kind, span]) => {
                let (_, from) = identity(old.strip_prefix("from=")?, kind, span)?;
                if !self.before.insert(from) {
                    return None;
                }
            }
            _ => return None,
        }
        if matches!(*status, "added" | "changed") {
            self.ranked.insert(id.clone(), None);
            *ranking = Some(id.clone());
        }
        let side = if *status == "removed" {
            &mut self.before
        } else {
            &mut self.after
        };
        side.insert(id).then_some(())
    }

    pub(super) fn check_candidates(&mut self, inputs: &super::Inventory) -> Result<(), Error> {
        if self.candidates.is_empty() {
            return Ok(());
        }
        for entry in &inputs.after {
            self.candidates.remove(&entry.site.identity());
        }
        if let Some(id) = self.candidates.first() {
            return Err(refusal(format!("unexpected candidate {id}")));
        }
        Ok(())
    }
}

pub(super) fn read(text: &str, base: &str, head: &str) -> Result<Rows, Error> {
    let body = text
        .strip_prefix(&format!("# {base}..{head}\n"))
        .ok_or_else(|| refusal(format!("expected report range {base}..{head}")))?;
    let body = body
        .strip_prefix(&score::legend())
        .ok_or_else(|| refusal("invalid report legend"))?;
    if !text.ends_with('\n') {
        return Err(refusal("truncated report row"));
    }
    let mut rows = Rows::default();
    let mut ranking = None;
    for (index, line) in body.lines().enumerate() {
        rows.row(line, &mut ranking)
            .ok_or_else(|| refusal(format!("invalid report row {} after legend", index + 1)))?;
    }
    Ok(rows)
}
