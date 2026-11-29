// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Matches child roles to the dump harness calls that start them.

use std::collections::BTreeSet;

use crate::rust_source::{self, Token, TokenKind, ident, matching, punct};

use super::source::{Inventory, Test, function_body, literal};

const HARNESS: [&str; 3] = ["crate", "dump", "harness"];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Launch {
    pub(super) line: usize,
    pub(super) role: String,
}

pub(super) fn launches(inventory: &Inventory, parent: &Test, child: &Test) -> Vec<Launch> {
    let Some(module) = inventory.modules.get(parent.module) else {
        return Vec::new();
    };
    let imports = harness_imports(&module.tokens);
    let Some(child_module) = inventory.modules.get(child.module) else {
        return Vec::new();
    };
    let child_imports = harness_imports(&child_module.tokens);
    let roles = child_roles(&child.body, &child_imports);
    let mut launches = Vec::new();
    let statements = statements(&parent.body);
    for (index, statement) in statements.iter().enumerate() {
        let Some((call, arguments, after)) = command(statement, &imports) else {
            continue;
        };
        let (program, entry, role) = match arguments.as_slice() {
            [entry, role] if call.name == "command" => (None, *entry, *role),
            [program, entry, role] if call.name == "command_at" => (Some(*program), *entry, *role),
            _ => continue,
        };
        if program.is_some_and(|program| {
            !copied_binary(program, &statements, index, &module.tokens, &imports)
        }) || value(entry, &module.tokens) != Some(child.id.name.as_str())
            || value(role, &module.tokens).is_none_or(|role| !roles.contains(&role))
            || !starts_child(statement, &statements, index, call.at, after, &imports)
        {
            continue;
        }
        if let Some(role) = value(role, &module.tokens) {
            launches.push(Launch {
                line: call.line,
                role: role.to_owned(),
            });
        }
    }
    launches
}

fn harness_imports(tokens: &[Token]) -> BTreeSet<String> {
    rust_source::use_items(tokens)
        .into_iter()
        .filter(|item| item.plain && item.depth == 0 && item.attributes.is_empty())
        .flat_map(|item| item.paths)
        .filter_map(|mut path| {
            let name = path.pop()?;
            path.iter().map(String::as_str).eq(HARNESS).then_some(name)
        })
        .collect()
}

fn child_roles<'a>(body: &'a [Token], imports: &BTreeSet<String>) -> Vec<&'a str> {
    enum Arm {
        Pattern,
        Guard,
        Body,
    }

    let statements = statements(body);
    let Some((binding, following)) = statements.split_first() else {
        return Vec::new();
    };
    let bound_role = calls(binding, &["role"], imports).iter().any(|call| {
        let Some([let_token, some, open, role, close, equals]) = binding.get(..call.start) else {
            return false;
        };
        ident(Some(let_token)) == Some("let")
            && ident(Some(some)) == Some("Some")
            && punct(Some(open)) == Some('(')
            && ident(Some(role)) == Some("role")
            && punct(Some(close)) == Some(')')
            && punct(Some(equals)) == Some('=')
            && matching(binding, call.at + 1, '(', ')') == Some(call.at + 2)
    });
    if !bound_role {
        return Vec::new();
    }
    let Some(body) = following
        .iter()
        .copied()
        .find(|statement| ident(statement.first()) != Some("println"))
    else {
        return Vec::new();
    };
    if ident(body.first()) != Some("match")
        || ident(body.get(1)) != Some("role")
        || punct(body.get(2)) != Some('.')
        || ident(body.get(3)) != Some("as_str")
        || matching(body, 4, '(', ')') != Some(5)
    {
        return Vec::new();
    }
    let Some(close) = matching(body, 6, '{', '}') else {
        return Vec::new();
    };
    let arms = body.get(7..close).unwrap_or_default();
    let mut roles = Vec::new();
    let mut arm = Arm::Pattern;
    let mut at = 0;
    let arrow = |at| punct(arms.get(at)) == Some('=') && punct(arms.get(at + 1)) == Some('>');
    while let Some(token) = arms.get(at) {
        if arrow(at) {
            arm = Arm::Body;
        } else if matches!(arm, Arm::Body) && matches!(punct(Some(token)), Some(',' | '{')) {
            // A block body can end an arm without a comma.
            arm = Arm::Pattern;
        } else if matches!(arm, Arm::Pattern) && ident(Some(token)) == Some("if") {
            arm = Arm::Guard;
        } else if matches!(arm, Arm::Pattern)
            && let Some(role) = literal(Some(token))
            && (punct(arms.get(at + 1)) == Some('|') || arrow(at + 1))
        {
            roles.push(role);
        }
        at = group_end(arms, at).unwrap_or(at + 1);
    }
    roles
}

