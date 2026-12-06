// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The operand proofs of ADR 0005, point 2: whether each restriction of an
//! implemented row (`arg`, `pointee`, `operand_type`) holds for the actual
//! operand at every site it governs, which call block serves which role,
//! and where an adopted value comes from (`guarded_return`,
//! `all_origins`).
//!
//! The proof reads the source of the target's compiled files, within the
//! narrow forms of the #180 design's "initial source forms":
//!
//! - a value is a typed literal, a `const` of the row's module (a C
//!   constant's Rust definition, which `check-abi` proves), a checked
//!   expression of those (`|`, `+`, `-`, `*`, casts whose value fits),
//!   `size_of::<T>()` of a primitive, an alias or a `#[repr(C)]` struct,
//!   an immutable local, an element of a fixed array a private helper
//!   returns, a closed `match` of a private helper with no guards, or a
//!   parameter of a private helper whose every caller passes such a value;
//! - an unknown value meets a bound only through an early refusal that
//!   dominates the site: `if NAME < A || NAME > B { return ...; }`;
//! - a pointee is the object a raw borrow (`&raw mut X`, `&raw const *P`,
//!   their `.cast()`), a typed raw pointer or a C string literal's
//!   `as_ptr` reaches, through locals and reference parameters of private
//!   helpers;
//! - an operand's type is the declared type of its binding.
//!
//! Anything else is unproved, and an unproved restriction fails.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::binding::{self, Observed};
use super::contract::{Clause, Column, Contract, Operand, origins};
use super::resolve::{Modules, module_path, normal};
use super::scan::{self, Imports, SiteKind};
use crate::rust_source::{Token, TokenKind, ident, matching, punct};

#[cfg(test)]
mod tests;

/// One file of the target's code, as the proofs read it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Unit<'a> {
    /// The file, relative to the crate.
    pub(crate) path: &'a Path,
    pub(crate) text: &'a str,
    pub(crate) tokens: &'a [Token],
    pub(crate) imports: &'a Imports,
}

/// The code the proofs read for one row on one target.
#[derive(Debug)]
pub(crate) struct Program<'a> {
    /// The row's module's files the target compiles.
    pub(crate) module: Vec<Unit<'a>>,
    /// The target's triple, for its C type widths and `c_char` sign.
    pub(crate) target: &'a str,
}

/// How deep a proof may follow helpers, callers and constants.
const DEPTH: usize = 12;

/// How many expressions one proof may read before it gives up.
const STEPS: usize = 20_000;

/// What a value is known to be.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Val {
    /// One of these integers.
    Ints(BTreeSet<i128>),
    /// This resolved Rust path, such as an enum variant.
    Path(String),
    /// Not known, and why.
    Unknown(String),
}

impl Val {
    fn int(value: i128) -> Self {
        Self::Ints(BTreeSet::from([value]))
    }

    fn unknown(why: impl Into<String>) -> Self {
        Self::Unknown(why.into())
    }
}

/// Where an expression is read: a range of a unit's tokens, the function
/// that holds it, and the token its bindings must come before.
#[derive(Clone, Copy, Debug)]
struct Place {
    unit: usize,
    start: usize,
    end: usize,
    /// The token index uses must precede (a let is found before it).
    at: usize,
}

/// One parameter of a function: its name, its type's token range, and
/// whether it is `mut`; `None` for a pattern this reader does not read,
/// which keeps its slot so later parameters keep their indices.
type Param = Option<Slot>;

/// A read parameter: its name, its type's token range, and whether it is
/// `mut`.
type Slot = (String, usize, usize, bool);

/// A function of a unit: its name, parameters and body.
#[derive(Clone, Debug)]
struct Function {
    name: String,
    /// Visible outside its module, or a method of an `impl` or `trait`:
    /// its callers are not all in the module, so none is read.
    public: bool,
    params: Vec<Param>,
    /// The parameter list's parentheses.
    params_span: (usize, usize),
    /// The return type's token range, if any.
    returns: Option<(usize, usize)>,
    open: usize,
    close: usize,
}

impl Function {
    /// The index of the parameter `name`, with its slot.
    fn param(&self, name: &str) -> Option<(usize, &Slot)> {
        self.params.iter().enumerate().find_map(|(index, param)| {
            param
                .as_ref()
                .filter(|(param, ..)| param == name)
                .map(|param| (index, param))
        })
    }
}

/// A call found in the source: its unit, where `unsafe` or the callee
/// starts, and each argument's token range.
#[derive(Clone, Debug)]
struct Call {
    unit: usize,
    at: usize,
    arguments: Vec<(usize, usize)>,
}

/// Qualifiers that may stand between a visibility and `fn`.
const FN_QUALIFIERS: &[&str] = &["const", "async", "unsafe", "extern", "safe"];

impl Program<'_> {
    fn tokens(&self, unit: usize) -> &[Token] {
        self.module.get(unit).map_or(&[], |unit| unit.tokens)
    }

    /// Whether `c_long` is 32 bits wide on the target (Windows).
    fn long32(&self) -> bool {
        self.target.contains("windows")
    }

    /// Whether `c_char` is unsigned on the target (Linux on ARM).
    fn char_unsigned(&self) -> bool {
        self.target.starts_with("aarch64") && self.target.contains("linux")
    }

    /// The integer type `path` (canonical) names on the target: a
    /// primitive or a `core::ffi` C type.
    fn int_type(&self, path: &str) -> Option<(u32, bool)> {
        int_bits(path, self.long32(), self.char_unsigned())
    }

    /// The one item of the module declared `keyword name` at the top level
    /// of the file of `crate::module::name` (canonical), as its unit and the
    /// index of its keyword; an error if there is none or more than one.
    fn item(&self, path: &str, keyword: &str) -> Result<(usize, usize), String> {
        let (module, name) = path
            .strip_prefix("crate::")
            .map(|rest| rest.rsplit_once("::").unwrap_or(("", rest)))
            .ok_or_else(|| format!("`{path}` is no item of this crate"))?;
        let mut found = Vec::new();
        for (unit, file) in self.module.iter().enumerate() {
            if module_path(file.path).as_deref() != Some(module) {
                continue;
            }
            let tokens = file.tokens;
            let mut depth = 0_i32;
            for (at, token) in tokens.iter().enumerate() {
                match punct(Some(token)) {
                    Some('{') => depth += 1,
                    Some('}') => depth -= 1,
                    _ => {}
                }
                // Not a const generic parameter (`<const N: usize>`).
                let generic = at
                    .checked_sub(1)
                    .is_some_and(|before| matches!(punct(tokens.get(before)), Some('<' | ',')));
                if depth == 0
                    && ident(Some(token)) == Some(keyword)
                    && !token.raw
                    && !generic
                    && ident(tokens.get(at + 1)) == Some(name)
                {
                    found.push((unit, at));
                }
            }
        }
        match found.as_slice() {
            [one] => Ok(*one),
            [] => Err(format!("`{path}` is no `{keyword}` of the module")),
            _ => Err(format!("`{path}` is declared more than once")),
        }
    }

    /// The canonical path of the one top-level `struct` or `type` named
    /// `name` among the module's files, as a clause names it.
    fn module_type(&self, name: &str) -> Option<String> {
        let mut found = BTreeSet::new();
        for file in &self.module {
            let module = module_path(file.path)?;
            let path = if module.is_empty() {
                format!("crate::{name}")
            } else {
                format!("crate::{module}::{name}")
            };
            if self.item(&path, "struct").is_ok() || self.item(&path, "type").is_ok() {
                found.insert(path);
            }
        }
        let mut found = found.into_iter();
        let first = found.next()?;
        found.next().is_none().then_some(first)
    }

    /// Every function of a unit.
    fn functions(&self, unit: usize) -> Vec<Function> {
        let tokens = self.tokens(unit);
        let mut found = Vec::new();
        for (at, token) in tokens.iter().enumerate() {
            if ident(Some(token)) != Some("fn") || token.raw {
                continue;
            }
            let Some(name) = ident(tokens.get(at + 1)) else {
                continue;
            };
            let mut open = at + 2;
            if punct(tokens.get(open)) == Some('<') {
                let Some(close) = matching(tokens, open, '<', '>') else {
                    continue;
                };
                open = close + 1;
            }
            let Some(params_close) = matching(tokens, open, '(', ')') else {
                continue;
            };
            let params = parameters(tokens, open + 1, params_close);
            let mut depth = 0_i32;
            let body = (params_close + 1..tokens.len()).find(|index| {
                match punct(tokens.get(*index)) {
                    Some('(' | '[') => depth += 1,
                    Some(')' | ']') => depth -= 1,
                    Some('{' | ';') => return depth == 0,
                    _ => {}
                }
                false
            });
            let Some(body) = body.filter(|index| punct(tokens.get(*index)) == Some('{')) else {
                continue;
            };
            let header_end = (params_close + 1..body)
                .find(|index| ident(tokens.get(*index)) == Some("where"))
                .unwrap_or(body);
            let returns = (punct(tokens.get(params_close + 1)) == Some('-')
                && punct(tokens.get(params_close + 2)) == Some('>'))
            .then_some((params_close + 3, header_end));
            let Some(close) = matching(tokens, body, '{', '}') else {
                continue;
            };
            found.push(Function {
                name: name.to_owned(),
                public: visible(tokens, at) || in_impl(tokens, at),
                params,
                params_span: (open, params_close),
                returns,
                open: body,
                close,
            });
        }
        found
    }

    /// The innermost function of a unit whose body holds `at`.
    fn function_at(&self, unit: usize, at: usize) -> Option<Function> {
        self.functions(unit)
            .into_iter()
            .filter(|function| function.open < at && at < function.close)
            .max_by_key(|function| function.open)
    }

    /// The private function of the module named `name`, if exactly one
    /// function of the module has that name and it is private.
    fn private_function(&self, name: &str) -> Option<(usize, Function)> {
        let mut found = (0..self.module.len()).flat_map(|unit| {
            self.functions(unit)
                .into_iter()
                .filter(|function| function.name == name)
                .map(move |function| (unit, function))
        });
        let first = found.next()?;
        (found.next().is_none() && !first.1.public).then_some(first)
    }

    /// The private helper a call of `path` written in `unit` names: the
    /// module's one private function of that name, which `path` resolves
    /// to.
    fn helper(&self, unit: usize, path: &str, modules: &Modules<'_>) -> Option<(usize, Function)> {
        let name = path.rsplit("::").next()?;
        let (home, function) = self.private_function(name)?;
        let file = self.module.get(unit)?;
        let canonical = modules.canonical(path, file.path, file.imports)?;
        (Some(canonical) == self.function_path(home, name)).then_some((home, function))
    }

    /// The canonical path of a function of `unit` named `name`.
    fn function_path(&self, unit: usize, name: &str) -> Option<String> {
        let module = module_path(self.module.get(unit)?.path)?;
        Some(if module.is_empty() {
            format!("crate::{name}")
        } else {
            format!("crate::{module}::{name}")
        })
    }

    /// Every direct call of the private function `name` in the module, or
    /// why its callers cannot all be read: no single private function of
    /// that name, a use that is no call, an import of it, or a path naming
    /// it that does not resolve.
    fn callers(&self, name: &str, modules: &Modules<'_>) -> Result<Vec<Call>, String> {
        let (home, _) = self.private_function(name).ok_or_else(|| {
            format!(
                "`{name}` is not one private function of the module, so its callers are unknown"
            )
        })?;
        let wanted = self.function_path(home, name);
        let mut calls = Vec::new();
        for unit in 0..self.module.len() {
            let tokens = self.tokens(unit);
            let file = self.module.get(unit).ok_or("no file")?;
            for (at, token) in tokens.iter().enumerate() {
                if ident(Some(token)) != Some(name) {
                    continue;
                }
                let before = at.checked_sub(1).and_then(|before| tokens.get(before));
                if ident(before) == Some("fn") || punct(before) == Some('.') {
                    continue;
                }
                if scan::in_use_item(tokens, at) {
                    return Err(format!(
                        "`{name}` is imported or re-exported at line {}, so its callers are \
                         unknown",
                        token.line
                    ));
                }
                // A local of the same name is no use of the function.
                if self.local_named(unit, at, name) {
                    continue;
                }
                let start = path_start(tokens, at);
                let Some((path, _)) = path_at(tokens, start) else {
                    return Err(format!(
                        "`{name}` is named at line {} in a path this proof does not read",
                        token.line
                    ));
                };
                match modules.canonical(&path, file.path, file.imports) {
                    None => {
                        return Err(format!(
                            "`{path}` at line {} does not resolve, so the callers of `{name}` \
                             are unknown",
                            token.line
                        ));
                    }
                    Some(canonical) if Some(&canonical) != wanted.as_ref() => continue,
                    Some(_) => {}
                }
                let Some(close) = matching(tokens, at + 1, '(', ')') else {
                    return Err(format!(
                        "`{name}` is used without being called, at line {}",
                        token.line
                    ));
                };
                calls.push(Call {
                    unit,
                    at: start,
                    arguments: split_arguments(tokens, at + 2, close),
                });
            }
        }
        if calls.is_empty() {
            return Err(format!("`{name}` has no caller this proof can read"));
        }
        Ok(calls)
    }

    /// Whether `name` at `at` is a local: bound there by `let`, or a
    /// parameter or earlier finished `let` of the function that holds it.
    fn local_named(&self, unit: usize, at: usize, name: &str) -> bool {
        let tokens = self.tokens(unit);
        let before = at
            .checked_sub(1)
            .and_then(|before| ident(tokens.get(before)));
        if matches!(before, Some("let" | "mut")) {
            return true;
        }
        let Some(function) = self.function_at(unit, at) else {
            return false;
        };
        function.param(name).is_some()
            || (function.open..at).any(|index| {
                ident(tokens.get(index)) == Some("let")
                    && encloses(tokens, index, at)
                    && matches!(let_of(tokens, index, name), Some(Binding::Let { init, .. }) if init.1 < at)
            })
    }

    /// The call of `site`: its `unsafe` block, whose whole body is one call
    /// of a path, with an optional `;`.
    fn site_call(&self, site: &Observed<'_>) -> Option<Call> {
        let unit = self.module.iter().position(|unit| unit.path == site.file)?;
        let tokens = self.tokens(unit);
        let at = site.at;
        if ident(tokens.get(at)) != Some("unsafe") {
            return None;
        }
        let open = at + 1;
        let close = matching(tokens, open, '{', '}')?;
        let (_, paren) = path_at(tokens, open + 1)?;
        let end = matching(tokens, paren, '(', ')')?;
        let rest = close.checked_sub(end + 1)?;
        let anchored = rest == 0 || (rest == 1 && punct(tokens.get(end + 1)) == Some(';'));
        anchored.then(|| Call {
            unit,
            at,
            arguments: split_arguments(tokens, paren + 1, end),
        })
    }

    /// Every direct call in the module of the item whose canonical paths
    /// are `wanted` (one item, by its last segment `short`), or why a use
    /// of its name cannot be read as one.
    fn safe_calls(
        &self,
        wanted: &BTreeSet<String>,
        short: &str,
        modules: &Modules<'_>,
    ) -> Result<Vec<Call>, String> {
        let mut calls = Vec::new();
        for (index, unit) in self.module.iter().enumerate() {
            let tokens = unit.tokens;
            for (at, token) in tokens.iter().enumerate() {
                if ident(Some(token)) != Some(short) || scan::in_use_item(tokens, at) {
                    continue;
                }
                let before = at.checked_sub(1).and_then(|before| tokens.get(before));
                if punct(before) == Some('.') || ident(before).is_some_and(|word| word == "fn") {
                    continue;
                }
                let start = path_start(tokens, at);
                let Some((path, end)) = path_at(tokens, start) else {
                    return Err(format!(
                        "`{short}` at line {} is in a path this proof does not read",
                        token.line
                    ));
                };
                match modules.canonical(&path, unit.path, unit.imports) {
                    None => {
                        return Err(format!("`{path}` at line {} does not resolve", token.line));
                    }
                    Some(canonical) if !wanted.contains(&canonical) => {}
                    Some(_) => match matching(tokens, end, '(', ')') {
                        Some(close) => calls.push(Call {
                            unit: index,
                            at: start,
                            arguments: split_arguments(tokens, end + 1, close),
                        }),
                        None => {
                            return Err(format!(
                                "`{path}` at line {} is no direct call this proof can read",
                                token.line
                            ));
                        }
                    },
                }
            }
        }
        Ok(calls)
    }
}

