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
use std::path::Path;

use super::{Violation, manifest, push_allowance};
use crate::metadata::Workspace;
use crate::os::{grammar, scan};
use crate::rust_source::{
    Token, TokenKind, angle_closing, closing, ident, is_punct, keyword, line,
};
use crate::seams::census::{Inventory, display_path};
use crate::seams::{
    WorkspaceSources, attribute_end, attribute_target, inside_macro, starts_item,
    without_cfg_test_items, workspace_tokens,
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
    // Seams spec 5.3, point 2: the direct mount's local pause.
    Entry {
        file: "crates/ironafs-client/src/owner/idle_wait.rs",
        place: "fn short_pause",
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
    manifest::check(
        &workspace.root.join("Cargo.toml"),
        workspace,
        &mut violations,
    );
    for member in &workspace.members {
        manifest::check(&member.dir.join("Cargo.toml"), workspace, &mut violations);
    }
    let mut seen_allowed = BTreeSet::new();
    for (canonical, shown) in &inventory.non_test_files {
        let Some(Ok(source)) = sources.get(canonical) else {
            violations.push(Violation::DisallowedMethodsAllowance {
                file: shown.clone(),
                line: 1,
                detail: "reached source file was not retained for allowance scan".to_owned(),
            });
            continue;
        };
        let tokens = without_cfg_test_items(workspace_tokens(source), |tokens, at| {
            attribute_target(tokens, at).0 == Some("mod")
        });
        check_source(shown, &tokens, &mut seen_allowed, &mut violations);
    }
    violations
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
        let Some(attr) = grammar::attribute(tokens, at) else {
            continue;
        };
        let body = tokens.get(attr.open + 1..attr.close).unwrap_or_default();
        let mut lifts = Vec::new();
        inspect_meta(body, false, &mut lifts);
        if lifts.is_empty() {
            continue;
        }
        let at_line = line(tokens, at);
        let place = classify_place(tokens, at, attr.close + 1, attr.inner);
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
    match lift {
        Lift::Group { name, via_cfg_attr } => {
            let prefix = if via_cfg_attr { "via cfg_attr, " } else { "" };
            push_allowance(
                file,
                at_line,
                format!("{prefix}lint group `{name}` can lift disallowed_methods"),
                violations,
            );
        }
        Lift::UnknownForm {
            detail,
            via_cfg_attr,
        } => {
            let prefix = if via_cfg_attr { "via cfg_attr, " } else { "" };
            push_allowance(file, at_line, format!("{prefix}{detail}"), violations);
        }
        Lift::Exact {
            via_cfg_attr: true, ..
        } => {
            push_allowance(
                file,
                at_line,
                "allowance inside `cfg_attr` is not on the exact list",
                violations,
            );
        }
        Lift::Exact {
            expect: false,
            via_cfg_attr: false,
        } => {
            push_allowance(
                file,
                at_line,
                "`allow` form is not on the exact list (listed entries use `expect`)",
                violations,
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
                    Some(_) => push_allowance(
                        file,
                        at_line,
                        format!("duplicate allowance at `{name}` ({})", scope.label()),
                        violations,
                    ),
                    None => push_allowance(
                        file,
                        at_line,
                        format!("`{name}` ({}) is not on the exact list", scope.label()),
                        violations,
                    ),
                }
            }
            Place::Widened(reason) => {
                push_allowance(
                    file,
                    at_line,
                    format!("widened scope ({reason})"),
                    violations,
                );
            }
            Place::Unknown(reason) => {
                push_allowance(
                    file,
                    at_line,
                    format!("unknown place ({reason})"),
                    violations,
                );
            }
        },
    }
}

fn mentions_lifting_word(tokens: &[Token]) -> bool {
    // `clippy` also catches qualified groups such as `clippy::default`.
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
            let args = grammar::split(tokens, open + 1, close);
            if args.len() < 2 || is_punct(tokens, open + 1, ',') {
                if mentions_lifting_word(inner) {
                    out.push(Lift::UnknownForm {
                        detail: "unreadable cfg_attr naming a lifting lint",
                        via_cfg_attr: true,
                    });
                }
                return;
            }
            for (from, to) in args.into_iter().skip(1) {
                inspect_meta(tokens.get(from..to).unwrap_or_default(), true, out);
            }
        }
        Some(attr @ ("allow" | "expect")) => {
            let is_expect = attr == "expect";
            for (from, to) in grammar::split(tokens, open + 1, close) {
                let arg = tokens.get(from..to).unwrap_or_default();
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
    let Some((path, _)) = scan::plain_path(arg, 0).filter(|(_, end)| *end == arg.len()) else {
        if mentions_lifting_word(arg) {
            out.push(Lift::UnknownForm {
                detail: "unreadable lint path inside allow/expect",
                via_cfg_attr,
            });
        }
        return;
    };
    let segments: Vec<&str> = path
        .strip_prefix("::")
        .unwrap_or(&path)
        .split("::")
        .collect();
    match segments.as_slice() {
        ["clippy", "disallowed_methods"] => out.push(Lift::Exact {
            expect: is_expect,
            via_cfg_attr,
        }),
        ["clippy", "style"] => out.push(Lift::Group {
            name: "clippy::style",
            via_cfg_attr,
        }),
        ["clippy", "default"] => out.push(Lift::Group {
            name: "clippy::default",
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
    let (_, cursor) = attribute_target(tokens, start);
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
    let slice = tokens.get(*cursor..limit)?;
    let (path, consumed) = scan::plain_path(slice, 0)?;
    *cursor += consumed;
    if is_punct(tokens, *cursor, '<') {
        *cursor = angle_closing(tokens, *cursor)? + 1;
    }
    Some(path.strip_prefix("::").unwrap_or(&path).to_owned())
}