struct Call<'a> {
    name: &'a str,
    start: usize,
    at: usize,
    line: usize,
}

fn calls<'a>(tokens: &'a [Token], names: &[&str], imports: &BTreeSet<String>) -> Vec<Call<'a>> {
    tokens
        .iter()
        .enumerate()
        .filter_map(|(at, token)| {
            let name = ident(Some(token)).filter(|name| names.contains(name))?;
            if punct(tokens.get(at + 1)) != Some('(') {
                return None;
            }
            let start = at.checked_sub(6).filter(|start| {
                tokens.get(*start..at).is_some_and(|prefix| {
                    prefix
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .zip(HARNESS)
                        .all(|(segment, expected)| {
                            ident(segment.first()) == Some(expected)
                                && segment
                                    .get(1)
                                    .is_some_and(|token| token.kind == TokenKind::PathSep)
                        })
                })
            });
            let start = match start {
                Some(start) => start,
                None if imports.contains(name)
                    && at.checked_sub(1).is_none_or(|i| {
                        tokens.get(i).is_none_or(|token| {
                            token.kind != TokenKind::PathSep && punct(Some(token)) != Some('.')
                        })
                    }) =>
                {
                    at
                }
                None => return None,
            };
            Some(Call {
                name,
                start,
                at,
                line: token.line,
            })
        })
        .collect()
}

fn command<'a>(
    statement: &'a [Token],
    imports: &BTreeSet<String>,
) -> Option<(Call<'a>, Vec<&'a [Token]>, usize)> {
    let mut calls = calls(statement, &["command", "command_at"], imports);
    if calls.len() != 1 {
        return None;
    }
    let call = calls.pop()?;
    let close = matching(statement, call.at + 1, '(', ')')?;
    let arguments = split(statement.get(call.at + 2..close)?, ',');
    Some((call, arguments, close + 1))
}

fn group_end(tokens: &[Token], at: usize) -> Option<usize> {
    let open = punct(tokens.get(at))?;
    let close = match open {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        _ => return None,
    };
    matching(tokens, at, open, close).map(|i| i + 1)
}

fn split(tokens: &[Token], separator: char) -> Vec<&[Token]> {
    let mut result = Vec::new();
    let mut start = 0;
    let mut at = 0;
    while let Some(token) = tokens.get(at) {
        if punct(Some(token)) == Some(separator) {
            if let Some(piece) = tokens.get(start..at).filter(|piece| !piece.is_empty()) {
                result.push(piece);
            }
            start = at + 1;
        }
        at = group_end(tokens, at).unwrap_or(at + 1);
    }
    if let Some(tail) = tokens.get(start..).filter(|tail| !tail.is_empty()) {
        result.push(tail);
    }
    result
}

fn statements(tokens: &[Token]) -> Vec<&[Token]> {
    split(tokens, ';')
}

fn value<'a>(argument: &'a [Token], module: &'a [Token]) -> Option<&'a str> {
    let [single] = argument else { return None };
    if let Some(value) = literal(Some(single)) {
        return Some(value);
    }
    let name = ident(Some(single))?;
    let mut values = module.windows(7).filter_map(|part| {
        (ident(part.first()) == Some("const")
            && ident(part.get(1)) == Some(name)
            && punct(part.get(2)) == Some(':')
            && punct(part.get(3)) == Some('&')
            && ident(part.get(4)) == Some("str")
            && punct(part.get(5)) == Some('='))
        .then(|| literal(part.get(6)))
        .flatten()
    });
    let value = values.next()?;
    values.next().is_none().then_some(value)
}

fn rhs(tokens: &[Token]) -> Option<(usize, &[Token])> {
    let mut at = 0;
    while let Some(token) = tokens.get(at) {
        if punct(Some(token)) == Some('=') {
            return Some((at, tokens.get(at + 1..)?));
        }
        at = group_end(tokens, at).unwrap_or(at + 1);
    }
    None
}

