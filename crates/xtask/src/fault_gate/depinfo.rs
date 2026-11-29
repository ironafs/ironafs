// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A closed reader of the dep-info file rustc writes for the disk's test
//! build: only the path forms the pinned toolchain writes there are read.
//! A rule's target is a raw absolute path, a space in it unescaped, so the
//! two expected targets are matched exactly rather than tokenised; each
//! prerequisite is a path relative to the working directory, and the
//! package's own relative names hold no space, backslash or drive prefix.

#[cfg(test)]
mod tests;

/// Checks `text` against the two expected rule targets (the dep-info
/// file's own path and the executable's) and the expected relative
/// prerequisites; returns the prerequisites, in the order the first rule
/// lists them.
///
/// # Errors
///
/// Returns what is wrong: an empty file, a line of another form, a target
/// missing or repeated, prerequisite lists that differ from the expected
/// set or from each other, or a missing or repeated empty rule.
pub(crate) fn read(
    text: &str,
    targets: [&str; 2],
    expected: &[&str],
) -> Result<Vec<String>, String> {
    if text.is_empty() {
        return Err("the dep-info file is empty".to_owned());
    }
    let mut fields: [Option<Vec<String>>; 2] = [None, None];
    let mut empty_rules: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.is_empty() {
            continue;
        }
        if line.starts_with('#') {
            return Err(format!("the dep-info file has a comment line: {line}"));
        }
        if line.contains('\\') {
            return Err(format!("the dep-info file has a backslash: {line}"));
        }
        if let Some((index, rest)) = targets
            .iter()
            .enumerate()
            .find_map(|(index, target)| rule_rest(line, target).map(|rest| (index, rest)))
        {
            let prerequisites = prerequisites(rest)?;
            let slot = fields
                .get_mut(index)
                .ok_or_else(|| "dep-info target index".to_owned())?;
            if slot.replace(prerequisites).is_some() {
                return Err(format!("the dep-info file repeats the rule of {line}"));
            }
            continue;
        }
        match line.strip_suffix(':') {
            Some(prerequisite) if expected.contains(&prerequisite) => {
                if empty_rules.iter().any(|seen| seen == prerequisite) {
                    return Err(format!(
                        "the dep-info file repeats the empty rule of {prerequisite}"
                    ));
                }
                empty_rules.push(prerequisite.to_owned());
            }
            _ => return Err(format!("the dep-info file has an unexpected line: {line}")),
        }
    }
    let [Some(first), Some(second)] = fields else {
        return Err(
            "the dep-info file lacks a rule for the dep-info file or the executable".to_owned(),
        );
    };
    if first != second {
        return Err("the dep-info file's two rules list different prerequisites".to_owned());
    }
    let mut listed: Vec<&str> = first.iter().map(String::as_str).collect();
    listed.sort_unstable();
    let mut wanted = expected.to_vec();
    wanted.sort_unstable();
    if listed != wanted {
        return Err(format!(
            "the dep-info file lists the prerequisites {listed:?}, not {wanted:?}"
        ));
    }
    if empty_rules.len() != expected.len() {
        return Err("the dep-info file lacks an empty rule for a prerequisite".to_owned());
    }
    Ok(first)
}

/// What follows `target` and its colon on a rule line: nothing, or one
/// space and the prerequisite field.
fn rule_rest<'a>(line: &'a str, target: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(target)?.strip_prefix(':')?;
    if rest.is_empty() {
        Some(rest)
    } else {
        rest.strip_prefix(' ')
    }
}

/// A prerequisite field split on single spaces; each must be a relative
/// path with no drive prefix.
fn prerequisites(field: &str) -> Result<Vec<String>, String> {
    if field.is_empty() {
        return Ok(Vec::new());
    }
    field
        .split(' ')
        .map(|prerequisite| {
            let drive = prerequisite.as_bytes().get(1) == Some(&b':');
            if prerequisite.is_empty() || prerequisite.starts_with('/') || drive {
                Err(format!(
                    "the dep-info prerequisite \"{prerequisite}\" is not a relative path of the \
                     package"
                ))
            } else {
                Ok(prerequisite.to_owned())
            }
        })
        .collect()
}
