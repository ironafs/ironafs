// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The closed source grammar of a row's own files (ADR 0005, point 2):
//! the files of an implemented row's module, outside its Miri stand-ins
//! and its tests, may use only forms from short, exact lists, and
//! `check-os` fails anything else, so it never has to read arbitrary Rust
//! to bind a site to the row's clauses.
//!
//! - **Imports.** At file scope only: `use crate::..`, `use core::..`,
//!   `use std::..`, `use alloc::..`, `use super::..` or `use <child>::..`,
//!   each ending in one name or one flat group of at least two names, with
//!   no glob, `self` or renaming; `mod <child>;` (never inline). The only
//!   cfg-gated `use` and `mod` items are the four-item cfg pairs (`miri`,
//!   `target_arch`, `target_env`), in a file that holds no site.
//! - **Attributes.** No `cfg` or `cfg_attr` anywhere but the test module
//!   gated by `#[cfg(test)]`, the pairs, and, on an item of a file without a site,
//!   `#[cfg_attr(not(miri), expect(dead_code, reason = "..."))]`. Other
//!   attributes: `doc`, `expect`, `repr`, `must_use`, `inline`, the built-in
//!   derives,
//!   and on an extern block one `#[link]` of the forms the link origins
//!   need.
//! - **Items.** No raw identifiers, no item inside a body, no trait, no
//!   `extern crate`, no inline module, no macro but `assert!`, `format!`
//!   and `core::mem::offset_of!`; an extern item is visible within its
//!   row's module only; an impl's trait resolves to a listed trait.
//! - **Names.** No declared or imported name is reserved (primitives,
//!   prelude names, crate roots, the listed macros); no binding shadows a
//!   value name of the file or a reserved name; no generic parameter
//!   shadows a name of the file. A name defined twice, or both imported
//!   and defined, at file scope is refused.
//! - **Patterns and closures.** Every pattern is read by a closed grammar
//!   (`_`, `()`, a binding, a path, a tuple, a slice, a constructor with
//!   alternatives inside its parentheses, a literal); every closure stands
//!   as a call's argument, untyped, neither `move` nor `async`; every other
//!   `|` follows an operand.
//!
//! The file's depth-zero items are read here for every file of the crate
//! (`Facts`), which resolution follows (`resolve`).

use std::collections::{BTreeMap, BTreeSet};

use super::scan::Problem;
use crate::rust_source::{
    Token, TokenKind, angle_closing, closing, ends_arrow, ident, line, opening, punct,
};

#[cfg(test)]
mod tests;

pub(crate) const USE_GLOB: &str = "a glob import: a row's file imports each name by name";
pub(crate) const USE_RENAME: &str = "a renaming import (`as`): a row's file imports each name \
                                     under its own name";
pub(crate) const USE_NESTED: &str = "a nested import group: a row's file groups names one \
                                     level deep only";
pub(crate) const USE_SELF: &str = "`self` in an import: a row's file imports items, not modules \
                                   by `self`";
pub(crate) const USE_SCOPE: &str = "a `use` that is not an item of the file's own scope: a row's \
                                    file imports at file scope only";
pub(crate) const USE_FORM: &str = "an import a row's file may not hold: one of `use crate::..`, \
                                   `use core::..`, `use std::..`, `use alloc::..`, `use super::..` \
                                   or `use <child module>::..`, ending in a name or a group of \
                                   names";
pub(crate) const USE_TWICE: &str = "two imports that bind one name, other than a cfg pair";
pub(crate) const INLINE_MOD: &str = "an inline module (`mod name { .. }`): a row's modules are \
                                     files";
pub(crate) const P1_FORM: &str = "a cfg-gated `mod` or `use` outside the four-item cfg pairs a \
                                  row's file may hold (`miri`, `target_arch`, `target_env`)";
pub(crate) const P1_NAMES: &str = "a cfg pair whose two imports bind different names";
pub(crate) const P1_SITE: &str = "a cfg pair in a file that holds a site";
pub(crate) const CFG_FORM: &str = "a cfg or cfg_attr a row's file may not hold: only `#[cfg(test)] \
                                   mod tests;`, the cfg pairs, and on an item of a file without \
                                   a site `#[cfg_attr(not(miri), expect(dead_code, reason = \
                                   \"..\"))]`";
pub(crate) const CFG_ATTR: &str = "a cfg_attr other than `#[cfg_attr(not(miri), \
                                   expect(dead_code, reason = \"..\"))]`";
pub(crate) const ATTRIBUTE: &str = "an attribute a row's file may not hold: only doc, expect, \
                                    repr, must_use, inline, derive and, on an extern block, link";
pub(crate) const DERIVE: &str = "a derive of anything but Debug, Clone, Copy, PartialEq, Eq, \
                                 Default and Hash";
pub(crate) const LINK_FORM: &str = "a #[link] other than `#[link(name = \"..\")]` or \
                                    `#[link(name = \"..\", kind = \"raw-dylib\" | \"framework\" | \
                                    \"static\")]` on an extern block";
pub(crate) const RAW: &str = "a raw identifier (`r#name`) in a row's file";
pub(crate) const INNER_ITEM: &str = "an item inside a function body or block: a row's file \
                                     declares items at file scope only";
pub(crate) const EXTERN_VIS: &str = "an extern item visible beyond its row's module: private, \
                                     `pub(super)` or `pub(in crate::<row module>..)` only";
pub(crate) const MACRO: &str = "a macro a row's file may not invoke: only `assert!`, `format!` \
                                and `core::mem::offset_of!`";
pub(crate) const ITEM_FORM: &str = "an item a row's file may not hold or this check cannot read \
                                    (a trait, `extern crate`, an item macro)";
pub(crate) const TRAIT_ITEM: &str = "a trait item in a row's file, whose methods could shadow an \
                                     operation";
pub(crate) const IMPL_TRAIT: &str = "an impl of a trait that does not resolve to Drop, Debug, \
                                     Display, Clone, Copy, Default, PartialEq, Eq, Hash, Send or \
                                     Sync";
pub(crate) const RESERVED: &str = "a declared or imported name that is reserved: a primitive \
                                   type, a prelude name, a crate root or a macro of the list";
pub(crate) const BINDING_SHADOWS: &str = "a binding that shadows a value name of the file or a \
                                          reserved name";
pub(crate) const GENERIC_SHADOWS: &str = "a generic parameter that shadows a name of the file \
                                          or a reserved name";
pub(crate) const PATTERN_FORM: &str = "a pattern outside the forms a row's file may use (`_`, \
                                       `()`, a binding, a path, a tuple, a slice, a \
                                       constructor, a literal)";
pub(crate) const PATTERN_ALT: &str = "an alternation outside a constructor's parentheses";
pub(crate) const PATTERN_KIND: &str = "a pattern name or path that resolves to a static, a \
                                       function or the wrong kind of struct or variant";
pub(crate) const MATCH_GUARD: &str = "a match arm with an `if` guard";
pub(crate) const PARAM_FORM: &str = "a parameter other than a `self` form, `name: Type` or \
                                     `_: Type`";
pub(crate) const CLOSURE_POSITION: &str = "a closure, or an or after a block, where this check \
                                           does not read one: closures stand only as a call's \
                                           arguments";
pub(crate) const CLOSURE_FORM: &str = "a `move` or `async` closure, or a closure parameter other \
                                       than `_` or a binding";
pub(crate) const CLOSURE_TYPED: &str = "a closure parameter with a type";
pub(crate) const DEFINED_TWICE: &str = "a name defined twice at file scope";
pub(crate) const TYPE_BLOCK: &str = "a brace outside a body or code: a block in a type, an \
                                     array length, a discriminant or a header, which this check \
                                     does not read";
pub(crate) const MATCH_SCRUTINEE: &str = "a match scrutinee other than paths, calls, method \
                                          calls, literals and operators, so its arms' block \
                                          cannot be found exactly";
pub(crate) const GENERIC_FORM: &str = "an attribute on a generic parameter";
pub(crate) const USE_VIS: &str = "an import or module visible beyond the crate: a row's file \
                                  declares them private, `pub(super)` or `pub(crate)` only";
pub(crate) const IMPL_HEADER: &str = "an impl header this check cannot read (a turbofish or \
                                      another form in its trait path)";
pub(crate) const PATTERN_DEPTH: &str = "a pattern nested more than 32 deep";
pub(crate) const EXTERN_SUPER_TOP: &str = "an extern item `pub(super)` in a row's top-level \
                                           file, which is visible to the whole crate";
pub(crate) const INNER_ATTRIBUTE: &str = "an inner attribute (`#![..]`) in a row's file";
pub(crate) const IMPORTED_AND_DEFINED: &str = "a name both imported and defined at file scope";

/// Names a row's file may not declare, import or bind: the primitive
/// types, the prelude names resolution reads, the crate roots, and the
/// macros of the list.
pub(crate) const RESERVED_NAMES: &[&str] = &[
    "u8",
    "u16",
    "u32",
    "u64",
    "u128",
    "i8",
    "i16",
    "i32",
    "i64",
    "i128",
    "usize",
    "isize",
    "bool",
    "char",
    "f32",
    "f64",
    "str",
    "Option",
    "Some",
    "None",
    "Result",
    "Ok",
    "Err",
    "Send",
    "Sync",
    "Drop",
    "Clone",
    "Copy",
    "Default",
    "PartialEq",
    "Eq",
    "size_of",
    "Self",
    "core",
    "std",
    "alloc",
    "crate",
    "assert",
    "format",
    "offset_of",
];

/// The macros a row's file may invoke, by path as written.
const MACROS: &[&str] = &["assert", "format", "core::mem::offset_of"];

/// The derives a row's file may name: the built-in ones (the crate has no
/// dependencies, so no other derive exists).
const DERIVES: &[&str] = &[
    "Debug",
    "Clone",
    "Copy",
    "PartialEq",
    "Eq",
    "Default",
    "Hash",
];

/// The attributes a row's file may carry beside `cfg`, `cfg_attr`,
/// `derive` and `link`, with any arguments.
const PLAIN_ATTRIBUTES: &[&str] = &["doc", "expect", "repr", "must_use", "inline"];

/// The kinds a `#[link]` may name, for the link origins `raw_dylib`,
/// `framework` and `static_shim`.
const LINK_KINDS: &[&str] = &["raw-dylib", "framework", "static"];

/// Rust's keywords, strict and reserved: never a name in a pattern, a
/// callee or a macro.
const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut",
    "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "typeof", "unsized", "virtual", "yield", "try",
];

/// Whether the token at `at` is the keyword `word`, not a raw identifier.
fn keyword(tokens: &[Token], at: usize, word: &str) -> bool {
    tokens
        .get(at)
        .is_some_and(|token| !token.raw && ident(Some(token)) == Some(word))
}

/// Whether `token` is an identifier that is no keyword (a raw one never is).
pub(crate) fn plain_name(token: Option<&Token>) -> Option<&str> {
    let token = token?;
    let word = ident(Some(token))?;
    (token.raw || !KEYWORDS.contains(&word)).then_some(word)
}

