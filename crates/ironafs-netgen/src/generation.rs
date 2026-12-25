// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The network generation's counter: one publisher, any number of readers
//! (docs/specs/network-generation.md, 5.2 and 5.3).
//!
//! The value `u64::MAX` marks the generation unavailable before the first
//! snapshot completes, from a loss until a fresh snapshot completes, and
//! after the source stops. The publisher tells every consumer before it
//! stores a generation (release), so a reader (acquire) never sees a
//! generation whose consumers have not been told of it.

use alloc::sync::Arc;
use core::fmt;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::consumer::{Cause, Consumers, Move};

#[cfg(test)]
mod tests;

/// The published value that means no generation is current.
const UNAVAILABLE: u64 = u64::MAX;

/// One network generation. Later generations compare greater.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NetworkGeneration(u64);

impl NetworkGeneration {
    /// The counter's value, from 1.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// No generation is current.
///
/// The source is waiting for its first snapshot to complete, is waiting
/// for a fresh snapshot to complete after a loss, or has stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unavailable;

impl fmt::Display for Unavailable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the network generation is unavailable")
    }
}

impl core::error::Error for Unavailable {}

/// Reads the current generation. Cheap to clone; any thread.
#[derive(Clone, Debug)]
pub struct Reader {
    cell: Arc<AtomicU64>,
}

impl Reader {
    /// The current generation.
    ///
    /// # Errors
    ///
    /// [`Unavailable`] before the first snapshot completes, from a loss
    /// until a fresh snapshot completes, and after the source stops.
    pub fn current(&self) -> Result<NetworkGeneration, Unavailable> {
        match self.cell.load(Ordering::Acquire) {
            UNAVAILABLE => Err(Unavailable),
            value => Ok(NetworkGeneration(value)),
        }
    }
}

/// The source stopped: the counter is exhausted or the source was told to
/// stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stopped;

impl fmt::Display for Stopped {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the network generation's source has stopped")
    }
}

impl core::error::Error for Stopped {}

/// A request that the source stop, for the driver alone: it makes one when
/// a hook, running under its lock, drops its handle. The publisher honours it once the
/// move being told has reached every consumer, before publishing it.
/// Cheap to clone; any thread.
#[derive(Clone, Debug)]
pub struct StopRequest {
    asked: Arc<AtomicBool>,
}

impl StopRequest {
    /// Asks the source to stop.
    pub fn ask(&self) {
        self.asked.store(true, Ordering::Release);
    }

    /// Whether the stop was asked for.
    #[must_use]
    pub fn is_asked(&self) -> bool {
        self.asked.load(Ordering::Acquire)
    }
}

/// The one writer of the counter. Dropping it stops the source.
#[derive(Debug)]
pub(crate) struct Publisher {
    cell: Arc<AtomicU64>,
    /// The last generation published, 0 before the first.
    value: u64,
    consumers: Consumers,
    /// While set, moves are told but not published: the source is
    /// recovering and nothing is readable.
    withheld: bool,
    stopped: bool,
    stop_request: StopRequest,
    /// Every generation stored for the readers, in order.
    #[cfg(test)]
    pub(crate) stored: alloc::vec::Vec<u64>,
}

impl Publisher {
    /// A publisher with nothing published yet, and its reader. `make`
    /// builds the consumers' hooks, and may give each a reader of its own.
    pub(crate) fn new(make: impl FnOnce(&Reader) -> Consumers) -> (Self, Reader) {
        let cell = Arc::new(AtomicU64::new(UNAVAILABLE));
        let reader = Reader {
            cell: Arc::clone(&cell),
        };
        let consumers = make(&reader);
        let publisher = Self {
            cell,
            value: 0,
            consumers,
            withheld: false,
            stopped: false,
            stop_request: StopRequest {
                asked: Arc::new(AtomicBool::new(false)),
            },
            #[cfg(test)]
            stored: alloc::vec::Vec::new(),
        };
        (publisher, reader)
    }

    /// Moves the generation by one: every consumer is told, then the new
    /// value is published.
    ///
    /// # Errors
    ///
    /// [`Stopped`] if the source has stopped, if the next value would be
    /// the unavailable marker, or if a stop was asked for (before or
    /// during the hooks), which stops it unpublished.
    pub(crate) fn advance(&mut self, cause: Cause) -> Result<NetworkGeneration, Stopped> {
        if self.stopped {
            return Err(Stopped);
        }
        if self.stop_request.is_asked() {
            self.stop();
            return Err(Stopped);
        }
        let next = match self.value.checked_add(1) {
            Some(next) if next != UNAVAILABLE => next,
            _ => {
                self.stop();
                return Err(Stopped);
            }
        };
        let generation = NetworkGeneration(next);
        // A hook that unwinds halts the source: nothing stays readable, and
        // no hook is called again, not even by the drop.
        let telling = HaltOnUnwind {
            cell: &self.cell,
            stopped: &mut self.stopped,
        };
        self.consumers.tell(Move::To(generation, cause));
        telling.disarm();
        if self.stop_request.is_asked() {
            self.stop();
            return Err(Stopped);
        }
        self.value = next;
        if !self.withheld {
            #[cfg(test)]
            self.stored.push(next);
            self.cell.store(next, Ordering::Release);
        }
        Ok(generation)
    }

    /// The request a hook makes to stop the source.
    pub(crate) fn stop_request(&self) -> &StopRequest {
        &self.stop_request
    }

    /// Makes reads fail from now until [`Publisher::release`]: moves are
    /// still told to every consumer, but not published.
    pub(crate) fn withhold(&mut self) {
        self.withheld = true;
        self.cell.store(UNAVAILABLE, Ordering::Release);
    }

    /// Ends [`Publisher::withhold`] with a move, which is published.
    ///
    /// # Errors
    ///
    /// As [`Publisher::advance`].
    pub(crate) fn release(&mut self, cause: Cause) -> Result<NetworkGeneration, Stopped> {
        self.withheld = false;
        self.advance(cause)
    }

    /// Whether the source has stopped, a hook's unwinding included.
    pub(crate) const fn is_stopped(&self) -> bool {
        self.stopped
    }

    /// Stops the source without telling any consumer: for a thread
    /// unwinding from a hook, where calling the hooks again could panic
    /// twice. Reads fail from now on.
    pub(crate) fn halt(&mut self) {
        self.stopped = true;
        self.cell.store(UNAVAILABLE, Ordering::Release);
    }

    /// Stops the source: every consumer is told once, and reads fail from
    /// now on.
    pub(crate) fn stop(&mut self) {
        if self.stopped {
            return;
        }
        self.halt();
        self.consumers.tell(Move::Stopped);
    }
}

/// Halts the source when dropped armed: while hooks are told of a move,
/// only a hook's unwinding drops it so.
struct HaltOnUnwind<'a> {
    cell: &'a AtomicU64,
    stopped: &'a mut bool,
}

impl HaltOnUnwind<'_> {
    /// The hooks returned.
    fn disarm(self) {
        core::mem::forget(self);
    }
}

impl Drop for HaltOnUnwind<'_> {
    fn drop(&mut self) {
        *self.stopped = true;
        self.cell.store(UNAVAILABLE, Ordering::Release);
    }
}

impl Drop for Publisher {
    fn drop(&mut self) {
        self.stop();
    }
}
