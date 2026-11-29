// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The workflow structure needed to prove a test selection. Shell is read
//! separately, after the job, step and runner for a row are known.

use std::collections::{BTreeMap, BTreeSet};

use super::shell::{self, Invocation};

type Values<'a> = BTreeMap<&'a str, &'a str>;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Site {
    job: String,
    step: String,
    line: usize,
}

impl std::fmt::Display for Site {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} / {}", self.job, self.step)
    }
}

#[derive(Debug)]
pub(super) struct Selection {
    pub(super) site: Site,
    pub(super) target: String,
    pub(super) ordinal: usize,
    pub(super) invocation: Invocation,
}

#[derive(Clone, Copy)]
struct Line<'a> {
    number: usize,
    text: &'a str,
}

impl Line<'_> {
    fn indent(self) -> usize {
        self.text.len() - self.text.trim_start_matches(' ').len()
    }
}

#[derive(Clone, Copy)]
struct Field<'a> {
    value: &'a str,
    children: &'a [Line<'a>],
}

type Fields<'a> = BTreeMap<&'a str, Field<'a>>;

pub(super) fn selections(text: &str) -> Result<Vec<Selection>, String> {
    let lines: Vec<_> = text
        .lines()
        .enumerate()
        .map(|(i, text)| Line {
            number: i + 1,
            text,
        })
        .collect();
    let top = fields(&lines, 0)?;
    let events = events(required(&top, "on")?)?;
    let jobs = required(&top, "jobs")?;
    let jobs = block_fields(jobs, 2)?;
    if jobs.is_empty() {
        return Err("workflow has no jobs".to_owned());
    }
    let mut anchors = BTreeMap::new();
    let mut selections = Vec::new();
    let mut jobs: Vec<_> = jobs.into_iter().collect();
    jobs.sort_by_key(|(_, field)| field.children.first().map(|line| line.number));
    for (id, job) in jobs {
        let job = block_fields(job, 4)?;
        let Some(step_list) = job.get("steps") else {
            continue;
        };
        for step in steps(*step_list, &mut anchors)? {
            let Some(script) = step.fields.get("run") else {
                continue;
            };
            let script = run_block(*script)?;
            if !shell::may_select(&script) {
                continue;
            }
            let name = step.fields.get("name").map_or_else(
                || format!("line {}", step.line),
                |field| field.value.to_owned(),
            );
            let site = Site {
                job: id.to_owned(),
                step: name,
                line: step.line,
            };
            let problem = |why: &str| format!("workflow line {} ({site}): {why}", site.line);
            if job.contains_key("needs")
                || job
                    .get("if")
                    .is_some_and(|field| field.value.contains("matrix."))
            {
                return Err(problem(
                    "unsupported job dependencies or matrix condition on a job",
                ));
            }
            let rows = rows(&job).map_err(|why| problem(&why))?;
            for row in rows {
                let mut eligible = false;
                for event in &events {
                    if applies(job.get("if"), &Values::new(), event).map_err(|why| problem(&why))?
                        && applies(step.fields.get("if"), &row, event)
                            .map_err(|why| problem(&why))?
                    {
                        eligible = true;
                    }
                }
                if !eligible {
                    continue;
                }
                let runner =
                    expand(required(&job, "runs-on")?.value, &row).map_err(|why| problem(&why))?;
                let host = runner_target(runner)
                    .ok_or_else(|| problem(&format!("unsupported runner {runner}")))?;
                let env =
                    environment([&top, &job, &step.fields], &row).map_err(|why| problem(&why))?;
                for (ordinal, invocation) in shell::invocations(&script, &env)
                    .map_err(|why| problem(&why))?
                    .into_iter()
                    .enumerate()
                {
                    let target = invocation.target.as_deref().unwrap_or(host);
                    // The supported workflow runs its own architecture and
                    // OS. The musl lanes use the same host with musl.
                    let host_arch = host.split('-').next();
                    if target.split('-').next() != host_arch || target_os(target) != target_os(host)
                    {
                        return Err(problem(&format!("target {target} cannot run on {runner}")));
                    }
                    selections.push(Selection {
                        target: target.to_owned(),
                        site: site.clone(),
                        ordinal,
                        invocation,
                    });
                }
            }
        }
    }
    Ok(selections)
}

