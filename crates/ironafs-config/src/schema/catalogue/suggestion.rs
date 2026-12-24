// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded local spelling suggestions in catalogue order.

use alloc::string::String;
use alloc::vec::Vec;

use super::{Row, table_exact};
use crate::{MAX_KEY_BYTES, schema::Layer};

const DISTANCE_MAX: u16 = 2;
const SUGGESTIONS_MAX: usize = 3;

pub(in crate::schema) fn suggestions(
    rows: &[Row],
    parent: &[String],
    last: &str,
    table: bool,
) -> Vec<&'static str> {
    let mut closest = Vec::with_capacity(SUGGESTIONS_MAX);
    for same_table in [true, false] {
        for (order, row) in rows.iter().enumerate() {
            if row.replacement.is_some() || !row.allows(Layer::Local) {
                continue;
            }
            let (pattern, key) = row.table_and_key();
            let (candidate_parent, candidate, path) = if table {
                // No concrete spelling can be inferred for the cell slot.
                let name = pattern.split('.').next().unwrap_or_default();
                if name.is_empty()
                    || rows.iter().take(order).any(|earlier| {
                        earlier.replacement.is_none()
                            && earlier.allows(Layer::Local)
                            && earlier.table_and_key().0.split('.').next() == Some(name)
                    })
                {
                    continue;
                }
                ("", name, name)
            } else {
                (pattern, key, row.path)
            };
            if table_exact(candidate_parent, parent) != same_table {
                continue;
            }
            let Some(distance) = distance(last, candidate) else {
                continue;
            };
            if distance <= DISTANCE_MAX {
                let rank = (distance, order);
                let index = closest.partition_point(|(prior, _)| *prior <= rank);
                if index < SUGGESTIONS_MAX {
                    if closest.len() == SUGGESTIONS_MAX {
                        closest.pop();
                    }
                    let rendered = if same_table { candidate } else { path };
                    closest.insert(index, (rank, rendered));
                }
            }
        }
    }
    closest.into_iter().map(|(_, path)| path).collect()
}

fn distance(left: &str, right: &str) -> Option<u16> {
    if left.len() > MAX_KEY_BYTES || right.len() > MAX_KEY_BYTES {
        return None;
    }
    let mut row = [0_u16; MAX_KEY_BYTES + 1];
    for (column, cost) in row
        .iter_mut()
        .take(right.chars().count().checked_add(1)?)
        .enumerate()
    {
        *cost = u16::try_from(column).ok()?;
    }
    for (index, left_char) in left.chars().enumerate() {
        let mut costs = row.iter_mut();
        let first = costs.next()?;
        let mut diagonal = *first;
        let mut previous = u16::try_from(index).ok()?.checked_add(1)?;
        *first = previous;
        for (cost, right_char) in costs.zip(right.chars()) {
            let next = diagonal
                .checked_add(u16::from(left_char != right_char))?
                .min(previous.checked_add(1)?)
                .min(cost.checked_add(1)?);
            diagonal = *cost;
            *cost = next;
            previous = next;
        }
    }
    row.get(right.chars().count()).copied()
}
