// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Definition-order traversal and bounded aggregation of source outcomes.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::iter;

use super::catalogue::{self, ROWS, Row, SOURCES_MAX, UNKNOWN_REPORTED_MAX, ValueRule};
use super::diagnostic::{cell_kind, syntax_error};
use super::value::string;
use super::{
    ConfiguredCell, DirectoryFailure, FileOutcome, Ignored, IgnoredKind, Layer, LocalLayer,
    LocalOutcomes, LocalRefusal, Origin, PolicyKeys, PolicyOutcome, PolicyValues, RawEnvelope,
    Read, RefusalRules, Rule, SchemaError, SchemaErrorKind, Scope, Setting, Site, SourceName,
    Unknowns,
};
use crate::{CellName, Document, Entry, MAX_DEFINITIONS, Position, Table, parse};

const LOCAL_DEFINITIONS_MAX: usize = (SOURCES_MAX + 1) * MAX_DEFINITIONS;

/// Validates F, starting with the main file and then the directory outcome
/// before its ordered drop-ins.
///
/// # Errors
///
/// Returns the first refusal with scoped rule evidence from every admitted
/// file that parsed.
pub fn validate_local(outcomes: LocalOutcomes<'_>) -> Result<LocalLayer, LocalRefusal> {
    local_with_catalogue(outcomes, ROWS)
}

pub(super) fn local_with_catalogue(
    outcomes: LocalOutcomes<'_>,
    rows: &[Row],
) -> Result<LocalLayer, LocalRefusal> {
    let mut validator = Validator::new(Layer::Local, rows);
    if let Some(main) = outcomes.main.as_ref() {
        validator.local_file(main);
    }
    if let Some(failure) = outcomes.failure {
        let (kind, source) = match failure {
            DirectoryFailure::Unreadable(source) => (SchemaErrorKind::Unreadable, source),
            DirectoryFailure::Untrusted(source) => (SchemaErrorKind::Untrusted, source),
            DirectoryFailure::TooMany(source) => (SchemaErrorKind::TooMany, source),
        };
        validator.source_failure(kind, &source);
    } else if outcomes.drop_ins.len() > SOURCES_MAX && validator.first.is_none() {
        let directory = outcomes
            .directory
            .unwrap_or_else(|| SourceName::new(Arc::from(b"ironafs.d".as_slice())));
        validator.source_failure(SchemaErrorKind::TooMany, &directory);
    }
    for source in outcomes.drop_ins.iter().take(SOURCES_MAX) {
        validator.local_file(source);
    }
    if let Some(first) = validator.first {
        Err(LocalRefusal {
            first: Box::new(first),
            rules: validator.rules,
        })
    } else {
        Ok(LocalLayer {
            settings: validator.settings,
            cells: validator.cells,
            rules: validator.rules,
        })
    }
}

/// Describes one trusted, successfully read P source.
#[must_use]
pub fn validate_policy_source(source: Read<'_>) -> PolicyKeys {
    policy_with_catalogue(source, ROWS)
}

pub(super) fn policy_with_catalogue(source: Read<'_>, rows: &[Row]) -> PolicyKeys {
    let mut validator = Validator::new(Layer::Policy, rows);
    validator.scan(&source);
    let outcome = if let Some(failure) = validator.first {
        PolicyOutcome::Refused {
            failure,
            rules: validator.rules,
        }
    } else {
        PolicyOutcome::Accepted(PolicyValues {
            settings: validator.settings,
            presence: validator.presence,
            cells: validator.cells,
            rules: validator.rules,
            envelope: validator.envelope,
        })
    };
    PolicyKeys {
        source: source.name,
        unknowns: validator.unknowns,
        outcome,
    }
}

struct Validator<'a> {
    layer: Layer,
    rows: &'a [Row],
    settings: Vec<Setting>,
    presence: u32,
    cells: Vec<ConfiguredCell>,
    cell_indices: BTreeMap<CellName, usize>,
    assigned_local: BTreeMap<(Option<CellName>, &'static str), Site>,
    rules: RefusalRules,
    envelope: Vec<RawEnvelope>,
    unknowns: Unknowns,
    first: Option<SchemaError>,
}

impl<'a> Validator<'a> {
    fn new(layer: Layer, rows: &'a [Row]) -> Self {
        Self {
            layer,
            rows,
            settings: Vec::new(),
            presence: 0,
            cells: Vec::new(),
            cell_indices: BTreeMap::new(),
            assigned_local: BTreeMap::new(),
            rules: RefusalRules(Vec::new()),
            envelope: Vec::new(),
            unknowns: Unknowns {
                named: Vec::new(),
                omitted: 0,
            },
            first: None,
        }
    }