fn environment(
    scopes: [&Fields<'_>; 3],
    row: &Values<'_>,
) -> Result<BTreeMap<String, String>, String> {
    let mut env = BTreeMap::new();
    for scope in scopes {
        let defaults = scope
            .get("defaults")
            .map(|field| mapping(*field))
            .transpose()?;
        let defaults = defaults
            .as_ref()
            .and_then(|fields| fields.get("run"))
            .map(|field| mapping(*field))
            .transpose()?;
        let setting = |key| {
            scope
                .get(key)
                .or_else(|| defaults.as_ref().and_then(|fields| fields.get(key)))
        };
        if setting("working-directory")
            .is_some_and(|field| !matches!(scalar(field.value), "." | "./"))
        {
            return Err("unsupported working-directory for test selection".to_owned());
        }
        if setting("shell").is_some_and(|field| !matches!(scalar(field.value), "bash" | "sh")) {
            return Err("unsupported shell for test selection".to_owned());
        }
        if let Some(field) = scope.get("env") {
            for (name, value) in mapping(*field)? {
                match name {
                    "TARGET" | "CARGO_BUILD_TARGET" => {
                        env.insert(name.to_owned(), expand(value.value, row)?.to_owned());
                    }
                    "RUSTFLAGS"
                    | "CARGO_ENCODED_RUSTFLAGS"
                    | "RUSTC"
                    | "RUSTC_WRAPPER"
                    | "NEXTEST_PROFILE"
                    | "NEXTEST_FILTER_EXPR" => {
                        return Err(format!(
                            "unsupported test-selection environment variable {name}"
                        ));
                    }
                    _ => (),
                }
            }
        }
    }
    Ok(env)
}

fn target_os(target: &str) -> Option<&str> {
    target.split('-').nth(2)
}

fn runner_target(runner: &str) -> Option<&'static str> {
    match runner {
        "ubuntu-24.04" | "ubuntu-26.04" => Some("x86_64-unknown-linux-gnu"),
        "ubuntu-24.04-arm" | "ubuntu-26.04-arm" => Some("aarch64-unknown-linux-gnu"),
        "windows-2025" | "windows-2022" => Some("x86_64-pc-windows-msvc"),
        "macos-14" | "macos-15" | "macos-26" => Some("aarch64-apple-darwin"),
        _ => None,
    }
}

fn required<'a>(map: &Fields<'a>, key: &str) -> Result<Field<'a>, String> {
    map.get(key)
        .copied()
        .ok_or_else(|| format!("workflow is missing {key}"))
}

fn ignorable(line: Line<'_>) -> bool {
    let text = line.text.trim();
    text.is_empty() || text.starts_with('#')
}

fn split_field(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once(':')?;
    (!key.is_empty()
        && key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        && (value.is_empty() || value.starts_with(' ')))
    .then_some((key, value.trim()))
}

