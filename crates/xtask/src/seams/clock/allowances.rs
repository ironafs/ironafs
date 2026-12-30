// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rule C: exact list of `clippy::disallowed_methods` allowances across every
//! non-test Cargo target (libraries, binaries, examples, benches, build
//! scripts) and workspace/member lint tables, skipping `cfg(test)` modules.
//!
//! Reads source and manifests as text and tokens without expanding macros;
//! review still covers second wall reads in listed items, macro expansions and
//! build-script `cfg`.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use super::Violation;
use crate::metadata::Workspace;
use crate::rust_source::{self, Token, TokenKind, angle_closing, closing, ident, is_punct, line};
use crate::seams::census::{Inventory, display_path};
use crate::seams::{
    WorkspaceSources, at_file_level, attribute_end, attribute_target, inside_macro, item_end,
    keyword, starts_item, workspace_tokens,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScopeKind {
    Item,
    Statement,
}

impl ScopeKind {
    fn label(self) -> &'static str {
        match self {
            Self::Item => "item",
            Self::Statement => "statement",
        }
    }
}

struct Entry {
    file: &'static str,
    place: &'static str,
    scope: ScopeKind,
}

/// Exact starting list of `clippy::disallowed_methods` allowances in non-test
/// Cargo targets. Every entry is an outer `#[expect(clippy::disallowed_methods, ...)]`.
const ALLOWED: &[Entry] = &[
    // ADR 0004 C37.8: the clock seam's sole wall-time read (`SystemTime::now`).
    Entry {
        file: "crates/ironafs-clock/src/driver.rs",
        place: "impl Source for OsTime::fn wall",
        scope: ScopeKind::Item,
    },
    // Seams spec 5.3, point 2: `ironafs-client`'s one deadline sampling function.
    Entry {
        file: "crates/ironafs-client/src/time.rs",
        place: "fn deadline_after",
        scope: ScopeKind::Item,
    },
    // Seams spec 5.3, point 2: `ironafs-sim`'s one deadline sampling function.
    Entry {
        file: "crates/ironafs-sim/src/scenario.rs",
        place: "fn scripted_deadline",
        scope: ScopeKind::Item,
    },
    // Test-only crate (`ironafs-test-support`): shrink-loop wall-clock kill timer (`Instant`).
    Entry {
        file: "crates/ironafs-test-support/src/property.rs",
        place: "impl Property::fn run_seeded",
        scope: ScopeKind::Item,
    },
    // XDR spec 5.2, point 9.2: the decoder's one reservation routine (`Vec::try_reserve_exact`).
    Entry {
        file: "crates/ironafs-xdr/src/decode/ledger.rs",
        place: "impl Ledger::fn reserve",
        scope: ScopeKind::Statement,
    },
    // XDR spec 5.5, point 3: the encoder's one output reservation (`Vec::try_reserve_exact`).
    Entry {
        file: "crates/ironafs-xdr/src/encode.rs",
        place: "fn write",
        scope: ScopeKind::Statement,
    },
];

pub(super) fn violations(
    workspace: &Workspace,
    sources: &WorkspaceSources,
    inventory: &Inventory,
) -> Vec<Violation> {
    let mut violations = Vec::new();
    check_manifest(
        &workspace.root.join("Cargo.toml"),
        workspace,
        &mut violations,
    );
    for member in &workspace.members {
        check_manifest(&member.dir.join("Cargo.toml"), workspace, &mut violations);
    }
    let mut seen_allowed = BTreeSet::new();
    for (canonical, shown) in &inventory.non_test_files {
        let Some(Ok(source)) = sources.get(canonical) else {
            continue;
        };
        let tokens = strip_cfg_test_modules(workspace_tokens(source));
        check_source(shown, &tokens, &mut seen_allowed, &mut violations);
    }
    violations
}