/// Whether `word` is a numeric literal.
fn numeric(word: &str) -> bool {
    word.starts_with(|first: char| first.is_ascii_digit())
}

/// What a struct or variant is, for patterns: unit, tuple or braced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    Unit,
    Tuple,
    Braced,
}

/// One definition at a file's depth zero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Def {
    Fn,
    Const,
    Static,
    Struct(Shape),
    /// An enum and its variants.
    Enum(BTreeMap<String, Shape>),
    Union,
    Type,
    /// A function of an extern block.
    ExternFn,
    /// A static of an extern block.
    ExternStatic,
    /// A child module declared in a separate file.
    Mod,
    /// A trait, read in a shared file (a row's file holds none).
    Trait,
}

impl Def {
    /// Whether the name is in the value namespace.
    pub(crate) const fn value(&self) -> bool {
        matches!(
            self,
            Self::Fn
                | Self::Const
                | Self::Static
                | Self::ExternFn
                | Self::ExternStatic
                | Self::Struct(Shape::Unit | Shape::Tuple)
        )
    }

    /// Whether the name is in the type namespace.
    pub(crate) const fn type_namespace(&self) -> bool {
        matches!(
            self,
            Self::Struct(_) | Self::Enum(_) | Self::Union | Self::Type | Self::Mod | Self::Trait
        )
    }
}

/// An attribute, `#[...]` or `#![...]`: the index of its `#`, of its `[`
/// and of its `]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Attr {
    pub(crate) hash: usize,
    pub(crate) open: usize,
    pub(crate) close: usize,
    pub(crate) inner: bool,
}

/// The attribute whose `#` is at `at`, if one is.
pub(crate) fn attribute(tokens: &[Token], at: usize) -> Option<Attr> {
    if punct(tokens.get(at)) != Some('#') {
        return None;
    }
    let inner = punct(tokens.get(at + 1)) == Some('!');
    let open = if inner { at + 2 } else { at + 1 };
    if punct(tokens.get(open)) != Some('[') {
        return None;
    }
    let close = closing(tokens, open)?;
    Some(Attr {
        hash: at,
        open,
        close,
        inner,
    })
}

/// An item's visibility.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Vis {
    Private,
    Pub,
    Super,
    Crate,
    /// `pub(in PATH)`, its path as written.
    In(String),
    /// `pub(self)` or anything else in the parentheses.
    Other,
}

/// The visibility at `at`, and where the item goes on after it.
pub(crate) fn visibility(tokens: &[Token], at: usize) -> (Vis, usize) {
    if !keyword(tokens, at, "pub") {
        return (Vis::Private, at);
    }
    if punct(tokens.get(at + 1)) != Some('(') {
        return (Vis::Pub, at + 1);
    }
    let Some(close) = closing(tokens, at + 1) else {
        return (Vis::Other, at + 1);
    };
    let inside = tokens.get(at + 2..close).unwrap_or_default();
    let vis = match inside {
        [only] if keyword(std::slice::from_ref(only), 0, "super") => Vis::Super,
        [only] if keyword(std::slice::from_ref(only), 0, "crate") => Vis::Crate,
        [first, rest @ ..] if keyword(std::slice::from_ref(first), 0, "in") => Vis::In(text(rest)),
        _ => Vis::Other,
    };
    (vis, close + 1)
}

/// Tokens written out without spaces, strings quoted.
pub(crate) fn text(tokens: &[Token]) -> String {
    tokens
        .iter()
        .map(|token| match &token.kind {
            TokenKind::Ident(word) => word.clone(),
            TokenKind::PathSep => "::".to_owned(),
            TokenKind::Punct(next) => next.to_string(),
            TokenKind::Str(text) => format!("{text:?}"),
            TokenKind::CStr(text) => format!("c{text:?}"),
            TokenKind::Lifetime => "'_".to_owned(),
        })
        .collect()
}

/// What an item is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Use,
    /// An out-of-line module declaration.
    Mod,
    /// `mod name { .. }`
    InlineMod,
    Fn,
    Const,
    Static,
    Struct(Shape),
    Enum,
    Union,
    Type,
    /// An impl, with the path of its trait, if it has one.
    Impl(Option<String>),
    Trait,
    ExternCrate,
    ExternBlock,
    /// A macro invocation in item position, its path as written.
    Macro(String),
}

/// One item: its outer attributes, visibility, kind and name, where it
/// starts (its first attribute), its keyword, where it ends (just past
/// it), and its body's braces, if it has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) attrs: Vec<Attr>,
    pub(crate) vis: Vis,
    pub(crate) kind: Kind,
    pub(crate) name: Option<String>,
    pub(crate) start: usize,
    pub(crate) keyword: usize,
    pub(crate) end: usize,
    pub(crate) body: Option<(usize, usize)>,
    /// The `<` of its generic parameter list, if it has one.
    pub(crate) generics: Option<usize>,
    /// A function's parameter list's parentheses.
    pub(crate) params: Option<(usize, usize)>,
    /// A `const` or `static`'s initializer: from its `=` to its `;`.
    pub(crate) initializer: Option<(usize, usize)>,
    pub(crate) line: usize,
}

/// The items of one scope, with the inner attributes it carries and the
/// lines of what could not be read as an item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Parsed {
    pub(crate) items: Vec<Item>,
    pub(crate) inner: Vec<Attr>,
    pub(crate) unreadable: Vec<usize>,
}

/// The first token from `from` (up to `to`) that is one of `stop`, with
/// `(..)`, `[..]` and `{..}` groups skipped whole (a `{` in `stop` stops).
pub(crate) fn first_at_depth(
    tokens: &[Token],
    from: usize,
    to: usize,
    stop: &[char],
) -> Option<usize> {
    let mut at = from;
    while at < to {
        if let Some(found) = punct(tokens.get(at)) {
            if stop.contains(&found) {
                return Some(at);
            }
            if matches!(found, '(' | '[' | '{') {
                at = closing(tokens, at)?;
            }
        }
        at += 1;
    }
    None
}

/// Reads the items between `from` and `to`.
pub(crate) fn items(tokens: &[Token], from: usize, to: usize) -> Parsed {
    let mut parsed = Parsed::default();
    let mut at = from;
    while at < to {
        let start = at;
        let mut attrs = Vec::new();
        while let Some(found) = attribute(tokens, at).filter(|found| found.close < to) {
            if found.inner {
                parsed.inner.push(found);
            } else {
                attrs.push(found);
            }
            at = found.close + 1;
        }
        if at >= to {
            if !attrs.is_empty() {
                parsed.unreadable.push(line(tokens, start));
            }
            break;
        }
        if let Some(found) = item(tokens, start, at, to, attrs, first_at_depth) {
            at = found.end.max(at + 1);
            parsed.items.push(found);
        } else {
            parsed.unreadable.push(line(tokens, at));
            at = skip_unreadable(tokens, at, to);
        }
    }
    parsed
}

/// Past what could not be read: its next `;` or `{..}` group at depth zero.
fn skip_unreadable(tokens: &[Token], at: usize, to: usize) -> usize {
    match first_at_depth(tokens, at, to, &[';', '{']) {
        Some(stop) if punct(tokens.get(stop)) == Some('{') => {
            closing(tokens, stop).map_or(to, |close| close + 1)
        }
        Some(stop) => stop + 1,
        None => to,
    }
}

/// Reads one item whose attributes end at `at`. The closed row grammar
/// uses `first_at_depth` for headers. Readers accepting braced const
/// arguments also skip angle brackets in those headers.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per item keyword, each reading its own shape"
)]
pub(crate) fn item(
    tokens: &[Token],
    start: usize,
    at: usize,
    to: usize,
    attrs: Vec<Attr>,
    header_end: fn(&[Token], usize, usize, &[char]) -> Option<usize>,
) -> Option<Item> {
    let (vis, mut at) = visibility(tokens, at);
    // Qualifiers before the keyword.
    loop {
        let qualifier = (keyword(tokens, at, "const")
            && ["fn", "unsafe", "async", "extern"]
                .iter()
                .any(|word| keyword(tokens, at + 1, word)))
            || keyword(tokens, at, "async")
            || keyword(tokens, at, "safe")
            || (keyword(tokens, at, "unsafe")
                && ["fn", "impl", "trait", "extern"]
                    .iter()
                    .any(|word| keyword(tokens, at + 1, word)));
        if qualifier {
            at += 1;
        } else if keyword(tokens, at, "extern")
            && matches!(
                tokens.get(at + 1).map(|token| &token.kind),
                Some(TokenKind::Str(_))
            )
            && keyword(tokens, at + 2, "fn")
        {
            at += 2;
        } else if keyword(tokens, at, "extern") && keyword(tokens, at + 1, "fn") {
            at += 1;
        } else {
            break;
        }
    }
    let keyword_at = at;
    let mut found = Item {
        attrs,
        vis,
        kind: Kind::Use,
        name: None,
        start,
        keyword: keyword_at,
        end: at,
        body: None,
        generics: None,
        params: None,
        initializer: None,
        line: line(tokens, keyword_at),
    };
    let name_at = |found: &mut Item, offset: usize| {
        found.name = ident(tokens.get(keyword_at + offset)).map(str::to_owned);
    };
    let word = ident(tokens.get(at)).filter(|_| tokens.get(at).is_some_and(|token| !token.raw));
    match word? {
        "use" => {
            let end = first_at_depth(tokens, at + 1, to, &[';'])?;
            found.kind = Kind::Use;
            found.end = end + 1;
        }
        "mod" => {
            name_at(&mut found, 1);
            match punct(tokens.get(at + 2)) {
                Some(';') => {
                    found.kind = Kind::Mod;
                    found.end = at + 3;
                }
                Some('{') => {
                    let close = closing(tokens, at + 2)?;
                    found.kind = Kind::InlineMod;
                    found.body = Some((at + 2, close));
                    found.end = close + 1;
                }
                _ => return None,
            }
        }
        "fn" => {
            name_at(&mut found, 1);
            let mut next = at + 2;
            if punct(tokens.get(next)) == Some('<') {
                found.generics = Some(next);
                next = angle_closing(tokens, next)? + 1;
            }
            if punct(tokens.get(next)) != Some('(') {
                return None;
            }
            let close = closing(tokens, next)?;
            found.params = Some((next, close));
            let stop = header_end(tokens, close + 1, to, &['{', ';'])?;
            found.kind = Kind::Fn;
            if punct(tokens.get(stop)) == Some('{') {
                let end = closing(tokens, stop)?;
                found.body = Some((stop, end));
                found.end = end + 1;
            } else {
                found.end = stop + 1;
            }
        }
        "struct" | "union" | "enum" | "trait" | "type" => {
            name_at(&mut found, 1);
            let mut next = at + 2;
            if punct(tokens.get(next)) == Some('<') {
                found.generics = Some(next);
                next = angle_closing(tokens, next)? + 1;
            }
            match word? {
                "type" => {
                    found.kind = Kind::Type;
                    found.end = first_at_depth(tokens, next, to, &[';'])? + 1;
                }
                "struct" => match punct(tokens.get(next)) {
                    Some('(') => {
                        let close = closing(tokens, next)?;
                        found.body = Some((next, close));
                        found.kind = Kind::Struct(Shape::Tuple);
                        found.end = first_at_depth(tokens, close + 1, to, &[';'])? + 1;
                    }
                    Some(';') => {
                        found.kind = Kind::Struct(Shape::Unit);
                        found.end = next + 1;
                    }
                    _ => {
                        let open = header_end(tokens, next, to, &['{', ';'])?;
                        if punct(tokens.get(open)) == Some('{') {
                            let close = closing(tokens, open)?;
                            found.body = Some((open, close));
                            found.kind = Kind::Struct(Shape::Braced);
                            found.end = close + 1;
                        } else {
                            found.kind = Kind::Struct(Shape::Unit);
                            found.end = open + 1;
                        }
                    }
                },
                other => {
                    let open = header_end(tokens, next, to, &['{'])?;
                    let close = closing(tokens, open)?;
                    found.body = Some((open, close));
                    found.end = close + 1;
                    found.kind = match other {
                        "union" => Kind::Union,
                        "enum" => Kind::Enum,
                        _ => Kind::Trait,
                    };
                }
            }
        }
        "const" | "static" => {
            let offset = usize::from(word? == "static" && keyword(tokens, at + 1, "mut"));
            name_at(&mut found, 1 + offset);
            if punct(tokens.get(at + 2 + offset)) == Some('<') {
                found.generics = Some(at + 2 + offset);
            }
            let end = first_at_depth(tokens, at + 1, to, &[';'])?;
            if let Some(equals) = first_at_depth(tokens, at + 1, end, &['=']) {
                found.initializer = Some((equals, end));
            }
            found.kind = if word? == "const" {
                Kind::Const
            } else {
                Kind::Static
            };
            found.end = end + 1;
        }
        "impl" => {
            let mut next = at + 1;
            if punct(tokens.get(next)) == Some('<') {
                found.generics = Some(next);
                next = angle_closing(tokens, next)? + 1;
            }
            let open = header_end(tokens, next, to, &['{'])?;
            let close = closing(tokens, open)?;
            found.kind = Kind::Impl(impl_trait(tokens, next, open));
            found.body = Some((open, close));
            found.end = close + 1;
        }
        "extern" => {
            if keyword(tokens, at + 1, "crate") {
                name_at(&mut found, 2);
                found.kind = Kind::ExternCrate;
                found.end = first_at_depth(tokens, at + 1, to, &[';'])? + 1;
            } else {
                let open = if matches!(
                    tokens.get(at + 1).map(|token| &token.kind),
                    Some(TokenKind::Str(_))
                ) {
                    at + 2
                } else {
                    at + 1
                };
                if punct(tokens.get(open)) != Some('{') {
                    return None;
                }
                let close = closing(tokens, open)?;
                found.kind = Kind::ExternBlock;
                found.body = Some((open, close));
                found.end = close + 1;
            }
        }
        _ => {
            // A macro invocation: a path, `!`, and a group.
            let mut path_end = at;
            let mut path = String::new();
            loop {
                path.push_str(ident(tokens.get(path_end))?);
                path_end += 1;
                if matches!(
                    tokens.get(path_end).map(|token| &token.kind),
                    Some(TokenKind::PathSep)
                ) {
                    path.push_str("::");
                    path_end += 1;
                } else {
                    break;
                }
            }
            if punct(tokens.get(path_end)) != Some('!') {
                return None;
            }
            let mut open = path_end + 1;
            if path == "macro_rules" {
                found.name = ident(tokens.get(open)).map(str::to_owned);
                open += 1;
            }
            let close = closing(tokens, open)?;
            found.end = if punct(tokens.get(open)) != Some('{')
                && punct(tokens.get(close + 1)) == Some(';')
            {
                close + 2
            } else {
                close + 1
            };
            found.body = Some((open, close));
            found.kind = Kind::Macro(path);
        }
    }
    Some(found)
}