fn fields<'a>(lines: &'a [Line<'a>], indent: usize) -> Result<Fields<'a>, String> {
    let mut found = BTreeMap::new();
    let mut at = 0;
    while let Some(line) = lines.get(at).copied() {
        at += 1;
        if ignorable(line) {
            continue;
        }
        let (key, value) = line
            .text
            .get(indent..)
            .filter(|_| line.indent() == indent)
            .and_then(split_field)
            .ok_or_else(|| format!("unparsed workflow mapping at line {}", line.number))?;
        let end = end_of(lines, at, indent);
        if found
            .insert(
                key,
                Field {
                    value,
                    children: lines.get(at..end).unwrap_or_default(),
                },
            )
            .is_some()
        {
            return Err(format!(
                "duplicate workflow key {key} at line {}",
                line.number
            ));
        }
        at = end;
    }
    Ok(found)
}

fn end_of(lines: &[Line<'_>], start: usize, indent: usize) -> usize {
    lines
        .iter()
        .enumerate()
        .skip(start)
        .find(|(_, line)| !ignorable(**line) && line.indent() <= indent)
        .map_or(lines.len(), |(i, _)| i)
}

fn block_fields(field: Field<'_>, indent: usize) -> Result<Fields<'_>, String> {
    if !field.value.is_empty() {
        return Err(format!("unsupported workflow mapping {}", field.value));
    }
    fields(field.children, indent)
}

fn mapping(field: Field<'_>) -> Result<Fields<'_>, String> {
    let indent = field
        .children
        .iter()
        .find(|line| !ignorable(**line))
        .map_or(0, |line| line.indent());
    block_fields(field, indent)
}

/// A block list item contributes its first field on the dash's own line,
/// and its remaining fields at the following indentation.
type ListItem<'a> = (Line<'a>, &'a str, &'a [Line<'a>]);

fn items(field: Field<'_>) -> Result<Vec<ListItem<'_>>, String> {
    if !field.value.is_empty() {
        return Err(format!("unsupported workflow list {}", field.value));
    }
    let mut result = Vec::new();
    let mut at = 0;
    let mut indent = None;
    while let Some(line) = field.children.get(at).copied() {
        at += 1;
        if ignorable(line) {
            continue;
        }
        let indent = *indent.get_or_insert(line.indent());
        let first = line
            .text
            .get(indent..)
            .and_then(|text| text.strip_prefix("- "))
            .ok_or_else(|| format!("unparsed workflow list at line {}", line.number))?;
        let end = end_of(field.children, at, indent);
        result.push((line, first, field.children.get(at..end).unwrap_or_default()));
        at = end;
    }
    Ok(result)
}

fn item_fields<'a>(
    line: Line<'a>,
    first: &'a str,
    children: &'a [Line<'a>],
) -> Result<Fields<'a>, String> {
    let indent = line.indent() + 2;
    let mut fields = fields(children, indent)?;
    if !first.is_empty() {
        let (key, value) = split_field(first)
            .ok_or_else(|| format!("unparsed workflow item at line {}", line.number))?;
        let end = end_of(children, 0, indent);
        if fields
            .insert(
                key,
                Field {
                    value,
                    children: children.get(..end).unwrap_or_default(),
                },
            )
            .is_some()
        {
            return Err(format!(
                "duplicate workflow key {key} at line {}",
                line.number
            ));
        }
    }
    Ok(fields)
}

#[derive(Clone)]
struct Step<'a> {
    line: usize,
    fields: Fields<'a>,
}

fn steps<'a>(
    field: Field<'a>,
    anchors: &mut BTreeMap<&'a str, Step<'a>>,
) -> Result<Vec<Step<'a>>, String> {
    let mut steps = Vec::new();
    for (line, first, rest) in items(field)? {
        let step = if let Some(alias) = first.strip_prefix('*') {
            if rest.iter().any(|line| !ignorable(*line)) {
                return Err(format!(
                    "workflow step alias at line {} has extra fields",
                    line.number
                ));
            }
            let mut step = anchors
                .get(alias.trim())
                .cloned()
                .ok_or_else(|| format!("unknown workflow step alias {alias}"))?;
            step.line = line.number;
            step
        } else if let Some(anchor) = first.strip_prefix('&') {
            let step = Step {
                line: line.number,
                fields: item_fields(line, "", rest)?,
            };
            if anchors.insert(anchor.trim(), step.clone()).is_some() {
                return Err(format!("duplicate workflow step anchor {anchor}"));
            }
            step
        } else {
            // A run may be the first key, including a multiline block.
            let body_end = end_of(rest, 0, line.indent() + 2);
            let mut fields = item_fields(line, first, rest.get(body_end..).unwrap_or_default())?;
            if let Some((key, _)) = split_field(first)
                && let Some(field) = fields.get_mut(key)
            {
                field.children = rest.get(..body_end).unwrap_or_default();
            }
            Step {
                line: line.number,
                fields,
            }
        };
        steps.push(step);
    }
    Ok(steps)
}

fn run_block(run: Field<'_>) -> Result<String, String> {
    match run.value {
        "|" | "|-" => {
            let indent = run
                .children
                .iter()
                .find(|line| !line.text.trim().is_empty())
                .map_or(0, |line| line.indent());
            let mut script = String::new();
            for line in run.children {
                if !line.text.trim().is_empty() {
                    let text = line.text.get(indent..).filter(|_| line.indent() >= indent);
                    // A YAML comment outside the scalar can follow it.
                    if text.is_none() && ignorable(*line) {
                        continue;
                    }
                    script.push_str(text.ok_or_else(|| {
                        format!("unsupported run indentation at line {}", line.number)
                    })?);
                }
                script.push('\n');
            }
            Ok(script)
        }
        inline if !inline.is_empty() && !inline.starts_with(['>', '|', '&', '*']) => {
            Ok(inline.to_owned())
        }
        _ => Err("unsupported workflow run block".to_owned()),
    }
}

