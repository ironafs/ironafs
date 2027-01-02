// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Anonymous volume read failures and matched abort evidence.

use core::fmt;

use ironafs_proto::{Aborted, Error, Procedure, directory::DirError};
use ironafs_rx::{NoReplyCause, NotSentCause, RpcError};

use crate::{CallError, PublishError, Server};

/// The failed step of an anonymous volume read and its reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListingError {
    /// The run has used its supply of connection identities.
    IdentityExhausted(Procedure),
    /// A call was refused without sending.
    NotSent(Procedure, NotSentCause),
    /// A call that may have been sent produced no usable reply.
    NoReply(Procedure, NoReplyCause),
    /// A fileserver result or its planning proof was crossed.
    Stale(Procedure),
    /// The protocol checks refused a request or reply.
    Protocol(Error),
    /// A live call failed with an unclassified abort and its raw code.
    Aborted(Aborted),
    /// The sole read/write site is offline because its address was unusable.
    Address(Error),
    /// The status or requested range cannot plan a fetch.
    Plan(Error),
    /// The location entry's read/write volume differs from the requested id.
    VolumeMismatch,
    /// A status denied the directory operation.
    Denied(Procedure),
    /// The data reply could supply no directory grant.
    Undecided,
    /// The directory decoder refused the object.
    Directory(DirError),
    /// The operation could not allocate request-local storage.
    Allocation,
    /// The request-local byte total cannot be represented.
    AllocationOverflow,
    /// The completed read failed its final fences.
    Publish(PublishError),
    /// Closing a connection encountered a failed clock sample.
    Close(Server, NotSentCause),
    /// The name is absent from the freshly read directory.
    NameAbsent,
    /// The path requires a directory at this object.
    DirectoryExpected,
    /// The path requires a regular file at this object.
    FileExpected,
    /// The server reports a symbolic link or mount point.
    LinkOrMount,
    /// A path component has no octets.
    EmptyComponent,
    /// A path component is a single dot.
    DotComponent,
    /// A path component is a double dot.
    DotDotComponent,
    /// A path component contains a zero octet.
    NulInComponent,
    /// A path component contains a slash.
    SlashInComponent,
    /// The path has too many components.
    PathTooDeep,
    /// The request exhausted its fileserver call budget.
    CallLimit,
    /// The planning length exceeds the caller's file size limit.
    FileTooLarge,
}

impl ListingError {
    pub(super) const fn call(procedure: Procedure, error: &CallError) -> Self {
        match error {
            CallError::Rpc(RpcError::NotSent(cause)) => Self::NotSent(procedure, *cause),
            CallError::Rpc(RpcError::NoReply(cause)) => Self::NoReply(procedure, *cause),
            CallError::Stale => Self::Stale(procedure),
            CallError::Rpc(RpcError::Aborted { code, .. }) => {
                Self::Aborted(Aborted::matched(procedure, code.cast_unsigned()))
            }
        }
    }

    /// Keeps abort evidence out of the path reader's diagnostic output.
    pub(super) const fn without_abort_evidence(self) -> Self {
        match self {
            Self::Aborted(abort) => {
                let error = abort.failure();
                match error.procedure {
                    Procedure::GetAddrs => Self::Address(error),
                    _ => Self::Protocol(error),
                }
            }
            other => other,
        }
    }
}

impl From<Error> for ListingError {
    fn from(error: Error) -> Self {
        Self::Protocol(error)
    }
}

impl From<DirError> for ListingError {
    fn from(error: DirError) -> Self {
        Self::Directory(error)
    }
}

impl From<PublishError> for ListingError {
    fn from(error: PublishError) -> Self {
        Self::Publish(error)
    }
}

impl fmt::Display for ListingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IdentityExhausted(procedure) => {
                write!(f, "{}: connection identities exhausted", procedure.name())
            }
            Self::NotSent(procedure, cause) => {
                write!(f, "{}: {}", procedure.name(), RpcError::NotSent(*cause))
            }
            Self::NoReply(procedure, cause) => {
                write!(f, "{}: {}", procedure.name(), RpcError::NoReply(*cause))
            }
            Self::Stale(procedure) => write!(f, "{}: fileserver result crossed", procedure.name()),
            Self::Protocol(error) => error.fmt(f),
            Self::Aborted(abort) => abort.failure().fmt(f),
            Self::Address(error) => write!(f, "volume offline: {error}"),
            Self::Plan(error) => write!(f, "cannot plan fetch ({error})"),
            Self::VolumeMismatch => f.write_str("read/write volume changed"),
            Self::Denied(procedure) => write!(f, "{} denied directory access", procedure.name()),
            Self::Undecided => f.write_str("fs.fetch_data64 left directory access undecided"),
            Self::Directory(error) => error.fmt(f),
            Self::Allocation => f.write_str("could not allocate read storage"),
            Self::AllocationOverflow => f.write_str("read storage size overflows"),
            Self::Publish(error) => write!(f, "could not publish read result ({error})"),
            Self::NameAbsent => f.write_str("name absent"),
            Self::DirectoryExpected => f.write_str("directory required"),
            Self::FileExpected => f.write_str("regular file required"),
            Self::LinkOrMount => f.write_str("symbolic link or mount point refused"),
            Self::EmptyComponent => f.write_str("empty path component"),
            Self::DotComponent => f.write_str("dot path component"),
            Self::DotDotComponent => f.write_str("double dot path component"),
            Self::NulInComponent => f.write_str("zero octet in path component"),
            Self::SlashInComponent => f.write_str("slash in path component"),
            Self::PathTooDeep => f.write_str("too many path components"),
            Self::CallLimit => f.write_str("too many fileserver calls"),
            Self::FileTooLarge => f.write_str("file exceeds caller size limit"),
            Self::Close(server, cause) => {
                let server = match server {
                    Server::Location => "volume location",
                    Server::File => "file service",
                };
                write!(f, "close {server}: {}", RpcError::NotSent(*cause))
            }
        }
    }
}

impl std::error::Error for ListingError {}