/// The trait of the impl whose header runs from `from` to its body's `{`
/// at `open`: a plain path (with generic arguments, which are dropped)
/// before `for`.
fn impl_trait(tokens: &[Token], from: usize, open: usize) -> Option<String> {
    let mut at = from;
    let mut path = String::new();
    if matches!(
        tokens.get(at).map(|token| &token.kind),
        Some(TokenKind::PathSep)
    ) {
        path.push_str("::");
        at += 1;
    }
    loop {
        path.push_str(ident(tokens.get(at))?);
        at += 1;
        if matches!(
            tokens.get(at).map(|token| &token.kind),
            Some(TokenKind::PathSep)
        ) && ident(tokens.get(at + 1)).is_some()
        {
            path.push_str("::");
            at += 1;
        } else {
            break;
        }
    }
    // A turbofish (`Trait::<..>`) is no path this reader reads.
    if matches!(
        tokens.get(at).map(|token| &token.kind),
        Some(TokenKind::PathSep)
    ) {
        return None;
    }
    if punct(tokens.get(at)) == Some('<') {
        at = angle_closing(tokens, at)? + 1;
    }
    (at < open && keyword(tokens, at, "for")).then_some(path)
}

/// One of the cfg pairs a row's file may hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pair {
    /// `not(miri)` / `miri`: `foreign` / `stand_in`.
    Miri,
    /// `target_arch = "aarch64"` / `"x86_64"`.
    Arch,
    /// `target_env = "gnu"` / `"musl"`.
    Env,
}

/// The pairs: each with its two predicates and two modules.
const PAIRS: &[(Pair, &str, &str, &str, &str)] = &[
    (Pair::Miri, "not(miri)", "miri", "foreign", "stand_in"),
    (
        Pair::Arch,
        "target_arch=\"aarch64\"",
        "target_arch=\"x86_64\"",
        "aarch64",
        "x86_64",
    ),
    (
        Pair::Env,
        "target_env=\"gnu\"",
        "target_env=\"musl\"",
        "gnu",
        "musl",
    ),
];

impl Pair {
    /// Whether `target` takes the pair's first side (`Some(true)`), its
    /// second (`Some(false)`), or neither. `miri` is false on every
    /// allowlisted target.
    pub(crate) fn side(self, target: &str) -> Option<bool> {
        match self {
            Self::Miri => Some(true),
            Self::Arch if target.starts_with("aarch64-") => Some(true),
            Self::Arch if target.starts_with("x86_64-") => Some(false),
            Self::Env if target.ends_with("-gnu") => Some(true),
            Self::Env if target.ends_with("-musl") => Some(false),
            Self::Arch | Self::Env => None,
        }
    }
}

/// One name a row's file imports: the name, the path it stands for as
/// written (its first segment a crate root, `crate`, `super` or a child
/// module), its line, and for an import of a cfg pair, the pair and its
/// side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Import {
    pub(crate) name: String,
    pub(crate) path: Vec<String>,
    pub(crate) line: usize,
    /// The token index of the item's `use` keyword.
    pub(crate) at: usize,
    pub(crate) pair: Option<(Pair, bool)>,
}

impl Import {
    /// Whether the import is in effect on `target`.
    pub(crate) fn in_effect(&self, target: &str) -> bool {
        self.pair
            .is_none_or(|(pair, first)| pair.side(target) == Some(first))
    }
}

/// What a file holds at depth zero, read for every file of the crate:
/// its definitions, the imports its file-scope `use` items make under the
/// row grammar, every name any of its `use` items binds, and its items.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Facts {
    pub(crate) defined: BTreeMap<String, Vec<Def>>,
    pub(crate) imports: Vec<Import>,
    pub(crate) use_names: BTreeSet<String>,
    pub(crate) parsed: Parsed,
    pub(crate) enum_variants: BTreeMap<usize, EnumVariants>,
    /// The import grammar's problems, reported for a row's file only.
    import_problems: Vec<Problem>,
    /// The `#` of each cfg attribute the import grammar accepts.
    allowed_cfg: BTreeSet<usize>,
    /// Whether the file holds a cfg pair.
    has_pair: bool,
}

/// Reads a file's depth-zero facts.
pub(crate) fn facts(tokens: &[Token]) -> Facts {
    let parsed = items(tokens, 0, tokens.len());
    let mut defined: BTreeMap<String, Vec<Def>> = BTreeMap::new();
    let mut enum_variants = BTreeMap::new();
    for item in &parsed.items {
        let def = match &item.kind {
            Kind::Fn => Def::Fn,
            Kind::Const => Def::Const,
            Kind::Static => Def::Static,
            Kind::Struct(shape) => Def::Struct(*shape),
            Kind::Enum => {
                let (variants, details) = variants(tokens, item.body);
                enum_variants.insert(item.start, details);
                Def::Enum(variants)
            }
            Kind::Union => Def::Union,
            Kind::Type => Def::Type,
            Kind::Trait => Def::Trait,
            Kind::Mod | Kind::InlineMod => Def::Mod,
            Kind::ExternBlock => {
                if let Some((open, close)) = item.body {
                    for inner in items(tokens, open + 1, close).items {
                        let def = match inner.kind {
                            Kind::Fn => Def::ExternFn,
                            Kind::Static => Def::ExternStatic,
                            _ => continue,
                        };
                        if let Some(name) = inner.name {
                            defined.entry(name).or_default().push(def);
                        }
                    }
                }
                continue;
            }
            Kind::Use | Kind::Impl(_) | Kind::ExternCrate | Kind::Macro(_) => {
                continue;
            }
        };
        if let Some(name) = item.name.clone().filter(|name| name != "_") {
            defined.entry(name).or_default().push(def);
        }
    }
    let use_names = crate::rust_source::use_items(tokens)
        .iter()
        .flat_map(|item| item.paths.iter().filter_map(|path| path.last().cloned()))
        .filter(|name| name != "*")
        .collect();
    let (imports, import_problems, allowed_cfg, has_pair) = read_imports(tokens, &parsed);
    Facts {
        defined,
        imports,
        use_names,
        parsed,
        enum_variants,
        import_problems,
        allowed_cfg,
        has_pair,
    }
}

/// The attributes on each variant and whether the list was read completely.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct EnumVariants {
    pub(crate) variant_attrs: BTreeMap<String, Vec<Attr>>,
    pub(crate) complete: bool,
}

/// The variants of the enum whose body is `body`, each with its shape.
fn variants(
    tokens: &[Token],
    body: Option<(usize, usize)>,
) -> (BTreeMap<String, Shape>, EnumVariants) {
    let mut found = BTreeMap::new();
    let mut details = EnumVariants::default();
    let Some((open, close)) = body else {
        return (found, details);
    };
    let mut at = open + 1;
    let mut complete = true;
    while at < close {
        let mut attrs = Vec::new();
        while let Some(attr) = attribute(tokens, at).filter(|attr| attr.close < close) {
            attrs.push(attr);
            at = attr.close + 1;
        }
        let Some(name) = ident(tokens.get(at)) else {
            break;
        };
        let end = first_at_depth(tokens, at + 1, close, &[',']).unwrap_or(close);
        let shape = match punct(tokens.get(at + 1)) {
            Some('(') => Shape::Tuple,
            Some('{') => Shape::Braced,
            _ => Shape::Unit,
        };
        complete &= found.insert(name.to_owned(), shape).is_none()
            && plain_name(tokens.get(at)).is_some()
            && match shape {
                Shape::Unit => {
                    at + 1 == end || (punct(tokens.get(at + 1)) == Some('=') && at + 2 < end)
                }
                _ => closing(tokens, at + 1) == end.checked_sub(1),
            };
        details.variant_attrs.insert(name.to_owned(), attrs);
        at = if end == close { close } else { end + 1 };
    }
    details.complete = complete && at == close;
    (found, details)
}

