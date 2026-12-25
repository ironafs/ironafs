// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Written Rust items. Use the shared grammar for declarations and descend
//! into bodies as well, including inactive code and macro token trees.

use std::collections::BTreeSet;
use std::ops::Range;

use crate::Error;
use crate::os::grammar::{self, Item, Kind, first_at_depth};
use crate::rust_source::{
    Token, TokenKind, closing, ident, integer_literal, punct, punct_pair, spelled_tokens, type_stop,
};

use super::{
    callers::Callers,
    refusal,
    score::{PREDICATE, Signals},
};

/// Source order for reports and for score ties. Offsets break ties even
/// between shadowing bindings on the same line.
#[derive(Debug, PartialOrd, Ord, PartialEq, Eq)]
pub(super) struct Site {
    pub path: String,
    pub line: usize,
    pub name: String,
    pub start: usize,
    pub end: usize,
    pub owner: String,
    pub kind: &'static str,
}

pub(super) struct Entry {
    pub site: Site,
    pub declaration: bool,
    pub exact: Vec<String>,
    pub signals: Signals,
}

struct File<'a> {
    path: &'a str,
    tokens: Vec<Token>,
    words: Vec<String>,
}

struct Scope {
    range: Range<usize>,
    owner: String,
    statements: bool,
}

fn nested(owner: &str, name: &str) -> String {
    if owner == "-" {
        name.to_owned()
    } else {
        format!("{owner}::{name}")
    }
}

/// Reads all occurrences without relying on compiler configuration or
/// expanding macros. A malformed group or an unreadable item stops the file.
pub(super) fn read(
    path: &str,
    source: &str,
    callers: Option<&mut Callers>,
) -> Result<Vec<Entry>, Error> {
    let (tokens, words) = spelled_tokens(source).map_err(|e| refusal(format!("{path}: {e}")))?;
    let (tokens, words) = macro_names(tokens, words);
    let file = File {
        path,
        tokens,
        words,
    };
    let mut declared = BTreeSet::new();
    let entries = file.read(&mut declared)?;
    if let Some(callers) = callers {
        callers.index(path, &file.tokens, declared);
    }
    Ok(entries)
}

/// Within a template, `struct $name` and `fn $name` have one declared
/// name. Keep its dollar sign, without expanding any invocation.
fn macro_names(tokens: Vec<Token>, words: Vec<String>) -> (Vec<Token>, Vec<String>) {
    if !words.iter().any(|word| word == "$") {
        return (tokens, words);
    }
    let mut input = tokens.into_iter().zip(words).peekable();
    let mut result = Vec::new();
    let mut spellings = Vec::new();
    while let Some((mut token, mut spelling)) = input.next() {
        if spelling == "$"
            && matches!(
                spellings.last().map(String::as_str),
                Some(
                    "fn" | "struct"
                        | "union"
                        | "enum"
                        | "type"
                        | "const"
                        | "static"
                        | "mod"
                        | "trait"
                        | "let"
                )
            )
            && let Some((_, name)) = input.next_if(|(next, _)| ident(Some(next)).is_some())
        {
            spelling.push_str(&name);
            token.kind = TokenKind::Ident(spelling.clone());
        }
        result.push(token);
        spellings.push(spelling);
    }
    (result, spellings)
}

