// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rule B: `ironafs_os::read_clock` confinement across every target of every
//! crate, rejection of OS re-exports from `ironafs-clock`, and rejection of
//! public items in `ironafs-clock` beyond ADR 0004 C37.8.
//!
//! Reads source as tokens without expanding macros; review covers anything a
//! macro invocation could generate.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::Violation;
use crate::deps;
use crate::metadata::{self, Member, Workspace};
use crate::rust_source::{Token, TokenKind, closing, ident, is_path_sep, is_punct, line};
use crate::seams::{
    WorkspaceSources, attribute_end, depth, item_end, keyword, without_test_items, workspace_tokens,
};

const OS_CRATE: &str = "ironafs-os";
const CLOCK_CRATE: &str = "ironafs-clock";

pub(super) fn violations(
    workspace: &Workspace,
    canonical_root: &Path,
    sources: &WorkspaceSources,
) -> Vec<Violation> {
    let mut violations = Vec::new();
    let members: Vec<(&Member, PathBuf)> = workspace
        .members
        .iter()
        .map(|member| {
            let dir = member
                .dir
                .canonicalize()
                .unwrap_or_else(|_| member.dir.clone());
            (member, dir)
        })
        .collect();
    for (path, read) in sources {
        let Ok(source) = read else { continue };
        let Some((member, canonical_dir)) = members
            .iter()
            .filter(|(_, dir)| path.starts_with(dir))
            .max_by_key(|(_, dir)| dir.as_os_str().len())
        else {
            continue;
        };
        let shown = path
            .strip_prefix(canonical_root)
            .or_else(|_| path.strip_prefix(&workspace.root))
            .unwrap_or(path)
            .to_path_buf();
        let all_tokens = workspace_tokens(source);
        if member.name != OS_CRATE && member.name != CLOCK_CRATE {
            check_outside_read_clock(&member.name, &shown, &all_tokens, &mut violations);
            continue;
        }
        if member.name == CLOCK_CRATE {
            if is_test_only_file(member, canonical_dir, path, sources) {
                continue;
            }
            let lib_root = member
                .lib_root
                .as_deref()
                .and_then(|root| root.canonicalize().ok())
                .is_some_and(|root| root == *path);
            let non_test = without_test_items(all_tokens);
            let os_names = os_crate_names(workspace, member, &non_test);
            check_clock_surface(&shown, lib_root, &non_test, &os_names, &mut violations);
        }
    }
    violations
}

fn check_outside_read_clock(
    krate: &str,
    file: &Path,
    tokens: &[Token],
    violations: &mut Vec<Violation>,
) {
    for token in tokens {
        if ident(Some(token)) == Some("read_clock") {
            violations.push(Violation::OutsideReadClock {
                file: file.to_path_buf(),
                line: token.line,
                krate: krate.to_owned(),
            });
        }
    }
}

fn is_test_only_file(
    member: &Member,
    canonical_dir: &Path,
    canonical_path: &Path,
    sources: &WorkspaceSources,
) -> bool {
    let relative = canonical_path
        .strip_prefix(canonical_dir)
        .unwrap_or(canonical_path);
    if relative.starts_with("tests") || relative.starts_with("benches") {
        return true;
    }
    let (Some(lib_dir), Some(lib_root)) = (member.lib_dir(), member.lib_root.as_deref()) else {
        return false;
    };
    let member_path = member.dir.join(relative);
    if member_path == lib_root {
        return false;
    }
    member_path
        .ancestors()
        .take_while(|ancestor| ancestor.starts_with(&member.dir))
        .filter_map(|ancestor| deps::pure_source::test_module_parent(ancestor, lib_dir, lib_root))
        .any(|parent| {
            let Ok(rel_parent) = parent.strip_prefix(&member.dir) else {
                return false;
            };
            sources
                .get(&canonical_dir.join(rel_parent))
                .is_some_and(|read| {
                    read.as_ref().is_ok_and(|source| {
                        deps::pure_source::gates_every_test_module(&source.tokens)
                    })
                })
        })
}

fn os_crate_names(workspace: &Workspace, member: &Member, tokens: &[Token]) -> BTreeSet<String> {
    let mut names = BTreeSet::from(["ironafs_os".to_owned()]);
    for declared in metadata::declarations(workspace, member) {
        if declared.package == OS_CRATE {
            names.insert(declared.name.replace('-', "_"));
        }
    }
    let mut changed = true;
    while changed {
        changed = false;
        for at in 0..tokens.len() {
            if keyword(tokens, at) == Some("use") || keyword(tokens, at) == Some("extern") {
                let end = item_end(tokens, at).unwrap_or(tokens.len());
                let mentions_os = (at..end)
                    .any(|idx| ident(tokens.get(idx)).is_some_and(|word| names.contains(word)));
                if !mentions_os {
                    continue;
                }
                for idx in at..end {
                    if keyword(tokens, idx) == Some("as")
                        && let Some(alias) = ident(tokens.get(idx + 1))
                        && alias != "_"
                        && names.insert(alias.to_owned())
                    {
                        changed = true;
                    }
                }
            }
        }
    }
    names
}

fn system_clock_impl_spans(tokens: &[Token]) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    for at in 0..tokens.len() {
        if keyword(tokens, at) != Some("impl") || depth(tokens, at) != 0 {
            continue;
        }
        let mut cursor = at + 1;
        if is_punct(tokens, cursor, '<') {
            let Some(close) = crate::rust_source::angle_closing(tokens, cursor) else {
                continue;
            };
            cursor = close + 1;
        }
        if ident(tokens.get(cursor)) != Some("SystemClock") {
            continue;
        }
        let mut open = cursor + 1;
        let mut is_trait_impl = false;
        while open < tokens.len() && !is_punct(tokens, open, '{') {
            if keyword(tokens, open) == Some("for") {
                is_trait_impl = true;
                break;
            }
            open += 1;
        }
        if is_trait_impl {
            continue;
        }
        if let Some(close) = closing(tokens, open) {
            spans.push((open, close));
        }
    }
    spans
}

