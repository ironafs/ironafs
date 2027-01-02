// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read failure mapping at the mount's VFS boundary.

use ironafs_proto::ErrorKind;
use ironafs_rx::{NoReplyCause, NotSentCause};
use ironafs_vfs::{Reply, VfsError};

use crate::{ListingError, PublishError};

pub(super) const fn listing_error(error: ListingError) -> VfsError {
    match error {
        ListingError::IdentityExhausted(_) | ListingError::Allocation | ListingError::CallLimit => {
            VfsError::Busy
        }
        ListingError::NotSent(_, cause) | ListingError::Close(_, cause) => not_sent(cause),
        ListingError::NoReply(_, cause) => match cause {
            NoReplyCause::Deadline | NoReplyCause::PeerLost | NoReplyCause::ClockFailed => {
                VfsError::TimedOut
            }
            NoReplyCause::Cancelled => VfsError::Interrupted,
            NoReplyCause::Closed => VfsError::Stale,
            NoReplyCause::Resource => VfsError::Busy,
            NoReplyCause::NetworkChanged
            | NoReplyCause::ReplyTooLarge
            | NoReplyCause::Security(_)
            | NoReplyCause::ProtocolViolation => VfsError::Protocol,
        },
        ListingError::Protocol(error) | ListingError::Plan(error) => match error.kind {
            ErrorKind::Offline => VfsError::Offline,
            ErrorKind::UnknownFileType
            | ErrorKind::SymlinkTooLong
            | ErrorKind::RangeNotSupported => VfsError::NotSupported,
            ErrorKind::FetchObjectMismatch => VfsError::Stale,
            ErrorKind::NameInvalid => VfsError::NotFound,
            ErrorKind::ReplyInvalid
            | ErrorKind::BulkCountMismatch
            | ErrorKind::FetchLengthMismatch
            | ErrorKind::BadLength
            | ErrorKind::VlEntryMismatch
            | ErrorKind::RequestInvalid
            | ErrorKind::Aborted => VfsError::Protocol,
        },
        ListingError::Address(_) => VfsError::Offline,
        ListingError::Stale(_) | ListingError::VolumeMismatch => VfsError::Stale,
        ListingError::Denied(_) | ListingError::Undecided => VfsError::Access,
        ListingError::NameAbsent => VfsError::NotFound,
        ListingError::DirectoryExpected => VfsError::NotADirectory,
        ListingError::FileExpected => VfsError::IsADirectory,
        ListingError::LinkOrMount | ListingError::FileTooLarge => VfsError::NotSupported,
        ListingError::Publish(error) => publish_error(error),
        ListingError::Aborted(_)
        | ListingError::Directory(_)
        | ListingError::EmptyComponent
        | ListingError::DotComponent
        | ListingError::DotDotComponent
        | ListingError::NulInComponent
        | ListingError::SlashInComponent
        | ListingError::PathTooDeep => VfsError::Protocol,
    }
}

pub(super) const fn publish_error(error: PublishError) -> VfsError {
    match error {
        PublishError::Refused(cause) => not_sent(cause),
        PublishError::Stale => VfsError::Stale,
        PublishError::Rights => VfsError::Access,
    }
}

pub(super) const fn not_sent(cause: NotSentCause) -> VfsError {
    match cause {
        NotSentCause::Deadline | NotSentCause::ClockFailed => VfsError::TimedOut,
        NotSentCause::Closed | NotSentCause::SocketGap => VfsError::Stale,
        NotSentCause::Cancelled => VfsError::Interrupted,
        NotSentCause::Resource => VfsError::Busy,
        NotSentCause::Admission | NotSentCause::Security(_) | NotSentCause::ProtocolViolation => {
            VfsError::Protocol
        }
    }
}

pub(super) const fn lasting_refusal(error: ListingError) -> bool {
    matches!(
        error,
        ListingError::NotSent(_, NotSentCause::Closed)
            | ListingError::NoReply(_, NoReplyCause::Closed)
            | ListingError::Publish(PublishError::Refused(NotSentCause::Closed))
    )
}

pub(super) const fn handle_error(error: ListingError) -> VfsError {
    match error {
        ListingError::DirectoryExpected
        | ListingError::FileExpected
        | ListingError::LinkOrMount => VfsError::Stale,
        other => listing_error(other),
    }
}

pub(super) const fn needs_read_check(outcome: &Result<Reply, VfsError>) -> bool {
    matches!(
        outcome,
        Ok(_)
            | Err(VfsError::Access
                | VfsError::NotFound
                | VfsError::IsADirectory
                | VfsError::NotADirectory
                | VfsError::NotSupported)
    )
}

#[cfg(test)]
mod tests;