/// Whether the `fn` at `at` is declared visible outside its module: `pub`
/// before it, past any qualifiers and `pub(..)` scope.
fn visible(tokens: &[Token], at: usize) -> bool {
    let mut index = at;
    while let Some(before) = index.checked_sub(1) {
        let token = tokens.get(before);
        if ident(token).is_some_and(|word| FN_QUALIFIERS.contains(&word))
            || matches!(token.map(|token| &token.kind), Some(TokenKind::Str(_)))
        {
            index = before;
            continue;
        }
        if punct(token) == Some(')') {
            // `pub(crate)`, `pub(super)`, `pub(in ..)`.
            let open = (0..before)
                .rev()
                .find(|index| punct(tokens.get(*index)) == Some('('));
            return open.is_some_and(|open| {
                open.checked_sub(1)
                    .is_some_and(|word| ident(tokens.get(word)) == Some("pub"))
            });
        }
        return ident(token) == Some("pub");
    }
    false
}

/// Whether the item at `at` stands inside an `impl` or `trait` block.
fn in_impl(tokens: &[Token], at: usize) -> bool {
    let mut depth = 0_usize;
    for index in (0..at).rev() {
        match punct(tokens.get(index)) {
            Some('}') => depth += 1,
            Some('{') if depth > 0 => depth -= 1,
            Some('{') => {
                let opener = (0..index)
                    .rev()
                    .find(|before| matches!(punct(tokens.get(*before)), Some(';' | '{' | '}')));
                let header = opener.map_or(0, |opener| opener + 1)..index;
                if header
                    .clone()
                    .any(|word| matches!(ident(tokens.get(word)), Some("impl" | "trait")))
                {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// Where the path that holds the name at `at` starts: back over `seg::`.
fn path_start(tokens: &[Token], at: usize) -> usize {
    let mut start = at;
    while start >= 2
        && matches!(
            tokens.get(start - 1).map(|token| &token.kind),
            Some(TokenKind::PathSep)
        )
        && ident(tokens.get(start - 2)).is_some()
    {
        start -= 2;
    }
    if start >= 1
        && matches!(
            tokens.get(start - 1).map(|token| &token.kind),
            Some(TokenKind::PathSep)
        )
    {
        start -= 1;
    }
    start
}

/// The parameters between `start` and `end`, one slot each: `name: Type`
/// or `mut name: Type`; any other pattern keeps an empty slot.
fn parameters(tokens: &[Token], start: usize, end: usize) -> Vec<Param> {
    split_types(tokens, start, end)
        .into_iter()
        .map(|(from, to)| {
            let mutable = ident(tokens.get(from)) == Some("mut");
            let name_at = if mutable { from + 1 } else { from };
            let name = ident(tokens.get(name_at))?;
            (punct(tokens.get(name_at + 1)) == Some(':')
                && !matches!(
                    tokens.get(name_at + 2).map(|token| &token.kind),
                    Some(TokenKind::PathSep)
                )
                && name != "self")
                .then(|| (name.to_owned(), name_at + 2, to, mutable))
        })
        .collect()
}

/// The ranges between top-level commas of an expression list in
/// `start..end`: only `()`, `[]` and `{}` nest, since `<` and `>` compare
/// and shift in an expression.
fn split_arguments(tokens: &[Token], start: usize, end: usize) -> Vec<(usize, usize)> {
    split_at_commas(tokens, start, end, false)
}

/// The ranges between top-level commas of a list of types (parameters,
/// fields), where `<` and `>` nest too (but not `->`).
fn split_types(tokens: &[Token], start: usize, end: usize) -> Vec<(usize, usize)> {
    split_at_commas(tokens, start, end, true)
}

fn split_at_commas(
    tokens: &[Token],
    start: usize,
    end: usize,
    angles: bool,
) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut depth = 0_i32;
    let mut from = start;
    for at in start..end {
        match punct(tokens.get(at)) {
            Some('(' | '[' | '{') => depth += 1,
            Some(')' | ']' | '}') => depth -= 1,
            Some('<') if angles => depth += 1,
            Some('>') if angles && punct(tokens.get(at.wrapping_sub(1))) != Some('-') => depth -= 1,
            Some(',') if depth == 0 => {
                found.push((from, at));
                from = at + 1;
            }
            _ => {}
        }
    }
    if from < end {
        found.push((from, end));
    }
    found
}

/// The path of identifiers joined by `::` at `at` (not after `.` or `::`),
/// and the index after it: `scan`'s path reader.
fn path_at(tokens: &[Token], at: usize) -> Option<(String, usize)> {
    let before = at.checked_sub(1).and_then(|before| tokens.get(before));
    if punct(before) == Some('.')
        || matches!(before.map(|token| &token.kind), Some(TokenKind::PathSep))
    {
        return None;
    }
    scan::plain_path(tokens, at)
}

/// An integer literal's value and its suffix type, if it is one.
fn literal(word: &str) -> Option<(i128, Option<&'static str>)> {
    const SUFFIXES: &[&str] = &[
        "u128", "i128", "usize", "isize", "u64", "i64", "u32", "i32", "u16", "i16", "u8", "i8",
    ];
    if !word.starts_with(|first: char| first.is_ascii_digit()) {
        return None;
    }
    let mut digits = word.replace('_', "");
    let mut suffix = None;
    for candidate in SUFFIXES {
        if let Some(rest) = digits.strip_suffix(candidate) {
            suffix = Some(*candidate);
            digits = rest.to_owned();
            break;
        }
    }
    let value = if let Some(hex) = digits.strip_prefix("0x") {
        i128::from_str_radix(hex, 16).ok()?
    } else {
        digits.parse().ok()?
    };
    Some((value, suffix))
}

/// Whether `path` names a primitive integer type (`u8` .. `isize`).
fn primitive(path: &str) -> bool {
    !path.contains("::") && path.starts_with(['u', 'i']) && int_bits(path, false, false).is_some()
}

/// The width and signedness of an integer type: a primitive by its name,
/// a C type by its `core::ffi` path.
fn int_bits(path: &str, long32: bool, char_unsigned: bool) -> Option<(u32, bool)> {
    let c_type = path.strip_prefix("core::ffi::");
    let name = c_type.unwrap_or(path);
    if c_type.is_none() && path.contains("::") {
        return None;
    }
    Some(match (name, c_type.is_some()) {
        ("u8", false) | ("c_uchar", true) => (8, false),
        ("i8", false) | ("c_schar", true) => (8, true),
        ("c_char", true) => (8, !char_unsigned),
        ("u16", false) | ("c_ushort", true) => (16, false),
        ("i16", false) | ("c_short", true) => (16, true),
        ("u32", false) | ("c_uint", true) => (32, false),
        ("i32", false) | ("c_int", true) => (32, true),
        ("u64" | "usize", false) | ("c_ulonglong", true) => (64, false),
        ("i64" | "isize", false) | ("c_longlong", true) => (64, true),
        ("c_long", true) => (if long32 { 32 } else { 64 }, true),
        ("c_ulong", true) => (if long32 { 32 } else { 64 }, false),
        _ => return None,
    })
}

/// The range of values an integer type of `bits` and sign holds.
fn int_range((bits, signed): (u32, bool)) -> (i128, i128) {
    if signed {
        let half = 1_i128 << (bits - 1);
        (-half, half - 1)
    } else {
        (0, (1_i128 << bits) - 1)
    }
}

/// The proofs' reader of one row's code on one target.
struct Prover<'a, 'b> {
    program: &'b Program<'a>,
    modules: &'b Modules<'a>,
    /// How many expressions this proof has read (bounded by [`STEPS`]).
    steps: Cell<usize>,
}

impl Prover<'_, '_> {
    /// Evaluates the expression `range` of `unit` with lets before `at`.
    fn eval(&self, place: Place, depth: usize) -> Val {
        if depth > DEPTH {
            return Val::unknown("too deep to follow");
        }
        let steps = self.steps.get() + 1;
        self.steps.set(steps);
        if steps > STEPS {
            return Val::unknown("too many expressions to follow");
        }
        let mut parser = Parser {
            prover: self,
            place,
            index: place.start,
            depth,
        };
        let value = parser.binary(0);
        if parser.index == place.end {
            value
        } else {
            Val::unknown(format!(
                "an expression this proof does not read, at line {}",
                self.line(place.unit, parser.index)
            ))
        }
    }

    fn line(&self, unit: usize, at: usize) -> usize {
        self.program
            .tokens(unit)
            .get(at)
            .map_or(0, |token| token.line)
    }

    /// The binding `name` is at `place`: a let before `place.at` in the
    /// enclosing function, a parameter, or a constant of the module.
    fn binding(&self, place: Place, name: &str) -> Binding {
        let program = self.program;
        let tokens = program.tokens(place.unit);
        if let Some(function) = program.function_at(place.unit, place.at) {
            if let Some(binding) = self.let_binding(place.unit, &function, place.at, name) {
                if let Binding::Let { start, .. } = &binding
                    && rebinds(tokens, *start, place.at, name)
                {
                    return Binding::Unread(format!(
                        "`{name}` is bound again by a pattern this proof does not read"
                    ));
                }
                return binding;
            }
            if let Some((index, _)) = function.param(name) {
                if rebinds(tokens, function.open, place.at, name) {
                    return Binding::Unread(format!(
                        "`{name}` is bound again by a pattern this proof does not read"
                    ));
                }
                return Binding::Param {
                    function,
                    index,
                    unit: place.unit,
                };
            }
            // A parameter bound by a pattern this reader does not read.
            let (params_open, params_close) = function.params_span;
            if function.params.iter().any(Option::is_none)
                && (params_open..params_close).any(|index| ident(tokens.get(index)) == Some(name))
            {
                return Binding::Unread(format!("`{name}` may be a parameter's pattern"));
            }
        }
        self.constant(place.unit, name)
    }

    /// The last `let` of `name` in `function` before `at` whose scope
    /// holds `at`: a plain `let` whose block still holds `at` and whose
    /// statement ends before it, or an `if let` or `while let` whose body
    /// holds `at`. A let the proofs read in no form is `Unread`.
    fn let_binding(
        &self,
        unit: usize,
        function: &Function,
        at: usize,
        name: &str,
    ) -> Option<Binding> {
        let tokens = self.program.tokens(unit);
        let mut found = None;
        for start in function.open + 1..at {
            if ident(tokens.get(start)) != Some("let") || tokens.get(start).is_some_and(|t| t.raw) {
                continue;
            }
            let Some(pattern_end) = let_pattern_end(tokens, start) else {
                continue;
            };
            if !(start + 1..pattern_end).any(|index| ident(tokens.get(index)) == Some(name)) {
                continue;
            }
            let before = start.checked_sub(1).and_then(|before| tokens.get(before));
            let conditional = matches!(ident(before), Some("if" | "while"))
                || (punct(before) == Some('&')
                    && punct(start.checked_sub(2).and_then(|b| tokens.get(b))) == Some('&'));
            if conditional {
                // Its bindings hold only inside the body it guards.
                let body = (pattern_end..at).find(|index| punct(tokens.get(*index)) == Some('{'));
                let holds = body
                    .and_then(|open| matching(tokens, open, '{', '}').map(|close| (open, close)))
                    .is_some_and(|(open, close)| open < at && at < close);
                if holds {
                    found = Some(Binding::Unread(format!(
                        "`{name}` is bound by an `if let` or `while let`"
                    )));
                }
                continue;
            }
            if !encloses(tokens, start, at) {
                continue;
            }
            let Some(end) = statement_end(tokens, start) else {
                continue;
            };
            if end >= at {
                continue;
            }
            found = Some(match let_of(tokens, start, name) {
                Some(mut binding) => {
                    if let Binding::Let { unit: slot, .. } = &mut binding {
                        *slot = unit;
                    }
                    binding
                }
                None => Binding::Unread(format!(
                    "`{name}` is bound by a `let` this proof does not read"
                )),
            });
        }
        found
    }

    /// Whether the object `name`, borrowed at `borrow`, is still as it was
    /// bound when `call` runs: a `mut` local named nowhere between its
    /// `let` and the call but in that borrow, and read in no loop it does
    /// not enclose.
    fn unchanged_until(&self, borrow: Place, name: &str, call: &Call) -> Result<(), String> {
        let binding = self.binding(borrow, name);
        let Binding::Let {
            unit,
            start,
            mutable: true,
            init,
            ..
        } = binding
        else {
            return self.stable(&binding, borrow, name);
        };
        if unit != call.unit {
            return Err(format!("`{name}` is a mutable local of another file"));
        }
        let tokens = self.program.tokens(unit);
        let named_elsewhere = (init.1..call.at).any(|index| {
            ident(tokens.get(index)) == Some(name) && !(borrow.start..borrow.end).contains(&index)
        });
        if named_elsewhere || in_loop(tokens, start, call.at) {
            return Err(format!(
                "`{name}` is mutable and named again before the call at line {}",
                self.line(call.unit, call.at)
            ));
        }
        Ok(())
    }

    /// Whether the value a binding had where it was bound is still its
    /// value at `place`: a `mut` local not named between its `let` and
    /// `place` nor read in a loop it does not enclose, a parameter that is
    /// not `mut`. An immutable local cannot be assigned or borrowed
    /// mutably once initialized.
    fn stable(&self, binding: &Binding, place: Place, name: &str) -> Result<(), String> {
        match binding {
            Binding::Let {
                unit,
                start,
                mutable: true,
                init,
                ..
            } => {
                let tokens = self.program.tokens(*unit);
                if (init.1..place.at).any(|index| ident(tokens.get(index)) == Some(name)) {
                    return Err(format!(
                        "`{name}` is mutable and named between its `let` and line {}",
                        self.line(place.unit, place.at)
                    ));
                }
                if in_loop(tokens, *start, place.at) {
                    return Err(format!("`{name}` is mutable and read in a loop"));
                }
                Ok(())
            }
            Binding::Param {
                function, index, ..
            } => match function.params.get(*index) {
                Some(Some((_, _, _, false))) => Ok(()),
                _ => Err(format!("`{name}` is a `mut` parameter")),
            },
            _ => Ok(()),
        }
    }

    /// The one top-level `const` named `name` among the row module's
    /// files, as a clause names it.
    fn module_constant(&self, name: &str) -> Binding {
        let mut found = Vec::new();
        for (unit, file) in self.program.module.iter().enumerate() {
            let Some(module) = module_path(file.path) else {
                continue;
            };
            let path = if module.is_empty() {
                format!("crate::{name}")
            } else {
                format!("crate::{module}::{name}")
            };
            if self.program.item(&path, "const").is_ok() && !found.contains(&path) {
                found.push(path);
            }
            let _ = unit;
        }
        match found.as_slice() {
            [path] => self.constant(0, path),
            [] => Binding::None,
            _ => Binding::Ambiguous,
        }
    }

    /// The `const` that `path`, written in `unit`, names: resolved to its
    /// canonical path, then the one top-level `const` of that name in that
    /// module's file, read as `const NAME: Type = value;`.
    fn constant(&self, unit: usize, path: &str) -> Binding {
        let Some(file) = self.program.module.get(unit) else {
            return Binding::None;
        };
        let Some(canonical) = self.modules.canonical(path, file.path, file.imports) else {
            return Binding::None;
        };
        let (unit, at) = match self.program.item(&canonical, "const") {
            Ok(found) => found,
            Err(why) if why.contains("more than once") => return Binding::Ambiguous,
            Err(_) => return Binding::None,
        };
        let tokens = self.program.tokens(unit);
        if punct(tokens.get(at + 2)) != Some(':') {
            return Binding::None;
        }
        let Some(end) = statement_end(tokens, at + 3) else {
            return Binding::None;
        };
        // The type ends at the first `=` of the statement at depth zero.
        let mut depth = 0_i32;
        let equals = (at + 3..end).find(|index| {
            match punct(tokens.get(*index)) {
                Some('(' | '[' | '{' | '<') => depth += 1,
                Some(')' | ']' | '}' | '>') => depth -= 1,
                Some('=') => return depth == 0,
                _ => {}
            }
            false
        });
        let Some(equals) = equals else {
            return Binding::None;
        };
        Binding::Const {
            unit,
            ty: (at + 3, equals),
            init: (equals + 1, end),
        }
    }

    /// The value of the binding `name` at `place`, and why if unknown.
    fn value_of(&self, place: Place, name: &str, depth: usize) -> Val {
        let binding = self.binding(place, name);
        if let Err(why) = self.stable(&binding, place, name) {
            return Val::unknown(why);
        }
        match binding {
            Binding::Let {
                unit,
                init,
                element,
                start,
                ..
            } => {
                let init_place = Place {
                    unit,
                    start: init.0,
                    end: init.1,
                    at: start,
                };
                match element {
                    None => self.eval(init_place, depth + 1),
                    Some(index) => self.element(init_place, index, depth + 1),
                }
            }
            Binding::Param {
                function,
                index,
                unit,
            } => self.param_value(unit, &function, index, depth),
            Binding::Const { unit, init, .. } => self.eval(
                Place {
                    unit,
                    start: init.0,
                    end: init.1,
                    at: init.0,
                },
                depth + 1,
            ),
            Binding::None => Val::unknown(format!("`{name}` is no binding this proof can read")),
            Binding::Ambiguous => Val::unknown(format!("`{name}` is defined more than once")),
            Binding::Unread(why) => Val::unknown(why),
        }
    }

    /// The union of what every caller passes for a private helper's
    /// parameter.
    fn param_value(&self, _unit: usize, function: &Function, index: usize, depth: usize) -> Val {
        if function.public {
            return Val::unknown(format!(
                "`{}` is public, so its callers are unknown",
                function.name
            ));
        }
        let calls = match self.program.callers(&function.name, self.modules) {
            Ok(calls) => calls,
            Err(why) => return Val::unknown(why),
        };
        let mut values = BTreeSet::new();
        let mut path = None;
        for call in calls {
            let Some(&(start, end)) = call.arguments.get(index) else {
                return Val::unknown("a caller passes too few arguments");
            };
            match self.eval(
                Place {
                    unit: call.unit,
                    start,
                    end,
                    at: call.at,
                },
                depth + 1,
            ) {
                Val::Ints(set) => values.extend(set),
                Val::Path(resolved) if path.is_none() || path.as_ref() == Some(&resolved) => {
                    path = Some(resolved);
                }
                Val::Path(_) => return Val::unknown("callers pass different paths"),
                unknown @ Val::Unknown(_) => return unknown,
            }
        }
        match path {
            Some(path) if values.is_empty() => Val::Path(path),
            Some(_) => Val::unknown("callers pass both paths and numbers"),
            None => Val::Ints(values),
        }
    }

    /// Element `index` of the fixed array an expression gives: a private
    /// helper's tail `Some([..])` or `[..]` (the call alone, or with `?` or
    /// `.ok()?` after it), or an array literal, the whole expression.
    fn element(&self, place: Place, index: usize, depth: usize) -> Val {
        if depth > DEPTH {
            return Val::unknown("too deep to follow");
        }
        let tokens = self.program.tokens(place.unit);
        let mut start = place.start;
        let mut end = place.end;
        if let Some((function_unit, function)) = self.helper_call(place) {
            return match helper_tail(self.program.tokens(function_unit), &function) {
                Err(why) => Val::unknown(why),
                Ok((tail_start, tail_end)) => self.element(
                    Place {
                        unit: function_unit,
                        start: tail_start,
                        end: tail_end,
                        at: tail_start,
                    },
                    index,
                    depth + 1,
                ),
            };
        }
        if ident(tokens.get(start)) == Some("Some") && punct(tokens.get(start + 1)) == Some('(') {
            if matching(tokens, start + 1, '(', ')').map(|close| close + 1) != Some(end) {
                return Val::unknown("not a fixed array this proof can read");
            }
            start += 2;
            end -= 1;
        }
        if punct(tokens.get(start)) != Some('[') {
            return Val::unknown("not a fixed array this proof can read");
        }
        let Some(close) = matching(tokens, start, '[', ']').filter(|close| close + 1 == end) else {
            return Val::unknown("not one array literal");
        };
        if (start..close).any(|at| punct(tokens.get(at)) == Some(';')) {
            return Val::unknown("a repeated array literal");
        }
        match split_arguments(tokens, start + 1, close).get(index) {
            Some(&(from, to)) => self.eval(
                Place {
                    unit: place.unit,
                    start: from,
                    end: to,
                    at: place.at,
                },
                depth + 1,
            ),
            None => Val::unknown("the array is shorter than the pattern"),
        }
    }

    /// The private helper `place` is exactly a call of: `helper(args)`,
    /// `helper(args)?` or `helper(args).ok()?`.
    fn helper_call(&self, place: Place) -> Option<(usize, Function)> {
        let tokens = self.program.tokens(place.unit);
        let (path, open) = path_at(tokens, place.start)?;
        let close = matching(tokens, open, '(', ')')?;
        let rest = place.end.checked_sub(close + 1)?;
        let anchored = match rest {
            0 => true,
            1 => punct(tokens.get(close + 1)) == Some('?'),
            5 => {
                punct(tokens.get(close + 1)) == Some('.')
                    && ident(tokens.get(close + 2)) == Some("ok")
                    && punct(tokens.get(close + 3)) == Some('(')
                    && punct(tokens.get(close + 4)) == Some(')')
                    && punct(tokens.get(close + 5)) == Some('?')
            }
            _ => false,
        };
        if !anchored || path == "Some" {
            return None;
        }
        self.program.helper(place.unit, &path, self.modules)
    }

    /// The bounds early refusals put on `name` before `at`, in the
    /// function that holds `at`: (lowest, highest). A refusal is
    /// `if C { .. return ..; }` in a block that holds `at`, not after
    /// `else`, with no `else`, whose block ends in a `return` at its top
    /// level, between the binding and `at`; each top-level disjunct of `C`
    /// that is one comparison of `name` with a known value bounds it, and a
    /// disjunct with a top-level `&&` or a leading `!` bounds nothing.
    fn guards(
        &self,
        unit: usize,
        at: usize,
        name: &str,
        depth: usize,
    ) -> (Option<i128>, Option<i128>) {
        let tokens = self.program.tokens(unit);
        let Some(function) = self.program.function_at(unit, at) else {
            return (None, None);
        };
        let site = Place {
            unit,
            start: at,
            end: at,
            at,
        };
        let binding = self.binding(site, name);
        if self.stable(&binding, site, name).is_err() {
            return (None, None);
        }
        let from = match binding {
            Binding::Let {
                start,
                mutable: false,
                ..
            } => start,
            Binding::Param { .. } => function.open,
            _ => return (None, None),
        };
        let mut low = None;
        let mut high = None;
        for start in from..at {
            if ident(tokens.get(start)) != Some("if") || !encloses(tokens, start, at) {
                continue;
            }
            let after_else = start
                .checked_sub(1)
                .is_some_and(|before| ident(tokens.get(before)) == Some("else"));
            let Some(open) = condition_end(tokens, start + 1, at) else {
                continue;
            };
            let Some(close) = matching(tokens, open, '{', '}') else {
                continue;
            };
            let has_else = ident(tokens.get(close + 1)) == Some("else");
            if after_else || has_else || close > at || !ends_in_return(tokens, open, close) {
                continue;
            }
            for (left, right) in split_or(tokens, start + 1, open) {
                let bounding = (left..right).all(|index| {
                    !(punct(tokens.get(index)) == Some('&')
                        && punct(tokens.get(index + 1)) == Some('&'))
                }) && punct(tokens.get(left)) != Some('!');
                if !bounding || !top_level(tokens, left, right) {
                    continue;
                }
                if let Some((low_bound, high_bound)) =
                    self.refusal(unit, start, name, left, right, depth)
                {
                    if let Some(value) = low_bound {
                        low = Some(low.map_or(value, |old: i128| old.max(value)));
                    }
                    if let Some(value) = high_bound {
                        high = Some(high.map_or(value, |old: i128| old.min(value)));
                    }
                }
            }
        }
        (low, high)
    }

    /// What surviving the refusal `left..right` (one comparison of `name`
    /// with a known value) says of `name`: its lowest and highest values.
    fn refusal(
        &self,
        unit: usize,
        at: usize,
        name: &str,
        left: usize,
        right: usize,
        depth: usize,
    ) -> Option<(Option<i128>, Option<i128>)> {
        let tokens = self.program.tokens(unit);
        let operator_at = (left..right)
            .find(|index| matches!(punct(tokens.get(*index)), Some('<' | '>' | '!' | '=')))?;
        let first = punct(tokens.get(operator_at))?;
        let equals = punct(tokens.get(operator_at + 1)) == Some('=');
        let operator = match (first, equals) {
            ('<', false) => "<",
            ('<', true) => "<=",
            ('>', false) => ">",
            ('>', true) => ">=",
            ('!', true) => "!=",
            _ => return None,
        };
        let rhs_start = operator_at + if equals { 2 } else { 1 };
        let lhs_is_name = operator_at == left + 1 && ident(tokens.get(left)) == Some(name);
        let rhs_is_name = right == rhs_start + 1 && ident(tokens.get(rhs_start)) == Some(name);
        let (other, operator) = if lhs_is_name {
            ((rhs_start, right), operator)
        } else if rhs_is_name {
            let flipped = match operator {
                "<" => ">",
                "<=" => ">=",
                ">" => "<",
                ">=" => "<=",
                same => same,
            };
            ((left, operator_at), flipped)
        } else {
            return None;
        };
        let Val::Ints(set) = self.eval(
            Place {
                unit,
                start: other.0,
                end: other.1,
                at,
            },
            depth + 1,
        ) else {
            return None;
        };
        let [bound] = set.into_iter().collect::<Vec<_>>()[..] else {
            return None;
        };
        // The refusal exits when the comparison holds; what passes is its
        // negation.
        Some(match operator {
            "<" => (Some(bound), None),
            "<=" => (Some(bound.checked_add(1)?), None),
            ">" => (None, Some(bound)),
            ">=" => (None, Some(bound.checked_sub(1)?)),
            // `!=`: what passes equals the bound.
            "!=" => (Some(bound), Some(bound)),
            _ => return None,
        })
    }

    /// The type of `name` at `place`: its declared type as a resolved path.
    fn type_of(&self, place: Place, name: &str, depth: usize) -> Option<String> {
        if depth > DEPTH {
            return None;
        }
        match self.binding(place, name) {
            Binding::Let {
                unit, ty: Some(ty), ..
            }
            | Binding::Const { unit, ty, .. } => self.type_path(unit, ty),
            Binding::Let {
                unit,
                init,
                element: Some(index),
                ty: None,
                start,
                ..
            } => self.element_type(
                Place {
                    unit,
                    start: init.0,
                    end: init.1,
                    at: start,
                },
                index,
            ),
            Binding::Let {
                unit,
                init,
                ty: None,
                start,
                ..
            } => {
                // A typed literal or another binding.
                let tokens = self.program.tokens(unit);
                if init.1 == init.0 + 1 {
                    let word = ident(tokens.get(init.0))?;
                    if let Some((_, Some(suffix))) = literal(word) {
                        return Some(suffix.to_owned());
                    }
                    return self.type_of(
                        Place {
                            unit,
                            start: init.0,
                            end: init.1,
                            at: start,
                        },
                        word,
                        depth + 1,
                    );
                }
                None
            }
            Binding::Param {
                function,
                index,
                unit,
            } => {
                let (_, from, to, _) = function.params.get(index)?.as_ref()?;
                self.type_path(unit, (*from, *to))
            }
            _ => None,
        }
    }

    /// The element type of the fixed array a private helper returns.
    fn element_type(&self, place: Place, _index: usize) -> Option<String> {
        let (unit, function) = self.helper_call(place)?;
        let (from, to) = function.returns?;
        let tokens = self.program.tokens(unit);
        // Exactly `[T; N]` or `Option<[T; N]>`.
        let open = if punct(tokens.get(from)) == Some('[') {
            from
        } else if ident(tokens.get(from)) == Some("Option")
            && punct(tokens.get(from + 1)) == Some('<')
            && punct(tokens.get(to.checked_sub(1)?)) == Some('>')
        {
            from + 2
        } else {
            return None;
        };
        let close = matching(tokens, open, '[', ']')?;
        if close + 1 != to && close + 2 != to {
            return None;
        }
        let semicolon = (open..close).find(|index| punct(tokens.get(*index)) == Some(';'))?;
        self.type_path(unit, (open + 1, semicolon))
    }

    /// A type written at `range`, as a resolved path (primitives as is).
    fn type_path(&self, unit: usize, range: (usize, usize)) -> Option<String> {
        let tokens = self.program.tokens(unit);
        let (path, end) = path_at(tokens, range.0)?;
        if end != range.1 {
            return None;
        }
        if primitive(&path) {
            return Some(path);
        }
        let file = self.program.module.get(unit)?;
        self.modules.canonical(&path, file.path, file.imports)
    }

    /// The size of a type, by its resolved path or name (`size_of`).
    fn size_of(&self, path: &str, depth: usize) -> Option<i128> {
        self.layout(path, depth).map(|(size, _)| size)
    }

    /// The size and alignment of a type: an integer type, an alias of the
    /// module, or a `#[repr(C)]` struct of the module laid out as C does.
    fn layout(&self, path: &str, depth: usize) -> Option<(i128, i128)> {
        if depth > DEPTH {
            return None;
        }
        if let Some((bits, _)) = self.program.int_type(path) {
            let size = i128::from(bits / 8);
            return Some((size, size));
        }
        let alias = self.program.item(path, "type").ok();
        let structure = self.program.item(path, "struct").ok();
        match (alias, structure) {
            (Some((unit, at)), None) => {
                let tokens = self.program.tokens(unit);
                if punct(tokens.get(at + 2)) != Some('=') {
                    return None;
                }
                let end = statement_end(tokens, at + 3)?;
                let target = self.type_path(unit, (at + 3, end))?;
                self.layout(&target, depth + 1)
            }
            (None, Some((unit, at))) => {
                let tokens = self.program.tokens(unit);
                if punct(tokens.get(at + 2)) != Some('{') || !repr_c(tokens, at) {
                    return None;
                }
                let close = matching(tokens, at + 2, '{', '}')?;
                self.struct_layout(unit, at + 3, close, depth)
            }
            _ => None,
        }
    }

    /// The layout of a C struct's fields between `start` and `end`.
    fn struct_layout(
        &self,
        unit: usize,
        start: usize,
        end: usize,
        depth: usize,
    ) -> Option<(i128, i128)> {
        let tokens = self.program.tokens(unit);
        let mut size = 0_i128;
        let mut align = 1_i128;
        for (from, to) in split_types(tokens, start, end) {
            let colon = (from..to).find(|index| punct(tokens.get(*index)) == Some(':'))?;
            let (field_size, field_align) = self.field_layout(unit, colon + 1, to, depth)?;
            align = align.max(field_align);
            size = round_up(size, field_align)?.checked_add(field_size)?;
        }
        Some((round_up(size, align)?, align))
    }

    fn field_layout(
        &self,
        unit: usize,
        start: usize,
        end: usize,
        depth: usize,
    ) -> Option<(i128, i128)> {
        let tokens = self.program.tokens(unit);
        if punct(tokens.get(start)) == Some('[') {
            let semicolon = (start..end).find(|index| punct(tokens.get(*index)) == Some(';'))?;
            let (element, align) = self.field_layout(unit, start + 1, semicolon, depth + 1)?;
            let Val::Ints(count) = self.eval(
                Place {
                    unit,
                    start: semicolon + 1,
                    end: end - 1,
                    at: start,
                },
                depth + 1,
            ) else {
                return None;
            };
            let [count] = count.into_iter().collect::<Vec<_>>()[..] else {
                return None;
            };
            return Some((element.checked_mul(count)?, align));
        }
        if punct(tokens.get(start)) == Some('*') {
            return Some((8, 8));
        }
        let path = self.type_path(unit, (start, end))?;
        self.layout(&path, depth + 1)
    }
}

/// `value` rounded up to a multiple of `align` (at least 1).
fn round_up(value: i128, align: i128) -> Option<i128> {
    let align = align.max(1);
    value
        .checked_add(align - 1)?
        .checked_div(align)?
        .checked_mul(align)
}

/// Whether the struct whose keyword is at `at` carries `#[repr(C...)]`.
fn repr_c(tokens: &[Token], at: usize) -> bool {
    let start = (0..at)
        .rev()
        .find(|index| matches!(punct(tokens.get(*index)), Some(';' | '}')))
        .map_or(0, |index| index + 1);
    // Exactly `#[repr(C)]`: no `packed`, `align` or other form.
    (start..at).any(|index| {
        ident(tokens.get(index)) == Some("repr")
            && punct(tokens.get(index + 1)) == Some('(')
            && ident(tokens.get(index + 2)) == Some("C")
            && punct(tokens.get(index + 3)) == Some(')')
            && punct(tokens.get(index + 4)) == Some(']')
    }) && !(start..at).any(|index| {
        ident(tokens.get(index)) == Some("repr") && ident(tokens.get(index + 2)) != Some("C")
    })
}

/// Where the statement starting at `from` ends: its `;` at depth 0.
fn statement_end(tokens: &[Token], from: usize) -> Option<usize> {
    let mut depth = 0_i32;
    for at in from..tokens.len() {
        match punct(tokens.get(at)) {
            Some('(' | '[' | '{') => depth += 1,
            Some(')' | ']' | '}') => depth -= 1,
            Some(';') if depth == 0 => return Some(at),
            _ => {}
        }
        if depth < 0 {
            return None;
        }
    }
    None
}

/// Whether the block holding the token at `from` still holds `to`: no
/// brace that closes it lies between them.
fn encloses(tokens: &[Token], from: usize, to: usize) -> bool {
    let mut depth = 0_i32;
    for at in from..to {
        match punct(tokens.get(at)) {
            Some('{') => depth += 1,
            Some('}') => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    true
}

/// The value a private helper returns: its tail expression, when its body
/// holds no `return` (an early `return` could give another value). A `?`
/// gives the caller only an `Err` or `None`, which a value proof never
/// reads as the helper's value.
fn helper_tail(tokens: &[Token], function: &Function) -> Result<(usize, usize), String> {
    if (function.open..function.close)
        .any(|at| ident(tokens.get(at)) == Some("return") && tokens.get(at).is_some_and(|t| !t.raw))
    {
        return Err(format!(
            "`{}` returns early, so its value is not its tail",
            function.name
        ));
    }
    tail(tokens, function).ok_or_else(|| format!("`{}` has no tail expression", function.name))
}

/// The tail expression of a function's body: after its last top-level
/// `;`, before its `}`.
fn tail(tokens: &[Token], function: &Function) -> Option<(usize, usize)> {
    let mut depth = 0_i32;
    let mut start = function.open + 1;
    for at in function.open + 1..function.close {
        match punct(tokens.get(at)) {
            Some('(' | '[' | '{') => depth += 1,
            Some(')' | ']') => depth -= 1,
            Some('}') => {
                depth -= 1;
                // A block statement (`for`, `if` without a value) ends
                // where a new statement starts with a name.
                if depth == 0
                    && at + 1 < function.close
                    && ident(tokens.get(at + 1)).is_some_and(|word| word != "else")
                {
                    start = at + 1;
                }
            }
            Some(';') if depth == 0 => start = at + 1,
            _ => {}
        }
    }
    (start < function.close).then_some((start, function.close))
}

/// The ranges of `start..end` between top-level `||`: each one comparison.
fn split_or(tokens: &[Token], start: usize, end: usize) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut from = start;
    let mut at = start;
    let mut depth = 0_i32;
    while at < end {
        match punct(tokens.get(at)) {
            Some('(' | '[' | '{') => depth += 1,
            Some(')' | ']' | '}') => depth -= 1,
            _ => {}
        }
        if depth == 0
            && punct(tokens.get(at)) == Some('|')
            && punct(tokens.get(at + 1)) == Some('|')
        {
            found.push((from, at));
            from = at + 2;
            at += 2;
            continue;
        }
        at += 1;
    }
    found.push((from, end));
    found
}

/// Whether `start..end` holds no `(`, `[` or `{` group that is the whole
/// range or wraps a `||`: a parenthesized disjunction is read as nothing.
fn top_level(tokens: &[Token], start: usize, end: usize) -> bool {
    !(punct(tokens.get(start)) == Some('(')
        && matching(tokens, start, '(', ')').is_some_and(|close| close + 1 == end))
}

/// The `{` that opens the block of an `if` whose condition starts at
/// `from`: the first `{` at depth zero, before `limit`.
fn condition_end(tokens: &[Token], from: usize, limit: usize) -> Option<usize> {
    let mut depth = 0_i32;
    (from..limit).find(|index| {
        match punct(tokens.get(*index)) {
            Some('(' | '[') => depth += 1,
            Some(')' | ']') => depth -= 1,
            Some('{') => return depth == 0,
            _ => {}
        }
        false
    })
}

/// Whether the block `open..=close` ends in a `return` statement at its
/// own top level: so the block always leaves the function.
fn ends_in_return(tokens: &[Token], open: usize, close: usize) -> bool {
    let mut depth = 0_i32;
    let mut last = open + 1;
    for at in open + 1..close {
        match punct(tokens.get(at)) {
            Some('(' | '[' | '{') => depth += 1,
            Some(')' | ']' | '}') => depth -= 1,
            Some(';') if depth == 0 && at + 1 < close => last = at + 1,
            _ => {}
        }
    }
    ident(tokens.get(last)) == Some("return") && tokens.get(last).is_some_and(|token| !token.raw)
}

/// Where the pattern of the `let` at `start` ends: its `=`, or the `;` of
/// a `let` without a value.
fn let_pattern_end(tokens: &[Token], start: usize) -> Option<usize> {
    let mut depth = 0_i32;
    (start + 1..tokens.len()).find(|index| {
        match punct(tokens.get(*index)) {
            Some('(' | '[' | '{' | '<') => depth += 1,
            Some(')' | ']' | '}') => depth -= 1,
            Some('>') if punct(tokens.get(index.wrapping_sub(1))) != Some('-') => depth -= 1,
            Some(';') => return true,
            Some('=') => {
                return depth == 0
                    && punct(tokens.get(*index + 1)) != Some('=')
                    && punct(tokens.get(*index + 1)) != Some('>');
            }
            _ => {}
        }
        false
    })
}

/// Whether `name` is bound again between `from` and `at` by a pattern
/// this proof does not read: a `for` loop's, a closure's parameters, a
/// match arm's.
fn rebinds(tokens: &[Token], from: usize, at: usize, name: &str) -> bool {
    let named =
        |start: usize, end: usize| (start..end).any(|index| ident(tokens.get(index)) == Some(name));
    for index in from..at {
        // `for PAT in`.
        if ident(tokens.get(index)) == Some("for") {
            let in_at = (index + 1..at).find(|later| ident(tokens.get(*later)) == Some("in"));
            if in_at.is_some_and(|in_at| named(index + 1, in_at)) {
                return true;
            }
        }
        // `|PAT, ..|` after a token that can start an expression.
        if punct(tokens.get(index)) == Some('|')
            && punct(tokens.get(index + 1)) != Some('|')
            && punct(tokens.get(index.wrapping_sub(1))) != Some('|')
        {
            let opens = index == 0
                || matches!(
                    punct(tokens.get(index - 1)),
                    Some('(' | ',' | '=' | '{' | ';')
                )
                || ident(tokens.get(index - 1)) == Some("move");
            let close = (index + 1..at).find(|later| punct(tokens.get(*later)) == Some('|'));
            if opens && close.is_some_and(|close| named(index + 1, close)) {
                return true;
            }
        }
        // `PAT =>` back to the arm's start.
        if punct(tokens.get(index)) == Some('=') && punct(tokens.get(index + 1)) == Some('>') {
            let mut depth = 0_i32;
            let mut arm = index;
            while arm > from {
                arm -= 1;
                match punct(tokens.get(arm)) {
                    Some(')' | ']' | '}') => depth += 1,
                    Some('{' | ',') if depth == 0 => break,
                    Some('(' | '[' | '{') => depth -= 1,
                    _ => {}
                }
            }
            if named(arm + 1, index) {
                return true;
            }
        }
    }
    false
}

/// Whether `at` lies in the body of a `loop`, `while` or `for` that
/// starts after `from`: a value read there may be one a later iteration
/// wrote.
fn in_loop(tokens: &[Token], from: usize, at: usize) -> bool {
    (from + 1..at).any(|index| {
        matches!(ident(tokens.get(index)), Some("loop" | "while" | "for"))
            && condition_end(tokens, index + 1, at).is_some_and(|open| {
                matching(tokens, open, '{', '}').is_some_and(|close| open < at && at < close)
            })
    })
}

/// A binding a name stands for.
#[derive(Clone, Debug)]
enum Binding {
    Let {
        unit: usize,
        start: usize,
        mutable: bool,
        ty: Option<(usize, usize)>,
        init: (usize, usize),
        /// The element of a destructured fixed array it binds.
        element: Option<usize>,
    },
    Param {
        function: Function,
        index: usize,
        unit: usize,
    },
    Const {
        unit: usize,
        ty: (usize, usize),
        init: (usize, usize),
    },
    None,
    Ambiguous,
    /// Bound by a form this proof does not read (an uninitialized `let`,
    /// a tuple or struct pattern, `if let`, `for`, a closure parameter, a
    /// match arm), so nothing is known of it.
    Unread(String),
}

/// The `let` at `start` if it binds `name`: `let [mut] NAME [: T] = E;`,
/// or `let Some([..]) = E else {..};` / `let [..] = E;` with `name` in the
/// array pattern.
fn let_of(tokens: &[Token], start: usize, name: &str) -> Option<Binding> {
    let mut at = start + 1;
    let mutable = ident(tokens.get(at)) == Some("mut");
    if mutable {
        at += 1;
    }
    // The `=` of this `let` only: never past its own `;`.
    let equals_at = |_: usize| {
        let equals = let_pattern_end(tokens, start)?;
        (punct(tokens.get(equals)) == Some('=')).then_some(equals)
    };
    let init_end = |from: usize| -> Option<usize> {
        let end = statement_end(tokens, from)?;
        // A let-else ends its value at `else`.
        let mut depth = 0_i32;
        let else_at = (from..end).find(|index| {
            match punct(tokens.get(*index)) {
                Some('(' | '[' | '{') => depth += 1,
                Some(')' | ']' | '}') => depth -= 1,
                _ => {}
            }
            depth == 0 && ident(tokens.get(*index)) == Some("else")
        });
        Some(else_at.unwrap_or(end))
    };
    if ident(tokens.get(at)) == Some(name) {
        let ty = (punct(tokens.get(at + 1)) == Some(':'))
            .then(|| (at + 2, equals_at(at + 2).unwrap_or(at + 2)));
        let equals = match ty {
            Some((_, equals)) => equals,
            None if punct(tokens.get(at + 1)) == Some('=') => at + 1,
            None => return None,
        };
        if punct(tokens.get(equals)) != Some('=') {
            return None;
        }
        return Some(Binding::Let {
            unit: 0,
            start,
            mutable,
            ty,
            init: (equals + 1, init_end(equals + 1)?),
            element: None,
        });
    }
    // A destructured fixed array.
    let mut open = at;
    if ident(tokens.get(open)) == Some("Some") && punct(tokens.get(open + 1)) == Some('(') {
        open += 2;
    }
    if punct(tokens.get(open)) != Some('[') {
        return None;
    }
    let close = matching(tokens, open, '[', ']')?;
    let names: Vec<(usize, usize)> = split_arguments(tokens, open + 1, close);
    let index = names
        .iter()
        .position(|(from, to)| *to == from + 1 && ident(tokens.get(*from)) == Some(name))?;
    let after = if open == at { close + 1 } else { close + 2 };
    let equals = equals_at(after)?;
    Some(Binding::Let {
        unit: 0,
        start,
        mutable,
        ty: None,
        init: (equals + 1, init_end(equals + 1)?),
        element: Some(index),
    })
}

/// A precedence-climbing reader of the expressions the proofs accept.
struct Parser<'p, 'a, 'b> {
    prover: &'p Prover<'a, 'b>,
    place: Place,
    index: usize,
    depth: usize,
}

impl Parser<'_, '_, '_> {
    fn tokens(&self) -> &[Token] {
        self.prover.program.tokens(self.place.unit)
    }

    fn peek(&self) -> Option<char> {
        punct(self.tokens().get(self.index)).filter(|_| self.index < self.place.end)
    }

    /// `|` (0), `+` and `-` (1), `*` (2), then casts and atoms.
    fn binary(&mut self, level: u8) -> Val {
        if level > 2 {
            return self.cast();
        }
        let mut left = self.binary(level + 1);
        loop {
            let operator = match (level, self.peek()) {
                (0, Some('|')) if punct(self.tokens().get(self.index + 1)) != Some('|') => '|',
                (1, Some(operator @ ('+' | '-'))) => operator,
                (2, Some('*')) => '*',
                _ => return left,
            };
            self.index += 1;
            let right = self.binary(level + 1);
            left = combine(&left, &right, operator);
        }
    }

    fn cast(&mut self) -> Val {
        let mut value = self.atom();
        while self.index < self.place.end && ident(self.tokens().get(self.index)) == Some("as") {
            let Some((path, end)) = path_at(self.tokens(), self.index + 1) else {
                return Val::unknown("a cast to a type this proof does not read");
            };
            self.index = end;
            let file = self.prover.program.module.get(self.place.unit);
            let resolved = if primitive(&path) {
                path
            } else {
                match file.and_then(|file| {
                    self.prover
                        .modules
                        .canonical(&path, file.path, file.imports)
                }) {
                    Some(resolved) => resolved,
                    None => {
                        return Val::unknown(format!("a cast to `{path}`, which does not resolve"));
                    }
                }
            };
            let range = self.alias_range(&resolved);
            value = match (value, range) {
                (Val::Ints(set), Some((low, high))) => {
                    if set.iter().all(|value| (low..=high).contains(value)) {
                        Val::Ints(set)
                    } else {
                        Val::unknown(format!(
                            "a cast to `{resolved}` that does not keep the value"
                        ))
                    }
                }
                (Val::Ints(_), None) => {
                    Val::unknown(format!("a cast to `{resolved}`, whose range is unknown"))
                }
                // A cast of a path (a pointer, a variant) is its address or
                // discriminant, no longer the path.
                (Val::Path(path), _) => Val::unknown(format!("a cast of `{path}`")),
                (unknown @ Val::Unknown(_), _) => unknown,
            };
        }
        value
    }

    /// The range of an integer type or of an alias of one.
    fn alias_range(&self, resolved: &str) -> Option<(i128, i128)> {
        let program = self.prover.program;
        let mut path = resolved.to_owned();
        for _ in 0..DEPTH {
            if let Some(bits) = program.int_type(&path) {
                return Some(int_range(bits));
            }
            // An alias of the module: `type Name = Target;`, followed.
            let (unit, at) = program.item(&path, "type").ok()?;
            let tokens = program.tokens(unit);
            if punct(tokens.get(at + 2)) != Some('=') {
                return None;
            }
            let end = statement_end(tokens, at + 3)?;
            path = self.prover.type_path(unit, (at + 3, end))?;
        }
        None
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one arm per source form the design's initial forms list, so one place shows \
                  every expression the proofs read"
    )]
    fn atom(&mut self) -> Val {
        let tokens = self.prover.program.tokens(self.place.unit);
        let start = self.index;
        if start >= self.place.end {
            return Val::unknown("an expression is missing");
        }
        match punct(tokens.get(start)) {
            Some('(') => {
                let Some(close) =
                    matching(tokens, start, '(', ')').filter(|close| *close < self.place.end)
                else {
                    return Val::unknown("an unclosed parenthesis");
                };
                self.index = close + 1;
                return self.prover.eval(
                    Place {
                        unit: self.place.unit,
                        start: start + 1,
                        end: close,
                        at: self.place.at,
                    },
                    self.depth + 1,
                );
            }
            Some('-') => {
                self.index += 1;
                return match self.atom() {
                    Val::Ints(set) => Val::Ints(set.into_iter().map(|value| -value).collect()),
                    other => other,
                };
            }
            _ => {}
        }
        if ident(tokens.get(start)) == Some("unsafe") {
            self.index = self.place.end;
            return Val::unknown("a foreign call's result");
        }
        if ident(tokens.get(start)) == Some("match") {
            return self.matched();
        }
        if let Some((value, _)) = ident(tokens.get(start)).and_then(literal) {
            self.index += 1;
            return Val::int(value);
        }
        let Some((path, end)) = path_at(tokens, start) else {
            return Val::unknown(format!(
                "an expression this proof does not read, at line {}",
                self.prover.line(self.place.unit, start)
            ));
        };
        self.index = end;
        // `size_of::<T>()`, with `size_of` resolving to `core::mem`'s.
        let inside = end < self.place.end;
        if inside
            && matches!(
                tokens.get(end).map(|token| &token.kind),
                Some(TokenKind::PathSep)
            )
            && punct(tokens.get(end + 1)) == Some('<')
        {
            let file = self.prover.program.module.get(self.place.unit);
            let canonical = file.and_then(|file| {
                self.prover
                    .modules
                    .canonical(&path, file.path, file.imports)
            });
            if canonical.as_deref() != Some("core::mem::size_of") {
                self.index = self.place.end;
                return Val::unknown(format!("a generic call of `{path}`"));
            }
            let Some(close) = matching(tokens, end + 1, '<', '>') else {
                return Val::unknown("an unclosed `size_of`");
            };
            if punct(tokens.get(close + 1)) != Some('(')
                || punct(tokens.get(close + 2)) != Some(')')
            {
                self.index = self.place.end;
                return Val::unknown("`size_of` named but not called");
            }
            let ty = self.prover.type_path(self.place.unit, (end + 2, close));
            self.index = close + 3;
            return match ty.and_then(|ty| self.prover.size_of(&ty, self.depth + 1)) {
                Some(size) => Val::int(size),
                None => Val::unknown("the size of a type this proof does not read"),
            };
        }
        if inside && punct(tokens.get(end)) == Some('(') {
            let Some(close) = matching(tokens, end, '(', ')') else {
                return Val::unknown("an unclosed call");
            };
            self.index = close + 1;
            return self.call(&path, end, close);
        }
        if inside && matches!(punct(tokens.get(end)), Some('.' | '{')) {
            self.index = self.place.end;
            return Val::unknown(format!(
                "`{path}` used through a method or as a struct, which this proof does not read as a number"
            ));
        }
        if path.contains("::") {
            // A constant through its module, or a path such as an enum
            // variant: by its canonical path, never its last segment.
            return match self.prover.constant(self.place.unit, &path) {
                Binding::Const { unit, init, .. } => self.prover.eval(
                    Place {
                        unit,
                        start: init.0,
                        end: init.1,
                        at: init.0,
                    },
                    self.depth + 1,
                ),
                Binding::Ambiguous => Val::unknown(format!("`{path}` is defined more than once")),
                _ => {
                    let file = self.prover.program.module.get(self.place.unit);
                    match file.and_then(|file| {
                        self.prover
                            .modules
                            .canonical(&path, file.path, file.imports)
                    }) {
                        Some(resolved) => Val::Path(resolved),
                        None => Val::unknown(format!("`{path}` does not resolve")),
                    }
                }
            };
        }
        let value = self.prover.value_of(self.place, &path, self.depth + 1);
        if let Val::Unknown(_) = &value {
            // A path of an imported item (an enum variant re-exported).
            let file = self.prover.program.module.get(self.place.unit);
            if let Some(resolved) = file
                .filter(|file| matches!(file.imports.names.get(&path), Some(Some(_))))
                .and_then(|file| {
                    self.prover
                        .modules
                        .canonical(&path, file.path, file.imports)
                })
            {
                return Val::Path(resolved);
            }
        }
        value
    }

    /// A call: `Some(x)`, `core::ptr::null()`, or a private helper's
    /// return.
    fn call(&mut self, path: &str, open: usize, close: usize) -> Val {
        let file = self.prover.program.module.get(self.place.unit);
        let resolved =
            file.and_then(|file| self.prover.modules.canonical(path, file.path, file.imports));
        if matches!(
            resolved.as_deref(),
            Some("core::ptr::null" | "core::ptr::null_mut")
        ) && close == open + 1
        {
            return Val::Path("core::ptr::null".to_owned());
        }
        let some = path == "Some"
            && file.is_some_and(|file| {
                !file.imports.opaque && !file.imports.names.contains_key("Some")
            });
        if some {
            return self.prover.eval(
                Place {
                    unit: self.place.unit,
                    start: open + 1,
                    end: close,
                    at: self.place.at,
                },
                self.depth + 1,
            );
        }
        let Some((unit, function)) =
            self.prover
                .program
                .helper(self.place.unit, path, self.prover.modules)
        else {
            return Val::unknown(format!(
                "a call of `{path}`, no private helper of the module"
            ));
        };
        let (start, end) = match helper_tail(self.prover.program.tokens(unit), &function) {
            Ok(tail) => tail,
            Err(why) => return Val::unknown(why),
        };
        self.prover.eval(
            Place {
                unit,
                start,
                end,
                at: start,
            },
            self.depth + 1,
        )
    }

    /// `match SCRUTINEE { PAT => VALUE, .. }` with no guard: the union of
    /// its values.
    fn matched(&mut self) -> Val {
        let tokens = self.prover.program.tokens(self.place.unit);
        let Some(open) =
            (self.index..self.place.end).find(|index| punct(tokens.get(*index)) == Some('{'))
        else {
            return Val::unknown("a match without arms");
        };
        let Some(close) = matching(tokens, open, '{', '}') else {
            return Val::unknown("an unclosed match");
        };
        self.index = close + 1;
        let mut values = BTreeSet::new();
        let mut path: Option<String> = None;
        let arms = split_arguments(tokens, open + 1, close);
        if arms.is_empty() {
            return Val::unknown("a match with no arm");
        }
        for (from, to) in arms {
            let Some(arrow) = (from..to).find(|index| {
                punct(tokens.get(*index)) == Some('=') && punct(tokens.get(*index + 1)) == Some('>')
            }) else {
                return Val::unknown("a match arm this proof does not read");
            };
            if (from..arrow).any(|index| ident(tokens.get(index)) == Some("if")) {
                return Val::unknown("a match arm with a guard");
            }
            match self.prover.eval(
                Place {
                    unit: self.place.unit,
                    start: arrow + 2,
                    end: to,
                    at: self.place.at,
                },
                self.depth + 1,
            ) {
                Val::Ints(set) => values.extend(set),
                Val::Path(arm) if path.as_ref().is_none_or(|path| *path == arm) => {
                    path = Some(arm);
                }
                Val::Path(_) => return Val::unknown("match arms give different paths"),
                unknown @ Val::Unknown(_) => return unknown,
            }
        }
        match path {
            Some(path) if values.is_empty() => Val::Path(path),
            Some(_) => Val::unknown("match arms give both paths and numbers"),
            None => Val::Ints(values),
        }
    }
}

/// `left operator right` over known values, checked.
fn combine(left: &Val, right: &Val, operator: char) -> Val {
    let (Val::Ints(left), Val::Ints(right)) = (left, right) else {
        return match (left, right) {
            (Val::Unknown(why), _) | (_, Val::Unknown(why)) => Val::Unknown(why.clone()),
            _ => Val::unknown("arithmetic on a path"),
        };
    };
    let mut values = BTreeSet::new();
    for a in left {
        for b in right {
            let value = match operator {
                '|' => Some(a | b),
                '+' => a.checked_add(*b),
                '-' => a.checked_sub(*b),
                '*' => a.checked_mul(*b),
                _ => return Val::unknown(format!("the operator `{operator}`")),
            };
            match value {
                Some(value) => {
                    values.insert(value);
                }
                None => return Val::unknown("an expression that overflows"),
            }
        }
    }
    Val::Ints(values)
}

/// The objects an operand reaches, each with the place it is named at.
type Objects = Vec<(Place, Object)>;

/// An operand's declared pointee type, if a typed raw pointer whose
/// value no `.cast()` changed, and the objects it reaches.
type Pointee = (Declared, Objects);

/// What a pointer's annotations say of its pointee.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Declared {
    /// No annotation says anything.
    Nothing,
    /// The type an annotation gives.
    Type(String),
    /// A `.cast()` changed the pointer's type on the way, so no annotation
    /// outside it speaks for the object.
    Cast,
}

/// A struct literal: its unit, each field's name and value range, and
/// where it stands.
type Literal = (usize, Vec<(String, usize, usize)>, usize);

/// An array literal: its unit, each element's range, and where it stands.
type ArrayLiteral = (usize, Vec<(usize, usize)>, usize);

/// What an object an operand points to is.
#[derive(Clone, Debug)]
enum Object {
    /// A binding (a local or a constant) at a place.
    Binding { place: Place, name: String },
    /// The referent of reference parameter `index` of a private helper,
    /// through every caller.
    Referent { function: Function, index: usize },
    /// A C string literal's text.
    CString(String),
}

impl Prover<'_, '_> {
    /// Where an operand at `place` (one binding or expression) points:
    /// its declared pointee type, if a typed raw pointer, and the objects
    /// it reaches.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per pointer form the design's initial forms list, so one place shows \
                  every pointer the proofs follow"
    )]
    fn pointee(&self, place: Place, depth: usize) -> Result<Pointee, String> {
        if depth > DEPTH {
            return Err("too deep to follow".to_owned());
        }
        let tokens = self.program.tokens(place.unit);
        let (start, end) = (place.start, place.end);
        // A single binding: its declared type and its initializer.
        if end == start + 1
            && let Some(name) = ident(tokens.get(start))
        {
            let binding = self.binding(place, name);
            self.stable(&binding, place, name)?;
            return match binding {
                Binding::Let {
                    unit,
                    ty,
                    init,
                    start: let_at,
                    ..
                } => {
                    // A cast anywhere on the way changes what an outer
                    // annotation says: the pointee is then the object the
                    // borrow reaches.
                    let (inner, objects) = self.pointee(
                        Place {
                            unit,
                            start: init.0,
                            end: init.1,
                            at: let_at,
                        },
                        depth + 1,
                    )?;
                    let declared = match inner {
                        Declared::Cast => Declared::Cast,
                        inner => match ty.and_then(|ty| self.pointer_target(unit, ty)) {
                            Some(ty) => Declared::Type(ty),
                            None => inner,
                        },
                    };
                    Ok((declared, objects))
                }
                Binding::Param {
                    function,
                    index,
                    unit,
                } => {
                    // A reference parameter coerced: its referent.
                    let declared = function
                        .params
                        .get(index)
                        .and_then(Option::as_ref)
                        .and_then(|(_, from, to, _)| self.reference_target(unit, (*from, *to)));
                    Ok((
                        declared.map_or(Declared::Nothing, Declared::Type),
                        vec![(place, Object::Referent { function, index })],
                    ))
                }
                _ => Err(format!("`{name}` is no binding this proof can read")),
            };
        }
        // `(EXPR).cast()`.
        if punct(tokens.get(start)) == Some('(')
            && let Some(close) = matching(tokens, start, '(', ')')
            && punct(tokens.get(close + 1)) == Some('.')
            && ident(tokens.get(close + 2)) == Some("cast")
            && punct(tokens.get(close + 3)) == Some('(')
            && punct(tokens.get(close + 4)) == Some(')')
            && close + 5 == end
        {
            let (_, objects) = self.pointee(
                Place {
                    unit: place.unit,
                    start: start + 1,
                    end: close,
                    at: place.at,
                },
                depth + 1,
            )?;
            return Ok((Declared::Cast, objects));
        }
        // `&raw mut X`, `&raw const X`, `&raw mut *P`, `&mut X`, `&X`.
        if punct(tokens.get(start)) == Some('&') {
            let mut at = start + 1;
            if ident(tokens.get(at)) == Some("raw") {
                at += 1;
            }
            if matches!(ident(tokens.get(at)), Some("mut" | "const")) {
                at += 1;
            }
            let deref = punct(tokens.get(at)) == Some('*');
            if deref {
                at += 1;
            }
            let Some(name) = ident(tokens.get(at)).filter(|_| at + 1 == end) else {
                return Err("a borrow of something other than one binding".to_owned());
            };
            if deref {
                return match self.binding(place, name) {
                    Binding::Param {
                        function,
                        index,
                        unit,
                    } => {
                        let declared = function
                            .params
                            .get(index)
                            .and_then(Option::as_ref)
                            .and_then(|(_, from, to, _)| self.reference_target(unit, (*from, *to)));
                        Ok((
                            declared.map_or(Declared::Nothing, Declared::Type),
                            vec![(place, Object::Referent { function, index })],
                        ))
                    }
                    _ => Err(format!("`*{name}` is not a reference parameter's referent")),
                };
            }
            return Ok((
                Declared::Nothing,
                vec![(
                    place,
                    Object::Binding {
                        place,
                        name: name.to_owned(),
                    },
                )],
            ));
        }
        // `c"text".as_ptr()`, all of the operand: the literal is not a
        // token; its text is.
        if punct(tokens.get(start)) == Some('.')
            && ident(tokens.get(start + 1)) == Some("as_ptr")
            && punct(tokens.get(start + 2)) == Some('(')
            && punct(tokens.get(start + 3)) == Some(')')
            && start + 4 == end
        {
            return self
                .c_string(place)
                .map(|text| (Declared::Nothing, vec![(place, Object::CString(text))]));
        }
        Err("a pointer this proof does not read".to_owned())
    }

    /// The C string literal just before `.as_ptr()` at `place.start`.
    fn c_string(&self, place: Place) -> Result<String, String> {
        let file = self.program.module.get(place.unit).ok_or("no file")?;
        let dot = file.tokens.get(place.start).ok_or("no token")?;
        // The text before the dot, back to the literal's opening `c"`: a
        // plain literal holds no `"` or `\\`, so its start is the `c"` just
        // before its one other quote.
        let before: Vec<char> = file.text.chars().take(dot.start).collect();
        let before = before.iter().collect::<String>();
        let trimmed = before.trim_end();
        let body = trimmed
            .strip_suffix('"')
            .ok_or("a pointer that is not a plain C string literal's")?;
        let open = body
            .rfind('"')
            .ok_or("a pointer that is not a plain C string literal's")?;
        let text = body.get(open + 1..).unwrap_or_default();
        let prefix = body.get(..open).unwrap_or_default();
        let ends_in_c = prefix.ends_with('c')
            && !prefix
                .get(..prefix.len().saturating_sub(1))
                .unwrap_or_default()
                .ends_with(|character: char| character.is_alphanumeric() || character == '_');
        if !ends_in_c || text.contains('\\') {
            return Err("a pointer that is not a plain C string literal's".to_owned());
        }
        Ok(text.to_owned())
    }

    /// `T` of a declared `*const T` or `*mut T`, unless it is `c_void`.
    fn pointer_target(&self, unit: usize, ty: (usize, usize)) -> Option<String> {
        let tokens = self.program.tokens(unit);
        if punct(tokens.get(ty.0)) != Some('*')
            || !matches!(ident(tokens.get(ty.0 + 1)), Some("const" | "mut"))
        {
            return None;
        }
        let target = self.type_path(unit, (ty.0 + 2, ty.1))?;
        (!target.ends_with("c_void")).then_some(target)
    }

    /// `T` of a declared `&T` or `&mut T`.
    fn reference_target(&self, unit: usize, ty: (usize, usize)) -> Option<String> {
        let tokens = self.program.tokens(unit);
        if punct(tokens.get(ty.0)) != Some('&') {
            return None;
        }
        let mut at = ty.0 + 1;
        if ident(tokens.get(at)) == Some("mut") {
            at += 1;
        }
        self.type_path(unit, (at, ty.1))
    }

    /// The objects a referent of reference parameter `index` of
    /// `function` stands for: what each caller borrows.
    fn referents(
        &self,
        function: &Function,
        index: usize,
        depth: usize,
    ) -> Result<Objects, String> {
        if function.public {
            return Err(format!(
                "`{}` is public, so its callers are unknown",
                function.name
            ));
        }
        let mut objects = Vec::new();
        for call in self.program.callers(&function.name, self.modules)? {
            let (start, end) = *call
                .arguments
                .get(index)
                .ok_or("a caller passes too few arguments")?;
            let place = Place {
                unit: call.unit,
                start,
                end,
                at: call.at,
            };
            let (_, found) = self.pointee(place, depth + 1)?;
            for (place, object) in found {
                match object {
                    Object::Referent { function, index } => {
                        objects.extend(self.referents(&function, index, depth + 1)?);
                    }
                    other => objects.push((place, other)),
                }
            }
        }
        Ok(objects)
    }

    /// The objects an operand reaches, with every referent followed to
    /// its callers' borrows.
    fn objects(&self, place: Place, depth: usize) -> Result<Pointee, String> {
        let (declared, found) = self.pointee(place, depth)?;
        let mut objects = Vec::new();
        for (at, object) in found {
            match object {
                Object::Referent { function, index } => {
                    objects.extend(self.referents(&function, index, depth + 1)?);
                }
                other => objects.push((at, other)),
            }
        }
        Ok((declared, objects))
    }

    /// An object binding's type: its declared type, or its initializer's
    /// struct literal or helper return type.
    fn object_type(&self, place: Place, name: &str) -> Option<String> {
        match self.binding(place, name) {
            Binding::Let {
                unit, ty: Some(ty), ..
            }
            | Binding::Const { unit, ty, .. } => self.type_path(unit, ty),
            Binding::Let { unit, init, .. } => {
                // The whole initializer: `Path { .. }` or `helper(..)`.
                let tokens = self.program.tokens(unit);
                let (path, end) = path_at(tokens, init.0)?;
                if punct(tokens.get(end)) == Some('{') {
                    let close = matching(tokens, end, '{', '}')?;
                    if close + 1 != init.1 {
                        return None;
                    }
                    let file = self.program.module.get(unit)?;
                    return self.modules.canonical(&path, file.path, file.imports);
                }
                if punct(tokens.get(end)) != Some('(')
                    || matching(tokens, end, '(', ')').map(|close| close + 1) != Some(init.1)
                {
                    return None;
                }
                let (helper_unit, function) = self.program.helper(unit, &path, self.modules)?;
                let (from, to) = function.returns?;
                self.type_path(helper_unit, (from, to))
            }
            _ => None,
        }
    }

    /// The struct literal an object binding is initialized with, directly
    /// or as a private helper's tail: its unit and field ranges.
    fn struct_literal(&self, place: Place, name: &str, depth: usize) -> Option<Literal> {
        let binding = self.binding(place, name);
        self.stable(&binding, place, name).ok()?;
        let Binding::Let { unit, init, .. } = binding else {
            return None;
        };
        self.literal_at(unit, init.0, init.1, depth)
    }

    fn literal_at(&self, unit: usize, start: usize, end: usize, depth: usize) -> Option<Literal> {
        if depth > DEPTH {
            return None;
        }
        let tokens = self.program.tokens(unit);
        let (path, after) = path_at(tokens, start)?;
        if punct(tokens.get(after)) == Some('{') {
            let close = matching(tokens, after, '{', '}')?;
            if close + 1 != end {
                return None;
            }
            let fields = split_arguments(tokens, after + 1, close)
                .into_iter()
                .filter_map(|(from, to)| {
                    let field = ident(tokens.get(from))?;
                    (punct(tokens.get(from + 1)) == Some(':'))
                        .then(|| (field.to_owned(), from + 2, to))
                })
                .collect();
            return Some((unit, fields, start));
        }
        if punct(tokens.get(after)) == Some('(') {
            if matching(tokens, after, '(', ')').map(|close| close + 1) != Some(end) {
                return None;
            }
            let (helper_unit, function) = self.program.helper(unit, &path, self.modules)?;
            let (from, to) = helper_tail(self.program.tokens(helper_unit), &function).ok()?;
            return self.literal_at(helper_unit, from, to, depth + 1);
        }
        None
    }

    /// The array literal an object binding is initialized with: its
    /// element ranges.
    fn array_literal(&self, place: Place, name: &str) -> Option<ArrayLiteral> {
        let binding = self.binding(place, name);
        self.stable(&binding, place, name).ok()?;
        let Binding::Let {
            unit, init, start, ..
        } = binding
        else {
            return None;
        };
        let tokens = self.program.tokens(unit);
        if punct(tokens.get(init.0)) != Some('[') {
            return None;
        }
        let close = matching(tokens, init.0, '[', ']')?;
        if close + 1 != init.1 || (init.0..close).any(|at| punct(tokens.get(at)) == Some(';')) {
            return None;
        }
        Some((unit, split_arguments(tokens, init.0 + 1, close), start))
    }
}