/// Removes file-level `#![cfg(test)]` files and outer `#[cfg(test)] mod ...`
/// items only, failing closed if an item's end cannot be established.
fn strip_cfg_test_modules(tokens: Vec<Token>) -> Vec<Token> {
    let mut removed = vec![false; tokens.len()];
    let mut index = 0;
    while index < tokens.len() {
        let Some(gate) = rust_source::cfg_test_attribute(&tokens, index) else {
            index += 1;
            continue;
        };
        if gate.inner {
            if at_file_level(&tokens, index) {
                return Vec::new();
            }
            index += 1;
            continue;
        }
        let (target, _) = attribute_target(&tokens, gate.end);
        if target != Some("mod") {
            index = gate.end;
            continue;
        }
        let mut start = gate.end;
        while let Some(next) = attribute_end(&tokens, start) {
            start = next;
        }
        let Some(end) = item_end(&tokens, start) else {
            break;
        };
        for flag in removed.iter_mut().take(end).skip(index) {
            *flag = true;
        }
        index = end;
    }
    tokens
        .into_iter()
        .zip(removed)
        .filter_map(|(token, removed)| (!removed).then_some(token))
        .collect()
}

#[derive(Clone, Copy, Debug)]
enum Lift {
    Exact {
        expect: bool,
        via_cfg_attr: bool,
    },
    Group {
        name: &'static str,
        via_cfg_attr: bool,
    },
    UnknownForm {
        detail: &'static str,
        via_cfg_attr: bool,
    },
}

fn check_source(
    file: &Path,
    tokens: &[Token],
    seen_allowed: &mut BTreeSet<usize>,
    violations: &mut Vec<Violation>,
) {
    let shown = display_path(file);
    for at in 0..tokens.len() {
        let Some(end) = attribute_end(tokens, at) else {
            continue;
        };
        let inner = is_punct(tokens, at + 1, '!');
        let open = if inner { at + 2 } else { at + 1 };
        let body = tokens
            .get(open + 1..end.saturating_sub(1))
            .unwrap_or_default();
        let mut lifts = Vec::new();
        inspect_meta(body, false, &mut lifts);
        if lifts.is_empty() {
            continue;
        }
        let at_line = line(tokens, at);
        let place = classify_place(tokens, at, end, inner);
        for lift in lifts {
            record_lift(
                file,
                &shown,
                at_line,
                lift,
                &place,
                seen_allowed,
                violations,
            );
        }
    }
}

fn record_lift(
    file: &Path,
    shown: &str,
    at_line: usize,
    lift: Lift,
    place: &Place,
    seen_allowed: &mut BTreeSet<usize>,
    violations: &mut Vec<Violation>,
) {
    let push = |violations: &mut Vec<Violation>, detail: String| {
        violations.push(Violation::DisallowedMethodsAllowance {
            file: file.to_path_buf(),
            line: at_line,
            detail,
        });
    };
    match lift {
        Lift::Group { name, via_cfg_attr } => {
            let prefix = if via_cfg_attr { "via cfg_attr, " } else { "" };
            push(
                violations,
                format!("{prefix}lint group `{name}` can lift disallowed_methods"),
            );
        }
        Lift::UnknownForm {
            detail,
            via_cfg_attr,
        } => {
            let prefix = if via_cfg_attr { "via cfg_attr, " } else { "" };
            push(violations, format!("{prefix}{detail}"));
        }
        Lift::Exact {
            via_cfg_attr: true, ..
        } => {
            push(
                violations,
                "allowance inside `cfg_attr` is not on the exact list".to_owned(),
            );
        }
        Lift::Exact {
            expect: false,
            via_cfg_attr: false,
        } => {
            push(
                violations,
                "`allow` form is not on the exact list (listed entries use `expect`)".to_owned(),
            );
        }
        Lift::Exact {
            expect: true,
            via_cfg_attr: false,
        } => match place {
            Place::Known { place: name, scope } => {
                let matched = ALLOWED.iter().position(|entry| {
                    entry.file == shown && entry.place == name && entry.scope == *scope
                });
                match matched {
                    Some(index) if seen_allowed.insert(index) => {}
                    Some(_) => push(
                        violations,
                        format!("duplicate allowance at `{name}` ({})", scope.label()),
                    ),
                    None => push(
                        violations,
                        format!("`{name}` ({}) is not on the exact list", scope.label()),
                    ),
                }
            }
            Place::Widened(reason) => push(violations, format!("widened scope ({reason})")),
            Place::Unknown(reason) => push(violations, format!("unknown place ({reason})")),
        },
    }
}