fn is_allowed_clock_reexport(tokens: &[Token], use_at: usize, end: usize) -> bool {
    let slice = tokens.get(use_at..end).unwrap_or_default();
    let [kw, module, sep, item, semi] = slice else {
        return false;
    };
    keyword(slice, 0) == Some("use")
        && ident(Some(kw)) == Some("use")
        && ident(Some(module)) == Some("driver")
        && matches!(sep.kind, TokenKind::PathSep)
        && ident(Some(item)) == Some("SystemClock")
        && matches!(semi.kind, TokenKind::Punct(';'))
}

fn check_clock_surface(
    file: &Path,
    lib_root: bool,
    tokens: &[Token],
    os_names: &BTreeSet<String>,
    violations: &mut Vec<Violation>,
) {
    for at in 0..tokens.len() {
        if let Some(end) = attribute_end(tokens, at)
            && (at..end).any(|idx| ident(tokens.get(idx)) == Some("macro_export"))
        {
            violations.push(Violation::ExtraPublicItem {
                file: file.to_path_buf(),
                line: line(tokens, at),
                detail: "#[macro_export]".to_owned(),
            });
        }
    }
    let impl_spans = system_clock_impl_spans(tokens);
    for at in 0..tokens.len() {
        if keyword(tokens, at) != Some("pub") || is_punct(tokens, at + 1, '(') {
            continue;
        }
        check_pub_item(
            file,
            lib_root,
            tokens,
            at,
            os_names,
            &impl_spans,
            violations,
        );
    }
}

fn skip_pub_qualifiers(tokens: &[Token], mut cursor: usize) -> usize {
    while keyword(tokens, cursor)
        .is_some_and(|word| matches!(word, "const" | "async" | "unsafe" | "extern" | "default"))
    {
        if keyword(tokens, cursor) == Some("const")
            && !keyword(tokens, cursor + 1)
                .is_some_and(|word| matches!(word, "fn" | "async" | "unsafe" | "extern"))
        {
            break;
        }
        if keyword(tokens, cursor) == Some("extern") && keyword(tokens, cursor + 1) == Some("crate")
        {
            break;
        }
        cursor += 1;
    }
    cursor
}

fn check_pub_item(
    file: &Path,
    lib_root: bool,
    tokens: &[Token],
    at: usize,
    os_names: &BTreeSet<String>,
    impl_spans: &[(usize, usize)],
    violations: &mut Vec<Violation>,
) {
    let cursor = skip_pub_qualifiers(tokens, at + 1);
    let item_depth = depth(tokens, at);
    let at_line = line(tokens, at);
    match keyword(tokens, cursor) {
        Some("use") => {
            let end = item_end(tokens, at).unwrap_or(tokens.len());
            let mentions_os = (cursor..end)
                .any(|idx| ident(tokens.get(idx)).is_some_and(|word| os_names.contains(word)));
            if mentions_os {
                violations.push(Violation::DriverOsReexport {
                    file: file.to_path_buf(),
                    line: at_line,
                });
            } else if !(lib_root
                && item_depth == 0
                && is_allowed_clock_reexport(tokens, cursor, end))
            {
                violations.push(Violation::ExtraPublicItem {
                    file: file.to_path_buf(),
                    line: at_line,
                    detail: "pub use".to_owned(),
                });
            }
        }
        Some("extern") if keyword(tokens, cursor + 1) == Some("crate") => {
            let end = item_end(tokens, at).unwrap_or(tokens.len());
            let mentions_os = (cursor..end)
                .any(|idx| ident(tokens.get(idx)).is_some_and(|word| os_names.contains(word)));
            if mentions_os {
                violations.push(Violation::DriverOsReexport {
                    file: file.to_path_buf(),
                    line: at_line,
                });
            } else {
                violations.push(Violation::ExtraPublicItem {
                    file: file.to_path_buf(),
                    line: at_line,
                    detail: "pub extern crate".to_owned(),
                });
            }
        }
        Some("fn") => {
            let name = ident(tokens.get(cursor + 1)).unwrap_or("<fn>");
            let allowed_pause = lib_root && item_depth == 0 && name == "pause";
            let allowed_polling = item_depth == 1
                && name == "polling"
                && impl_spans
                    .iter()
                    .any(|(open, close)| *open < at && at < *close);
            if !allowed_pause && !allowed_polling {
                violations.push(Violation::ExtraPublicItem {
                    file: file.to_path_buf(),
                    line: at_line,
                    detail: format!("pub fn {name}"),
                });
            }
        }
        Some("struct") => {
            let name = ident(tokens.get(cursor + 1)).unwrap_or("<struct>");
            if !(item_depth == 0 && name == "SystemClock") {
                violations.push(Violation::ExtraPublicItem {
                    file: file.to_path_buf(),
                    line: at_line,
                    detail: format!("pub struct {name}"),
                });
            }
        }
        Some(other) => {
            let name = ident(tokens.get(cursor + 1)).unwrap_or("");
            let detail = if name.is_empty() || is_path_sep(tokens, cursor + 1) {
                format!("pub {other}")
            } else {
                format!("pub {other} {name}")
            };
            violations.push(Violation::ExtraPublicItem {
                file: file.to_path_buf(),
                line: at_line,
                detail,
            });
        }
        None => {
            violations.push(Violation::ExtraPublicItem {
                file: file.to_path_buf(),
                line: at_line,
                detail: "pub item".to_owned(),
            });
        }
    }
}