/// Whether `attr` names `cfg` or `cfg_attr` (raw or not), and which.
fn cfg_word(tokens: &[Token], attr: Attr) -> Option<&str> {
    ident(tokens.get(attr.open + 1)).filter(|word| matches!(*word, "cfg" | "cfg_attr"))
}

/// The predicate of a `#[cfg(..)]`, written out.
fn cfg_predicate(tokens: &[Token], attr: Attr) -> Option<String> {
    (cfg_word(tokens, attr) == Some("cfg")
        && punct(tokens.get(attr.open + 2)) == Some('(')
        && punct(tokens.get(attr.close - 1)) == Some(')')
        && closing(tokens, attr.open + 2) == Some(attr.close - 1))
    .then(|| {
        text(
            tokens
                .get(attr.open + 3..attr.close - 1)
                .unwrap_or_default(),
        )
    })
}

/// Whether `item` declares the test module under `#[cfg(test)]`.
fn test_gate(tokens: &[Token], item: &Item) -> bool {
    item.kind == Kind::Mod
        && item.vis == Vis::Private
        && item.name.as_deref() == Some("tests")
        && matches!(item.attrs.as_slice(), [attr] if crate::rust_source::cfg_test_attribute(tokens, attr.hash)
            .is_some_and(|gate| !gate.inner))
}

/// The prefix and the names of a `use` item under the row grammar.
fn read_use(
    tokens: &[Token],
    item: &Item,
    children: &BTreeSet<String>,
) -> Result<(Vec<String>, Vec<String>), &'static str> {
    let tree = tokens
        .get(item.keyword + 1..item.end.saturating_sub(1))
        .unwrap_or_default();
    if tree.iter().any(|token| punct(Some(token)) == Some('*')) {
        return Err(USE_GLOB);
    }
    if tree
        .iter()
        .any(|token| !token.raw && ident(Some(token)) == Some("as"))
    {
        return Err(USE_RENAME);
    }
    if tree.iter().any(|token| ident(Some(token)) == Some("self")) {
        return Err(USE_SELF);
    }
    if tree
        .iter()
        .filter(|token| punct(Some(token)) == Some('{'))
        .count()
        > 1
    {
        return Err(USE_NESTED);
    }
    let mut segments = Vec::new();
    let mut at = 0;
    let mut names = None;
    loop {
        if segments.is_empty() {
            let word = ident(tree.get(at)).ok_or(USE_FORM)?;
            segments.push(word.to_owned());
        } else {
            match tree.get(at) {
                Some(token) if punct(Some(token)) == Some('{') => {
                    let close = closing(tree, at).ok_or(USE_FORM)?;
                    if close + 1 != tree.len() {
                        return Err(USE_FORM);
                    }
                    names = Some(group(tree.get(at + 1..close).unwrap_or_default())?);
                    break;
                }
                _ => {
                    let word = plain_name(tree.get(at)).ok_or(USE_FORM)?;
                    segments.push(word.to_owned());
                }
            }
        }
        at += 1;
        if at == tree.len() {
            break;
        }
        if !matches!(
            tree.get(at).map(|token| &token.kind),
            Some(TokenKind::PathSep)
        ) {
            return Err(USE_FORM);
        }
        at += 1;
    }
    let names = if let Some(names) = names {
        names
    } else {
        vec![segments.pop().ok_or(USE_FORM)?]
    };
    let root = segments.first().ok_or(USE_FORM)?;
    let first_token = tree.first();
    let rooted = first_token.is_some_and(|token| !token.raw)
        && matches!(root.as_str(), "crate" | "core" | "std" | "alloc" | "super");
    if !(rooted || children.contains(root)) {
        return Err(USE_FORM);
    }
    Ok((segments, names))
}

/// The names of a flat import group: at least two, distinct, plain.
fn group(inside: &[Token]) -> Result<Vec<String>, &'static str> {
    let mut names = Vec::new();
    let mut at = 0;
    while at < inside.len() {
        let name = plain_name(inside.get(at)).ok_or(USE_FORM)?;
        if names.iter().any(|known| known == name) {
            return Err(USE_FORM);
        }
        names.push(name.to_owned());
        at += 1;
        match inside.get(at) {
            None => break,
            Some(token) if punct(Some(token)) == Some(',') => at += 1,
            Some(_) => return Err(USE_FORM),
        }
    }
    if names.len() < 2 {
        return Err(USE_FORM);
    }
    Ok(names)
}

/// The imports of a file's file-scope `use` items, the problems the
/// import grammar finds, the cfg attributes it accepts, and whether the
/// file holds a cfg pair.
#[expect(
    clippy::too_many_lines,
    reason = "the pairs, then the plain imports, then the names bound twice, in one pass order"
)]
fn read_imports(
    tokens: &[Token],
    parsed: &Parsed,
) -> (Vec<Import>, Vec<Problem>, BTreeSet<usize>, bool) {
    let items = &parsed.items;
    let cfgs = |item: &Item| -> Vec<Attr> {
        item.attrs
            .iter()
            .copied()
            .filter(|attr| cfg_word(tokens, *attr).is_some())
            .collect()
    };
    let children: BTreeSet<String> = items
        .iter()
        .filter(|item| item.kind == Kind::Mod && cfgs(item).is_empty())
        .filter_map(|item| item.name.clone())
        .collect();
    let mut imports = Vec::new();
    let mut problems = Vec::new();
    let mut allowed = BTreeSet::new();
    let mut paired = vec![false; items.len()];
    let mut has_pair = false;
    for (index, item) in items.iter().enumerate() {
        if paired.get(index).copied().unwrap_or(false)
            || !matches!(item.kind, Kind::Use | Kind::Mod)
        {
            continue;
        }
        let gates = cfgs(item);
        if gates.is_empty() {
            continue;
        }
        if test_gate(tokens, item) {
            allowed.extend(gates.iter().map(|attr| attr.hash));
            continue;
        }
        match pair_at(tokens, items, index) {
            Ok((pair, uses)) => {
                has_pair = true;
                for offset in 0..4 {
                    if let Some(flag) = paired.get_mut(index + offset) {
                        *flag = true;
                    }
                    if let Some(member) = items.get(index + offset) {
                        allowed.extend(member.attrs.iter().map(|attr| attr.hash));
                    }
                }
                for (first, (prefix, names, item)) in [(true, uses.0), (false, uses.1)] {
                    for name in names {
                        let mut path = prefix.clone();
                        path.push(name.clone());
                        imports.push(Import {
                            name,
                            path,
                            line: item.line,
                            at: item.keyword,
                            pair: Some((pair, first)),
                        });
                    }
                }
            }
            Err(what) => {
                allowed.extend(gates.iter().map(|attr| attr.hash));
                if what == P1_NAMES {
                    // The pair's shape holds: its four items are reported
                    // once, here.
                    for offset in 0..4 {
                        if let Some(flag) = paired.get_mut(index + offset) {
                            *flag = true;
                        }
                        if let Some(member) = items.get(index + offset) {
                            allowed.extend(member.attrs.iter().map(|attr| attr.hash));
                        }
                    }
                }
                problems.push(Problem {
                    line: item.line,
                    what,
                });
            }
        }
    }
    for (index, item) in items.iter().enumerate() {
        if item.kind != Kind::Use
            || paired.get(index).copied().unwrap_or(false)
            || !cfgs(item).is_empty()
        {
            continue;
        }
        if !matches!(item.vis, Vis::Private | Vis::Super | Vis::Crate) {
            problems.push(Problem {
                line: item.line,
                what: USE_VIS,
            });
        }
        match read_use(tokens, item, &children) {
            Ok((prefix, names)) => {
                for name in names {
                    let mut path = prefix.clone();
                    path.push(name.clone());
                    imports.push(Import {
                        name,
                        path,
                        line: item.line,
                        at: item.keyword,
                        pair: None,
                    });
                }
            }
            Err(what) => problems.push(Problem {
                line: item.line,
                what,
            }),
        }
    }
    problems.extend(twice(&imports).into_iter().map(|line| Problem {
        line,
        what: USE_TWICE,
    }));
    (imports, problems, allowed, has_pair)
}

/// The lines of imports that bind a name another import binds too, other
/// than the two sides of one cfg pair.
fn twice(imports: &[Import]) -> Vec<usize> {
    let mut by_name: BTreeMap<&str, Vec<&Import>> = BTreeMap::new();
    for import in imports {
        by_name.entry(&import.name).or_default().push(import);
    }
    let mut lines = Vec::new();
    for bound in by_name.values() {
        let one_pair = match bound.as_slice() {
            [_] => true,
            [first, second] => matches!(
                (first.pair, second.pair),
                (Some((one, true)), Some((other, false))) if one == other
            ),
            _ => false,
        };
        if !one_pair {
            lines.extend(bound.iter().map(|import| import.line));
        }
    }
    lines
}

/// The two imports of the cfg pair whose first item is `items[index]`:
/// its pair, and each side's prefix, names and item.
#[expect(
    clippy::type_complexity,
    reason = "the two sides' prefix, names and item, used once"
)]
fn pair_at<'a>(
    tokens: &[Token],
    items: &'a [Item],
    index: usize,
) -> Result<
    (
        Pair,
        (
            (Vec<String>, Vec<String>, &'a Item),
            (Vec<String>, Vec<String>, &'a Item),
        ),
    ),
    &'static str,
> {
    let window = items.get(index..index + 4).ok_or(P1_FORM)?;
    let [first_mod, second_mod, first_use, second_use] = window else {
        return Err(P1_FORM);
    };
    let predicate = |item: &Item| -> Option<String> {
        match item.attrs.as_slice() {
            [attr] => cfg_predicate(tokens, *attr),
            _ => None,
        }
    };
    let visible = |item: &Item| matches!(item.vis, Vis::Private | Vis::Super | Vis::Crate);
    let (pair, a, b, x, y) = PAIRS
        .iter()
        .copied()
        .find(|(_, a, b, _, _)| {
            predicate(first_mod).as_deref() == Some(a)
                && predicate(second_mod).as_deref() == Some(b)
        })
        .ok_or(P1_FORM)?;
    let shaped = first_mod.kind == Kind::Mod
        && second_mod.kind == Kind::Mod
        && first_use.kind == Kind::Use
        && second_use.kind == Kind::Use
        && first_mod.name.as_deref() == Some(x)
        && second_mod.name.as_deref() == Some(y)
        && predicate(first_use).as_deref() == Some(a)
        && predicate(second_use).as_deref() == Some(b)
        && [first_mod, second_mod, first_use, second_use]
            .iter()
            .all(|item| visible(item));
    if !shaped {
        return Err(P1_FORM);
    }
    let side = |item: &'a Item,
                module: &str|
     -> Result<(Vec<String>, Vec<String>, &'a Item), &'static str> {
        let children = BTreeSet::from([module.to_owned()]);
        let (prefix, mut names) = read_use(tokens, item, &children).map_err(|_| P1_FORM)?;
        if prefix != [module] {
            return Err(P1_FORM);
        }
        names.sort();
        Ok((prefix, names, item))
    };
    let first = side(first_use, x)?;
    let second = side(second_use, y)?;
    if first.1 != second.1 {
        return Err(P1_NAMES);
    }
    Ok((pair, (first, second)))
}

/// What resolution must make of a name or path of a row's file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Want {
    /// A pattern path: a constant, a unit struct or a unit variant.
    Constant,
    /// A pattern constructor: a tuple struct or a tuple variant.
    Constructor,
    /// A bare pattern name the file imports: a constant pattern, or else
    /// refused (a static, a tuple struct or variant, or a binding that
    /// would shadow the import).
    Imported,
    /// An impl's trait: one of the listed traits.
    Trait,
}

/// A name or path of a row's file that only resolution can classify.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NameRef {
    pub(crate) path: String,
    pub(crate) line: usize,
    pub(crate) want: Want,
}

pub(crate) type Span = (usize, usize);

/// The complete pattern and expression of a match arm, as token ranges.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MatchArm {
    pub(crate) pattern: Span,
    pub(crate) expression: Span,
}