fn copied_binary(
    program: &[Token],
    previous: &[&[Token]],
    index: usize,
    module: &[Token],
    imports: &BTreeSet<String>,
) -> bool {
    let [reference, binding] = program else {
        return false;
    };
    let Some(name) = ident(Some(binding)).filter(|_| punct(Some(reference)) == Some('&')) else {
        return false;
    };
    let Some((pattern, expression)) = previous
        .get(..index)
        .unwrap_or_default()
        .iter()
        .rev()
        .find_map(|statement| {
            let (at, expression) = rhs(statement)?;
            let pattern = statement.get(..at)?;
            pattern
                .iter()
                .any(|token| ident(Some(token)) == Some(name))
                .then_some((pattern, expression))
        })
    else {
        return false;
    };
    if ident(pattern.first()) != Some("let")
        || !pattern.windows(4).any(|part| {
            ident(part.first()).is_some()
                && punct(part.get(1)) == Some(',')
                && ident(part.get(2)) == Some(name)
                && punct(part.get(3)) == Some(')')
        })
    {
        return false;
    }
    if calls(expression, &["nobody_copy", "binary_copy"], imports)
        .iter()
        .any(|call| {
            call.start == 0
                && matching(expression, call.at + 1, '(', ')') == expression.len().checked_sub(1)
        })
    {
        return true;
    }
    let [helper, open, close] = expression else {
        return false;
    };
    let Some(helper) = ident(Some(helper))
        .filter(|_| punct(Some(open)) == Some('(') && punct(Some(close)) == Some(')'))
    else {
        return false;
    };
    // A local helper may return an array of copies, as the set-id test
    // does. Prove that each element of the tail expression is a copy.
    let Some((body, _)) = module
        .windows(2)
        .position(|part| ident(part.first()) == Some("fn") && ident(part.get(1)) == Some(helper))
        .and_then(|i| function_body(module, i + 2))
    else {
        return false;
    };
    let tail = statements(body).last().copied().unwrap_or_default();
    if !matches!(punct(tail.first()), Some('['))
        || matching(tail, 0, '[', ']') != tail.len().checked_sub(1)
    {
        return false;
    }
    let copies = split(
        tail.get(1..tail.len().saturating_sub(1))
            .unwrap_or_default(),
        ',',
    );
    !copies.is_empty()
        && copies.iter().all(|copy| {
            calls(copy, &["binary_copy"], imports).iter().any(|call| {
                call.start == 0
                    && matching(copy, call.at + 1, '(', ')') == copy.len().checked_sub(1)
            })
        })
}

fn starts_child(
    statement: &[Token],
    statements: &[&[Token]],
    index: usize,
    at: usize,
    after: usize,
    imports: &BTreeSet<String>,
) -> bool {
    let (equals, expression) =
        rhs(statement).map_or((None, statement), |(i, expr)| (Some(i), expr));
    let begins = equals.map_or(0, |i| i + 1);
    let direct = calls(statement, &["run"], imports).iter().any(|call| {
        call.start == begins
            && at > call.at
            && matching(statement, call.at + 1, '(', ')') == Some(after)
            && statement.get(call.at + 2..).is_some_and(|args| {
                punct(args.first()) == Some('&') && ident(args.get(1)) == Some("mut")
            })
    });
    if direct {
        return true;
    }
    let constructor = calls(expression, &["command", "command_at"], imports)
        .iter()
        .any(|call| call.start == 0 && call.at + begins == at);
    if !constructor {
        return false;
    }
    let suffix = statement.get(after..).unwrap_or_default();
    if method_chain(suffix, true) == Some(true) {
        return true;
    }
    let Some(binding) = equals
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| ident(statement.get(i)))
    else {
        return false;
    };
    if !suffix.is_empty() || ident(statement.first()) != Some("let") {
        return false;
    }
    for next in statements.iter().skip(index + 1) {
        if !next.iter().any(|token| ident(Some(token)) == Some(binding)) {
            continue;
        }
        if ident(next.first()) == Some(binding)
            && let Some(spawn) = method_chain(next.get(1..).unwrap_or_default(), false)
        {
            if spawn {
                return true;
            }
            continue;
        }
        let expression = if ident(next.first()) == Some("let") {
            rhs(next).map_or(&[][..], |(_, expression)| expression)
        } else {
            next
        };
        return calls(expression, &["run"], imports).iter().any(|call| {
            call.start == 0
                && expression
                    .get(call.at + 2..call.at + 6)
                    .is_some_and(|args| {
                        punct(args.first()) == Some('&')
                            && ident(args.get(1)) == Some("mut")
                            && ident(args.get(2)) == Some(binding)
                            && punct(args.get(3)) == Some(')')
                    })
        });
    }
    false
}

/// Only modifiers that leave the executable, test name and role intact
/// may stand between a harness constructor and its launch.
fn method_chain(tokens: &[Token], unwrap: bool) -> Option<bool> {
    let mut at = 0;
    while at < tokens.len() {
        if punct(tokens.get(at)) != Some('.') {
            return None;
        }
        let name = ident(tokens.get(at + 1))?;
        let close = matching(tokens, at + 2, '(', ')')?;
        match name {
            "spawn" if close == at + 3 => return Some(unwrap || close + 1 == tokens.len()),
            "uid" | "gid" => (),
            "env" => {
                let key = tokens.get(at + 3)?;
                let name = ident(Some(key))?;
                if !matches!(name, "SOCKET" | "SET_ID_COPY") {
                    return None;
                }
            }
            _ => return None,
        }
        at = close + 1;
    }
    Some(false)
}
