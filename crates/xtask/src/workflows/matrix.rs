// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Expands literal GitHub Actions matrices and checks their execution venues.

use std::collections::{BTreeMap, BTreeSet};

use super::yaml::Node;

#[cfg(test)]
mod tests;

type Row<'a> = BTreeMap<&'a str, &'a str>;
const MAX_ROWS: usize = 256;
const MAX_DIMENSIONS: usize = 16;
const MAX_KEYS: usize = 32;
pub(super) const LABELS: &[&str] = &[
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
        identifier(key).ok()?;
        row.get(key).copied()
    } else if value.contains("${{") {
        None
    } else {
        Some(value)
    }
}

pub(super) fn identifier(key: &str) -> Result<&str, &'static str> {
    let mut bytes = key.bytes();
    if bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    {
        Ok(key)
    } else {
        Err("(13) invalid matrix identifier")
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
    let rules = node
        .seq()
        .ok_or("(13) matrix include/exclude must be a sequence")?;
    if rules.len() > MAX_ROWS {
        return Err("(13) matrix exceeds the include/exclude rule limit");
    }
    rules
        .iter()
        .map(|row| {
            let row = row
                .map()
                .filter(|row| !row.is_empty())
                .ok_or("(13) matrix include/exclude row must be a nonempty mapping")?;
            if row.len() > MAX_KEYS {
                return Err("(13) matrix row exceeds the key limit");
            }
            row.iter()
                .map(|(key, value)| Ok((identifier(key)?, literal(value)?)))
                .collect()
        })
        .collect()
}

/// Include entries can add to original products without overwriting an
/// original dimension. An unmatched inclusion adds a standalone row.
fn expand(matrix: &Node) -> Result<Vec<Row<'_>>, &'static str> {
    let matrix = matrix
        .map()
        .ok_or("(13) matrix must be a literal mapping")?;
    let axes = matrix
        .iter()
        .filter(|(key, _)| !matches!(key.as_str(), "include" | "exclude"));
    let dimensions = axes.clone().count();
    if dimensions > MAX_DIMENSIONS {
        return Err("(13) matrix exceeds the dimension limit");
    }
    let mut rows = vec![Row::new()];
    for (key, dimension) in axes {
        let key = identifier(key)?;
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
        if let [value] = values {
            let value = literal(value)?;
            for row in &mut rows {
                row.insert(key, value);
            }
            continue;
        }
        let mut product = Vec::new();
        for value in values {
            let value = literal(value)?;
            for row in &rows {
                let mut row = row.clone();
                row.insert(key, value);
                product.push(row);
            }
        }
        rows = product;
    }
    if dimensions == 0 {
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
    for rule in rules(matrix, "include")? {
        let mut matched = false;
        for (before, row) in original.iter().zip(&mut rows) {
            if rule
                .iter()
                .all(|(key, value)| before.get(key).is_none_or(|entry| entry == value))
            {
                let new_keys = rule.keys().filter(|key| !row.contains_key(*key)).count();
                if row.len() + new_keys > MAX_KEYS {
                    return Err("(13) matrix row exceeds the key limit");
                }
                row.extend(&rule);
                matched = true;
            }
        }
        if !matched {
            if rows.len() == MAX_ROWS {
                return Err("(13) matrix exceeds the runner row limit");
            }
            rows.push(rule);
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
