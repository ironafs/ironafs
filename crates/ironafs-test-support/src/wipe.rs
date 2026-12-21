// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Recording and read-back of wipe calls on live, synthetic test buffers.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::marker::PhantomData;
use std::rc::Rc;

#[cfg(test)]
mod tests;

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
    static FAILURE: Cell<Option<TraceError>> = const { Cell::new(None) };
}

/// A fault in the scope or callback protocol.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TraceError {
    /// A scope is already active on the thread.
    Nested,
    /// A callback ran without a scope.
    MissingSession,
    /// A callback disagreed with the active scope's mode.
    WrongMode,
    /// A callback exceeded the reserved event count.
    ExcessEvents,
    /// The eraser called back into the wiper or the scope ended during erasure.
    Reentrant,
    /// The session was already borrowed.
    Borrowed,
    /// The thread-local storage was unavailable.
    Unavailable,
}

/// A live slice's identity at entry to a wipe callback.
#[derive(PartialEq, Eq)]
pub struct Event {
    /// The slice's starting address, for identity comparison only.
    pub address: usize,
    /// The length of the slice in bytes.
    pub length: usize,
}

impl fmt::Debug for Event {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Event").finish_non_exhaustive()
    }
}

/// Ordered wipe events and the results of checking the addressed bytes.
#[derive(Debug)]
pub struct Report {
    /// Events in callback-entry order.
    pub events: Vec<Event>,
    /// Zero-based event ordinals with at least one byte still nonzero.
    pub nonzero: Vec<usize>,
}

struct Session {
    erase: Option<fn(&mut [u8])>,
    limit: usize,
    in_callback: bool,
    report: Report,
}

/// The current thread's wipe session.
///
/// Keep the scope alive until all owners under test have been dropped.
#[derive(Debug)]
#[must_use]
pub struct Scope {
    _thread: PhantomData<Rc<()>>,
}

impl Scope {
    /// Starts a recording session with space for the expected callbacks.
    ///
    /// # Errors
    /// Returns a protocol fault if the thread cannot start a new session.
    pub fn recording(capacity: usize) -> Result<Self, TraceError> {
        Self::start(capacity, None)
    }

    /// Starts a checking session with a synchronous, non-panicking eraser.
    ///
    /// # Errors
    /// Returns a protocol fault if the thread cannot start a new session.
    pub fn checking(capacity: usize, erase: fn(&mut [u8])) -> Result<Self, TraceError> {
        Self::start(capacity, Some(erase))
    }

    fn start(capacity: usize, erase: Option<fn(&mut [u8])>) -> Result<Self, TraceError> {
        with_slot(|slot| {
            if slot.is_some() {
                return Err(TraceError::Nested);
            }
            if let Some(error) = FAILURE
                .try_with(Cell::take)
                .map_err(|_| TraceError::Unavailable)?
            {
                return Err(error);
            }
            *slot = Some(Session {
                erase,
                limit: capacity,
                in_callback: false,
                report: Report {
                    events: Vec::with_capacity(capacity),
                    nonzero: Vec::with_capacity(capacity),
                },
            });
            Ok(Self {
                _thread: PhantomData,
            })
        })
    }

    /// Returns the number of logged callback entries for a checkpoint.
    ///
    /// # Errors
    /// Returns a protocol fault if the session cannot be read.
    pub fn count(&self) -> Result<usize, TraceError> {
        with_session(|session| Ok(session.report.events.len()))
    }

    /// Ends the session after the tested owners have dropped.
    ///
    /// # Errors
    /// Returns the first latched protocol fault, or a session access error.
    pub fn report(self) -> Result<Report, TraceError> {
        let result = with_slot(|slot| {
            if let Some(error) = FAILURE
                .try_with(Cell::get)
                .map_err(|_| TraceError::Unavailable)?
            {
                return Err(error);
            }
            let session = slot.take().ok_or(TraceError::MissingSession)?;
            if session.in_callback {
                return Err(TraceError::Reentrant);
            }
            Ok(session.report)
        });
        drop(self);
        result
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        match with_slot(|slot| {
            *slot = None;
            Ok(())
        }) {
            Ok(()) => {
                let _ = FAILURE.try_with(|latch| latch.set(None));
            }
            Err(error) => latch(error),
        }
    }
}

fn with_slot<T>(
    run: impl FnOnce(&mut Option<Session>) -> Result<T, TraceError>,
) -> Result<T, TraceError> {
    SESSION
        .try_with(|slot| {
            let mut slot = slot.try_borrow_mut().map_err(|_| TraceError::Borrowed)?;
            run(&mut slot)
        })
        .map_err(|_| TraceError::Unavailable)?
}

fn with_session<T>(
    run: impl FnOnce(&mut Session) -> Result<T, TraceError>,
) -> Result<T, TraceError> {
    with_slot(|slot| run(slot.as_mut().ok_or(TraceError::MissingSession)?))
}

fn latch(error: TraceError) {
    let _ = FAILURE.try_with(|fault| {
        if fault.get().is_none() {
            fault.set(Some(error));
        }
    });
}

/// Records the slice and zeroes it under a recording scope.
pub fn record(bytes: &mut [u8]) {
    wipe(bytes, false);
}

/// Records the slice, runs the checking scope's eraser and reads it back.
pub fn check(bytes: &mut [u8]) {
    wipe(bytes, true);
}

fn zero(bytes: &mut [u8]) {
    bytes.fill(0);
}

fn wipe(bytes: &mut [u8], checking: bool) {
    let started = with_session(|session| {
        if session.in_callback {
            return Err(TraceError::Reentrant);
        }
        let erase = match (checking, session.erase) {
            (true, Some(erase)) => erase,
            (false, None) => zero,
            _ => return Err(TraceError::WrongMode),
        };
        let ordinal = session.report.events.len();
        if ordinal == session.limit {
            return Err(TraceError::ExcessEvents);
        }
        session.report.events.push(Event {
            address: bytes.as_ptr().addr(),
            length: bytes.len(),
        });
        session.in_callback = true;
        Ok((ordinal, erase))
    });
    let (ordinal, erase) = match started {
        Ok(started) => started,
        Err(error) => {
            latch(error);
            return;
        }
    };

    erase(bytes);
    let nonzero = checking && bytes.iter().fold(0, |value, &byte| value | byte) != 0;
    if let Err(error) = with_session(|session| {
        if nonzero {
            session.report.nonzero.push(ordinal);
        }
        session.in_callback = false;
        Ok(())
    }) {
        latch(error);
    }
}