/// Whether the known value `value` meets an argument predicate; `Err` is
/// why it is not known to.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per predicate of point 2, so one place shows how each is established"
)]
fn meets(
    prover: &Prover<'_, '_>,
    value: &Val,
    predicate: &Clause,
    bounds: (Option<i128>, Option<i128>),
    place: Place,
) -> Result<(), String> {
    // When the predicate's value cannot be read, the operand's own value
    // is still named, so the report shows what the call passes.
    let expected = |operand: Option<&Operand>| {
        expected_value(prover, operand, place)
            .map_err(|why| format!("{why}; the operand is {}", show(value)))
    };
    if matches!(value, Val::Ints(set) if set.is_empty()) {
        return Err("the operand has no value this proof can name".to_owned());
    }
    match predicate.name.as_str() {
        "eq" => {
            let want = expected(predicate.operands.first())?;
            match (value, &want) {
                (Val::Ints(set), Val::Ints(want)) if set.len() == 1 && set == want => Ok(()),
                (Val::Path(path), Val::Path(want)) if path == want => Ok(()),
                (Val::Unknown(why), _) => Err(why.clone()),
                _ => Err(format!(
                    "the operand is {}, not {}",
                    show(value),
                    show(&want)
                )),
            }
        }
        "ne" => {
            let want = expected(predicate.operands.first())?;
            match (value, &want) {
                (Val::Ints(set), Val::Ints(want)) if set.is_disjoint(want) => Ok(()),
                (Val::Unknown(why), _) => Err(why.clone()),
                _ => Err(format!("the operand may be {}", show(&want))),
            }
        }
        "one_of" => {
            let Val::Ints(set) = value else {
                return Err(match value {
                    Val::Unknown(why) => why.clone(),
                    other => format!("the operand is {}", show(other)),
                });
            };
            let mut allowed = BTreeSet::new();
            for member in &predicate.operands {
                match member {
                    Operand::Clause(bits_clause) if bits_clause.name == "bits" => {
                        match bit_union(prover, bits_clause, place)? {
                            Val::Ints(bits) => allowed.extend(bits),
                            other => return Err(format!("an alternative is {}", show(&other))),
                        }
                    }
                    other => match expected(Some(other))? {
                        Val::Ints(one) => allowed.extend(one),
                        other => return Err(format!("an alternative is {}", show(&other))),
                    },
                }
            }
            if set.is_subset(&allowed) {
                Ok(())
            } else {
                Err(format!(
                    "the operand may be {}, outside the alternatives",
                    show(value)
                ))
            }
        }
        "bits" => {
            let want = bit_union(prover, predicate, place)?;
            match (value, &want) {
                (Val::Ints(set), Val::Ints(want)) if set == want => Ok(()),
                (Val::Unknown(why), _) => Err(why.clone()),
                _ => Err(format!(
                    "the operand is {}, not the union {}",
                    show(value),
                    show(&want)
                )),
            }
        }
        "at_least" | "at_most" => {
            let bound = i128::from(
                predicate
                    .number_at(0)
                    .ok_or_else(|| format!("`{predicate}` gives no number"))?,
            );
            let above = |low: i128| low >= bound;
            let below = |high: i128| high <= bound;
            let at_least = predicate.name == "at_least";
            match value {
                Val::Ints(set) => {
                    let fits = set.iter().all(|value| {
                        if at_least {
                            above(*value)
                        } else {
                            below(*value)
                        }
                    });
                    if fits {
                        Ok(())
                    } else {
                        Err(format!(
                            "the operand may be {}, outside the bound",
                            show(value)
                        ))
                    }
                }
                Val::Unknown(why) => {
                    let established = if at_least {
                        bounds.0.is_some_and(above)
                    } else {
                        bounds.1.is_some_and(below)
                    };
                    if established {
                        Ok(())
                    } else {
                        Err(format!("the bound could not be established: {why}"))
                    }
                }
                Val::Path(path) => Err(format!("the operand is `{path}`")),
            }
        }
        "null" => match value {
            Val::Path(path) if path == "core::ptr::null" => Ok(()),
            Val::Unknown(why) => Err(why.clone()),
            other => Err(format!(
                "the operand is {}, not a null pointer",
                show(other)
            )),
        },
        other => Err(format!(
            "`{other}` is a predicate this proof does not establish"
        )),
    }
}

