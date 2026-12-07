// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Expands literal GitHub Actions matrices and checks their execution venues.

use std::collections::{BTreeMap, BTreeSet};

use super::yaml::Node;

#[cfg(test)]
mod tests;

type Row<'a> = BTreeMap<&'a str, &'a str>;
const MAX_ROWS: usize = 256;
const LABELS: &[&str] = &[
    "ubuntu-24.04",
    "ubuntu-24.04-arm",
    "ubuntu-26.04",
    "ubuntu-26.04-arm",
];

pub(super) fn check(job: &Node) -> Result<(), &'static str> {
    let rows = match job.get("strategy") {
        None => vec![Row::new()],
        Some(strategy) => expand(strategy.get("matrix").ok_or("(13) missing matrix")?)?,
    };
    let runner = job
        .get("runs-on")
        .and_then(Node::scalar)
        .ok_or("(13) runner label must be a single literal or matrix selector")?;
    for row in rows {
        let label = resolve(runner, &row).ok_or("(13) runner label does not resolve")?;
        if !LABELS.contains(&label) {
            return Err("(13) runner label is outside the measured set");
        }
        if let Some(container) = job.get("container") {
            let image = container
                .get("image")
                .or_else(|| container.scalar().map(|_| container))
                .and_then(Node::scalar)
                .and_then(|image| resolve(image, &row))
                .ok_or("(13) container image does not resolve")?;
            let expected = match label {
                "ubuntu-24.04" => {
                    "docker.io/library/almalinux:8@sha256:974135fa35c47f8406ae9f81e8479fe0c372bdd64244a48770848466ceb694ce"
                }
                "ubuntu-24.04-arm" => {
                    "docker.io/library/almalinux:8@sha256:34a85f19e05e28243249d45dd3842621741a43b110865ca80575c9b4e083cc29"
                }
                _ => return Err("(13) container runner is outside the reviewed set"),
            };
            if image != expected {
                return Err("(13) container image is outside the reviewed set");
            }
        }
    }
    Ok(())
}

fn resolve<'a>(value: &'a str, row: &Row<'a>) -> Option<&'a str> {
    if let Some(key) = value
        .strip_prefix("${{ matrix.")
        .and_then(|rest| rest.strip_suffix(" }}"))
    {
        row.get(key).copied()
    } else if value.contains("${{") {
        None
    } else {
        Some(value)
    }
}

fn literal(node: &Node) -> Result<&str, &'static str> {
    node.scalar()
        .filter(|value| !value.contains("${{"))
        .ok_or("(13) matrix value must be literal")
}

fn rules<'a>(matrix: &'a BTreeMap<String, Node>, key: &str) -> Result<Vec<Row<'a>>, &'static str> {
    let Some(node) = matrix.get(key) else {
        return Ok(Vec::new());
    };
    node.seq()
        .ok_or("(13) matrix include/exclude must be a sequence")?
        .iter()
        .map(|row| {
            row.map()
                .filter(|row| !row.is_empty())
                .ok_or("(13) matrix include/exclude row must be a nonempty mapping")?
                .iter()
                .map(|(key, value)| Ok((key.as_str(), literal(value)?)))
                .collect()
        })
        .collect()
}

/// Include entries can add to original products without overwriting an
/// original dimension. An unmatched include adds a standalone row.
fn expand(matrix: &Node) -> Result<Vec<Row<'_>>, &'static str> {
    let matrix = matrix
        .map()
        .ok_or("(13) matrix must be a literal mapping")?;
    let mut rows = vec![Row::new()];
    let mut has_dimensions = false;
    for (key, dimension) in matrix
        .iter()
        .filter(|(key, _)| !matches!(key.as_str(), "include" | "exclude"))
    {
        has_dimensions = true;
        let values = dimension
            .seq()
            .ok_or("(13) matrix dimension must be a literal sequence")?;
        if values.is_empty() {
            return Err("(13) empty matrix dimension");
        }
        if rows
            .len()
            .checked_mul(values.len())
            .is_none_or(|count| count > MAX_ROWS)
        {
            return Err("(13) matrix exceeds the runner row limit");
        }
        let mut product = Vec::new();
        for value in values {
            let value = literal(value)?;
            for row in &rows {
                let mut row = row.clone();
                row.insert(key.as_str(), value);
                product.push(row);
            }
        }
        rows = product;
    }
    if !has_dimensions {
        rows.clear();
    }
    for excluded in rules(matrix, "exclude")? {
        rows.retain(|row| {
            !excluded
                .iter()
                .all(|(key, value)| row.get(key) == Some(value))
        });
    }
    let original = rows.clone();
    for include in rules(matrix, "include")? {
        let mut matched = false;
        for (before, row) in original.iter().zip(&mut rows) {
            if include
                .iter()
                .all(|(key, value)| before.get(key).is_none_or(|entry| entry == value))
            {
                row.extend(&include);
                matched = true;
            }
        }
        if !matched {
            if rows.len() == MAX_ROWS {
                return Err("(13) matrix exceeds the runner row limit");
            }
            rows.push(include);
        }
    }
    if rows.is_empty() {
        return Err("(13) matrix has no runner rows");
    }
    if rows.iter().collect::<BTreeSet<_>>().len() != rows.len() {
        return Err("(13) duplicate matrix row");
    }
    Ok(rows)
}