fn rows<'a>(job: &Fields<'a>) -> Result<Vec<Values<'a>>, String> {
    let Some(strategy) = job.get("strategy") else {
        return Ok(vec![Values::new()]);
    };
    let strategy = mapping(*strategy)?;
    let Some(matrix) = strategy.get("matrix") else {
        return Ok(vec![Values::new()]);
    };
    let matrix = mapping(*matrix)?;
    if let Some(included_rows) = matrix.get("include").filter(|_| matrix.len() == 1) {
        let mut rows = Vec::new();
        for (line, first, rest) in items(*included_rows)? {
            let fields = item_fields(line, first, rest)?;
            rows.push(
                fields
                    .into_iter()
                    .map(|(name, value)| (name, scalar(value.value)))
                    .collect(),
            );
        }
        return Ok(rows);
    }
    if let Some((key, field)) = matrix
        .iter()
        .next()
        .filter(|(key, _)| matrix.len() == 1 && **key != "exclude")
    {
        return Ok(flow_list(field.value)?
            .into_iter()
            .map(|value| BTreeMap::from([(*key, value)]))
            .collect());
    }
    Err("unsupported workflow matrix".to_owned())
}

fn flow_list(text: &str) -> Result<Vec<&str>, String> {
    let list = text
        .strip_prefix('[')
        .and_then(|text| text.strip_suffix(']'))
        .ok_or_else(|| format!("unsupported flow list {text}"))?;
    Ok(list
        .split(',')
        .filter(|value| !value.trim().is_empty())
        .map(scalar)
        .collect())
}

fn events(on: Field<'_>) -> Result<BTreeSet<&str>, String> {
    let events: BTreeSet<_> = if on.value.is_empty() {
        mapping(on)?.into_keys().collect()
    } else if on.value.starts_with('[') {
        flow_list(on.value)?.into_iter().collect()
    } else {
        BTreeSet::from([scalar(on.value)])
    };
    if events.is_empty()
        || events
            .iter()
            .any(|event| !matches!(*event, "push" | "pull_request"))
    {
        return Err("unresolved CI workflow triggers".to_owned());
    }
    Ok(events)
}

fn scalar(text: &str) -> &str {
    let text = text.trim();
    text.strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
        .or_else(|| text.strip_prefix('"').and_then(|s| s.strip_suffix('"')))
        .unwrap_or(text)
}

fn expression(text: &str) -> &str {
    text.strip_prefix("${{")
        .and_then(|text| text.strip_suffix("}}"))
        .map_or(text, str::trim)
}

fn expand<'a>(text: &'a str, row: &Values<'a>) -> Result<&'a str, String> {
    let text = scalar(text);
    if let Some(key) = expression(text).strip_prefix("matrix.") {
        return row
            .get(key)
            .copied()
            .ok_or_else(|| format!("missing matrix value {key}"));
    }
    if text.contains("${{") || text.is_empty() {
        return Err(format!("unresolved workflow scalar {text}"));
    }
    Ok(text)
}

fn operand<'a>(value: &'a str, row: &Values<'a>, event: &'a str) -> Option<&'a str> {
    let value = value.trim();
    if let Some(key) = value.strip_prefix("matrix.") {
        return key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
            .then(|| row.get(key).copied().unwrap_or(""));
    }
    if value == "github.event_name" {
        return Some(event);
    }
    value.strip_prefix('\'')?.strip_suffix('\'')
}

fn applies(condition: Option<&Field<'_>>, row: &Values<'_>, event: &str) -> Result<bool, String> {
    let Some(condition) = condition else {
        return Ok(true);
    };
    let original = scalar(condition.value);
    let condition = expression(original);
    let unknown = || format!("unsupported workflow condition {original}");
    if let Some(rest) = condition.strip_prefix('!') {
        return applies(
            Some(&Field {
                value: rest.trim(),
                children: &[],
            }),
            row,
            event,
        )
        .map(|value| !value);
    }
    match condition {
        "true" | "always()" | "success()" => return Ok(true),
        "false" => return Ok(false),
        _ => (),
    }
    if let Some(args) = condition
        .strip_prefix("contains(")
        .and_then(|s| s.strip_suffix(')'))
        && let Some((left, right)) = args.split_once(',')
    {
        let left = operand(left, row, event).ok_or_else(unknown)?;
        let right = operand(right, row, event).ok_or_else(unknown)?;
        return Ok(left
            .to_ascii_lowercase()
            .contains(&right.to_ascii_lowercase()));
    }
    for operator in ["==", "!="] {
        if let Some((left, right)) = condition.split_once(operator) {
            let left = operand(left, row, event).ok_or_else(unknown)?;
            let right = operand(right, row, event).ok_or_else(unknown)?;
            return Ok(left.eq_ignore_ascii_case(right) == (operator == "=="));
        }
    }
    Err(unknown())
}
