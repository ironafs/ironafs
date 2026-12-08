// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Guard APT's configuration reads before running apt-config.

use super::*;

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
    while !dependencies.is_empty() {
        let before = dependencies.len();
        let names: std::collections::BTreeSet<_> = dependencies.keys().copied().collect();
        dependencies.retain(|_, targets| targets.iter().any(|target| names.contains(target)));
        if dependencies.len() == before {
            return Err(UNSAFE);
        }
    }
    Ok(())
}

fn includes(mut rest: &str) -> Checked<Vec<&str>> {
    if rest.contains('\0') {
        return Err(UNSAFE);
    }
    let mut targets = Vec::new();
    loop {
        rest = rest.trim_ascii_start();
        let Some(first) = rest.chars().next() else {
            return Ok(targets);
        };
        if let Some(comment) = rest.strip_prefix("//") {
            rest = comment.split_once('\n').map_or("", |(_, next)| next);
        } else if let Some(comment) = rest.strip_prefix("/*") {
            rest = comment.split_once("*/").ok_or(UNSAFE)?.1;
        } else if let Some(directive) = rest.strip_prefix('#') {
            let (directive, next) = word(directive.trim_ascii_start());
            rest = match directive.to_ascii_lowercase().as_str() {
                "clear" => next,
                "include" => {
                    let (target, next) = quoted(next.trim_ascii_start())?;
                    let target = target.strip_prefix('/').ok_or(UNSAFE)?;
                    if target.is_empty()
                        || target
                            .split('/')
                            .any(|part| matches!(part, "" | "." | ".."))
                        || target.contains(['\\', '"'])
                        || targets.len() == 256
                    {
                        return Err(UNSAFE);
                    }
                    targets.push(target);
                    next.trim_ascii_start().strip_prefix(';').ok_or(UNSAFE)?
                }
                _ => return Err(UNSAFE),
            };
        } else if first == '"' {
            rest = quoted(rest)?.1;
        } else if key_char(first) {
            let (key, next) = word(rest);
            let key = key.to_ascii_lowercase();
            if key
                .split("::")
                .any(|part| matches!(part, "etc" | "rootdir"))
                || key.rsplit("::").next() == Some("dir")
            {
                return Err(UNSAFE);
            }
            rest = next;
        } else {
            rest = rest.get(first.len_utf8()..).ok_or(UNSAFE)?;
        }
    }
}

fn key_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, ':' | '_' | '-')
}

fn word(text: &str) -> (&str, &str) {
    let next = text.trim_start_matches(key_char);
    (text.strip_suffix(next).unwrap_or_default(), next)
}

fn quoted(text: &str) -> Checked<(&str, &str)> {
    let text = text.strip_prefix('"').ok_or(UNSAFE)?;
    let mut escaped = false;
    for (offset, ch) in text.char_indices() {
        if ch == '"' && !escaped {
            return text.get(..offset).zip(text.get(offset + 1..)).ok_or(UNSAFE);
        }
        escaped = ch == '\\' && !escaped;
    }
    Err(UNSAFE)
}