impl File<'_> {
    fn error(&self, at: usize) -> Error {
        let line = self.tokens.get(at).map_or(1, |t| t.line);
        refusal(format!(
            "{}:{line}: cannot read Rust item or delimiter",
            self.path
        ))
    }

    fn text(&self, range: Range<usize>) -> Result<&[String], Error> {
        let start = range.start;
        self.words.get(range).ok_or_else(|| self.error(start))
    }

    fn word(&self, at: usize) -> Option<&str> {
        self.words.get(at).map(String::as_str)
    }

    fn read(&self, declared: &mut BTreeSet<usize>) -> Result<Vec<Entry>, Error> {
        let mut at = 0;
        while let Some(token) = self.tokens.get(at) {
            match punct(Some(token)) {
                Some('(' | '[' | '{') => {
                    at = closing(&self.tokens, at).ok_or_else(|| self.error(at))?;
                }
                Some(')' | ']' | '}') => return Err(self.error(at)),
                _ => {}
            }
            at += 1;
        }
        let mut pending = vec![Scope {
            range: 0..self.tokens.len(),
            owner: "-".into(),
            statements: false,
        }];
        let mut entries = Vec::new();
        while let Some(scope) = pending.pop() {
            let mut at = scope.range.start;
            let end = scope.range.end;
            while at < end {
                if self.word(at) == Some(";") {
                    at += 1;
                    continue;
                }
                let mut start = at;
                while let Some(attr) = grammar::attribute(&self.tokens, at) {
                    at = attr.close + 1;
                    if attr.inner {
                        start = at;
                    }
                }
                if at >= end && start == at {
                    break;
                }
                if scope.statements && self.word(at) == Some("let") {
                    let name_at = self.binding(at);
                    if matches!(self.word(name_at + 1), Some("=" | ":" | ";")) {
                        declared.insert(name_at);
                    }
                    if let Some((entry, body, next)) =
                        self.closure(start, at, end, &scope.owner, declared)?
                    {
                        at = next;
                        pending.push(Scope {
                            range: body,
                            owner: nested(&scope.owner, &entry.site.name),
                            statements: true,
                        });
                        entries.push(entry);
                        continue;
                    }
                }
                if scope.statements && !self.item_start(at) {
                    at += 1;
                    continue;
                }
                // Only the path of a macro call starts with `::`.
                let global = self.word(at) == Some("::");
                let key = at + usize::from(global);
                let Some(item) =
                    grammar::item(&self.tokens, start, key, end, Vec::new(), type_stop)
                        .filter(|item| item.end <= end)
                        .filter(|item| !global || matches!(item.kind, Kind::Macro(_)))
                else {
                    if scope.statements
                        && !matches!(
                            self.word(at),
                            Some("fn" | "struct" | "union" | "enum" | "type" | "static")
                        )
                    {
                        at += 1;
                        continue;
                    }
                    return Err(self.error(at));
                };
                declared.extend(crate::os::scan::item_name(&self.tokens, &item));
                self.collect(&item, &scope.owner, &mut pending, &mut entries, declared)?;
                at = item.end;
            }
        }
        entries.sort_by_key(|item| item.site.start);
        Ok(entries)
    }

    /// In a block, distinguish declarations from function pointers,
    /// inline const blocks, pointer types and expression qualifiers.
    fn item_start(&self, at: usize) -> bool {
        if at > 0 && self.word(at - 1) == Some("$") {
            return false;
        }
        let next = self.word(at + 1);
        match self.word(at) {
            Some("const") => {
                matches!(next, Some("fn" | "unsafe" | "extern" | "async"))
                    || self.word(at + 2) == Some(":")
            }
            Some("fn") => ident(self.tokens.get(at + 1)).is_some(),
            Some("union") => grammar::plain_name(self.tokens.get(at + 1)).is_some(),
            Some("unsafe" | "async" | "extern" | "safe") => {
                matches!(next, Some("fn" | "unsafe" | "extern" | "impl" | "trait"))
                    || next.is_some_and(|s| s.starts_with('"'))
            }
            Some("impl") => {
                at == 0 || matches!(self.word(at - 1), Some("{" | ";" | "}" | "]" | "("))
            }
            Some("pub" | "static" | "trait" | "mod" | "struct" | "enum" | "type") => true,
            _ => false,
        }
    }

    fn collect(
        &self,
        item: &Item,
        owner: &str,
        pending: &mut Vec<Scope>,
        entries: &mut Vec<Entry>,
        declared: &mut BTreeSet<usize>,
    ) -> Result<(), Error> {
        let key = item.keyword;
        let name = item.name.as_deref();
        if let Some((open, close)) = item.body {
            let child = match &item.kind {
                Kind::Impl(_) => Some((
                    format!("impl({})", self.text(key + 1..open)?.join(",")),
                    false,
                )),
                Kind::ExternBlock => Some(("extern".into(), false)),
                Kind::InlineMod | Kind::Trait | Kind::Fn => Some((
                    name.ok_or_else(|| self.error(key))?.to_owned(),
                    item.kind == Kind::Fn,
                )),
                Kind::Macro(path) => Some((format!("{}!", name.unwrap_or(path)), true)),
                _ => None,
            };
            if let Some((label, statements)) = child {
                pending.push(Scope {
                    range: open + 1..close,
                    owner: nested(owner, &label),
                    statements,
                });
            }
        }
        let kind = match item.kind {
            Kind::Fn => "fn",
            Kind::Const => "const",
            Kind::Static => "static",
            Kind::Struct(_) => "struct",
            Kind::Union if name.is_some() => "union",
            Kind::Enum => "enum",
            Kind::Type => "type",
            _ => return Ok(()),
        };
        let name = name.ok_or_else(|| self.error(key))?;
        let site = self.site(item.start..item.end, key, owner, kind, name)?;
        let mut signals = Signals::named(name);
        let mut declaration = false;
        if kind == "fn" {
            let (left, right) = item.params.ok_or_else(|| self.error(key))?;
            let mut locals = BTreeSet::new();
            for part in grammar::split(&self.tokens, left + 1, right) {
                let ty = self.parameter(part, &mut locals, declared);
                if item.body.is_some() {
                    signals.types.push(self.text(ty)?.to_vec());
                }
            }
            if let Some((open, close)) = item.body {
                let stop = (right + 1..open)
                    .find(|i| self.word(*i) == Some("where"))
                    .unwrap_or(open);
                if right + 1 < stop {
                    signals.types.push(self.text(right + 1..stop)?.to_vec());
                }
                signals.body = self.normalized(open + 1..close, locals)?;
                signals.predicates = self.predicates(open + 1..close, &signals.body)?;
            } else {
                declaration = true;
            }
        } else if matches!(kind, "const" | "static") {
            if let Some((equal, end)) = item.initializer {
                signals.value = self
                    .text(equal + 1..end)?
                    .iter()
                    .map(|word| {
                        integer_literal(word)
                            .map_or_else(|| word.clone(), |(value, _, _)| value.to_string())
                    })
                    .collect();
                pending.push(Scope {
                    range: equal + 1..end,
                    owner: nested(owner, name),
                    statements: true,
                });
            } else {
                declaration = true;
            }
        } else {
            declaration =
                kind == "type" && type_stop(&self.tokens, key + 2, item.end, &['=']).is_none();
            signals.value = self.text(item.start..key + 1)?.to_vec();
            signals
                .value
                .extend_from_slice(self.text(key + 2..item.end)?);
        }
        entries.push(Entry {
            site,
            declaration,
            exact: self.text(item.start..item.end)?.to_vec(),
            signals,
        });
        Ok(())
    }

    fn site(
        &self,
        range: Range<usize>,
        key: usize,
        owner: &str,
        kind: &'static str,
        name: &str,
    ) -> Result<Site, Error> {
        let last = range.end.checked_sub(1).ok_or_else(|| self.error(key))?;
        let get = |at| self.tokens.get(at).ok_or_else(|| self.error(at));
        let end = get(last)?
            .start
            .checked_add(
                self.word(last)
                    .ok_or_else(|| self.error(last))?
                    .chars()
                    .count(),
            )
            .ok_or_else(|| self.error(last))?;
        Ok(Site {
            path: self.path.to_owned(),
            line: get(key)?.line,
            name: name.to_owned(),
            start: get(range.start)?.start,
            end,
            owner: owner.to_owned(),
            kind,
        })
    }

    /// Collect names in a parameter pattern and return its type range.
    /// A receiver without a type annotation keeps its whole spelling.
    fn parameter<'a>(
        &'a self,
        (from, to): (usize, usize),
        locals: &mut BTreeSet<&'a str>,
        declared: &mut BTreeSet<usize>,
    ) -> Range<usize> {
        let colon = first_at_depth(&self.tokens, from, to, &[':']);
        let end = colon.unwrap_or(to);
        let mut at = from;
        while at < end {
            if let Some(attr) = grammar::attribute(&self.tokens, at) {
                at = attr.close + 1;
                continue;
            }
            // Walk through destructuring groups, leaving paths, constructors
            // and explicit field labels out of the set of bound names.
            if grammar::plain_name(self.tokens.get(at)).is_some()
                && let Some(name) = self.word(at)
                && name != "_"
                && (at == from || self.word(at - 1) != Some("::"))
                && (at + 1 == end
                    || !matches!(self.word(at + 1), Some("::" | "(" | "{" | ":" | "!")))
            {
                declared.insert(at);
                locals.insert(name);
            }
            at += 1;
        }
        colon.map_or(from, |at| at + 1)..to
    }

    fn binding(&self, binding: usize) -> usize {
        let mut at = binding + 1;
        for modifier in ["ref", "mut"] {
            if self.word(at) == Some(modifier) {
                at += 1;
            }
        }
        at
    }

    /// A named closure is a let binding, optionally by reference, mutable
    /// and typed, whose initializer starts with a closure, including async and move.
    fn closure(
        &self,
        start: usize,
        binding: usize,
        end: usize,
        owner: &str,
        declared: &mut BTreeSet<usize>,
    ) -> Result<Option<(Entry, Range<usize>, usize)>, Error> {
        // A conditional let has no statement terminator of its own.
        if (binding > 0 && matches!(self.word(binding - 1), Some("if" | "while")))
            || (binding >= 2 && punct_pair(&self.tokens, binding - 2, '&', '&'))
        {
            return Ok(None);
        }
        let name_at = self.binding(binding);
        let Some(name) = ident(self.tokens.get(name_at)) else {
            return Ok(None);
        };
        if name == "_" || !matches!(self.word(name_at + 1), Some("=" | ":")) {
            return Ok(None);
        }
        let Some(equal) = type_stop(&self.tokens, name_at + 1, end, &['=', ';'])
            .filter(|i| self.word(*i) == Some("="))
        else {
            return Ok(None);
        };
        let mut pipe = equal + 1;
        let mut limit = end;
        while self.word(pipe) == Some("(") {
            limit = closing(&self.tokens, pipe).ok_or_else(|| self.error(pipe))?;
            pipe += 1;
        }
        while matches!(self.word(pipe), Some("async" | "move")) {
            pipe += 1;
        }
        if self.word(pipe) != Some("|") {
            return Ok(None);
        }
        // A token tree may contain just a fragment. Do not borrow the
        // next statement's semicolon from outside the enclosing group.
        let stop = match first_at_depth(&self.tokens, equal + 1, end, &[';', ')', ']', '}']) {
            Some(at) if self.word(at) == Some(";") => at,
            _ if owner.ends_with('!')
                || crate::seams::inside_macro(&self.tokens, 0, binding, grammar::plain_name) =>
            {
                return Ok(None);
            }
            _ => return Err(self.error(binding)),
        };
        let right = first_at_depth(&self.tokens, pipe + 1, stop, &['|'])
            .ok_or_else(|| self.error(binding))?;
        let body = right + 1..stop.min(limit);
        let mut signals = Signals::named(name);
        let mut locals = BTreeSet::new();
        for part in grammar::split(&self.tokens, pipe + 1, right) {
            self.parameter(part, &mut locals, declared);
        }
        signals.body = self.normalized(body.clone(), locals)?;
        Ok(Some((
            Entry {
                site: self.site(start..stop + 1, binding, owner, "closure", name)?,
                declaration: false,
                exact: self.text(start..stop + 1)?.to_vec(),
                signals,
            },
            body,
            stop + 1,
        )))
    }

    /// Give a repeated branch condition its own chance to match, even
    /// where the enclosing functions share little other code.
    fn predicates(
        &self,
        range: Range<usize>,
        body: &[String],
    ) -> Result<BTreeSet<Vec<String>>, Error> {
        let mut found = BTreeSet::new();
        for (i, word) in body.iter().enumerate() {
            if matches!(word.as_str(), "if" | "while")
                && let Some(open) =
                    first_at_depth(&self.tokens, range.start + i + 1, range.end, &['{', ';'])
                && self.word(open) == Some("{")
            {
                let condition = body
                    .get(i + 1..open - range.start)
                    .ok_or_else(|| self.error(open))?;
                if condition.len() >= PREDICATE {
                    found.insert(condition.to_vec());
                }
            }
        }
        Ok(found)
    }

    /// Keep calls, fields and paths informative while abstracting over
    /// parameter and local names. The exact stream remains separate.
    fn normalized<'a>(
        &'a self,
        range: Range<usize>,
        mut locals: BTreeSet<&'a str>,
    ) -> Result<Vec<String>, Error> {
        let body = self.text(range)?;
        for (at, word) in body.iter().enumerate() {
            if word == "let" {
                let name = at + 1 + usize::from(body.get(at + 1).is_some_and(|w| w == "mut"));
                if let Some(word) = body
                    .get(name)
                    .filter(|s| s.starts_with(char::is_alphabetic) || s.starts_with('_'))
                {
                    locals.insert(word);
                }
            }
        }
        Ok(body
            .iter()
            .enumerate()
            .map(|(at, word)| {
                let previous = at
                    .checked_sub(1)
                    .and_then(|i| body.get(i))
                    .map(String::as_str);
                if locals.contains(word.as_str())
                    && !matches!(word.as_str(), "mut" | "ref" | "self" | "&")
                    && !matches!(previous, Some("." | "::"))
                {
                    "_".to_owned()
                } else {
                    word.clone()
                }
            })
            .collect())
    }
}