/// The value a predicate names: a number, a C constant of the module, a
/// Rust path, or `size_of(T)`.
fn expected_value(
    prover: &Prover<'_, '_>,
    operand: Option<&Operand>,
    _place: Place,
) -> Result<Val, String> {
    match operand {
        Some(Operand::Number(number)) => Ok(Val::int(i128::from(*number))),
        Some(Operand::Name(name)) if name.contains("::") => {
            // A Rust path: a size or a constant has no such form here, so
            // it is an item such as an enum variant.
            Ok(Val::Path(normal(name)))
        }
        // The module's constant itself, never a same-named local in scope.
        Some(Operand::Name(name)) => match prover.module_constant(name) {
            Binding::Const { unit, init, .. } => match prover.eval(
                Place {
                    unit,
                    start: init.0,
                    end: init.1,
                    at: init.0,
                },
                1,
            ) {
                Val::Ints(set) => Ok(Val::Ints(set)),
                other => Err(format!(
                    "the C constant `{name}` has no value here: {}",
                    show(&other)
                )),
            },
            _ => Err(format!(
                "the C constant `{name}` is not defined once in the row's module"
            )),
        },
        Some(Operand::Clause(size)) if size.name == "size_of" => {
            let ty = size.name_at(0).unwrap_or_default();
            let path = if ty.contains("::") || primitive(ty) {
                Some(normal(ty))
            } else {
                prover.program.module_type(ty)
            };
            path.and_then(|path| prover.size_of(&path, 1))
                .map(Val::int)
                .ok_or_else(|| format!("the size of `{ty}` is unknown here"))
        }
        _ => Err("a value this proof does not read".to_owned()),
    }
}

