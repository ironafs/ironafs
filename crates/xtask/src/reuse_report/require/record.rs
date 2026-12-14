// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The line-oriented review record format. Keep examples out of the pass.

use super::{Error, refusal};
use crate::{trailers::in_fenced_code, workflows::is_oid};

#[cfg(test)]
mod tests;

pub(super) struct Section<'a> {
    pub(super) commit: &'a str,
    pub(super) verdicts: Vec<(&'a str, String)>,
}

/// ATX headings permit up to three spaces of indentation and an optional
/// closing run of hashes separated from the title by whitespace.
pub(crate) fn heading(line: &str) -> Option<(usize, &str)> {
    let start = line.trim_start_matches(' ');
    let rest = start.trim_start_matches('#');
    let level = start.len() - rest.len();
    if line.len() - start.len() > 3
        || !(1..=6).contains(&level)
        || !(rest.is_empty() || rest.starts_with([' ', '\t']))
    {
        return None;
    }
    let text = rest.trim_end_matches([' ', '\t']);
    let unmarked = text.trim_end_matches('#');
    let title = if unmarked.ends_with([' ', '\t']) {
        unmarked
    } else {
        text
    };
    Some((level, title.trim_matches([' ', '\t'])))
}

fn verdict(line: &str) -> Result<(&str, String), &'static str> {
    let (label, fields) = line.split_once("] ").ok_or("invalid verdict label")?;
    if !matches!(
        label,
        "reuses" | "extends" | "new" | "departure" | "finding"
    ) {
        return Err("invalid verdict label");
    }
    // A path may itself contain the separator. Look only after the two tabs.
    let (location, rest) = fields.split_once('\t').ok_or("missing verdict kind")?;
    let (kind, rest) = rest.split_once('\t').ok_or("missing verdict span")?;
    let (span, _) = rest
        .split_once(" | ")
        .filter(|(_, text)| !text.trim().is_empty())
        .ok_or("missing verdict text")?;
    super::rows::identity(location, kind, span)
        .map(|(_, id)| (label, id))
        .ok_or("invalid verdict identity")
}

pub(super) fn sections<'a>(path: &str, contents: &'a str) -> Result<Vec<Section<'a>>, Error> {
    let mut sections = Vec::new();
    let mut open = None;
    let mut fence = None;
    let mut comment = false;
    for (index, line) in contents.lines().enumerate() {
        if comment || (fence.is_none() && line.trim_start().starts_with("<!--")) {
            comment = !line.contains("-->");
            continue;
        }
        if in_fenced_code(&mut fence, line) {
            continue;
        }
        let error = |why: &str| refusal(format!("{path}:{}: {why}", index + 1));
        if let Some((level, title)) = heading(line) {
            if open.is_some_and(|depth| level <= depth) {
                open = None;
            }
            if matches!(level, 2 | 3) && title == "Consistency pass" {
                open = Some(level);
                sections.push(Section {
                    commit: "",
                    verdicts: Vec::new(),
                });
            }
            continue;
        }
        if open.is_none() {
            continue;
        }
        let section = sections
            .last_mut()
            .ok_or_else(|| error("missing section"))?;
        if line.starts_with("Commit:") {
            if !section.commit.is_empty() {
                return Err(error("duplicate Commit: line"));
            }
            section.commit = line
                .strip_prefix("Commit: ")
                .filter(|id| is_oid(id))
                .ok_or_else(|| error("expected Commit: followed by 40 lowercase hex digits"))?;
        } else if let Some(item) = line.strip_prefix("- [") {
            section.verdicts.push(verdict(item).map_err(error)?);
        } else if line.starts_with("added\t") || line.starts_with("changed\t") {
            return Err(error("report row without a verdict"));
        }
    }
    if sections.iter().any(|s| s.commit.is_empty()) {
        return Err(refusal(format!(
            "{path}: missing Commit: line in Consistency pass"
        )));
    }
    Ok(sections)
}