    fn limit(&self) -> usize {
        match self.layer {
            Layer::Local => LOCAL_DEFINITIONS_MAX,
            Layer::Policy => MAX_DEFINITIONS,
        }
    }

    fn local_file(&mut self, outcome: &FileOutcome<'_>) {
        match outcome {
            FileOutcome::Read(read) => self.scan(read),
            FileOutcome::Unreadable(source) => {
                self.source_failure(SchemaErrorKind::Unreadable, source);
            }
            FileOutcome::Untrusted(source) => {
                self.source_failure(SchemaErrorKind::Untrusted, source);
            }
        }
    }

    fn source_failure(&mut self, kind: SchemaErrorKind, source: &SourceName) {
        if self.first.is_none() {
            let (expected, hint) = match kind {
                SchemaErrorKind::Unreadable => {
                    ("a readable source", "check that the source can be read")
                }
                SchemaErrorKind::Untrusted => (
                    "a trusted source",
                    "check source ownership, permissions and file type",
                ),
                _ => ("at most 64 drop-ins", "remove excess drop-ins"),
            };
            self.first = Some(SchemaError {
                kind,
                layer: self.layer,
                source: source.clone(),
                position: None,
                related: None,
                path: None,
                expected,
                hint,
                suggestions: Vec::new(),
            });
        }
    }

