// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Definition similarity. Index token windows once, so uncommon fragments
//! need no pairwise scan through unrelated function bodies.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use super::items::Entry;

pub(super) const FLOOR: usize = 40;
pub(super) const CAP: usize = 5;
pub(super) const STRONG: usize = 100;
const NAME: usize = 40;
const TYPES: usize = 40;
const CONTENT: usize = 60;
const WINDOW: usize = 5;
const MIN_PARTIAL: usize = 6;
const RUN: usize = 18;
pub(super) const PREDICATE: usize = 8;
const INLINE: usize = 40;

pub(super) fn legend() -> String {
    format!(
        "# floor={FLOOR} cap={CAP} score=name+types+content (integer parts)\n\
    # --require refuses [new] for every ranked definition with a top score >= {STRONG}\n\
    # name={NAME}*word Dice (case folded, snake/camel split), types={TYPES} for equal nonempty parameter/return type lists\n\
    # content={CONTENT} for equal initializer tokens (integers by magnitude), type tokens without name, or equal nonempty normalized body\n\
    # otherwise content=max({CONTENT}*shared distinct {WINDOW}-token windows/smaller set, {INLINE} for inline match), minimum {MIN_PARTIAL} tokens each\n\
    # inline match = shared {RUN}-token run or equal if/while predicate of at least {PREDICATE} tokens. Bodies normalize parameter bindings (including simple destructuring) and names immediately after let or let mut.\n"
    )
}

#[derive(Default)]
pub(super) struct Signals {
    words: BTreeSet<String>,
    pub types: Vec<Vec<String>>,
    pub body: Vec<String>,
    pub predicates: BTreeSet<Vec<String>>,
    pub value: Vec<String>,
}

impl Signals {
    pub(super) fn named(name: &str) -> Self {
        let mut words = BTreeSet::new();
        let mut part = String::new();
        for ch in name.chars() {
            if (ch == '_' || (ch.is_uppercase() && part.ends_with(char::is_lowercase)))
                && !part.is_empty()
            {
                words.insert(std::mem::take(&mut part));
            }
            if ch != '_' {
                part.push(ch);
            }
        }
        if !part.is_empty() {
            words.insert(part);
        }
        Self {
            words: words.into_iter().map(|s| s.to_lowercase()).collect(),
            ..Self::default()
        }
    }
}

struct Windows<'a> {
    owners: BTreeMap<&'a [String], Vec<usize>>,
    sizes: Vec<usize>,
    width: usize,
}

impl<'a> Windows<'a> {
    fn build(entries: &'a [Entry], width: usize) -> Self {
        let mut owners: BTreeMap<&[String], Vec<usize>> = BTreeMap::new();
        let mut sizes = Vec::new();
        for (id, entry) in entries.iter().enumerate() {
            let mut size = 0;
            for window in entry.signals.body.windows(width) {
                let found = owners.entry(window).or_default();
                if found.last() != Some(&id) {
                    found.push(id);
                    size += 1;
                }
            }
            sizes.push(size);
        }
        Self {
            owners,
            sizes,
            width,
        }
    }

    fn shared(&self, body: &[String]) -> (usize, BTreeMap<usize, usize>) {
        let mut counts = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for window in body.windows(self.width) {
            if seen.insert(window)
                && let Some(ids) = self.owners.get(window)
            {
                for &id in ids {
                    *counts.entry(id).or_default() += 1;
                }
            }
        }
        (seen.len(), counts)
    }
}

pub(super) struct Index<'a> {
    entries: &'a [Entry],
    short: Windows<'a>,
    inline: Windows<'a>,
}

fn scaled(points: usize, part: usize, whole: usize) -> usize {
    // The numerator can exceed usize even though the result cannot.
    usize::try_from(
        (points as u128 * part as u128)
            .checked_div(whole as u128)
            .unwrap_or_default(),
    )
    .unwrap_or_default()
}

impl<'a> Index<'a> {
    pub(super) fn new(entries: &'a [Entry]) -> Self {
        Self {
            entries,
            short: Windows::build(entries, WINDOW),
            inline: Windows::build(entries, RUN),
        }
    }

    /// Rank only head occurrences. This excludes the old version of an
    /// edited item and allows two additions to be one another's originals.
    pub(super) fn rank(&self, entry: &Entry) -> (Vec<(usize, &'a Entry)>, usize) {
        let a = &entry.signals;
        let (count, short) = self.short.shared(&a.body);
        let (_, inline) = self.inline.shared(&a.body);
        let mut ranked = Vec::new();
        for (id, other) in self.entries.iter().enumerate() {
            let compatible = entry.site.kind == other.site.kind
                || matches!(
                    (entry.site.kind, other.site.kind),
                    ("const", "static") | ("static", "const")
                );
            if !compatible || other.declaration || entry.site == other.site {
                continue;
            }
            let b = &other.signals;
            let name = if entry.site.name == other.site.name {
                NAME
            } else {
                scaled(
                    2 * NAME,
                    a.words.intersection(&b.words).count(),
                    a.words.len() + b.words.len(),
                )
            };
            let types = if !a.types.is_empty() && a.types == b.types {
                TYPES
            } else {
                0
            };
            let content = if (!a.value.is_empty() && a.value == b.value)
                || (!a.body.is_empty() && a.body == b.body)
            {
                CONTENT
            } else if a.body.len().min(b.body.len()) >= MIN_PARTIAL
                && let Some(&shared) = short.get(&id)
            {
                let size = self.short.sizes.get(id).copied().unwrap_or_default();
                let overlap = scaled(CONTENT, shared, size.min(count));
                let repeated = inline.contains_key(&id) || !a.predicates.is_disjoint(&b.predicates);
                overlap.max(if repeated { INLINE } else { 0 })
            } else {
                0
            };
            let score = name + types + content;
            if score >= FLOOR {
                ranked.push((score, other));
            }
        }
        ranked.sort_by_key(|(score, other)| (Reverse(*score), &other.site));
        let cut = ranked.len().saturating_sub(CAP);
        ranked.truncate(CAP);
        (ranked, cut)
    }
}