/// The union of the named constants' values.
fn bit_union(prover: &Prover<'_, '_>, bits: &Clause, place: Place) -> Result<Val, String> {
    let mut union = 0_i128;
    for operand in &bits.operands {
        let Val::Ints(set) = expected_value(prover, Some(operand), place)? else {
            return Err("a bit that is not a number".to_owned());
        };
        let [value] = set.into_iter().collect::<Vec<_>>()[..] else {
            return Err("a bit with more than one value".to_owned());
        };
        union |= value;
    }
    Ok(Val::int(union))
}

fn show(value: &Val) -> String {
    match value {
        Val::Ints(set) => {
            let values: Vec<String> = set.iter().map(ToString::to_string).collect();
            if values.len() == 1 {
                values.concat()
            } else {
                format!("one of {}", values.join(", "))
            }
        }
        Val::Path(path) => format!("`{path}`"),
        Val::Unknown(why) => format!("unknown ({why})"),
    }
}

/// An operation the restrictions govern: its unsafe call blocks or safe
/// calls, as calls of the source.
struct Governed {
    calls: Vec<Call>,
}

/// The row's call blocks by declaration, and by canonical safe path.
type SiteCalls<'c> = (BTreeMap<&'c str, Vec<Call>>, BTreeMap<String, Vec<Call>>);

