// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Protocol failures with static diagnostic fields and separate abort evidence.

use core::fmt;

/// The supported procedure associated with a failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Procedure {
    /// Volume lookup by name.
    GetEntryByName,
    /// Server address lookup by UUID.
    GetAddrs,
    /// File status.
    FetchStatus,
    /// Inline bulk file status.
    InlineBulkStatus,
    /// File data.
    FetchData64,
}

impl Procedure {
    /// The protocol name used for diagnostics.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::GetEntryByName => "vl.get_entry_by_name",
            Self::GetAddrs => "vl.get_addrs",
            Self::FetchStatus => "fs.fetch_status",
            Self::InlineBulkStatus => "fs.inline_bulk_status",
            Self::FetchData64 => "fs.fetch_data64",
        }
    }
}

/// The closed set of protocol failures for these procedures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// A reply violates its wire layout or field rules.
    ReplyInvalid,
    /// A bulk list count disagrees with its request.
    BulkCountMismatch,
    /// A status names an unknown object kind.
    UnknownFileType,
    /// A data count disagrees with the request plan or reply status.
    FetchLengthMismatch,
    /// The object kind, length or version changed during a read.
    FetchObjectMismatch,
    /// The directory length is outside the directory format's bounds.
    BadLength,
    /// The declared link target is too long.
    SymlinkTooLong,
    /// The requested range is outside the supported fetch profile.
    RangeNotSupported,
    /// The volume name cannot be sent.
    NameInvalid,
    /// The returned volume name differs from the expected base name.
    VlEntryMismatch,
    /// The caller supplied an invalid request.
    RequestInvalid,
    /// The volume lookup found no usable site for the chosen version.
    Offline,
    /// The live call settled with an unclassified abort.
    Aborted,
}

impl ErrorKind {
    const fn message(self) -> &'static str {
        match self {
            Self::ReplyInvalid => "invalid reply",
            Self::BulkCountMismatch => "bulk count mismatch",
            Self::UnknownFileType => "unknown file type",
            Self::FetchLengthMismatch => "fetch length mismatch",
            Self::FetchObjectMismatch => "fetch object mismatch",
            Self::BadLength => "bad directory length",
            Self::SymlinkTooLong => "symbolic link too long",
            Self::RangeNotSupported => "range not supported",
            Self::NameInvalid => "invalid volume name",
            Self::VlEntryMismatch => "volume entry mismatch",
            Self::RequestInvalid => "invalid request",
            Self::Offline => "volume offline",
            Self::Aborted => "call aborted",
        }
    }
}

/// A protocol failure. Diagnostic text is chosen by the implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Error {
    /// The failure category.
    pub kind: ErrorKind,
    /// The procedure that failed.
    pub procedure: Procedure,
    /// The static field or cap name.
    pub field: &'static str,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} ({}, {})",
            self.kind.message(),
            self.procedure.name(),
            self.field
        )
    }
}

impl core::error::Error for Error {}

/// Out-of-band evidence from an abort already matched to a live call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aborted {
    procedure: Procedure,
    code: u32,
}

impl Aborted {
    /// Carries the transport's matched abort with its raw code bits.
    #[must_use]
    pub const fn matched(procedure: Procedure, code: u32) -> Self {
        Self { procedure, code }
    }

    /// Returns the procedure's generic failure.
    #[must_use]
    pub const fn failure(self) -> Error {
        Error {
            kind: ErrorKind::Aborted,
            procedure: self.procedure,
            field: "outcome",
        }
    }

    /// Returns the raw abort bits for the diagnostic side channel.
    #[must_use]
    pub const fn code(self) -> u32 {
        self.code
    }
}

#[cfg(test)]
mod tests;
