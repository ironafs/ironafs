// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Item and reference rules for files that may reach protected modules.

use std::collections::BTreeSet;
use std::ops::Range;

use super::walk::attribute_values;
use crate::os::grammar::{self, Item, Kind, Shape, Vis};
use crate::rust_source::{Token, angle_closing, closing, ident, line, punct, type_stop};

pub(super) type Scope<'a> = (&'a [&'a str], &'a [(&'a str, &'a str)]);

pub(super) fn violations(tokens: &[Token], scope: Option<Scope<'_>>) -> Vec<(usize, &'static str)> {
    let mut found = Vec::new();
    let Some(items) = items(tokens, 0..tokens.len()) else {
        return vec![(line(tokens, 0), "G1")];
    };
    let names: BTreeSet<_> = items
        .iter()
        .filter(|item| {
            matches!(item.kind, Kind::Struct(_) | Kind::Enum) && !conditional(item, tokens)
        })
        .filter_map(|item| item.name.as_deref())
        .collect();
    let mut open_scopes = BTreeSet::new();
    let mut ranges = Vec::new();
    let words = scope.map_or(&[][..], |(words, _)| words);
    for item in &items {
        inspect(
            item,
            tokens,
            scope.is_some(),
            words,
            &mut ranges,
            &mut found,
        );
        if let Some((open, close)) = item.body {
            match item.kind {
                Kind::Impl(_) => {
                    open_scopes.insert(open);
                    if !own_impl(item, open, tokens, &names) {
                        found.push((item.line, "G8"));
                    }
                    if let Some(children) = self::items(tokens, open + 1..close) {
                        for child in &children {
                            inspect(
                                child,
                                tokens,
                                scope.is_some(),
                                words,
                                &mut ranges,
                                &mut found,
                            );
                        }
                    } else {
                        found.push((item.line, "G1"));
                    }
                }
                Kind::Struct(Shape::Braced) | Kind::Enum | Kind::Union => {
                    open_scopes.insert(open);
                    if let (Kind::Struct(Shape::Braced), Some((_, storage)), Some(name)) =
                        (&item.kind, scope, &item.name)
                    {
                        storage_ranges(tokens, open + 1..close, name, storage, &mut ranges);
                    }
                }
                _ => {}
            }
        }
    }
    inspect_tokens(tokens, &open_scopes, words, &ranges, &mut found);
    found.sort_unstable();
    found.dedup();
    found
}

fn conditional(item: &Item, tokens: &[Token]) -> bool {
    item.attrs.iter().any(|attr| {
        let mut values = Vec::new();
        attribute_values(tokens, attr.open + 1, attr.close, &mut values);
        values
            .iter()
            .any(|(_, body, _)| ident(body.first()) == Some("cfg"))
    })
}

pub(super) fn items(tokens: &[Token], scope: Range<usize>) -> Option<Vec<Item>> {
    let mut at = scope.start;
    let mut items = Vec::new();
    while at < scope.end {
        let start = at;
        let mut attrs = Vec::new();
        while let Some(attr) = grammar::attribute(tokens, at) {
            if attr.close >= scope.end {
                return None;
            }
            at = attr.close + 1;
            if !attr.inner {
                attrs.push(attr);
            }
        }
        if at == scope.end && attrs.is_empty() {
            break;
        }
        let item = grammar::item(tokens, start, at, scope.end, attrs, type_stop)?;
        if item.end <= at || item.end > scope.end {
            return None;
        }
        at = item.end;
        items.push(item);
    }
    Some(items)
}

fn inspect(
    item: &Item,
    tokens: &[Token],
    guarded: bool,
    words: &[&str],
    ranges: &mut Vec<Range<usize>>,
    found: &mut Vec<(usize, &'static str)>,
) {
    match item.kind {
        Kind::Macro(_) | Kind::ExternCrate | Kind::ExternBlock => found.push((item.line, "G1")),
        Kind::Trait => found.push((item.line, "G9")),
        Kind::Mod | Kind::InlineMod if guarded => found.push((item.line, "G7")),
        Kind::Use if guarded => {
            let tree = tokens.get(item.keyword + 1..item.end).unwrap_or_default();
            if item.vis != Vis::Private
                || tree
                    .iter()
                    .any(|token| ident(Some(token)).is_some_and(|name| words.contains(&name)))
            {
                found.push((item.line, "G5"));
            }
        }
        Kind::Fn => {
            if let Some((open, close)) = item.body {
                ranges.push(open + 1..close);
            }
        }
        _ => {}
    }
}

fn own_impl(item: &Item, open: usize, tokens: &[Token], names: &BTreeSet<&str>) -> bool {
    let start = item.keyword + 1;
    let mut at = start;
    let mut self_at = start;
    if punct(tokens.get(start)) == Some('<') {
        return false;
    }
    while at < open {
        if punct(tokens.get(at)) == Some('<') {
            let Some(end) = angle_closing(tokens, at) else {
                return false;
            };
            at = end + 1;
        } else {
            match ident(tokens.get(at)) {
                Some("for") => self_at = at + 1,
                Some("where") => break,
                _ => {}
            }
            at += 1;
        }
    }
    at == self_at + 1
        && grammar::plain_name(tokens.get(self_at)).is_some_and(|name| names.contains(name))
}

fn storage_ranges(
    tokens: &[Token],
    scope: Range<usize>,
    ty: &str,
    storage: &[(&str, &str)],
    ranges: &mut Vec<Range<usize>>,
) {
    for (mut start, end) in grammar::split(tokens, scope.start, scope.end) {
        while let Some(attr) = grammar::attribute(tokens, start) {
            start = attr.close + 1;
        }
        let (visibility, field) = grammar::visibility(tokens, start);
        if visibility == Vis::Private
            && let Some(field_name) = grammar::plain_name(tokens.get(field))
            && storage.contains(&(ty, field_name))
            && punct(tokens.get(field + 1)) == Some(':')
        {
            ranges.push(field + 2..end);
        }
    }
}

fn inspect_tokens(
    tokens: &[Token],
    scopes: &BTreeSet<usize>,
    words: &[&str],
    ranges: &[Range<usize>],
    found: &mut Vec<(usize, &'static str)>,
) {
    const ITEM_WORDS: &[&str] = &[
        "impl",
        "use",
        "mod",
        "macro_rules",
        "macro",
        "struct",
        "enum",
        "union",
        "trait",
        "type",
        "const",
        "static",
        "fn",
        "extern",
    ];
    let mut braces = Vec::new();
    let mut macros = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        if macros.last() == Some(&at) {
            macros.pop();
        }
        match punct(Some(token)) {
            Some('{') => braces.push(!scopes.contains(&at)),
            Some('}') => {
                braces.pop();
            }
            _ => {}
        }
        if matches!(punct(Some(token)), Some('(' | '[' | '{'))
            && super::walk::macro_group(tokens, at)
            && let Some(end) = closing(tokens, at)
        {
            macros.push(end);
        }
        if token.raw {
            found.push((token.line, "G1"));
        }
        if let Some(name) = ident(Some(token)) {
            if name == "extern" {
                found.push((token.line, "G1"));
            }
            if name == "macro_rules" || !macros.is_empty() && words.contains(&name) {
                found.push((token.line, "G6"));
            }
            if braces.iter().any(|group| *group) && ITEM_WORDS.contains(&name) {
                found.push((token.line, "G4"));
            }
            if words.contains(&name) && !ranges.iter().any(|range| range.contains(&at)) {
                found.push((token.line, "G3"));
            }
        }
    }
}