/// The call blocks of the row's sites: by the declaration each calls, or
/// by the canonical path of the safe operation it names. A site whose call
/// or callee cannot be read fails.
fn site_calls<'c>(
    contract: &'c Contract,
    target: &str,
    program: &Program<'_>,
    sites: &[Observed<'_>],
    modules: &Modules<'_>,
    found: &mut Vec<String>,
) -> SiteCalls<'c> {
    let decls = binding::declared_paths(sites);
    let declared: Vec<&str> = contract.declarations(target);
    let mut by_declaration: BTreeMap<&str, Vec<Call>> = BTreeMap::new();
    let mut by_path: BTreeMap<String, Vec<Call>> = BTreeMap::new();
    for site in sites {
        let SiteKind::Block { operation, .. } = site.kind else {
            continue;
        };
        let Some(call) = program.site_call(site) else {
            found.push(format!(
                "has a site at {}:{} whose call this proof cannot read",
                site.file.display(),
                site.line
            ));
            continue;
        };
        let Some(canonical) = modules.canonical(operation, site.file, site.imports) else {
            found.push(format!(
                "has a site at {}:{} whose callee `{operation}` does not resolve",
                site.file.display(),
                site.line
            ));
            continue;
        };
        let declaration = decls
            .get(&canonical)
            .and_then(|name| declared.iter().find(|declared| **declared == name.as_str()));
        if let Some(name) = declaration {
            by_declaration.entry(name).or_default().push(call);
        } else {
            by_path.entry(canonical).or_default().push(call);
        }
    }
    (by_declaration, by_path)
}

