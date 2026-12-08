// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Guard APT's configuration reads before running apt-config.

use super::*;

#[cfg(test)]
mod tests;

const MAX_INCLUDES: usize = 256;
const MAX_DEPTH: usize = 16;

const UNSAFE: Refusal = Refusal::Reject("base APT configuration input");

pub(super) fn check(expected: &base::Inventory, entries: &BTreeMap<String, Entry>) -> Checked<()> {
    let mut dependencies = BTreeMap::new();
    let mut included = std::collections::BTreeSet::new();
    for (name, want) in expected {
        if matches!(want, Expected::File(_)) {
            let file = entries.get(name).ok_or(UNSAFE)?;
            let text = std::str::from_utf8(&file.bytes).map_err(|_| UNSAFE)?;
            let targets = includes(text)?;
            for target in &targets {
                if !matches!(expected.get(*target), Some(Expected::File(_)))
                    || !included.insert(*target)
                {
                    return Err(UNSAFE);
                }
            }
            dependencies.insert(name.as_str(), targets);
        }
    }
    for _ in 0..=MAX_DEPTH {
        if dependencies.is_empty() {
            return Ok(());
        }
        let before = dependencies.len();
        let names: std::collections::BTreeSet<_> = dependencies.keys().copied().collect();
        dependencies.retain(|_, targets| targets.iter().any(|target| names.contains(target)));
        if dependencies.len() == before {
            return Err(UNSAFE);
        }
    }
    if dependencies.is_empty() {
        Ok(())
    } else {
        Err(UNSAFE)
    }
}

// Accept an ASCII line grammar with bare qualified keys, one quoted value
// per statement, balanced blocks and quoted list entries. A line containing
// only a key can open a block on a later line, with blank lines or whole-line
// comments in between. Double quotes end at the next double quote on the same
// line: backslash escapes and quoted keys are outside the grammar.
fn includes(text: &str) -> Checked<Vec<&str>> {
    let mut depth = 0_usize;
    let mut awaiting_brace = false;
    let mut targets = Vec::new();
    for mut line in text.split_terminator('\n') {
        if !line
            .bytes()
            .all(|byte| byte == b'\t' || (b' '..=b'~').contains(&byte))
        {
            return Err(UNSAFE);
        }
        line = horizontal(line);
        if line.is_empty() || slash_comment(line)? {
            continue;
        }
        if let Some(body) = line.strip_prefix('#') {
            if hash_comment(body) {
                continue;
            }
            if depth != 0 || awaiting_brace {
                return Err(UNSAFE);
            }
            if let Some(target) = directive(line)? {
                if targets.len() == MAX_INCLUDES {
                    return Err(UNSAFE);
                }
                targets.push(target);
            }
            continue;
        }
        let start = line;
        if awaiting_brace {
            line = open_block(line.strip_prefix('{').ok_or(UNSAFE)?, &mut depth)?;
            awaiting_brace = false;
        }
        while !line.is_empty() && !slash_comment(line)? {
            if let Some(tail) = line.strip_prefix('}') {
                depth = depth.checked_sub(1).ok_or(UNSAFE)?;
                line = semicolon(tail)?;
            } else if depth != 0 && line.starts_with('"') {
                line = semicolon(quoted(line)?.1)?;
            } else {
                let tail = key(line)?;
                if let Some(tail) = tail.strip_prefix('{') {
                    line = open_block(tail, &mut depth)?;
                } else if tail.is_empty() && line == start {
                    awaiting_brace = true;
                    break;
                } else {
                    line = semicolon(quoted(tail)?.1)?;
                }
            }
        }
    }
    if depth == 0 && !awaiting_brace {
        Ok(targets)
    } else {
        Err(UNSAFE)
    }
}

fn open_block<'a>(tail: &'a str, depth: &mut usize) -> Checked<&'a str> {
    if *depth == MAX_DEPTH {
        return Err(UNSAFE);
    }
    *depth += 1;
    Ok(horizontal(tail))
}

// Only skip unmistakable hash comments. All other hash lines must pass
// the directive parser, including lines with an ambiguous comment boundary.
fn hash_comment(body: &str) -> bool {
    if !body.is_empty() && !body.starts_with([' ', '\t']) {
        return false;
    }
    if has_block_comment_marker(body) {
        return false;
    }
    let body = body.trim_ascii().to_ascii_lowercase();
    !body.starts_with("include") && !body.starts_with("clear")
}

fn slash_comment(line: &str) -> Checked<bool> {
    match line.strip_prefix("//") {
        Some(body) if has_block_comment_marker(body) => Err(UNSAFE),
        Some(_) => Ok(true),
        None => Ok(false),
    }
}

fn has_block_comment_marker(body: &str) -> bool {
    body.contains("/*") || body.contains("*/")
}

fn directive(line: &str) -> Checked<Option<&str>> {
    let (directive, tail) = line
        .find([' ', '\t'])
        .and_then(|n| line.split_at_checked(n))
        .ok_or(UNSAFE)?;
    let (target, rest) = match directive {
        "#clear" => (None, key(horizontal(tail))?),
        "#include" => {
            let (path, rest) = quoted(horizontal(tail))?;
            let relative = path.strip_prefix('/').ok_or(UNSAFE)?;
            if relative.split('/').any(|part| {
                matches!(part, "" | "." | "..")
                    || !part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
            }) {
                return Err(UNSAFE);
            }
            (Some(relative), rest)
        }
        _ => return Err(UNSAFE),
    };
    let rest = semicolon(rest)?;
    if rest.is_empty() || slash_comment(rest)? {
        Ok(target)
    } else {
        Err(UNSAFE)
    }
}

fn key(line: &str) -> Checked<&str> {
    let next = line
        .trim_start_matches(|ch: char| ch.is_ascii_alphanumeric() || matches!(ch, ':' | '_' | '-'));
    if next.starts_with('"') {
        return Err(UNSAFE);
    }
    let name = line
        .strip_suffix(next)
        .unwrap_or_default()
        .to_ascii_lowercase();
    if name.split("::").any(|part| {
        part.is_empty() || part.contains(':') || matches!(part, "etc" | "rootdir" | "methods")
    }) || name.rsplit("::").next() == Some("dir")
    {
        return Err(UNSAFE);
    }
    Ok(horizontal(next))
}

fn horizontal(tail: &str) -> &str {
    tail.trim_start_matches([' ', '\t'])
}

fn semicolon(tail: &str) -> Checked<&str> {
    horizontal(tail)
        .strip_prefix(';')
        .map(horizontal)
        .ok_or(UNSAFE)
}

fn quoted(line: &str) -> Checked<(&str, &str)> {
    let (value, tail) = line
        .strip_prefix('"')
        .and_then(|rest| rest.split_once('"'))
        .ok_or(UNSAFE)?;
    if value.contains('\\') {
        return Err(UNSAFE);
    }
    Ok((value, tail))
}
