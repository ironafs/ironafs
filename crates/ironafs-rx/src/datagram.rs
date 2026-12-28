// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Outcomes shared by the direct owner and a guarded datagram transport.

/// Why a boot-clock check requires process cutoff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendCutoff {
    /// The mark has passed but the end has not.
    Mark,
    /// The absolute end has passed.
    End,
    /// The clock failed, regressed or became doubtful.
    Clock,
}

/// A local refusal before the socket was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendRefusal {
    /// The destination is outside the fixed endpoints.
    Destination,
    /// The clock does not permit an attempt.
    Cutoff(SendCutoff),
}

/// A refusal, or the result of exactly one socket attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckedSend<T> {
    /// Nothing was handed to the socket.
    Refused(SendRefusal),
    /// The socket was asked, even if it reported an interruption or error.
    Attempted {
        /// The socket result.
        result: T,
        /// A cutoff found by the sample immediately after the attempt.
        cutoff: Option<SendCutoff>,
    },
}