/// The operand proofs for a row on a target: each restriction against
/// each call it governs, the role of each call, and the origins of the
/// adoptions.
pub(crate) fn problems(
    contract: &Contract,
    target: &str,
    program: &Program<'_>,
    sites: &[Observed<'_>],
    modules: &Modules<'_>,
) -> Vec<String> {
    let prover = Prover {
        program,
        modules,
        steps: Cell::new(0),
    };
    let mut found = Vec::new();
    let roles = contract.roles();
    let (by_declaration, by_path) =
        site_calls(contract, target, program, sites, modules, &mut found);
    let restrictions: Vec<&Clause> = contract
        .on(Column::Foreign, target)
        .into_iter()
        .filter(|clause| matches!(clause.name.as_str(), "arg" | "pointee" | "operand_type"))
        .collect();
    // The role of each call block of a declaration counted by role.
    let by_role = assign_roles(
        &prover,
        contract,
        target,
        &by_declaration,
        &restrictions,
        &mut found,
    );
    let decls = binding::declared_paths(sites);
    let on_target: BTreeSet<&str> = contract
        .on(Column::Counts, target)
        .into_iter()
        .filter(|term| term.name == "call" && term.operands.len() == 3)
        .filter_map(|term| term.name_at(1))
        .collect();
    for clause in &restrictions {
        let Some(operation) = clause.name_at(0) else {
            found.push(format!("`{clause}` names no operation"));
            continue;
        };
        let governed = if let Some(calls) = by_role.get(operation) {
            Governed {
                calls: calls.clone(),
            }
        } else if on_target.contains(operation) || roles.contains_key(operation) {
            // A role no block serves: `assign_roles` already failed its
            // count on this target.
            continue;
        } else {
            // Every block of the operation and every direct call of it
            // outside a block, once each.
            let wanted: BTreeSet<String> = if operation.contains("::") {
                BTreeSet::from([normal(operation)])
            } else {
                decls
                    .iter()
                    .filter(|(_, name)| name.as_str() == operation)
                    .map(|(path, _)| path.clone())
                    .collect()
            };
            let mut calls: Vec<Call> = by_declaration.get(operation).cloned().unwrap_or_default();
            for path in &wanted {
                calls.extend(by_path.get(path).cloned().unwrap_or_default());
            }
            let short = operation.rsplit("::").next().unwrap_or(operation);
            match program.safe_calls(&wanted, short, modules) {
                Ok(direct) => {
                    for call in direct {
                        let seen = calls.iter().any(|known| {
                            known.unit == call.unit && known.arguments == call.arguments
                        });
                        if !seen {
                            calls.push(call);
                        }
                    }
                }
                Err(why) => {
                    found.push(format!("cannot read the calls `{clause}` governs: {why}"));
                    continue;
                }
            }
            Governed { calls }
        };
        if governed.calls.is_empty() {
            found.push(format!(
                "`{clause}` governs no call this proof can find here"
            ));
        }
        for call in &governed.calls {
            prover.steps.set(0);
            let result = match clause.name.as_str() {
                "arg" => check_argument(&prover, clause, call),
                "pointee" => check_pointee(&prover, clause, call),
                _ => check_type(&prover, clause, call),
            };
            if let Err(why) = result {
                found.push(format!(
                    "does not meet `{clause}` at line {}: {why}",
                    prover.line(call.unit, call.at)
                ));
            }
        }
    }
    found.extend(origin_problems(&prover, contract, target, sites));
    found
}

/// The role each call block of a declaration counted by role serves: the
/// one role whose `arg` restrictions it meets, exactly as many as each
/// role's count. A block that meets none or more than one, or a count
/// not met, is a problem.
fn assign_roles<'c>(
    prover: &Prover<'_, '_>,
    contract: &'c Contract,
    target: &str,
    by_declaration: &BTreeMap<&str, Vec<Call>>,
    restrictions: &[&Clause],
    found: &mut Vec<String>,
) -> BTreeMap<&'c str, Vec<Call>> {
    let mut by_role: BTreeMap<&str, Vec<Call>> = BTreeMap::new();
    // The call roles the Site counts give on this target, by declaration,
    // each with its term: a declaration with no call still has its roles'
    // counts checked.
    let mut role_terms: BTreeMap<&str, Vec<(&str, &Clause)>> = BTreeMap::new();
    for term in contract.on(Column::Counts, target) {
        if term.name == "call"
            && term.operands.len() == 3
            && let (Some(declaration), Some(role)) = (term.name_at(0), term.name_at(1))
        {
            role_terms
                .entry(declaration)
                .or_default()
                .push((role, term));
        }
    }
    let none: Vec<Call> = Vec::new();
    for (declaration, applicable) in &role_terms {
        let calls = by_declaration.get(declaration).unwrap_or(&none);
        for call in calls {
            let matching_roles: Vec<&str> = applicable
                .iter()
                .filter(|(role, _)| {
                    restrictions
                        .iter()
                        .filter(|clause| clause.name == "arg" && clause.name_at(0) == Some(*role))
                        .all(|clause| check_argument(prover, clause, call).is_ok())
                })
                .map(|(role, _)| *role)
                .collect();
            match matching_roles.as_slice() {
                [role] => by_role.entry(role).or_default().push(call.clone()),
                [] => found.push(format!(
                    "has a `{declaration}` call at line {} that serves none of its roles",
                    prover.line(call.unit, call.at)
                )),
                many => found.push(format!(
                    "has a `{declaration}` call at line {} that serves more than one role ({})",
                    prover.line(call.unit, call.at),
                    many.join(", ")
                )),
            }
        }
        for (role, term) in applicable {
            let held = by_role.get(role).map_or(0, Vec::len);
            let count = term.operands.last().and_then(|operand| match operand {
                Operand::Number(count) => usize::try_from(*count).ok(),
                _ => None,
            });
            if Some(held) != count {
                found.push(format!(
                    "has {held} `{declaration}` calls serving role `{role}`, where `{term}` requires {}",
                    count.unwrap_or_default()
                ));
            }
        }
    }
    by_role
}

/// The argument at `index` of `call`, as a place.
fn argument(call: &Call, index: u64) -> Option<Place> {
    let index = usize::try_from(index).ok()?;
    let (start, end) = *call.arguments.get(index)?;
    Some(Place {
        unit: call.unit,
        start,
        end,
        at: call.at,
    })
}

fn check_argument(prover: &Prover<'_, '_>, clause: &Clause, call: &Call) -> Result<(), String> {
    let place = argument(call, clause.number_at(1).unwrap_or(u64::MAX))
        .ok_or("the call has no such operand")?;
    let predicate = clause.clause_at(2).ok_or("no predicate")?;
    let value = prover.eval(place, 0);
    let tokens = prover.program.tokens(place.unit);
    let bounds = match (place.end == place.start + 1, ident(tokens.get(place.start))) {
        (true, Some(name)) => prover.guards(place.unit, place.at, name, 0),
        _ => (None, None),
    };
    // A refusal of every other value fixes an unknown one.
    let value = match (&value, bounds) {
        (Val::Unknown(_), (Some(low), Some(high))) if low == high => Val::int(low),
        _ => value,
    };
    meets(prover, &value, predicate, bounds, place)
}

fn check_pointee(prover: &Prover<'_, '_>, clause: &Clause, call: &Call) -> Result<(), String> {
    let place = argument(call, clause.number_at(1).unwrap_or(u64::MAX))
        .ok_or("the call has no such operand")?;
    let predicate = clause.clause_at(2).ok_or("no predicate")?;
    let (declared, objects) = prover.objects(place, 0)?;
    if objects.is_empty() {
        return Err("the operand reaches no object this proof can read".to_owned());
    }
    for (_, object) in objects {
        // An object borrowed in the calling function itself must not change
        // between its borrow and the call; one a caller lends by `&mut` is
        // the callee's alone for the call.
        if let Object::Binding { place, name } = &object
            && same_function(prover, place, call)
        {
            prover.unchanged_until(*place, name, call)?;
        }
        match (predicate.name.as_str(), &object) {
            ("c_string", Object::CString(text)) => {
                let Some(Operand::Text(want)) = predicate.operands.first() else {
                    return Err("no text".to_owned());
                };
                if text != want {
                    return Err(format!(
                        "the operand points to c\"{text}\", not c\"{want}\""
                    ));
                }
            }
            (_, Object::CString(_) | Object::Referent { .. }) | ("c_string", _) => {
                return Err("the operand's object is not what the predicate reads".to_owned());
            }
            ("type", Object::Binding { place, name }) => {
                pointee_type(prover, predicate, &declared, *place, name)?;
            }
            ("eq", Object::Binding { place, name }) => {
                let value = prover.value_of(*place, name, 0);
                meets(prover, &value, predicate, (None, None), *place)?;
            }
            ("fields", Object::Binding { place, name }) => {
                pointee_fields(prover, predicate, *place, name)?;
            }
            ("length" | "every_field", Object::Binding { place, name }) => {
                pointee_entries(prover, predicate, *place, name)?;
            }
            (other, _) => {
                return Err(format!(
                    "`{other}` on this object is a predicate this proof does not establish"
                ));
            }
        }
    }
    Ok(())
}