fn mentions_lifting_word(tokens: &[Token]) -> bool {
    tokens.iter().any(|token| {
        ident(Some(token)).is_some_and(|word| {
            matches!(
                word,
                "disallowed_methods" | "style" | "all" | "warnings" | "clippy"
            )
        })
    })
}

fn inspect_meta(tokens: &[Token], via_cfg_attr: bool, out: &mut Vec<Lift>) {
    if tokens.is_empty() {
        return;
    }
    let Some(open) = tokens
        .iter()
        .position(|token| is_punct(std::slice::from_ref(token), 0, '('))
    else {
        return;
    };
    let Some(close) = closing(tokens, open) else {
        if mentions_lifting_word(tokens) {
            out.push(Lift::UnknownForm {
                detail: "unclosed attribute group naming a lifting lint",
                via_cfg_attr,
            });
        }
        return;
    };
    let head = open.checked_sub(1).and_then(|idx| ident(tokens.get(idx)));
    let inner = tokens.get(open + 1..close).unwrap_or_default();
    match head {
        Some("cfg_attr") => {
            let args = split_top_level_commas(inner);
            if args.len() < 2 {
                if mentions_lifting_word(inner) {
                    out.push(Lift::UnknownForm {
                        detail: "unreadable cfg_attr naming a lifting lint",
                        via_cfg_attr: true,
                    });
                }
                return;
            }
            for arg in args.into_iter().skip(1) {
                inspect_meta(arg, true, out);
            }
        }
        Some(attr @ ("allow" | "expect")) => {
            let is_expect = attr == "expect";
            let args = split_top_level_commas(inner);
            for arg in args {
                if arg.is_empty() {
                    continue;
                }
                if arg
                    .iter()
                    .any(|token| matches!(token.kind, TokenKind::Punct('=')))
                {
                    if ident(arg.first()) == Some("reason")
                        && is_punct(arg, 1, '=')
                        && arg.len() == 2
                    {
                        continue;
                    }
                    if mentions_lifting_word(arg) {
                        out.push(Lift::UnknownForm {
                            detail: "unrecognized key-value form inside allow/expect",
                            via_cfg_attr,
                        });
                    }
                    continue;
                }
                classify_lint_arg(arg, is_expect, via_cfg_attr, out);
            }
        }
        _ => {
            if inner
                .iter()
                .any(|token| matches!(ident(Some(token)), Some("allow" | "expect" | "cfg_attr")))
                && mentions_lifting_word(inner)
            {
                out.push(Lift::UnknownForm {
                    detail: "unknown attribute form naming allow/expect and a lifting lint",
                    via_cfg_attr,
                });
            }
        }
    }
}

fn classify_lint_arg(arg: &[Token], is_expect: bool, via_cfg_attr: bool, out: &mut Vec<Lift>) {
    let mut segments = Vec::new();
    let mut cursor = 0;
    if matches!(arg.first().map(|t| &t.kind), Some(TokenKind::PathSep)) {
        cursor = 1;
    }
    let mut valid_path = cursor < arg.len();
    while cursor < arg.len() {
        let Some(word) = ident(arg.get(cursor)) else {
            valid_path = false;
            break;
        };
        segments.push(word);
        cursor += 1;
        if cursor < arg.len() {
            if matches!(arg.get(cursor).map(|t| &t.kind), Some(TokenKind::PathSep)) {
                cursor += 1;
                if cursor >= arg.len() {
                    valid_path = false;
                }
            } else {
                valid_path = false;
                break;
            }
        }
    }
    if !valid_path {
        if mentions_lifting_word(arg) {
            out.push(Lift::UnknownForm {
                detail: "unreadable lint path inside allow/expect",
                via_cfg_attr,
            });
        }
        return;
    }
    match segments.as_slice() {
        ["clippy", "disallowed_methods"] => out.push(Lift::Exact {
            expect: is_expect,
            via_cfg_attr,
        }),
        ["clippy", "style"] => out.push(Lift::Group {
            name: "clippy::style",
            via_cfg_attr,
        }),
        ["clippy", "all"] => out.push(Lift::Group {
            name: "clippy::all",
            via_cfg_attr,
        }),
        ["clippy"] => out.push(Lift::Group {
            name: "clippy",
            via_cfg_attr,
        }),
        ["warnings"] => out.push(Lift::Group {
            name: "warnings",
            via_cfg_attr,
        }),
        other if other.contains(&"disallowed_methods") || other.contains(&"warnings") => {
            out.push(Lift::UnknownForm {
                detail: "unrecognized lint path naming disallowed_methods or warnings",
                via_cfg_attr,
            });
        }
        _ => {}
    }
}