    fn scan(&mut self, read: &Read<'_>) {
        match parse(read.bytes) {
            Ok(document) => {
                let mut walk = Walk {
                    validator: self,
                    source: &read.name,
                    cell: None,
                    spellings: BTreeMap::new(),
                    suppressed: BTreeSet::new(),
                };
                walk.document(&document);
            }
            Err(error) => {
                if self.first.is_none() {
                    self.first = Some(syntax_error(self.layer, read.name.clone(), error));
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Path<'a> {
    parent: &'a [String],
    last: &'a str,
}

impl<'a> Path<'a> {
    fn table(path: &'a [String]) -> Option<Self> {
        let (last, parent) = path.split_last()?;
        Some(Self { parent, last })
    }

    // The syntax caps bound the borrowed parts before this copy. A
    // table has at most eight segments and a key contributes at most one.
    fn owned(self) -> Vec<String> {
        self.parent
            .iter()
            .map(String::as_str)
            .chain(iter::once(self.last))
            .map(String::from)
            .collect()
    }
}

struct Failure {
    kind: SchemaErrorKind,
    position: Position,
    related: Option<Site>,
    guidance: (&'static str, &'static str),
}

impl Failure {
    fn at(
        kind: SchemaErrorKind,
        position: Position,
        guidance: (&'static str, &'static str),
    ) -> Self {
        Self {
            kind,
            position,
            related: None,
            guidance,
        }
    }
}

struct Walk<'a, 'r, 'd> {
    validator: &'a mut Validator<'r>,
    source: &'a SourceName,
    cell: Option<CellName>,
    spellings: BTreeMap<CellName, (&'d str, Position)>,
    suppressed: BTreeSet<&'d [String]>,
}

impl<'d> Walk<'_, '_, 'd> {
    fn document(&mut self, document: &'d Document) {
        let mut tables = document.tables().peekable();
        let mut entries = document.entries().peekable();
        loop {
            match (tables.peek(), entries.peek()) {
                (Some(table), Some((_, entry))) if entry.key_position() < table.position() => {
                    if let Some((path, entry)) = entries.next() {
                        self.entry(path, entry);
                    }
                }
                (Some(_), _) => {
                    if let Some(table) = tables.next() {
                        self.header(table);
                    }
                }
                (None, Some(_)) => {
                    for (path, entry) in entries {
                        self.entry(path, entry);
                    }
                    return;
                }
                (None, None) => return,
            }
        }
    }

    fn site(&self, position: Position) -> Site {
        Site {
            layer: self.validator.layer,
            source: self.source.clone(),
            position,
        }
    }

    fn fail(&mut self, path: Path<'_>, failure: Failure) {
        if self.validator.first.is_some() {
            return;
        }
        let suggestions = match (self.validator.layer, failure.kind) {
            (Layer::Local, SchemaErrorKind::UnknownKey | SchemaErrorKind::UnknownTable) => {
                catalogue::suggestions(
                    self.validator.rows,
                    path.parent,
                    path.last,
                    failure.kind == SchemaErrorKind::UnknownTable,
                )
            }
            _ => Vec::new(),
        };
        self.validator.first = Some(SchemaError {
            layer: self.validator.layer,
            kind: failure.kind,
            source: self.source.clone(),
            position: Some(failure.position),
            related: failure.related,
            path: Some(path.owned()),
            expected: failure.guidance.0,
            hint: failure.guidance.1,
            suggestions,
        });
    }

    fn limit(&mut self, path: Path<'_>, position: Position) {
        self.fail(
            path,
            Failure::at(
                SchemaErrorKind::LimitExceeded,
                position,
                (
                    "input within the validation bounds",
                    "reduce the number of definitions",
                ),
            ),
        );
    }

    fn ignored(&mut self, path: Path<'_>, position: Position, kind: IgnoredKind) {
        if self.validator.unknowns.named.len() < UNKNOWN_REPORTED_MAX {
            let record = Ignored {
                path: path.owned(),
                at: self.site(position),
                kind,
            };
            self.validator.unknowns.named.push(record);
        } else if let Some(omitted) = self.validator.unknowns.omitted.checked_add(1)
            && omitted <= MAX_DEFINITIONS
        {
            self.validator.unknowns.omitted = omitted;
        } else {
            self.limit(path, position);
        }
    }

    fn header(&mut self, table: &'d Table) {
        self.cell = None;
        let layer = self.validator.layer;
        let path = table.path();
        let position = table.position();
        if layer == Layer::Local && self.validator.first.is_some() {
            if let [cells, name] = path
                && cells == "cells"
            {
                self.cell = CellName::new(name.as_bytes()).ok();
            }
            return;
        }
        for depth in 1..=path.len() {
            let Some(prefix) = path.get(..depth) else {
                return;
            };
            let Some(parts) = Path::table(prefix) else {
                return;
            };
            if catalogue::known_table(self.validator.rows, layer, prefix) {
                continue;
            }
            if catalogue::find_entry(self.validator.rows, layer, parts.parent, parts.last)
                .is_some_and(|row| row.replacement.is_none())
            {
                self.fail(
                    parts,
                    Failure::at(
                        SchemaErrorKind::ExpectedValue,
                        position,
                        ("a value at this path", "assign the key in its parent table"),
                    ),
                );
            } else if layer == Layer::Local {
                self.fail(
                    parts,
                    Failure::at(
                        SchemaErrorKind::UnknownTable,
                        position,
                        (
                            "a known local table",
                            "check the table name or remove the header",
                        ),
                    ),
                );
            } else if !self.suppressed.contains(prefix) {
                if self.suppressed.len() >= MAX_DEFINITIONS {
                    self.limit(parts, position);
                    return;
                }
                self.suppressed.insert(prefix);
                self.ignored(parts, position, IgnoredKind::UnknownTable);
            }
            return;
        }
        if let [cells, name] = path
            && cells == "cells"
        {
            self.configure_cell(
                Path {
                    parent: path.get(..1).unwrap_or_default(),
                    last: name,
                },
                position,
            );
        }
    }

    fn configure_cell(&mut self, path: Path<'d>, position: Position) {
        let cell = match CellName::new(path.last.as_bytes()) {
            Ok(cell) => cell,
            Err(error) => {
                self.fail(
                    path,
                    Failure::at(
                        cell_kind(error),
                        position,
                        ValueRule::HomeCell.expectation(),
                    ),
                );
                return;
            }
        };
        if self.validator.first.is_none() {
            if let Some((spelling, first)) = self.spellings.get(&cell) {
                if *spelling != path.last {
                    self.fail(
                        path,
                        Failure {
                            kind: SchemaErrorKind::CellAlias,
                            position,
                            related: Some(self.site(*first)),
                            guidance: (
                                "one spelling per configured cell in a source",
                                "use the same decoded spelling",
                            ),
                        },
                    );
                }
            } else if self.spellings.len() < MAX_DEFINITIONS {
                self.spellings.insert(cell.clone(), (path.last, position));
                self.retain_cell(&cell, path, position);
            } else {
                self.limit(path, position);
            }
        }
        self.cell = Some(cell);
    }

    fn retain_cell(&mut self, cell: &CellName, path: Path<'_>, position: Position) {
        let at = self.site(position);
        if let Some(&index) = self.validator.cell_indices.get(cell) {
            if let Some(record) = self.validator.cells.get_mut(index)
                && record.additional.len() < SOURCES_MAX
            {
                record.additional.push((path.last.into(), at));
                return;
            }
            self.limit(path, position);
        } else if self.validator.cells.len() < self.validator.limit() {
            self.validator
                .cell_indices
                .insert(cell.clone(), self.validator.cells.len());
            self.validator.cells.push(ConfiguredCell {
                name: cell.clone(),
                spelling: path.last.into(),
                first: at,
                additional: Vec::new(),
            });
        } else {
            self.limit(path, position);
        }
    }

    fn entry(&mut self, table: &[String], entry: &Entry) {
        let path = Path {
            parent: table,
            last: entry.key(),
        };
        let position = entry.key_position();
        let layer = self.validator.layer;
        let Some(row) = catalogue::find_entry(self.validator.rows, layer, table, path.last) else {
            if (layer == Layer::Policy || self.validator.first.is_none())
                && catalogue::known_table(self.validator.rows, layer, table)
            {
                self.unknown_entry(path, position);
            }
            return;
        };
        if let Some(replacement) = row.replacement {
            if layer == Layer::Policy {
                self.ignored(path, position, IgnoredKind::Retired);
            } else {
                self.fail(
                    path,
                    Failure::at(
                        SchemaErrorKind::Retired { replacement },
                        position,
                        ("a live schema path", "use the replacement key"),
                    ),
                );
            }
            return;
        }
        let cell_scoped = row.table_and_key().0 == "cells.*";
        if cell_scoped && self.cell.is_none() {
            return;
        }
        if let ValueRule::Security(key) = row.rule
            && string(entry.value()).is_some()
        {
            if self.validator.rules.0.len() >= self.validator.limit() {
                self.limit(path, position);
                return;
            }
            let scope = self.cell.clone().map_or(Scope::All, Scope::Cell);
            let value = self.site(entry.value_position());
            self.validator.rules.0.push(Rule { key, scope, value });
        }
        if self.validator.first.is_none() {
            self.record(row, path, entry);
        }
    }

    fn unknown_entry(&mut self, path: Path<'_>, position: Position) {
        let layer = self.validator.layer;
        if catalogue::known_child_table(self.validator.rows, layer, path.parent, path.last) {
            self.fail(
                path,
                Failure::at(
                    SchemaErrorKind::ExpectedTable,
                    position,
                    ("a table at this path", "use a table header"),
                ),
            );
        } else if layer == Layer::Local {
            self.fail(
                path,
                Failure::at(
                    SchemaErrorKind::UnknownKey,
                    position,
                    (
                        "a known local key",
                        "check the key name or remove the assignment",
                    ),
                ),
            );
        } else {
            self.ignored(path, position, IgnoredKind::UnknownKey);
        }
    }

    fn record(&mut self, row: &Row, path: Path<'_>, entry: &Entry) {
        let origin = Origin {
            key: self.site(entry.key_position()),
            value: entry.value_position(),
        };
        if let ValueRule::Envelope { field, .. } = row.rule {
            // Each of the three fields can occur once in a parsed source.
            if self.validator.envelope.len() < 3 {
                self.validator.envelope.push(RawEnvelope {
                    field,
                    raw: entry.value().clone(),
                    origin,
                });
            } else {
                self.limit(path, entry.key_position());
            }
            return;
        }
        let identity = (self.cell.clone(), row.path);
        if let Some(first) = self.validator.assigned_local.get(&identity) {
            self.fail(
                path,
                Failure {
                    kind: SchemaErrorKind::DuplicateKey,
                    position: entry.key_position(),
                    related: Some(first.clone()),
                    guidance: (
                        "one local assignment for this key",
                        "remove the repeated assignment",
                    ),
                },
            );
            return;
        }
        match row.rule.check(entry.value(), origin.value) {
            Ok(value) => {
                if self.validator.settings.len() >= self.validator.limit() {
                    self.limit(path, entry.key_position());
                    return;
                }
                if self.validator.layer == Layer::Local {
                    self.validator
                        .assigned_local
                        .insert(identity, origin.key.clone());
                } else if let Some(bit) = catalogue::presence_bit(row.path) {
                    self.validator.presence |= bit;
                }
                self.validator.settings.push(Setting {
                    path: row.path,
                    cell: self.cell.clone(),
                    value,
                    origin,
                });
            }
            Err(error) => self.fail(
                path,
                Failure {
                    kind: error.kind,
                    position: error.position,
                    related: error.related.map(|at| self.site(at)),
                    guidance: row.rule.expectation(),
                },
            ),
        }
    }
}