/// Whether `place` lies in the function that makes `call`.
fn same_function(prover: &Prover<'_, '_>, place: &Place, call: &Call) -> bool {
    place.unit == call.unit
        && prover
            .program
            .function_at(place.unit, place.start)
            .zip(prover.program.function_at(call.unit, call.at))
            .is_some_and(|(object, caller)| object.open == caller.open)
}

/// `type(T)`: the object's type, and the pointer's declared pointee type
/// where it has one, are `T`.
fn pointee_type(
    prover: &Prover<'_, '_>,
    predicate: &Clause,
    declared: &Declared,
    place: Place,
    name: &str,
) -> Result<(), String> {
    let want = predicate.name_at(0).ok_or("`type` names no type")?;
    let found = prover.object_type(place, name);
    let declared = match declared {
        Declared::Type(ty) => Some(ty),
        // After a cast only the object itself says what it is.
        Declared::Cast if found.is_none() => {
            return Err(format!(
                "the type of `{name}`, reached through a cast, is unknown"
            ));
        }
        Declared::Nothing | Declared::Cast => None,
    };
    if found.is_none() && declared.is_none() {
        return Err(format!("the type of `{name}` is unknown"));
    }
    for candidate in [declared, found.as_ref()].into_iter().flatten() {
        if !same_type(prover, candidate, want) {
            return Err(format!(
                "the operand points to a `{candidate}`, not a `{want}`"
            ));
        }
    }
    Ok(())
}

/// `fields(f, v, ..)`: each named field of the object's struct literal
/// has its exact value or one of its alternatives.
fn pointee_fields(
    prover: &Prover<'_, '_>,
    predicate: &Clause,
    place: Place,
    name: &str,
) -> Result<(), String> {
    let (unit, fields, at_literal) = prover.struct_literal(place, name, 0).ok_or_else(|| {
        format!("`{name}` is not initialized with a struct literal this proof reads")
    })?;
    if predicate.operands.is_empty() || !predicate.operands.len().is_multiple_of(2) {
        return Err(format!("`{predicate}` is not field and value pairs"));
    }
    for pair in predicate.operands.chunks(2) {
        let [Operand::Name(field), wanted] = pair else {
            return Err(format!("`{predicate}` names a field that is no name"));
        };
        let (_, from, to) = fields
            .iter()
            .find(|(name, ..)| name == field)
            .ok_or_else(|| format!("the literal has no field `{field}`"))?;
        let field_place = Place {
            unit,
            start: *from,
            end: *to,
            at: at_literal,
        };
        let value = prover.eval(field_place, 0);
        let predicate = match wanted {
            Operand::Clause(one_of) => one_of.clone(),
            other => Clause {
                name: "eq".to_owned(),
                operands: vec![other.clone()],
            },
        };
        meets(prover, &value, &predicate, (None, None), field_place)
            .map_err(|why| format!("field `{field}`: {why}"))?;
    }
    Ok(())
}

/// `length(n)` and `every_field(f, p)`: the object's array literal has
/// `n` entries, or each entry's field `f` meets `p`.
fn pointee_entries(
    prover: &Prover<'_, '_>,
    predicate: &Clause,
    place: Place,
    name: &str,
) -> Result<(), String> {
    let (unit, elements, at_let) = prover
        .array_literal(place, name)
        .ok_or_else(|| format!("`{name}` is not an array literal this proof reads"))?;
    if predicate.name == "length" {
        let want = predicate.number_at(0).ok_or("`length` gives no number")?;
        if u64::try_from(elements.len()) != Ok(want) {
            return Err(format!(
                "`{name}` holds {} entries, not {want}",
                elements.len()
            ));
        }
        return Ok(());
    }
    let field = predicate.name_at(0).ok_or("`every_field` names no field")?;
    let inner = predicate.clause_at(1).ok_or("no predicate")?;
    let _ = at_let;
    for (from, to) in elements {
        let (literal_unit, fields, at_literal) = prover
            .literal_at(unit, from, to, 0)
            .ok_or("an entry that is not a struct literal")?;
        let (_, field_from, field_to) = fields
            .iter()
            .find(|(name, ..)| name == field)
            .ok_or_else(|| format!("an entry has no field `{field}`"))?;
        let field_place = Place {
            unit: literal_unit,
            start: *field_from,
            end: *field_to,
            at: at_literal,
        };
        let value = prover.eval(field_place, 0);
        meets(prover, &value, inner, (None, None), field_place)?;
    }
    Ok(())
}

/// Whether a resolved type is the type a predicate names: a path by its
/// normal form, a C type by its name.
fn same_type(prover: &Prover<'_, '_>, found: &str, want: &str) -> bool {
    if want.contains("::") || primitive(want) {
        normal(found) == normal(want)
    } else {
        prover.program.module_type(want).as_deref() == Some(found)
    }
}

fn check_type(prover: &Prover<'_, '_>, clause: &Clause, call: &Call) -> Result<(), String> {
    let want = clause.name_at(2).ok_or("no type")?;
    let indices: Vec<usize> = match clause.operands.get(1) {
        Some(Operand::Number(index)) => vec![usize::try_from(*index).map_err(|_| "a bad index")?],
        Some(Operand::Name(every)) if every == "every" => (0..call.arguments.len()).collect(),
        Some(Operand::Clause(after)) if after.name == "after" => {
            let from = after
                .number_at(0)
                .and_then(|from| usize::try_from(from).ok())
                .and_then(|from| from.checked_add(1))
                .ok_or("a bad `after` index")?;
            (from..call.arguments.len()).collect()
        }
        _ => return Err("a selector this proof does not read".to_owned()),
    };
    if indices.is_empty() {
        return Err("the selector selects no operand".to_owned());
    }
    let tokens = prover.program.tokens(call.unit);
    for index in indices {
        let &(start, end) = call
            .arguments
            .get(index)
            .ok_or("the call has no such operand")?;
        let place = Place {
            unit: call.unit,
            start,
            end,
            at: call.at,
        };
        let found = if end == start + 1 {
            let word = ident(tokens.get(start)).ok_or("an operand that is no binding")?;
            match literal(word) {
                Some((_, Some(suffix))) => Some(suffix.to_owned()),
                Some((_, None)) => literal_type(prover, call, index),
                None => prover.type_of(place, word, 0),
            }
        } else {
            None
        };
        let found = found.ok_or_else(|| {
            format!("operand {index}'s type is not declared where this proof reads it")
        })?;
        if !same_type(prover, &found, want) {
            return Err(format!("operand {index} is a `{found}`, not a `{want}`"));
        }
    }
    Ok(())
}

/// The type an unsuffixed literal takes from its call: the volatile
/// write's value has the type its destination points to.
fn literal_type(prover: &Prover<'_, '_>, call: &Call, index: usize) -> Option<String> {
    let tokens = prover.program.tokens(call.unit);
    let open = (call.at..tokens.len()).find(|at| punct(tokens.get(*at)) == Some('('))?;
    let path_start =
        (call.at + 1..open).find(|at| path_at(tokens, *at).is_some_and(|(_, end)| end == open))?;
    let (path, _) = path_at(tokens, path_start)?;
    let file = prover.program.module.get(call.unit)?;
    let callee = prover.modules.canonical(&path, file.path, file.imports)?;
    if callee != "core::ptr::write_volatile" || index != 1 {
        return None;
    }
    let &(start, end) = call.arguments.first()?;
    let name = ident(tokens.get(start)).filter(|_| end == start + 1)?;
    match prover.binding(
        Place {
            unit: call.unit,
            start,
            end,
            at: call.at,
        },
        name,
    ) {
        Binding::Param {
            function,
            index,
            unit,
        } => {
            let (_, from, to, _) = function.params.get(index)?.as_ref()?;
            prover.reference_target(unit, (*from, *to))
        }
        Binding::Let {
            unit, ty: Some(ty), ..
        } => prover.pointer_target(unit, ty),
        _ => None,
    }
}

/// The origins of each adoption: `guarded_return` and `all_origins` are
/// established here; `reviewed` carries evidence (listed as a gap) and
/// the other origins are listed as gaps (`binding::unchecked`).
fn origin_problems(
    prover: &Prover<'_, '_>,
    contract: &Contract,
    target: &str,
    sites: &[Observed<'_>],
) -> Vec<String> {
    let mut found = Vec::new();
    let decls = binding::declared_paths(sites);
    for term in contract.on(Column::Counts, target) {
        if term.name != "adopt" {
            continue;
        }
        let Some(origin) = term.clause_at(3) else {
            found.push(format!("`{term}` names no origin"));
            continue;
        };
        let alternatives = origins(origin);
        // Other origins are gaps or refused (`binding::unchecked`,
        // `binding::origin_problems`); only guarded returns are traced.
        if alternatives.is_empty()
            || !alternatives
                .iter()
                .all(|origin| origin.name == "guarded_return")
        {
            continue;
        }
        let Some(method) = term.name_at(0).map(normal) else {
            found.push(format!("`{term}` names no method"));
            continue;
        };
        let adoptions: Vec<Call> = sites
            .iter()
            .filter(|site| {
                matches!(site.kind, SiteKind::Block { operation, .. }
                    if prover.modules.canonical(operation, site.file, site.imports).as_deref()
                        == Some(method.as_str()))
            })
            .filter_map(|site| prover.program.site_call(site))
            .collect();
        for adoption in adoptions {
            match edges(prover, &adoption) {
                Err(why) => found.push(format!("cannot trace the operand of `{term}`: {why}")),
                Ok(edges) => {
                    let mut used = vec![false; alternatives.len()];
                    for edge in &edges {
                        // The first alternative it fits that no edge has
                        // used yet, else the first it fits at all.
                        let fits: Vec<usize> = alternatives
                            .iter()
                            .enumerate()
                            .filter(|(_, origin)| guarded(prover, &decls, origin, edge).is_ok())
                            .map(|(index, _)| index)
                            .collect();
                        let matched = fits
                            .iter()
                            .copied()
                            .find(|index| used.get(*index) == Some(&false))
                            .or_else(|| fits.first().copied());
                        if let Some(slot) = matched.and_then(|index| used.get_mut(index)) {
                            *slot = true;
                        } else {
                            {
                                let why = alternatives
                                    .iter()
                                    .map(|origin| {
                                        guarded(prover, &decls, origin, edge)
                                            .err()
                                            .unwrap_or_default()
                                    })
                                    .collect::<Vec<_>>()
                                    .join("; ");
                                found.push(format!(
                                    "adopts at line {} a value from line {} that `{origin}` does not allow: {why}",
                                    prover.line(adoption.unit, adoption.at),
                                    prover.line(edge.unit, edge.at)
                                ));
                            }
                        }
                    }
                    for (origin, used) in alternatives.iter().zip(used) {
                        if !used {
                            found.push(format!(
                                "adopts no value of origin `{origin}`, which `{term}` requires"
                            ));
                        }
                    }
                }
            }
        }
    }
    found
}

/// Every place the adopted operand's value comes from: the binding itself,
/// or each caller's argument for a parameter of a private helper.
fn edges(prover: &Prover<'_, '_>, adoption: &Call) -> Result<Vec<Place>, String> {
    let &(start, end) = adoption
        .arguments
        .first()
        .ok_or("an adoption with no operand")?;
    let place = Place {
        unit: adoption.unit,
        start,
        end,
        at: adoption.at,
    };
    let tokens = prover.program.tokens(place.unit);
    let name = ident(tokens.get(start))
        .filter(|_| end == start + 1)
        .ok_or("an operand that is no binding")?;
    match prover.binding(place, name) {
        Binding::Param {
            function, index, ..
        } => {
            if function.public {
                return Err(format!("`{}` is public", function.name));
            }
            prover
                .program
                .callers(&function.name, prover.modules)?
                .into_iter()
                .map(|call| {
                    let &(from, to) = call
                        .arguments
                        .get(index)
                        .ok_or("a caller passes too few arguments")?;
                    Ok(Place {
                        unit: call.unit,
                        start: from,
                        end: to,
                        at: call.at,
                    })
                })
                .collect()
        }
        Binding::Let { .. } => Ok(vec![place]),
        _ => Err(format!("`{name}` is no binding this proof can read")),
    }
}

/// Whether the value at `edge` is a guarded result of the origin's
/// declaration: an immutable binding initialized by the unsafe block that
/// calls it, which a refusal of values failing the predicate dominates.
fn guarded(
    prover: &Prover<'_, '_>,
    decls: &BTreeMap<String, String>,
    origin: &Clause,
    edge: &Place,
) -> Result<(), String> {
    let declaration = origin.name_at(0).ok_or("no declaration")?;
    let predicate = origin.clause_at(1).ok_or("no predicate")?;
    let tokens = prover.program.tokens(edge.unit);
    let name = ident(tokens.get(edge.start))
        .filter(|_| edge.end == edge.start + 1)
        .ok_or("the value is not one binding")?;
    let Binding::Let {
        unit,
        init,
        mutable: false,
        ..
    } = prover.binding(*edge, name)
    else {
        return Err(format!("`{name}` is not an immutable local"));
    };
    // Exactly `unsafe { PATH(args) }`, PATH the declaration itself.
    let init_tokens = prover.program.tokens(unit);
    let file = prover.program.module.get(unit).ok_or("no file")?;
    let calls_declaration = ident(init_tokens.get(init.0)) == Some("unsafe")
        && matching(init_tokens, init.0 + 1, '{', '}').map(|close| close + 1) == Some(init.1)
        && path_at(init_tokens, init.0 + 2).is_some_and(|(path, open)| {
            matching(init_tokens, open, '(', ')').map(|close| close + 2) == Some(init.1)
                && prover
                    .modules
                    .canonical(&path, file.path, file.imports)
                    .and_then(|canonical| decls.get(&canonical))
                    .is_some_and(|declared| declared == declaration)
        });
    if !calls_declaration {
        return Err(format!("`{name}` is not the result of `{declaration}`"));
    }
    let bounds = prover.guards(edge.unit, edge.at, name, 0);
    meets(
        prover,
        &Val::unknown(format!("`{name}` is a foreign call's result")),
        predicate,
        bounds,
        *edge,
    )
}