/// What the grammar finds in a row's file: the forms it refuses, and the
/// names it leaves to resolution.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Checked {
    pub(crate) problems: Vec<Problem>,
    pub(crate) refs: Vec<NameRef>,
    pub(crate) parameter_spans: BTreeMap<usize, Vec<Span>>,
    pub(crate) binding_spans: BTreeSet<usize>,
    pub(crate) match_arm_spans: BTreeMap<usize, Vec<MatchArm>>,
    pub(crate) closure_parameter_spans: BTreeSet<Span>,
}

/// The names of a row's file.
struct Names {
    value: BTreeSet<String>,
    types: BTreeSet<String>,
    imported: BTreeSet<String>,
    defined: BTreeMap<String, Vec<Def>>,
}

impl Names {
    fn of(facts: &Facts) -> Self {
        let imported: BTreeSet<String> = facts
            .imports
            .iter()
            .map(|import| import.name.clone())
            .collect();
        let mut value = imported.clone();
        let mut types = imported.clone();
        for (name, defs) in &facts.defined {
            if defs.iter().any(Def::value) {
                value.insert(name.clone());
            }
            if defs.iter().any(Def::type_namespace) {
                types.insert(name.clone());
            }
        }
        Self {
            value,
            types,
            imported,
            defined: facts.defined.clone(),
        }
    }
}

fn reserved(name: &str) -> bool {
    RESERVED_NAMES.contains(&name)
}

/// The walker over a row's file.
struct Walk<'a> {
    tokens: &'a [Token],
    names: Names,
    found: Checked,
    /// The `|` tokens a pattern or a closure has read.
    consumed: Vec<bool>,
    /// The token ranges of code: function bodies and initializers.
    code: Vec<(usize, usize)>,
    /// The `#` of every attribute on an item or an associated item.
    item_attrs: BTreeSet<usize>,
    /// The `#` of every attribute on an extern block.
    extern_attrs: BTreeSet<usize>,
    /// The keyword of every file-scope `use` item.
    file_uses: BTreeSet<usize>,
    /// The `{` of every item body and braced enum variant.
    braces: BTreeSet<usize>,
    /// Ranges read no further: `use` items, and the bodies of items
    /// refused whole (inline modules, traits, item macros).
    skipped: Vec<(usize, usize)>,
    /// How deep the pattern being read is nested.
    depth: usize,
    /// Whether the file is its row's top-level file.
    top: bool,
}

/// Reads a row's file under the grammar. `has_site` says whether it holds
/// a site; `module` is its row's module.
pub(crate) fn check(
    tokens: &[Token],
    facts: &Facts,
    has_site: bool,
    module: &str,
    top: bool,
) -> Checked {
    let mut walk = Walk {
        tokens,
        names: Names::of(facts),
        found: Checked::default(),
        consumed: vec![false; tokens.len()],
        code: Vec::new(),
        item_attrs: BTreeSet::new(),
        extern_attrs: BTreeSet::new(),
        file_uses: BTreeSet::new(),
        braces: BTreeSet::new(),
        skipped: Vec::new(),
        depth: 0,
        top,
    };
    for token in tokens.iter().filter(|token| token.raw) {
        walk.problem(token.line, RAW);
    }
    walk.found
        .problems
        .extend(facts.import_problems.iter().cloned());
    if facts.has_pair && has_site {
        let line = facts
            .imports
            .iter()
            .find(|import| import.pair.is_some())
            .map_or(0, |import| import.line);
        walk.problem(line, P1_SITE);
    }
    for line in &facts.parsed.unreadable {
        walk.problem(*line, ITEM_FORM);
    }
    for item in &facts.parsed.items {
        walk.item(item, module);
    }
    walk.names_of_file(facts);
    walk.attributes(facts, has_site);
    walk.macros();
    walk.uses();
    walk.inner_items();
    walk.type_blocks();
    walk.patterns_and_closures();
    walk.ors();
    walk.found.problems.sort_by_key(|problem| problem.line);
    walk.found
}

