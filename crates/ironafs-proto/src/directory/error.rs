// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Directory errors and positions (directory-format.md, section 7).

use core::fmt;

/// The position of a directory check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirLocation {
    /// The page whose header failed a check.
    Page(usize),
    /// The octet offset of a bucket head or chain link.
    Offset(usize),
    /// The first record of the entry being checked.
    Record(usize),
}

/// The directory check that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirErrorKind {
    /// The object length is outside the admitted range or not page aligned.
    BadLength,
    /// Page zero marks the legacy format.
    LegacyFormat,
    /// Page zero's count does not agree with the length.
    PageCountMismatch,
    /// A page has a bad tag.
    BadTag,
    /// A link points outside the object.
    IndexOutOfRange,
    /// A link points into a header.
    IndexIntoHeader,
    /// A record was reached twice.
    RecordReused,
    /// No terminator lies within the admitted name range.
    NameUnterminated,
    /// Two entries occupy the same record.
    SpanOverlap,
    /// A name is empty.
    NameEmpty,
    /// A lookup name contains a zero.
    NameHasZero,
    /// A name contains a slash.
    NameHasSlash,
    /// A name's bucket is ambiguous or does not match its chain.
    WrongBucket,
    /// Two entries have the same name.
    DuplicateName,
    /// The dot entry does not name the directory.
    DotWrong,
    /// An entry names the directory outside the dot exceptions.
    SelfEntry,
    /// A reservation would exceed the decode budget.
    BudgetExceeded,
    /// The allocator refused a reservation.
    AllocationFailed,
}

/// A failed check and its position, if it has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirError {
    /// The check that failed.
    pub kind: DirErrorKind,
    /// Where the check failed.
    pub location: Option<DirLocation>,
}

impl DirError {
    pub(super) const fn new(kind: DirErrorKind, location: Option<DirLocation>) -> Self {
        Self { kind, location }
    }
}

impl fmt::Display for DirError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self.kind {
            DirErrorKind::BadLength => "bad directory length",
            DirErrorKind::LegacyFormat => "legacy directory format",
            DirErrorKind::PageCountMismatch => "directory page count mismatch",
            DirErrorKind::BadTag => "bad directory page tag",
            DirErrorKind::IndexOutOfRange => "directory index out of range",
            DirErrorKind::IndexIntoHeader => "directory index into header",
            DirErrorKind::RecordReused => "directory record reused",
            DirErrorKind::NameUnterminated => "unterminated directory name",
            DirErrorKind::SpanOverlap => "overlapping directory entries",
            DirErrorKind::NameEmpty => "empty directory name",
            DirErrorKind::NameHasZero => "directory name contains zero",
            DirErrorKind::NameHasSlash => "directory name contains slash",
            DirErrorKind::WrongBucket => "wrong directory bucket",
            DirErrorKind::DuplicateName => "duplicate directory name",
            DirErrorKind::DotWrong => "wrong directory dot target",
            DirErrorKind::SelfEntry => "self-naming directory entry",
            DirErrorKind::BudgetExceeded => "directory decode budget exceeded",
            DirErrorKind::AllocationFailed => "directory allocation failed",
        };
        formatter.write_str(message)?;
        match self.location {
            Some(DirLocation::Page(page)) => write!(formatter, " at page {page}"),
            Some(DirLocation::Offset(offset)) => write!(formatter, " at offset {offset}"),
            Some(DirLocation::Record(record)) => write!(formatter, " at record {record}"),
            None => Ok(()),
        }
    }
}

impl core::error::Error for DirError {}
