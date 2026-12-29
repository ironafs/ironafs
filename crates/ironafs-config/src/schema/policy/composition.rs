// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Single assignment and canonical cell identity across policy sources.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::collections::btree_map::Entry;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::envelope::EnvelopeAssignments;
use super::{
    ConfiguredCell, PolicyValues, RefusalRules, SchemaError, SchemaErrorKind, Setting, Site,
};
use super::{LocatedSite, positioned};

pub(super) struct Composition {
    pub(super) settings: Vec<Setting>,
    pub(super) cells: Vec<ConfiguredCell>,
    pub(super) rules: RefusalRules,
    pub(super) envelope: EnvelopeAssignments,
    pub(super) presence: u32,
    pub(super) first_managed: Option<LocatedSite>,
}

impl Composition {
    pub(super) fn new(files: Vec<PolicyValues>) -> Result<Self, Box<SchemaError>> {
        let mut composition = Self {
            settings: Vec::new(),
            cells: Vec::new(),
            rules: RefusalRules(Vec::new()),
            envelope: EnvelopeAssignments::default(),
            presence: 0,
            first_managed: None,
        };
        let mut assigned = BTreeMap::new();
        let mut cell_indices = BTreeMap::new();
        // Both the file count and definitions per file are already bounded.
        for (file, values) in files.into_iter().enumerate() {
            let mut conflict = None;
            composition.note_managed(file, &values);
            for setting in values.settings {
                match assigned.entry((setting.cell.clone(), setting.path())) {
                    Entry::Vacant(entry) => {
                        entry.insert(setting.origin.key.clone());
                        composition.settings.push(setting);
                    }
                    Entry::Occupied(entry) => {
                        let path = setting
                            .path()
                            .split('.')
                            .map(|part| {
                                if part == "*"
                                    && let Some(cell) = &setting.cell
                                {
                                    String::from(cell.as_str())
                                } else {
                                    String::from(part)
                                }
                            })
                            .collect();
                        earlier(
                            &mut conflict,
                            duplicate(setting.origin.key, entry.get().clone(), path),
                        );
                    }
                }
            }
            for cell in values.cells {
                match cell_indices.entry(cell.name.clone()) {
                    Entry::Vacant(entry) => {
                        entry.insert(composition.cells.len());
                        composition.cells.push(cell);
                    }
                    Entry::Occupied(entry) => {
                        if let Some(first) = composition.cells.get_mut(*entry.get()) {
                            compose_cell(first, cell, &mut conflict);
                        }
                    }
                }
            }
            for raw in values.envelope {
                if let Some(error) = composition.envelope.insert(file, raw) {
                    earlier(&mut conflict, error);
                }
            }
            if let Some(error) = conflict {
                return Err(error);
            }
            composition.presence |= values.presence;
            composition.rules.0.extend(values.rules.0);
        }
        Ok(composition)
    }

    fn note_managed(&mut self, file: usize, values: &PolicyValues) {
        if self.first_managed.is_some() {
            return;
        }
        let settings = values.settings.first().map(|setting| &setting.origin.key);
        let cells = values.cells.first().map(|cell| &cell.first);
        self.first_managed = settings
            .into_iter()
            .chain(cells)
            .min_by_key(|site| site.position)
            .map(|site| LocatedSite {
                file,
                site: site.clone(),
            });
    }
}

fn compose_cell(
    first: &mut ConfiguredCell,
    cell: ConfiguredCell,
    conflict: &mut Option<Box<SchemaError>>,
) {
    if first.spelling == cell.spelling {
        // A source contributes at most one site per canonical cell.
        first.additional.push((cell.spelling, cell.first));
    } else {
        earlier(
            conflict,
            positioned(
                cell.first,
                SchemaErrorKind::CellAlias,
                Some(first.first.clone()),
                Some(vec!["cells".into(), cell.spelling]),
                (
                    "one spelling per configured cell in policy",
                    "use the same decoded spelling",
                ),
            ),
        );
    }
}

fn earlier(first: &mut Option<Box<SchemaError>>, candidate: Box<SchemaError>) {
    if first
        .as_ref()
        .is_none_or(|previous| candidate.position() < previous.position())
    {
        *first = Some(candidate);
    }
}

pub(super) fn duplicate(later: Site, earlier: Site, path: Vec<String>) -> Box<SchemaError> {
    positioned(
        later,
        SchemaErrorKind::DuplicateKey,
        Some(earlier),
        Some(path),
        (
            "one policy assignment for this key",
            "remove the repeated assignment",
        ),
    )
}