impl Walk<'_> {
    fn problem(&mut self, line: usize, what: &'static str) {
        self.found.problems.push(Problem { line, what });
    }

    fn line(&self, at: usize) -> usize {
        line(self.tokens, at)
    }

    /// One file-scope item.
    fn item(&mut self, item: &Item, module: &str) {
        self.item_attrs
            .extend(item.attrs.iter().map(|attr| attr.hash));
        self.bodies(item);
        match &item.kind {
            Kind::Use => {
                self.file_uses.insert(item.keyword);
                self.skipped.push((item.keyword, item.end));
            }
            Kind::InlineMod => self.problem(item.line, INLINE_MOD),
            Kind::Trait => self.problem(item.line, TRAIT_ITEM),
            Kind::ExternCrate => self.problem(item.line, ITEM_FORM),
            Kind::Macro(path) => {
                if MACROS.contains(&path.as_str()) {
                    self.problem(item.line, ITEM_FORM);
                }
            }
            Kind::Fn => self.function(item, false),
            Kind::Const | Kind::Static => {
                self.generics(item.generics);
                if let Some(range) = item.initializer {
                    self.code.push(range);
                }
            }
            Kind::Struct(_) | Kind::Enum | Kind::Union | Kind::Type => {
                self.generics(item.generics);
            }
            Kind::Mod => {
                if !matches!(item.vis, Vis::Private | Vis::Super | Vis::Crate) {
                    self.problem(item.line, USE_VIS);
                }
            }
            Kind::Impl(trait_path) => {
                self.generics(item.generics);
                match trait_path {
                    Some(path) => self.found.refs.push(NameRef {
                        path: path.clone(),
                        line: item.line,
                        want: Want::Trait,
                    }),
                    None => {
                        if self.names_a_trait(item) {
                            self.problem(item.line, IMPL_HEADER);
                        }
                    }
                }
                if let Some((open, close)) = item.body {
                    let inner = items(self.tokens, open + 1, close);
                    for line in &inner.unreadable {
                        self.problem(*line, ITEM_FORM);
                    }
                    for associated in &inner.items {
                        self.item_attrs
                            .extend(associated.attrs.iter().map(|attr| attr.hash));
                        match &associated.kind {
                            Kind::Fn => self.function(associated, false),
                            Kind::Const => {
                                self.generics(associated.generics);
                                if let Some(range) = associated.initializer {
                                    self.code.push(range);
                                }
                            }
                            Kind::Type => self.generics(associated.generics),
                            // A `use` is refused wherever it is not a
                            // file-scope item (`uses`), a macro off the
                            // list by `macros`.
                            Kind::Use => {}
                            Kind::Macro(path) if !MACROS.contains(&path.as_str()) => {}
                            _ => self.problem(associated.line, ITEM_FORM),
                        }
                    }
                }
            }
            Kind::ExternBlock => self.extern_block(item, module),
        }
    }

    /// An extern block: its attributes, and each item's form, visibility
    /// and parameters.
    fn extern_block(&mut self, item: &Item, module: &str) {
        self.extern_attrs
            .extend(item.attrs.iter().map(|attr| attr.hash));
        if let Some((open, close)) = item.body {
            let inner = items(self.tokens, open + 1, close);
            for line in &inner.unreadable {
                self.problem(*line, ITEM_FORM);
            }
            for declared in &inner.items {
                self.item_attrs
                    .extend(declared.attrs.iter().map(|attr| attr.hash));
                if declared.vis == Vis::Super && self.top {
                    self.problem(declared.line, EXTERN_SUPER_TOP);
                }
                let within = match &declared.vis {
                    Vis::Private | Vis::Super => true,
                    Vis::In(path) => {
                        let row = format!("crate::{module}");
                        *path == row || path.starts_with(&format!("{row}::"))
                    }
                    Vis::Pub | Vis::Crate | Vis::Other => false,
                };
                match declared.kind {
                    Kind::Fn | Kind::Static => {
                        if !within {
                            self.problem(declared.line, EXTERN_VIS);
                        }
                        if declared.kind == Kind::Fn {
                            self.function(declared, true);
                        }
                    }
                    _ => self.problem(declared.line, ITEM_FORM),
                }
            }
        }
    }

    /// The braces of `item`'s body: an item's body and a braced variant's
    /// are allowed, the body of an item refused whole is read no further.
    fn bodies(&mut self, item: &Item) {
        match (&item.kind, item.body) {
            (Kind::InlineMod | Kind::Trait | Kind::Macro(_), Some(body)) => {
                self.skipped.push(body);
            }
            (
                Kind::Struct(Shape::Braced)
                | Kind::Union
                | Kind::Enum
                | Kind::Impl(_)
                | Kind::ExternBlock,
                Some((open, close)),
            ) => {
                self.braces.insert(open);
                if item.kind == Kind::Enum {
                    self.variant_braces(open, close);
                }
            }
            _ => {}
        }
    }

    /// Whether the impl `item`, read as inherent, has a `for` anywhere in
    /// its header before its `where` clause: a trait path, or a
    /// higher-ranked binder, this check could not read.
    fn names_a_trait(&self, item: &Item) -> bool {
        let tokens = self.tokens;
        let start = item
            .generics
            .and_then(|open| angle_closing(tokens, open))
            .map_or(item.keyword + 1, |close| close + 1);
        let body = item.body.map_or(item.end, |(open, _)| open);
        let end = (start..body)
            .find(|at| keyword(tokens, *at, "where"))
            .unwrap_or(body);
        (start..end).any(|at| keyword(tokens, at, "for"))
    }

    /// The `{` of each braced variant of the enum whose body is `open` to
    /// `close`: the brace after a variant's name.
    fn variant_braces(&mut self, open: usize, close: usize) {
        let tokens = self.tokens;
        let mut at = open + 1;
        while at < close {
            while let Some(attr) = attribute(tokens, at).filter(|attr| attr.close < close) {
                at = attr.close + 1;
            }
            if ident(tokens.get(at)).is_some() && punct(tokens.get(at + 1)) == Some('{') {
                self.braces.insert(at + 1);
            }
            at = first_at_depth(tokens, at + 1, close, &[',']).map_or(close, |comma| comma + 1);
        }
    }

    /// Every `{` outside a body, a braced variant and code: a block in a
    /// type, an array length, a discriminant or a header, which this check
    /// does not read.
    fn type_blocks(&mut self) {
        let tokens = self.tokens;
        let within = |ranges: &[(usize, usize)], at: usize| {
            ranges
                .iter()
                .any(|(open, close)| *open <= at && at <= *close)
        };
        for (at, token) in tokens.iter().enumerate() {
            if punct(Some(token)) == Some('{')
                && !self.braces.contains(&at)
                && !within(&self.code, at)
                && !within(&self.skipped, at)
            {
                self.problem(token.line, TYPE_BLOCK);
            }
        }
    }

    /// A function: its generic names, its parameters (a foreign one may end
    /// with `...`), and its body as code.
    fn function(&mut self, item: &Item, foreign: bool) {
        self.generics(item.generics);
        if let Some((open, close)) = item.params {
            self.parameters(open, close, foreign);
        }
        if let Some(range) = item.body {
            self.code.push(range);
        }
    }

    /// The names of the generic parameter list at `open`: none may be a
    /// name of the file or a reserved name.
    fn generics(&mut self, open: Option<usize>) {
        let Some(open) = open else {
            return;
        };
        let Some(close) = angle_closing(self.tokens, open) else {
            self.problem(self.line(open), GENERIC_SHADOWS);
            return;
        };
        for (start, _) in split(self.tokens, open + 1, close) {
            if punct(self.tokens.get(start)) == Some('#') {
                self.problem(self.line(start), GENERIC_FORM);
                continue;
            }
            let at = if keyword(self.tokens, start, "const") {
                start + 1
            } else {
                start
            };
            let Some(name) = ident(self.tokens.get(at)) else {
                continue;
            };
            if self.names.types.contains(name) || self.names.value.contains(name) || reserved(name)
            {
                self.problem(self.line(at), GENERIC_SHADOWS);
            }
        }
    }

    /// A binding named `name` at `at`: under the no-shadowing rule.
    fn binding(&mut self, name: &str, at: usize) {
        self.found.binding_spans.insert(at);
        if self.names.value.contains(name) || reserved(name) {
            self.problem(self.line(at), BINDING_SHADOWS);
        }
    }

    /// The parameters between `open` and `close`.
    fn parameters(&mut self, open: usize, close: usize, foreign: bool) {
        let parts = split(self.tokens, open + 1, close);
        let count = parts.len();
        self.found.parameter_spans.insert(open, parts.clone());
        for (index, (start, end)) in parts.into_iter().enumerate() {
            let mut at = start;
            while let Some(attr) = attribute(self.tokens, at).filter(|attr| attr.close < end) {
                at = attr.close + 1;
            }
            let part = self.tokens.get(at..end).unwrap_or_default();
            let self_form = match part {
                [only] => keyword(part, 0, "self") && ident(Some(only)).is_some(),
                [first, _] => {
                    (punct(Some(first)) == Some('&') || keyword(part, 0, "mut"))
                        && keyword(part, 1, "self")
                }
                [first, _, _] => {
                    punct(Some(first)) == Some('&')
                        && keyword(part, 1, "mut")
                        && keyword(part, 2, "self")
                }
                _ => false,
            };
            if self_form {
                continue;
            }
            let variadic =
                part.len() == 3 && part.iter().all(|token| punct(Some(token)) == Some('.'));
            if variadic {
                if !(foreign && index + 1 == count) {
                    self.problem(self.line(at), PARAM_FORM);
                }
                continue;
            }
            let (name_at, colon) = if keyword(self.tokens, at, "mut") {
                (at + 1, at + 2)
            } else {
                (at, at + 1)
            };
            let typed = punct(self.tokens.get(colon)) == Some(':')
                && punct(self.tokens.get(colon + 1)) != Some(':')
                && colon < end;
            match plain_name(self.tokens.get(name_at)) {
                Some(name) if typed => {
                    if name != "_" {
                        self.binding(name, name_at);
                    }
                }
                _ => self.problem(self.line(at), PARAM_FORM),
            }
        }
    }

    /// The name rules on the file's own names: nothing reserved is
    /// declared or imported, nothing defined twice, nothing both imported
    /// and defined.
    fn names_of_file(&mut self, facts: &Facts) {
        let mut lines: BTreeMap<String, usize> = BTreeMap::new();
        for item in &facts.parsed.items {
            if let Some(name) = &item.name {
                lines.entry(name.clone()).or_insert(item.line);
            }
            if let (Kind::ExternBlock, Some((open, close))) = (&item.kind, item.body) {
                for declared in items(self.tokens, open + 1, close).items {
                    if let Some(name) = declared.name {
                        lines.entry(name).or_insert(declared.line);
                    }
                }
            }
        }
        for import in &facts.imports {
            lines.entry(import.name.clone()).or_insert(import.line);
        }
        let at = |name: &str| lines.get(name).copied().unwrap_or(0);
        for (name, defs) in &self.names.defined.clone() {
            if defs.len() > 1 {
                self.problem(at(name), DEFINED_TWICE);
            }
            if self.names.imported.contains(name) {
                self.problem(at(name), IMPORTED_AND_DEFINED);
            }
            if reserved(name) {
                self.problem(at(name), RESERVED);
            }
        }
        for import in &facts.imports {
            if reserved(&import.name) {
                self.problem(import.line, RESERVED);
            }
        }
    }

    /// Every attribute of the file against the lists.
    fn attributes(&mut self, facts: &Facts, has_site: bool) {
        let tokens = self.tokens;
        let mut at = 0;
        while at < tokens.len() {
            let Some(attr) = attribute(tokens, at) else {
                at += 1;
                continue;
            };
            let line = self.line(attr.hash);
            let word = ident(tokens.get(attr.open + 1)).unwrap_or_default();
            if attr.inner && !matches!(word, "cfg" | "cfg_attr") {
                self.problem(line, INNER_ATTRIBUTE);
                at = attr.close + 1;
                continue;
            }
            match word {
                "cfg" => {
                    if attr.inner || !facts.allowed_cfg.contains(&attr.hash) {
                        self.problem(line, CFG_FORM);
                    }
                }
                "cfg_attr" => {
                    if !lint_only(tokens, attr) {
                        self.problem(line, CFG_ATTR);
                    } else if attr.inner || has_site || !self.item_attrs.contains(&attr.hash) {
                        self.problem(line, CFG_FORM);
                    }
                }
                "derive" => {
                    if !derives_only_builtins(tokens, attr) {
                        self.problem(line, DERIVE);
                    }
                }
                "link" => {
                    if !self.extern_attrs.contains(&attr.hash) || !link_form(tokens, attr) {
                        self.problem(line, LINK_FORM);
                    }
                }
                word if PLAIN_ATTRIBUTES.contains(&word) => {}
                _ => self.problem(line, ATTRIBUTE),
            }
            at = attr.close + 1;
        }
    }

    /// Every bang-macro invocation: only the listed paths.
    fn macros(&mut self) {
        let tokens = self.tokens;
        for (at, token) in tokens.iter().enumerate() {
            if punct(Some(token)) != Some('!')
                || !matches!(punct(tokens.get(at + 1)), Some('(' | '[' | '{'))
                    && ident(tokens.get(at + 1)).is_none()
            {
                continue;
            }
            let Some(mut first) = at.checked_sub(1) else {
                continue;
            };
            let Some(name) = tokens.get(first) else {
                continue;
            };
            if ident(Some(name)).is_none()
                || (!name.raw
                    && KEYWORDS.contains(&ident(Some(name)).unwrap_or_default())
                    && ident(Some(name)) != Some("macro_rules"))
            {
                continue;
            }
            // `macro_rules! name {` puts a name between `!` and the group.
            if ident(tokens.get(at + 1)).is_some() && ident(Some(name)) != Some("macro_rules") {
                continue;
            }
            while first >= 2
                && matches!(
                    tokens.get(first - 1).map(|token| &token.kind),
                    Some(TokenKind::PathSep)
                )
                && ident(tokens.get(first - 2)).is_some()
            {
                first -= 2;
            }
            let path = text(tokens.get(first..at).unwrap_or_default());
            if !MACROS.contains(&path.as_str()) {
                self.problem(token.line, MACRO);
            }
        }
    }

    /// Every `use` that is not a file-scope item.
    fn uses(&mut self) {
        let tokens = self.tokens;
        for (at, token) in tokens.iter().enumerate() {
            if keyword(tokens, at, "use")
                && punct(tokens.get(at + 1)) != Some('<')
                && !self.file_uses.contains(&at)
            {
                self.problem(token.line, USE_SCOPE);
            }
        }
    }

    /// Whether the token at `at` starts a statement: the token before it,
    /// past any attributes, is `{`, `}` or `;`.
    fn statement_start(&self, at: usize) -> bool {
        let tokens = self.tokens;
        let mut before = at;
        loop {
            let Some(previous) = before.checked_sub(1) else {
                return true;
            };
            if punct(tokens.get(previous)) == Some(']')
                && let Some(open) = opening(tokens, previous)
            {
                let hash = if punct(tokens.get(open.wrapping_sub(1))) == Some('!') {
                    open.wrapping_sub(2)
                } else {
                    open.wrapping_sub(1)
                };
                if punct(tokens.get(hash)) == Some('#') {
                    before = hash;
                    continue;
                }
            }
            return matches!(punct(tokens.get(previous)), Some('{' | '}' | ';'));
        }
    }

    /// An item declared inside a body or block of code.
    fn inner_items(&mut self) {
        let tokens = self.tokens;
        let ranges = self.code.clone();
        for (open, close) in ranges {
            for at in open + 1..close {
                if !self.statement_start(at) {
                    continue;
                }
                let starts_item = match ident(tokens.get(at))
                    .filter(|_| tokens.get(at).is_some_and(|token| !token.raw))
                {
                    // An item keyword or qualifier, whatever follows: a
                    // statement may not start with one.
                    Some(
                        "fn" | "struct" | "enum" | "trait" | "impl" | "mod" | "static" | "type"
                        | "macro_rules" | "pub" | "extern" | "async",
                    ) => true,
                    // Contextual words, plain names elsewhere: an item
                    // only where an item keyword or qualifier follows.
                    Some("default" | "auto" | "safe") => [
                        "fn", "impl", "trait", "unsafe", "extern", "const", "type", "static",
                        "async",
                    ]
                    .iter()
                    .any(|word| keyword(tokens, at + 1, word)),
                    Some("union") => ident(tokens.get(at + 1)).is_some(),
                    // `const { .. }` and `unsafe { .. }` are blocks; any
                    // other `const` or `unsafe` starts an item.
                    Some("const" | "unsafe") => punct(tokens.get(at + 1)) != Some('{'),
                    _ => false,
                };
                if starts_item {
                    self.problem(self.line(at), INNER_ITEM);
                }
            }
        }
    }
}

