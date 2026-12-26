// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Listing failures without peer reply or abort data.

use core::fmt;

use ironafs_proto::{Aborted, Error, Procedure, directory::DirError};
use ironafs_rx::{NoReplyCause, NotSentCause, RpcError};

use crate::{CallError, PublishError, Server};

/// The failed step of an anonymous listing and its reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListingError {
    /// A call was refused without sending.
    NotSent(Procedure, NotSentCause),
    /// A call that may have been sent produced no usable reply.
    NoReply(Procedure, NoReplyCause),
    /// A fileserver result or its planning proof was crossed.
    Stale(Procedure),
    /// The protocol checks refused a request or reply.
    Protocol(Error),
    /// The sole read/write site is offline because its address was unusable.
    Address(Error),
    /// The status cannot plan a whole directory fetch.
    Plan(Error),
    /// A status denied the right to list the directory.
    Denied(Procedure),
    /// The data reply could supply no listing grant.
    Undecided,
    /// The directory decoder refused the object.
    Directory(DirError),
    /// The operation could not allocate the names.
    Allocation,
    /// The completed listing failed its final fences.
    Publish(PublishError),
    /// Closing a connection encountered a failed clock sample.
    Close(Server, NotSentCause),
}

impl ListingError {
    pub(super) const fn call(procedure: Procedure, error: &CallError) -> Self {
        match error {
            CallError::Rpc(RpcError::NotSent(cause)) => Self::NotSent(procedure, *cause),
            CallError::Rpc(RpcError::NoReply(cause)) => Self::NoReply(procedure, *cause),
            CallError::Stale => Self::Stale(procedure),
            CallError::Rpc(RpcError::Aborted { code, .. }) => {
                let error = Aborted::matched(procedure, code.cast_unsigned()).failure();
                match procedure {
                    Procedure::GetAddrs => Self::Address(error),
                    _ => Self::Protocol(error),
                }
            }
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

impl fmt::Display for ListingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotSent(procedure, cause) => {
                write!(f, "{}: {}", procedure.name(), RpcError::NotSent(*cause))
            }
            Self::NoReply(procedure, cause) => {
                write!(f, "{}: {}", procedure.name(), RpcError::NoReply(*cause))
            }
            Self::Stale(procedure) => write!(f, "{}: fileserver result crossed", procedure.name()),
            Self::Protocol(error) => error.fmt(f),
            Self::Address(error) => write!(f, "volume offline: {error}"),
            Self::Plan(error) => write!(f, "plan listing fetch: {error}"),
            Self::Denied(procedure) => write!(f, "{}: listing denied", procedure.name()),
            Self::Undecided => f.write_str("fs.fetch_data64: listing right undecided"),
            Self::Directory(error) => error.fmt(f),
            Self::Allocation => f.write_str("listing allocation failed"),
            Self::Publish(error) => write!(f, "publish listing: {error}"),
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
