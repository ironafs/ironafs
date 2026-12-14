// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Possible references to edited helpers in the working Rust sources.
//! Keep ambiguous spellings, including methods and function values.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::os::grammar::plain_name;
use crate::rust_source::{Token, ident, use_items};

use super::{Entry, Site};

struct Reference {
    path: Rc<str>,
    line: usize,
    start: usize,
}

#[derive(Default)]
pub(super) struct Callers {
    aliases: BTreeMap<String, BTreeSet<String>>,
    references: BTreeMap<String, Vec<Reference>>,
}

impl Callers {
    pub(super) fn index(&mut self, path: &str, tokens: &[Token], mut skipped: BTreeSet<usize>) {
        let path = Rc::<str>::from(path);
        for import in use_items(tokens) {
            let (start, end) = import.tree;
            skipped.extend(start..end);
            for triple in tokens.get(start..end).unwrap_or_default().windows(3) {
                if let [from, rename, to] = triple
                    && !rename.raw
                    && ident(Some(rename)) == Some("as")
                    && let Some(name) = ident(Some(from))
                    && let Some(alias) = ident(Some(to))
                    && name != "self"
                    && alias != "_"
                {
                    self.aliases
                        .entry(name.to_owned())
                        .or_default()
                        .insert(alias.to_owned());
                }
            }
        }
        for (at, token) in tokens.iter().enumerate() {
            if let Some(name) = plain_name(Some(token))
                && !skipped.contains(&at)
                && !name.starts_with(|c: char| c.is_ascii_digit())
            {
                self.references
                    .entry(name.to_owned())
                    .or_default()
                    .push(Reference {
                        path: Rc::clone(&path),
                        line: token.line,
                        start: token.start,
                    });
            }
        }
    }

    pub(super) fn warn(&self, helper: &Site, entries: &[Entry], warnings: &mut BTreeSet<String>) {
        let prefix = format!("# caller {} <-", helper.identity());
        let mut pending = vec![helper.name.as_str()];
        let mut visited = BTreeSet::new();
        let mut found = false;
        while let Some(name) = pending.pop() {
            if !visited.insert(name) {
                continue;
            }
            if let Some(aliases) = self.aliases.get(name) {
                pending.extend(aliases.iter().map(String::as_str));
            }
            let Some(hits) = self.references.get(name) else {
                continue;
            };
            for hit in hits {
                let caller = hit.enclosing(entries);
                if caller == Some(helper) {
                    continue;
                }
                let context =
                    caller.map_or_else(String::new, |site| format!(" in {}", site.binding()));
                warnings.insert(format!("{prefix} {}:{}{context}", hit.path, hit.line));
                found = true;
            }
        }
        if !found {
            warnings.insert(format!("{prefix} no written references found"));
        }
    }
}

impl Reference {
    /// Entries are in path and start order. The last containing interval
    /// distinguishes an inner closure or nested function from its host.
    fn enclosing<'a>(&self, entries: &'a [Entry]) -> Option<&'a Site> {
        let path = self.path.as_ref();
        let end = entries.partition_point(|entry| {
            (entry.site.path.as_str(), entry.site.start) <= (path, self.start)
        });
        entries
            .get(..end)?
            .iter()
            .rev()
            .map(|entry| &entry.site)
            .take_while(|site| site.path == path)
            .find(|site| self.start < site.end)
    }
}