/// The parts of a comma-separated list between `from` and `to`, each as
/// its start and end, split at commas outside any group or angle brackets
/// (an arrow's `>` closes none). Empty parts are dropped.
pub(crate) fn split(tokens: &[Token], from: usize, to: usize) -> Vec<(usize, usize)> {
    let mut parts = Vec::new();
    let mut start = from;
    let mut angles = 0_usize;
    let mut at = from;
    while at < to {
        match punct(tokens.get(at)) {
            Some('(' | '[' | '{') => {
                at = closing(tokens, at).unwrap_or(to);
            }
            Some('<') => angles += 1,
            Some('>') if !ends_arrow(tokens, at) => angles = angles.saturating_sub(1),
            Some(',') if angles == 0 => {
                if at > start {
                    parts.push((start, at));
                }
                start = at + 1;
            }
            _ => {}
        }
        at += 1;
    }
    if to > start {
        parts.push((start, to));
    }
    parts
}

/// Unwraps any nested `cfg_attr(predicate, attr, ...)` around the attribute
/// body in `tokens[start..end]`, skipping each predicate before the first
/// top-level comma. Each entry in `values` is `(offset, slice, nested)`,
/// where `nested` is `true` iff the entry came from inside a `cfg_attr`.
pub(crate) fn attribute_values<'a>(
    tokens: &'a [Token],
    start: usize,
    end: usize,
    values: &mut Vec<(usize, &'a [Token], bool)>,
) {
    let mut pending = vec![(start, end, false)];
    while let Some((start, end, nested)) = pending.pop() {
        let Some(body) = tokens.get(start..end) else {
            continue;
        };
        if ident(body.first()) == Some("cfg_attr")
            && punct(body.get(1)) == Some('(')
            && closing(body, 1) == end.checked_sub(start + 1)
        {
            let args = split(tokens, start + 2, end - 1);
            pending.extend(
                args.into_iter()
                    .skip(1)
                    .rev()
                    .map(|(from, to)| (from, to, true)),
            );
        } else {
            values.push((start, body, nested));
        }
    }
}

/// Whether `attr` is exactly `#[cfg_attr(not(miri), expect(dead_code,
/// reason = "..."))]`.
fn lint_only(tokens: &[Token], attr: Attr) -> bool {
    let inside = tokens.get(attr.open + 1..attr.close).unwrap_or_default();
    let shape = text(inside);
    let Some(reason) = inside.get(13) else {
        return false;
    };
    matches!(&reason.kind, TokenKind::Str(_))
        && shape.starts_with("cfg_attr(not(miri),expect(dead_code,reason=")
        && shape.ends_with("))")
        && inside.len() == 16
}

/// Whether `attr` is `#[derive(..)]` of built-in derives only.
fn derives_only_builtins(tokens: &[Token], attr: Attr) -> bool {
    if punct(tokens.get(attr.open + 2)) != Some('(')
        || closing(tokens, attr.open + 2) != Some(attr.close - 1)
    {
        return false;
    }
    split(tokens, attr.open + 3, attr.close - 1)
        .into_iter()
        .all(|(start, end)| {
            end == start + 1
                && tokens.get(start).is_some_and(|token| !token.raw)
                && ident(tokens.get(start)).is_some_and(|name| DERIVES.contains(&name))
        })
}

/// Whether `attr` is `#[link(name = "..")]` or `#[link(name = "..", kind =
/// "K")]`, in either key order, `K` one of the kinds the link origins need.
fn link_form(tokens: &[Token], attr: Attr) -> bool {
    if punct(tokens.get(attr.open + 2)) != Some('(')
        || closing(tokens, attr.open + 2) != Some(attr.close - 1)
    {
        return false;
    }
    let mut keys = BTreeMap::new();
    for (start, end) in split(tokens, attr.open + 3, attr.close - 1) {
        let (Some(key), Some('='), Some(TokenKind::Str(value)), true) = (
            ident(tokens.get(start)),
            punct(tokens.get(start + 1)),
            tokens.get(start + 2).map(|token| &token.kind),
            end == start + 3,
        ) else {
            return false;
        };
        if keys.insert(key.to_owned(), value.clone()).is_some() {
            return false;
        }
    }
    let kind_ok = keys
        .get("kind")
        .is_none_or(|kind| LINK_KINDS.contains(&kind.as_str()));
    keys.contains_key("name")
        && kind_ok
        && keys
            .keys()
            .all(|key| matches!(key.as_str(), "name" | "kind"))
}

/// What may follow a pattern where it stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum After {
    /// A `let` statement: `:`, `=` or `;`.
    Let,
    /// `if let`, `while let` or a chained `let`: `=`.
    Condition,
    /// A `for`: `in`.
    For,
    /// A match arm: `=>`.
    Arm,
}

