// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Message-wide aggregate cap counters (`docs/specs/xdr.md`, 5.2, point 11).
//!
//! Each decode and each encode keeps a fixed-size table of running totals
//! with no heap allocation, so nested lists and items share one checked
//! counter per [`AggregateCap`] across the whole message.

use core::cell::Cell;

use crate::limits::AGGREGATE_CAPS_MAX;
use crate::{AggregateCap, Error, ErrorKind};

#[cfg(test)]
mod tests;

/// One active message-wide aggregate cap and its running total.
#[derive(Clone, Copy)]
struct Slot {
    cap: AggregateCap,
    total: u64,
}

/// Fixed-capacity running totals for one message's aggregate caps.
pub(crate) struct AggregateCounters {
    slots: [Cell<Option<Slot>>; AGGREGATE_CAPS_MAX],
}

impl AggregateCounters {
    /// Creates an empty counter table for a fresh message.
    pub(crate) const fn new() -> Self {
        Self {
            slots: [const { Cell::new(None) }; AGGREGATE_CAPS_MAX],
        }
    }

    /// Checks whether adding `amount` to `cap` stays within its limit,
    /// without mutating the running total.
    ///
    /// # Errors
    ///
    /// `CapExceeded` naming `cap` if adding `amount` overflows or exceeds
    /// `cap.limit`; `MessageTooLarge` if the table is full or `cap.name`
    /// was already recorded with a different limit.
    pub(crate) fn check(&self, cap: &AggregateCap, amount: u64) -> Result<(), Error> {
        self.plan(cap, amount).map(|_| ())
    }

    /// Checks and adds `amount` to `cap`'s running total.
    ///
    /// # Errors
    ///
    /// As [`AggregateCounters::check`].
    pub(crate) fn charge(&self, cap: &AggregateCap, amount: u64) -> Result<(), Error> {
        let (cell, updated) = self.plan(cap, amount)?;
        cell.set(Some(updated));
        Ok(())
    }

    /// Locates the slot for `cap` and computes its next total in checked
    /// arithmetic without mutating the table.
    fn plan(&self, cap: &AggregateCap, amount: u64) -> Result<(&Cell<Option<Slot>>, Slot), Error> {
        let mut free: Option<&Cell<Option<Slot>>> = None;
        for cell in &self.slots {
            match cell.get() {
                Some(slot) if slot.cap.name == cap.name => {
                    if slot.cap.limit != cap.limit {
                        return Err(Error::new(ErrorKind::MessageTooLarge));
                    }
                    let total = slot
                        .total
                        .checked_add(amount)
                        .filter(|total| *total <= slot.cap.limit)
                        .ok_or_else(|| Error::aggregate_cap_exceeded(cap))?;
                    return Ok((
                        cell,
                        Slot {
                            cap: slot.cap,
                            total,
                        },
                    ));
                }
                Some(_) => {}
                None if free.is_none() => free = Some(cell),
                None => {}
            }
        }
        let cell = free.ok_or_else(|| Error::new(ErrorKind::MessageTooLarge))?;
        if amount > cap.limit {
            return Err(Error::aggregate_cap_exceeded(cap));
        }
        Ok((
            cell,
            Slot {
                cap: *cap,
                total: amount,
            },
        ))
    }
}
