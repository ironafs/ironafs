// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Expected wipe places and lifetime checks for public paths.

use std::ops::Range;

use ironafs_test_support::wipe::Report;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Place {
    Q,
    K,
    B,
    I,
    O,
    Ih,
    Ib,
    In,
    Oh,
    Ob,
    On,
}

pub(super) const CORE: [(Place, usize); 9] = [
    (Place::B, 64),
    (Place::I, 64),
    (Place::O, 64),
    (Place::Ih, 32),
    (Place::Ib, 64),
    (Place::In, 8),
    (Place::Oh, 32),
    (Place::Ob, 64),
    (Place::On, 8),
];

pub(super) struct Expected {
    pub(super) place: Place,
    pub(super) length: usize,
    pub(super) address: Option<usize>,
    pub(super) live: Range<usize>,
}

pub(super) struct Checkpoint {
    pub(super) at: &'static str,
    pub(super) due: usize,
    pub(super) observed: usize,
}

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Fault {
    Checkpoint(&'static str, usize, usize),
    Count(usize, usize),
    Length(usize, Place),
    Address(usize, Place),
    Overflow(usize, Place),
    Overlap(Vec<(usize, Place, usize, Place)>),
    Nonzero(usize),
}

pub(super) fn compare(
    expected: &[Expected],
    checkpoints: &[Checkpoint],
    report: &Report,
) -> Result<(), Fault> {
    for point in checkpoints {
        if point.due != point.observed {
            return Err(Fault::Checkpoint(point.at, point.due, point.observed));
        }
    }
    if expected.len() != report.events.len() {
        return Err(Fault::Count(expected.len(), report.events.len()));
    }
    let mut earlier: Vec<(&Expected, Range<usize>)> = Vec::with_capacity(expected.len());
    let mut overlaps_found = Vec::new();
    for (at, (want, got)) in expected.iter().zip(&report.events).enumerate() {
        if want.length != got.length {
            return Err(Fault::Length(at, want.place));
        }
        if want.address.is_some_and(|address| address != got.address) {
            return Err(Fault::Address(at, want.place));
        }
        let end = got
            .address
            .checked_add(got.length)
            .ok_or(Fault::Overflow(at, want.place))?;
        let range = got.address..end;
        if !range.is_empty() {
            for (index, (prior, address)) in earlier.iter().enumerate() {
                if !address.is_empty()
                    && overlaps(&want.live, &prior.live)
                    && overlaps(&range, address)
                {
                    overlaps_found.push((index, prior.place, at, want.place));
                }
            }
        }
        earlier.push((want, range));
    }
    if !overlaps_found.is_empty() {
        return Err(Fault::Overlap(overlaps_found));
    }
    if let Some(&ordinal) = report.nonzero.first() {
        return Err(Fault::Nonzero(ordinal));
    }
    Ok(())
}

fn overlaps(a: &Range<usize>, b: &Range<usize>) -> bool {
    a.start < b.end && b.start < a.end
}

#[cfg(test)]
mod tests;