fn split_top_level_commas(tokens: &[Token]) -> Vec<&[Token]> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut at = 0;
    while at < tokens.len() {
        match tokens.get(at).map(|token| &token.kind) {
            Some(TokenKind::Punct('(' | '[' | '{')) => {
                at = closing(tokens, at).map_or(tokens.len(), |close| close + 1);
            }
            Some(TokenKind::Punct(',')) => {
                parts.push(tokens.get(start..at).unwrap_or_default());
                start = at + 1;
                at += 1;
            }
            _ => at += 1,
        }
    }
    if start < tokens.len() {
        parts.push(tokens.get(start..).unwrap_or_default());
    }
    parts
}

enum Place {
    Known { place: String, scope: ScopeKind },
    Widened(&'static str),
    Unknown(&'static str),
}

enum Frame {
    Mod(String),
    Impl(String),
    Fn(String),
    Other,
}

fn classify_place(tokens: &[Token], at: usize, end: usize, inner: bool) -> Place {
    if inside_macro(tokens, 0, at, ident) {
        return Place::Unknown("inside a macro invocation");
    }
    if inner {
        return Place::Widened("inner attribute covers the whole module or block");
    }
    let frames = enclosing_frames(tokens, at);
    let (target, target_at) = attribute_target(tokens, end);
    if frames.iter().any(|frame| matches!(frame, Frame::Other)) {
        return Place::Unknown("inside an unclassified block");
    }
    let fn_count = frames
        .iter()
        .filter(|frame| matches!(frame, Frame::Fn(_)))
        .count();
    if fn_count > 1 {
        return Place::Unknown("inside a nested function");
    }
    if let Some(Frame::Fn(fn_name)) = frames.last() {
        if starts_item(tokens, end) {
            return Place::Unknown("on a nested item inside a function");
        }
        let prefix = frame_prefix(frames.get(..frames.len() - 1).unwrap_or_default());
        let place = if prefix.is_empty() {
            format!("fn {fn_name}")
        } else {
            format!("{prefix}::fn {fn_name}")
        };
        return Place::Known {
            place,
            scope: ScopeKind::Statement,
        };
    }
    if fn_count == 1 {
        return Place::Unknown("inside a nested block within a function");
    }
    match target {
        Some("fn") => {
            let Some(name) = ident(tokens.get(target_at + 1)) else {
                return Place::Unknown("unnamed function");
            };
            let prefix = frame_prefix(&frames);
            let place = if prefix.is_empty() {
                format!("fn {name}")
            } else {
                format!("{prefix}::fn {name}")
            };
            Place::Known {
                place,
                scope: ScopeKind::Item,
            }
        }
        Some("mod") => Place::Widened("on a module"),
        Some("impl") => Place::Widened("on an impl block"),
        Some("trait") => Place::Widened("on a trait"),
        _ => Place::Unknown("not on a function or statement in a known place"),
    }
}

fn frame_prefix(frames: &[Frame]) -> String {
    let mut parts = Vec::new();
    for frame in frames {
        match frame {
            Frame::Mod(name) => parts.push(format!("mod {name}")),
            Frame::Impl(header) => parts.push(header.clone()),
            Frame::Fn(name) => parts.push(format!("fn {name}")),
            Frame::Other => parts.push("<other>".to_owned()),
        }
    }
    parts.join("::")
}

fn enclosing_frames(tokens: &[Token], target: usize) -> Vec<Frame> {
    let mut frames = Vec::new();
    let mut at = 0;
    while at < target {
        if let Some(end) = attribute_end(tokens, at) {
            at = end;
            continue;
        }
        if is_punct(tokens, at, '{')
            && let Some(close) = closing(tokens, at)
        {
            if close > target {
                frames.push(classify_brace_owner(tokens, at));
                at += 1;
            } else {
                at = close + 1;
            }
            continue;
        }
        if (is_punct(tokens, at, '(') || is_punct(tokens, at, '['))
            && let Some(close) = closing(tokens, at)
            && close < target
        {
            at = close + 1;
            continue;
        }
        at += 1;
    }
    frames
}

fn classify_brace_owner(tokens: &[Token], open: usize) -> Frame {
    let mut start = open;
    while start > 0 {
        let prev = start - 1;
        if matches!(
            tokens.get(prev).map(|t| &t.kind),
            Some(TokenKind::Punct(';' | '{' | '}'))
        ) {
            break;
        }
        start = prev;
    }
    let mut cursor = start;
    while let Some(end) = attribute_end(tokens, cursor) {
        cursor = end;
    }
    if keyword(tokens, cursor) == Some("pub") {
        cursor += 1;
        if is_punct(tokens, cursor, '(')
            && let Some(close) = closing(tokens, cursor)
        {
            cursor = close + 1;
        }
    }
    while keyword(tokens, cursor)
        .is_some_and(|word| matches!(word, "const" | "async" | "unsafe" | "extern" | "default"))
    {
        cursor += 1;
    }
    match keyword(tokens, cursor) {
        Some("mod") => {
            ident(tokens.get(cursor + 1)).map_or(Frame::Other, |name| Frame::Mod(name.to_owned()))
        }
        Some("fn") => {
            ident(tokens.get(cursor + 1)).map_or(Frame::Other, |name| Frame::Fn(name.to_owned()))
        }
        Some("impl") => {
            parse_impl_header(tokens, cursor + 1, open).map_or(Frame::Other, Frame::Impl)
        }
        _ => Frame::Other,
    }
}

fn parse_impl_header(tokens: &[Token], mut cursor: usize, open: usize) -> Option<String> {
    if is_punct(tokens, cursor, '<') {
        cursor = angle_closing(tokens, cursor)? + 1;
    }
    let first = read_base_type_path(tokens, &mut cursor, open)?;
    if keyword(tokens, cursor) == Some("for") {
        cursor += 1;
        let second = read_base_type_path(tokens, &mut cursor, open)?;
        Some(format!("impl {first} for {second}"))
    } else {
        Some(format!("impl {first}"))
    }
}

fn read_base_type_path(tokens: &[Token], cursor: &mut usize, limit: usize) -> Option<String> {
    let mut path = String::new();
    if matches!(
        tokens.get(*cursor).map(|t| &t.kind),
        Some(TokenKind::PathSep)
    ) {
        *cursor += 1;
    }
    while *cursor < limit {
        let word = ident(tokens.get(*cursor))?;
        if !path.is_empty() {
            path.push_str("::");
        }
        path.push_str(word);
        *cursor += 1;
        if matches!(
            tokens.get(*cursor).map(|t| &t.kind),
            Some(TokenKind::PathSep)
        ) {
            *cursor += 1;
            continue;
        }
        if is_punct(tokens, *cursor, '<') {
            *cursor = angle_closing(tokens, *cursor)? + 1;
        }
        break;
    }
    (!path.is_empty()).then_some(path)
}

fn check_manifest(path: &Path, workspace: &Workspace, violations: &mut Vec<Violation>) {
    let Ok(text) = fs::read_to_string(path) else {
        return;
    };
    let shown = workspace.shown(path);
    let mut table: Option<String> = None;
    let mut in_multiline = false;
    for (idx, raw_line) in text.lines().enumerate() {
        let line_no = idx + 1;
        if raw_line.contains("\"\"\"") || raw_line.contains("'''") {
            let count = raw_line.matches("\"\"\"").count() + raw_line.matches("'''").count();
            if table.as_deref().is_some_and(|t| t.contains("lints")) {
                violations.push(Violation::DisallowedMethodsAllowance {
                    file: shown.clone(),
                    line: line_no,
                    detail: "unreadable multi-line string inside lint table".to_owned(),
                });
            }
            if count % 2 == 1 {
                in_multiline = !in_multiline;
            }
            continue;
        }
        if in_multiline {
            continue;
        }
        let stripped = strip_toml_comment(raw_line);
        let compact: String = stripped.chars().filter(|ch| !ch.is_whitespace()).collect();
        if compact.is_empty() {
            continue;
        }
        if let Some(header) = compact.strip_prefix('[') {
            let name = header.trim_start_matches('[').trim_end_matches(']');
            table = Some(name.to_owned());
            if name.contains("lints")
                && !matches!(
                    name,
                    "lints"
                        | "lints.rust"
                        | "lints.clippy"
                        | "workspace.lints"
                        | "workspace.lints.rust"
                        | "workspace.lints.clippy"
                )
            {
                violations.push(Violation::DisallowedMethodsAllowance {
                    file: shown.clone(),
                    line: line_no,
                    detail: format!("unsupported lint table `[{name}]`"),
                });
            }
            continue;
        }
        if let Some(current) = table.as_deref() {
            if !current.contains("lints") {
                continue;
            }
            let Some((key, value)) = compact.split_once('=') else {
                violations.push(Violation::DisallowedMethodsAllowance {
                    file: shown.clone(),
                    line: line_no,
                    detail: format!("unreadable entry in `[{current}]`"),
                });
                continue;
            };
            check_manifest_lint_entry(&shown, line_no, current, key, value, violations);
        } else if compact.starts_with("lints")
            && compact != "lints.workspace=true"
            && compact != "lints={workspace=true}"
        {
            violations.push(Violation::DisallowedMethodsAllowance {
                file: shown.clone(),
                line: line_no,
                detail: format!("unrecognized top-level lint entry `{compact}`"),
            });
        }
    }
}

fn check_manifest_lint_entry(
    file: &Path,
    line_no: usize,
    table: &str,
    key: &str,
    value: &str,
    violations: &mut Vec<Violation>,
) {
    match table {
        "lints" | "workspace.lints" => {
            if key == "workspace" && value == "true" {
                return;
            }
            violations.push(Violation::DisallowedMethodsAllowance {
                file: file.to_path_buf(),
                line: line_no,
                detail: format!("unsupported entry `{key}` in `[{table}]`"),
            });
        }
        "lints.clippy" | "workspace.lints.clippy" => {
            let unquoted = key.trim_matches('"').trim_matches('\'');
            if matches!(
                unquoted,
                "disallowed_methods" | "style" | "all" | "warnings" | "clippy"
            ) && !is_non_lifting_level(value)
            {
                violations.push(Violation::DisallowedMethodsAllowance {
                    file: file.to_path_buf(),
                    line: line_no,
                    detail: format!("lint table `[{table}]` sets `{unquoted} = {value}`"),
                });
            }
        }
        "lints.rust" | "workspace.lints.rust" => {
            let unquoted = key.trim_matches('"').trim_matches('\'');
            if matches!(unquoted, "warnings" | "disallowed_methods") && !is_non_lifting_level(value)
            {
                violations.push(Violation::DisallowedMethodsAllowance {
                    file: file.to_path_buf(),
                    line: line_no,
                    detail: format!("lint table `[{table}]` sets `{unquoted} = {value}`"),
                });
            }
        }
        _ => {}
    }
}

fn is_non_lifting_level(value: &str) -> bool {
    if matches!(value, "\"warn\"" | "\"deny\"" | "\"forbid\"") {
        return true;
    }
    if let Some(inner) = value.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
        for field in inner.split(',') {
            if let Some(("level", level)) = field.split_once('=') {
                return matches!(level, "\"warn\"" | "\"deny\"" | "\"forbid\"");
            }
        }
    }
    false
}

fn strip_toml_comment(line: &str) -> &str {
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_double => escaped = true,
            '"' if !in_single => in_double = !in_double,
            '\'' if !in_double => in_single = !in_single,
            '#' if !in_double && !in_single => return line.get(..idx).unwrap_or(line),
            _ => {}
        }
    }
    line
}
