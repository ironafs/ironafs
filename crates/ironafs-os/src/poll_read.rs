// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Single-descriptor readability wait (ADR 0005, sheet 30; ADR 0017): the
//! result, error types and owned-value validator, whatever made the call.
//! This is safe code over owned values, so the tests and fuzz target
//! `ironafs-os_poll_read` reach every branch on every target without a
//! socket.

use std::error::Error;
use std::fmt;
use std::io;

#[cfg(test)]
pub(crate) mod tests;

/// `POLLIN` on Linux (`<poll.h>`, proved per target by `check-abi`).
#[cfg_attr(
    all(not(target_os = "linux"), not(test)),
    expect(dead_code, reason = "used by the Linux site")
)]
pub(crate) const POLLIN: i16 = 0x0001;

/// `POLLERR` on Linux (`<poll.h>`, proved per target by `check-abi`).
#[cfg_attr(
    all(not(target_os = "linux"), not(test)),
    expect(dead_code, reason = "used by the Linux site")
)]
pub(crate) const POLLERR: i16 = 0x0008;

/// `POLLHUP` on Linux (`<poll.h>`, proved per target by `check-abi`).
#[cfg_attr(
    all(not(target_os = "linux"), not(test)),
    expect(dead_code, reason = "used by the Linux site")
)]
pub(crate) const POLLHUP: i16 = 0x0010;

/// `POLLNVAL` on Linux (`<poll.h>`, proved per target by `check-abi`).
#[cfg_attr(
    all(not(target_os = "linux"), not(test)),
    expect(dead_code, reason = "used by the Linux site")
)]
pub(crate) const POLLNVAL: i16 = 0x0020;

/// The outcome of one bounded readability wait on a descriptor.
///
/// Every outcome is a hint only: the caller still performs a non-blocking
/// receive and arbitrates time and cancellation on return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PollRead {
    /// Status was `1` and the descriptor reported readable (`POLLIN` set
    /// in `revents`, whatever else was set).
    Readable,
    /// Status was `0` and `revents` was zero: the requested timeout
    /// elapsed with no event reported.
    TimedOut,
    /// Status was `-1` with `EINTR`: a signal interrupted the wait; the
    /// wait is not retried internally.
    Interrupted,
}

/// Error flags reported for a descriptor in `revents`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PollFlags {
    /// `POLLERR` was set.
    pub err: bool,
    /// `POLLHUP` was set.
    pub hup: bool,
    /// `POLLNVAL` was set.
    pub nval: bool,
}

/// Why a readability wait did not complete normally.
#[derive(Debug)]
pub enum PollReadError {
    /// Status was `1` and `revents` carried `POLLERR`, `POLLHUP` or
    /// `POLLNVAL` without `POLLIN`.
    Socket(PollFlags),
    /// Status was `-1` with an errno other than `EINTR`.
    Failed(io::Error),
    /// Any other `(status, revents)` pair outside the expected contract
    /// for one descriptor.
    Unexpected {
        /// The return value of `poll`.
        status: i32,
        /// The `revents` field written by `poll`.
        revents: i16,
    },
}

impl PollFlags {
    /// Decodes the three Linux poll error bits independently.
    pub(crate) fn from_revents(revents: i16) -> Self {
        Self {
            err: (revents & POLLERR) != 0,
            hup: (revents & POLLHUP) != 0,
            nval: (revents & POLLNVAL) != 0,
        }
    }
}

impl fmt::Display for PollReadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Socket(flags) => write!(
                formatter,
                "poll reported descriptor error without POLLIN (err={}, hup={}, nval={})",
                flags.err, flags.hup, flags.nval
            ),
            Self::Failed(error) => write!(formatter, "poll failed: {error}"),
            Self::Unexpected { status, revents } => write!(
                formatter,
                "poll returned unexpected status {status} with revents {revents:#x}"
            ),
        }
    }
}

impl Error for PollReadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Failed(error) => Some(error),
            Self::Socket(_) | Self::Unexpected { .. } => None,
        }
    }
}

/// Classifies the errno captured immediately on the calling thread when
/// `poll(2)` returns `-1`: `EINTR` maps to [`PollRead::Interrupted`], and
/// every other errno maps to [`PollReadError::Failed`].
///
/// # Errors
///
/// Returns [`PollReadError::Failed`] for any error whose kind is not
/// [`io::ErrorKind::Interrupted`].
#[cfg_attr(
    all(not(target_os = "linux"), not(test)),
    expect(dead_code, reason = "used by the Linux site")
)]
pub(crate) fn classify_error(error: io::Error) -> Result<PollRead, PollReadError> {
    if error.kind() == io::ErrorKind::Interrupted {
        return Ok(PollRead::Interrupted);
    }
    Err(PollReadError::Failed(error))
}

/// Validates every non-`-1` `(status, revents)` pair written by
/// single-descriptor `poll(2)` (ADR 0005, sheet 30; ADR 0017).
///
/// Exact outcome table:
/// - `0` with `revents == 0` -> [`PollRead::TimedOut`];
/// - `1` with `POLLIN` -> [`PollRead::Readable`], whatever else is set;
/// - `1` with `POLLIN` clear and `POLLERR`/`POLLHUP`/`POLLNVAL` set ->
///   [`PollReadError::Socket`];
/// - every other `(status, revents)` pair -> [`PollReadError::Unexpected`].
///
/// # Errors
///
/// Returns [`PollReadError::Socket`] or [`PollReadError::Unexpected`] per
/// the table above.
#[cfg_attr(
    all(not(target_os = "linux"), not(test)),
    expect(dead_code, reason = "used by the Linux site")
)]
pub(crate) fn checked(status: i32, revents: i16) -> Result<PollRead, PollReadError> {
    if status == 0 && revents == 0 {
        return Ok(PollRead::TimedOut);
    }
    if status == 1 {
        if (revents & POLLIN) != 0 {
            return Ok(PollRead::Readable);
        }
        let flags = PollFlags::from_revents(revents);
        if flags.err || flags.hup || flags.nval {
            return Err(PollReadError::Socket(flags));
        }
    }
    Err(PollReadError::Unexpected { status, revents })
}
