// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Single-descriptor readability wait (ADR 0005, sheet 30): the result,
//! error types and classification logic, whatever made the call. This is
//! safe code over owned values, so the tests reach every branch on every
//! target without a socket.

use std::error::Error;
use std::fmt;
use std::io;

#[cfg(test)]
mod tests;

/// The outcome of one bounded readability wait on a descriptor.
///
/// Every outcome is a hint only: the caller still performs a non-blocking
/// receive and arbitrates time and cancellation on return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PollRead {
    /// The descriptor reported readable (`POLLIN` set in `revents`,
    /// whatever else was set).
    Readable,
    /// The requested timeout elapsed with no event reported.
    TimedOut,
    /// A signal interrupted the wait (`EINTR`); the wait is not retried
    /// internally.
    Interrupted,
}

/// Non-readable error flags reported in `revents` when `POLLIN` is clear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    /// The requested timeout was outside the allowed 1 to 10 ms range;
    /// refused before calling the operating system.
    InvalidTimeout(u8),
    /// The descriptor reported error flags without `POLLIN`.
    Socket(PollFlags),
    /// The operating system call failed with an errno other than `EINTR`.
    Failed(io::Error),
    /// The call returned a status or `revents` mask outside the expected
    /// contract for one descriptor.
    Unexpected {
        /// The return value of `poll`.
        status: i32,
        /// The `revents` field written by `poll`.
        revents: i16,
    },
}

impl fmt::Display for PollReadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeout(ms) => {
                write!(formatter, "poll timeout {ms} ms is outside 1..=10 ms")
            }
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
            Self::InvalidTimeout(_) | Self::Socket(_) | Self::Unexpected { .. } => None,
        }
    }
}

/// Classifies one single-descriptor `poll` result from its return status,
/// decoded `revents` bits and captured error (when `status < 0`).
///
/// # Errors
///
/// Returns [`PollReadError::Socket`] when `status == 1` with `POLLIN`
/// clear and any of `POLLERR`, `POLLHUP` or `POLLNVAL` set,
/// [`PollReadError::Failed`] for any errno other than `EINTR`, and
/// [`PollReadError::Unexpected`] for any other status or empty `revents`.
#[cfg_attr(
    all(not(target_os = "linux"), not(test)),
    expect(dead_code, reason = "used by the Linux site")
)]
pub(crate) fn classify(
    status: i32,
    revents: i16,
    readable: bool,
    flags: PollFlags,
    error: Option<io::Error>,
) -> Result<PollRead, PollReadError> {
    if status < 0 {
        let error = error.unwrap_or_else(|| io::Error::other("poll failed with no error"));
        if error.kind() == io::ErrorKind::Interrupted {
            return Ok(PollRead::Interrupted);
        }
        return Err(PollReadError::Failed(error));
    }
    if status == 0 {
        return Ok(PollRead::TimedOut);
    }
    if status == 1 {
        if readable {
            return Ok(PollRead::Readable);
        }
        if flags.err || flags.hup || flags.nval {
            return Err(PollReadError::Socket(flags));
        }
    }
    Err(PollReadError::Unexpected { status, revents })
}
