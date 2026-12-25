// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Why a handle's dirty data is committed (ADR 0004, C9).
//!
//! A write reaches the server through one operation, commit, and each
//! layer maps its own events to one of these reasons (C9, point 2). A
//! commit reports success only when the server has accepted the store
//! (C9, point 5); release never fails (C9, point 4). On a live handle
//! without a login, an empty commit succeeds locally if the other checks
//! pass (ADR 0013, decision 2).

/// The reason a commit carries (C9, point 1; the contract specification,
/// 5.7, point 6). Which of its events a layer maps to which reason is in L6,
/// L12 and L19.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommitReason {
    /// A flush that is neither a close nor an fsync.
    Flush,
    /// The application asked for the file's data to be durable.
    Fsync,
    /// A close, or a release that finds data no commit stored (L6, points 1
    /// and 5).
    Close,
    /// A bounded interval for dirty data passed.
    Interval,
    /// The file was opened for synchronous writes, so each write commits.
    WriteThrough,
    /// A volume synchronisation.
    Sync,
}