impl Walk<'_> {
    /// Every pattern and every closure in the file's code.
    fn patterns_and_closures(&mut self) {
        let tokens = self.tokens;
        let ranges = self.code.clone();
        for (open, close) in ranges {
            for at in open + 1..close {
                if keyword(tokens, at, "let") {
                    let after = if keyword(tokens, at.wrapping_sub(1), "if")
                        || keyword(tokens, at.wrapping_sub(1), "while")
                        || punct(tokens.get(at.wrapping_sub(1))) == Some('&')
                    {
                        After::Condition
                    } else {
                        After::Let
                    };
                    self.pattern_at(at + 1, after);
                } else if keyword(tokens, at, "for") && punct(tokens.get(at + 1)) != Some('<') {
                    self.pattern_at(at + 1, After::For);
                } else if keyword(tokens, at, "match") {
                    self.arms(at, close);
                } else if punct(tokens.get(at)) == Some('(')
                    && at > 0
                    && plain_name(tokens.get(at - 1)).is_some()
                {
                    self.arguments(at);
                }
            }
        }
    }

    /// A pattern at `at`, and the delimiter `after` requires past it.
    fn pattern_at(&mut self, at: usize, after: After) {
        let line = self.line(at);
        match self.pattern(at) {
            Ok(end) => {
                let tokens = self.tokens;
                let fits = match after {
                    After::Let => matches!(punct(tokens.get(end)), Some(':' | '=' | ';')),
                    After::Condition => punct(tokens.get(end)) == Some('='),
                    After::For => keyword(tokens, end, "in"),
                    After::Arm => arrow(tokens, end),
                };
                if !fits {
                    let what = if punct(tokens.get(end)) == Some('|') {
                        PATTERN_ALT
                    } else if after == After::Arm && keyword(tokens, end, "if") {
                        MATCH_GUARD
                    } else {
                        PATTERN_FORM
                    };
                    self.problem(self.line(end), what);
                }
            }
            Err(what) => self.problem(line, what),
        }
    }

    /// The arms of the `match` at `at`, within code ending at `limit`.
    fn arms(&mut self, at: usize, limit: usize) {
        let tokens = self.tokens;
        let Some(open) = first_at_depth(tokens, at + 1, limit, &['{']) else {
            return;
        };
        let Some(close) = closing(tokens, open) else {
            return;
        };
        if !closed_scrutinee(tokens, at + 1, open) {
            self.problem(self.line(at), MATCH_SCRUTINEE);
            return;
        }
        let mut arm = open + 1;
        let mut spans = Vec::new();
        while arm < close {
            let start = arm;
            let line = self.line(arm);
            let end = match self.pattern(arm) {
                Ok(end) => end,
                Err(what) => {
                    self.problem(line, what);
                    return;
                }
            };
            if !arrow(tokens, end) {
                let what = if punct(tokens.get(end)) == Some('|') {
                    PATTERN_ALT
                } else if keyword(tokens, end, "if") {
                    MATCH_GUARD
                } else {
                    PATTERN_FORM
                };
                self.problem(self.line(end), what);
                return;
            }
            // Past the arm's expression: to its `,`, or to the end of a
            // block that no `else`, `.` or `?` continues.
            let mut next = end + 2;
            arm = loop {
                if next >= close {
                    break close;
                }
                match punct(tokens.get(next)) {
                    Some(',') => break next + 1,
                    Some('(' | '[') => next = closing(tokens, next).unwrap_or(close) + 1,
                    Some('{') => {
                        next = closing(tokens, next).unwrap_or(close) + 1;
                        let continues = keyword(tokens, next, "else")
                            || matches!(punct(tokens.get(next)), Some(',' | '.' | '?'));
                        if !continues {
                            break next;
                        }
                    }
                    _ => next += 1,
                }
            };
            let expression_end = if punct(tokens.get(arm.saturating_sub(1))) == Some(',') {
                arm - 1
            } else {
                arm
            };
            spans.push(MatchArm {
                pattern: (start, end),
                expression: (end + 2, expression_end),
            });
        }
        self.found.match_arm_spans.insert(at, spans);
    }

    /// The arguments of the call whose `(` is at `open`: a closure may
    /// stand as one.
    fn arguments(&mut self, open: usize) {
        let tokens = self.tokens;
        let Some(close) = closing(tokens, open) else {
            return;
        };
        let mut starts = vec![open + 1];
        let mut at = open + 1;
        while at < close {
            match punct(tokens.get(at)) {
                Some('(' | '[' | '{') => at = closing(tokens, at).unwrap_or(close),
                Some(',') => starts.push(at + 1),
                _ => {}
            }
            at += 1;
        }
        for start in starts {
            self.closure(start);
        }
    }

    /// A closure, if one starts at `at`: its parameter list read, its `|`s
    /// consumed.
    fn closure(&mut self, at: usize) {
        let tokens = self.tokens;
        let mut bar = at;
        if keyword(tokens, at, "move") || keyword(tokens, at, "async") {
            if punct(tokens.get(at + 1)) != Some('|') {
                return;
            }
            self.problem(self.line(at), CLOSURE_FORM);
            bar = at + 1;
        }
        if punct(tokens.get(bar)) != Some('|') {
            return;
        }
        self.consume(bar);
        let mut at = bar + 1;
        if punct(tokens.get(at)) == Some('|') {
            self.consume(at);
            self.found.closure_parameter_spans.insert((bar + 1, at));
            return;
        }
        loop {
            match tokens.get(at) {
                Some(token) if ident(Some(token)) == Some("_") => at += 1,
                Some(_) if keyword(tokens, at, "mut") => match plain_name(tokens.get(at + 1)) {
                    Some(name) => {
                        self.binding(name, at + 1);
                        at += 2;
                    }
                    None => return self.closure_fault(at, CLOSURE_FORM),
                },
                Some(token) => match plain_name(Some(token)) {
                    Some(name) => {
                        self.binding(name, at);
                        at += 1;
                    }
                    None => return self.closure_fault(at, CLOSURE_FORM),
                },
                None => return,
            }
            match punct(tokens.get(at)) {
                Some(',') if punct(tokens.get(at + 1)) == Some('|') => {
                    self.consume(at + 1);
                    self.found.closure_parameter_spans.insert((bar + 1, at + 1));
                    return;
                }
                Some(',') => at += 1,
                Some('|') => {
                    self.consume(at);
                    self.found.closure_parameter_spans.insert((bar + 1, at));
                    return;
                }
                Some(':') => return self.closure_fault(at, CLOSURE_TYPED),
                _ => return self.closure_fault(at, CLOSURE_FORM),
            }
        }
    }

    /// A closure parameter list this check refuses: reported, and its
    /// closing `|` consumed so it is not reported again.
    fn closure_fault(&mut self, at: usize, what: &'static str) {
        self.problem(self.line(at), what);
        let tokens = self.tokens;
        if let Some(end) = first_at_depth(tokens, at, tokens.len(), &['|']) {
            self.consume(end);
        }
    }

    fn consume(&mut self, at: usize) {
        if let Some(flag) = self.consumed.get_mut(at) {
            *flag = true;
        }
    }

    /// A pattern at `at`: where it ends, or why it is refused; refused
    /// past 32 levels of nesting.
    fn pattern(&mut self, at: usize) -> Result<usize, &'static str> {
        if self.depth >= 32 {
            return Err(PATTERN_DEPTH);
        }
        self.depth += 1;
        let found = self.pattern_inner(at);
        self.depth -= 1;
        found
    }

    fn pattern_inner(&mut self, at: usize) -> Result<usize, &'static str> {
        let tokens = self.tokens;
        let token = tokens.get(at).ok_or(PATTERN_FORM)?;
        if token.after_literal {
            // A character, byte or C string literal the reader dropped.
            return Ok(at);
        }
        match &token.kind {
            TokenKind::Str(_) | TokenKind::CStr(_) => Ok(at + 1),
            TokenKind::Punct('-') => match ident(tokens.get(at + 1)) {
                Some(word) if numeric(word) => Ok(at + 2),
                _ => Err(PATTERN_FORM),
            },
            TokenKind::Punct('(') => {
                if punct(tokens.get(at + 1)) == Some(')') {
                    return Ok(at + 2);
                }
                let mut next = self.pattern(at + 1)?;
                if punct(tokens.get(next)) != Some(',') {
                    return Err(PATTERN_FORM);
                }
                loop {
                    // At a `,`: the end, or the next element.
                    next += 1;
                    if punct(tokens.get(next)) == Some(')') {
                        return Ok(next + 1);
                    }
                    next = self.pattern(next)?;
                    match punct(tokens.get(next)) {
                        Some(',') => {}
                        Some(')') => return Ok(next + 1),
                        _ => return Err(PATTERN_FORM),
                    }
                }
            }
            TokenKind::Punct('[') => {
                let mut next = at + 1;
                loop {
                    next = self.pattern(next)?;
                    match punct(tokens.get(next)) {
                        Some(',') if punct(tokens.get(next + 1)) == Some(']') => {
                            return Ok(next + 2);
                        }
                        Some(',') => next += 1,
                        Some(']') => return Ok(next + 1),
                        _ => return Err(PATTERN_FORM),
                    }
                }
            }
            TokenKind::Punct('|') => {
                self.consume(at);
                Err(PATTERN_ALT)
            }
            TokenKind::Punct(_) | TokenKind::PathSep | TokenKind::Lifetime => Err(PATTERN_FORM),
            TokenKind::Ident(word) => {
                let word = word.as_str();
                if word == "_" || (!token.raw && matches!(word, "true" | "false")) || numeric(word)
                {
                    return Ok(at + 1);
                }
                if !token.raw && word == "mut" {
                    let name = plain_name(tokens.get(at + 1)).ok_or(PATTERN_FORM)?;
                    self.binding(name, at + 1);
                    return Ok(at + 2);
                }
                self.path_pattern(at)
            }
        }
    }

    /// A pattern that starts with a name: a binding, a constant path or a
    /// constructor.
    fn path_pattern(&mut self, at: usize) -> Result<usize, &'static str> {
        let tokens = self.tokens;
        let first = tokens.get(at).ok_or(PATTERN_FORM)?;
        let first_word = ident(Some(first)).ok_or(PATTERN_FORM)?;
        let rooted = !first.raw && matches!(first_word, "crate" | "super" | "self");
        if !rooted && plain_name(Some(first)).is_none() {
            return Err(PATTERN_FORM);
        }
        let mut segments = vec![first_word.to_owned()];
        let mut end = at + 1;
        while matches!(
            tokens.get(end).map(|token| &token.kind),
            Some(TokenKind::PathSep)
        ) {
            let segment = plain_name(tokens.get(end + 1)).ok_or(PATTERN_FORM)?;
            segments.push(segment.to_owned());
            end += 2;
        }
        let path = segments.join("::");
        let line = self.line(at);
        match punct(tokens.get(end)) {
            Some('(') => {
                let close = closing(tokens, end).ok_or(PATTERN_FORM)?;
                if close == end + 1 {
                    return Err(PATTERN_FORM);
                }
                let mut next = end + 1;
                loop {
                    next = self.pattern(next)?;
                    while punct(tokens.get(next)) == Some('|') {
                        self.consume(next);
                        next = self.pattern(next + 1)?;
                    }
                    match punct(tokens.get(next)) {
                        Some(',') if next + 1 == close => break,
                        Some(',') => next += 1,
                        Some(')') if next == close => break,
                        _ => return Err(PATTERN_FORM),
                    }
                }
                self.found.refs.push(NameRef {
                    path,
                    line,
                    want: Want::Constructor,
                });
                Ok(close + 1)
            }
            Some('{' | '@' | '!' | '.') => Err(PATTERN_FORM),
            _ if segments.len() > 1 || rooted => {
                self.found.refs.push(NameRef {
                    path,
                    line,
                    want: Want::Constant,
                });
                Ok(end)
            }
            _ => {
                self.bare_name(first_word, at)?;
                Ok(end)
            }
        }
    }

    /// A bare name in a pattern: a constant pattern if it names a constant
    /// or a unit struct or variant, refused if it names a static, a tuple
    /// struct or variant, or a function; else a binding.
    fn bare_name(&mut self, name: &str, at: usize) -> Result<(), &'static str> {
        if name == "None" {
            return Ok(());
        }
        if matches!(name, "Some" | "Ok" | "Err") {
            return Err(PATTERN_KIND);
        }
        if reserved(name) {
            return Err(BINDING_SHADOWS);
        }
        if let Some(defs) = self.names.defined.get(name) {
            if let [def] = defs.as_slice() {
                // A constant or unit struct is a constant pattern; a
                // type-namespace name binds a value of that name.
                return match def {
                    Def::Static | Def::ExternStatic | Def::Struct(Shape::Tuple) => {
                        Err(PATTERN_KIND)
                    }
                    // A braced struct, enum, union, alias or trait is no
                    // constant pattern; a binding of its name is refused,
                    // as an imported one's is. A module is in the type
                    // namespace only, and a local is never a path prefix.
                    Def::Fn
                    | Def::ExternFn
                    | Def::Struct(Shape::Braced)
                    | Def::Enum(_)
                    | Def::Union
                    | Def::Type
                    | Def::Trait => Err(BINDING_SHADOWS),
                    Def::Const | Def::Struct(Shape::Unit) => Ok(()),
                    Def::Mod => {
                        self.binding(name, at);
                        Ok(())
                    }
                };
            }
            // A name defined twice is refused by the name rules.
            return Ok(());
        }
        if self.names.imported.contains(name) {
            let line = self.line(at);
            self.found.refs.push(NameRef {
                path: name.to_owned(),
                line,
                want: Want::Imported,
            });
        } else {
            self.binding(name, at);
        }
        Ok(())
    }

    /// Every `|` and `||` no pattern or closure read: an or after an
    /// operand.
    fn ors(&mut self) {
        let tokens = self.tokens;
        let mut at = 0;
        while at < tokens.len() {
            if punct(tokens.get(at)) != Some('|') || self.consumed.get(at).copied().unwrap_or(true)
            {
                at += 1;
                continue;
            }
            let pair = punct(tokens.get(at + 1)) == Some('|')
                && !self.consumed.get(at + 1).copied().unwrap_or(true)
                && tokens
                    .get(at)
                    .zip(tokens.get(at + 1))
                    .is_some_and(|(first, second)| second.start == first.start + 1);
            if !operand_end(tokens, at) {
                self.problem(self.line(at), CLOSURE_POSITION);
            }
            at += if pair { 2 } else { 1 };
        }
    }
}

/// Whether the scrutinee from `from` to the arms' `{` at `open` is read
/// exactly: names, paths, literals, operators and parenthesized or
/// bracketed groups only, so no brace of its own can stand before the
/// arms' block.
fn closed_scrutinee(tokens: &[Token], from: usize, open: usize) -> bool {
    // Never empty, and the brace taken for the arms follows an operand: a
    // `{` after an operator (`x + {}`) would be a block of the scrutinee,
    // and the arms' block another one after it.
    if from >= open || !operand_end(tokens, open) {
        return false;
    }
    let mut at = from;
    while at < open {
        let Some(token) = tokens.get(at) else {
            return false;
        };
        match &token.kind {
            TokenKind::Ident(word) => {
                let plain = token.raw
                    || !KEYWORDS.contains(&word.as_str())
                    || matches!(word.as_str(), "self" | "as" | "true" | "false");
                if !plain {
                    return false;
                }
            }
            TokenKind::Punct('(' | '[') => match closing(tokens, at) {
                Some(close) if close < open => at = close,
                _ => return false,
            },
            TokenKind::PathSep
            | TokenKind::Str(_)
            | TokenKind::CStr(_)
            | TokenKind::Punct(
                '.' | '?' | '&' | '*' | '!' | '-' | '+' | '/' | '%' | '<' | '>' | '=' | '^',
            ) => {}
            TokenKind::Punct(_) | TokenKind::Lifetime => return false,
        }
        at += 1;
    }
    true
}

/// Whether `=>` stands at `at`, its two characters touching.
fn arrow(tokens: &[Token], at: usize) -> bool {
    punct(tokens.get(at)) == Some('=') && ends_arrow(tokens, at + 1)
}

/// Whether an operand ends just before the token at `at`: a name that is
/// no keyword (or `self`, `Self`, `true`, `false`), a literal, `)`, `?`,
/// or a `]` that closes an index or an array, not an attribute.
fn operand_end(tokens: &[Token], at: usize) -> bool {
    if tokens.get(at).is_some_and(|token| token.after_literal) {
        return true;
    }
    let Some(previous) = at.checked_sub(1) else {
        return false;
    };
    let Some(token) = tokens.get(previous) else {
        return false;
    };
    match &token.kind {
        TokenKind::Ident(word) => {
            token.raw
                || !KEYWORDS.contains(&word.as_str())
                || matches!(word.as_str(), "self" | "Self" | "true" | "false")
        }
        TokenKind::Str(_) | TokenKind::Punct(')' | '?') => true,
        TokenKind::Punct(']') => opening(tokens, previous).is_some_and(|open| {
            let before = punct(tokens.get(open.wrapping_sub(1)));
            let before_two = punct(tokens.get(open.wrapping_sub(2)));
            before != Some('#') && !(before == Some('!') && before_two == Some('#'))
        }),
        _ => false,
    }
}
