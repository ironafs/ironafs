// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared conversion and encoding of core completions, before submission.

use ironafs_vfs::{Attributes, Completion, HandleCap, Listing, NodeId, Reply as VfsReply};

use ironafs_vfs::VfsError;

use super::{HandleKind, PendingReply, convert, swap_node_id};
use crate::reply::{Refused, Reply, ReplyTo, shape};
use crate::{Errno, errno};

/// Reply token for a successful `OPEN` or `OPENDIR`, awaiting a handle
/// number.
#[derive(Debug)]
pub(super) enum OpenToken {
    File(ReplyTo<shape::Open>),
    Directory(ReplyTo<shape::Opendir>),
}

impl OpenToken {
    pub(super) fn encode(self, fh: u64) -> (HandleKind, Reply) {
        match self {
            Self::File(reply) => (HandleKind::File, reply.open(fh)),
            Self::Directory(reply) => (HandleKind::Directory, reply.opendir(fh)),
        }
    }

    /// Refuses an open whose handle number cannot be reserved.
    #[cfg(any(feature = "direct-mount", test))]
    pub(super) fn error(self, errno: Errno) -> Reply {
        match self {
            Self::File(reply) => reply.error(errno),
            Self::Directory(reply) => reply.error(errno),
        }
    }
}

/// Resource granted by a completion that must be given back to the core
/// unless the matching success reply is sent.
#[cfg(test)]
#[derive(Debug)]
pub(super) enum Grant {
    None,
    Forget(NodeId),
    ReleaseFile(HandleCap),
    ReleaseDirectory(HandleCap),
}

/// Extracts any binding reference or handle capability granted by `reply`.
#[cfg(test)]
pub(super) fn granted_resource(outcome: Result<VfsReply, VfsError>) -> Grant {
    match outcome {
        Ok(VfsReply::Entry(attributes)) => Grant::Forget(attributes.node),
        Ok(VfsReply::Opened { handle, .. }) => Grant::ReleaseFile(handle),
        Ok(VfsReply::DirectoryOpened(handle)) => Grant::ReleaseDirectory(handle),
        Ok(
            VfsReply::Attributes(_)
            | VfsReply::Done
            | VfsReply::Data(_)
            | VfsReply::Listing(_)
            | VfsReply::LinkTarget(_)
            | VfsReply::Statistics(_),
        )
        | Err(_) => Grant::None,
    }
}

/// A completion prepared for submission or replacement.
pub(super) enum Answer {
    Encoded {
        reply: Reply,
        replaced: bool,
    },
    Open {
        token: OpenToken,
        handle: HandleCap,
    },
    Unexpected {
        reply: Reply,
        #[cfg(test)]
        grant: Grant,
    },
}

type DirectoryKinds<'a> =
    &'a mut dyn FnMut(usize) -> Result<Vec<Option<ironafs_vfs::NodeKind>>, VfsError>;

/// Encodes the core completion, leaving handle numbers for the caller to allocate.
pub(super) fn encode_answer(
    root: NodeId,
    token: PendingReply,
    completion: Completion,
    kinds: Option<DirectoryKinds<'_>>,
) -> Answer {
    match completion.outcome {
        Ok(vfs_reply) => plan_success(root, token, vfs_reply, kinds),
        Err(error) => plain_reply(token.error(errno::for_error(error))),
    }
}

fn plan_success(
    root: NodeId,
    token: PendingReply,
    vfs_reply: VfsReply,
    kinds: Option<DirectoryKinds<'_>>,
) -> Answer {
    match (token, vfs_reply) {
        (PendingReply::Entry(reply), VfsReply::Entry(attributes)) => {
            plan_entry(root, reply, &attributes)
        }
        (PendingReply::Attr(reply), VfsReply::Attributes(attributes)) => {
            let converted = swap_node_id(root, attributes.node.0)
                .ok_or(Errno::EIO)
                .and_then(|ino| convert::attributes_to_attr(ino, &attributes));
            match converted {
                Ok(attr) => plain_reply(reply.attr(&attr)),
                Err(errno) => replaced_reply(reply.error(errno)),
            }
        }
        (PendingReply::Statx(reply), VfsReply::Attributes(attributes)) => {
            let converted = swap_node_id(root, attributes.node.0)
                .ok_or(Errno::EIO)
                .and_then(|ino| convert::attributes_to_statx(ino, &attributes));
            match converted {
                Ok(statx) => plain_reply(reply.statx(&statx.attr, statx.birth)),
                Err(errno) => replaced_reply(reply.error(errno)),
            }
        }
        (PendingReply::Open(reply), VfsReply::Opened { handle, .. }) => Answer::Open {
            token: OpenToken::File(reply),
            handle,
        },
        (PendingReply::Opendir(reply), VfsReply::DirectoryOpened(handle)) => Answer::Open {
            token: OpenToken::Directory(reply),
            handle,
        },
        (PendingReply::Data(reply), VfsReply::Data(data)) => encoded(reply.data(data.as_bytes())),
        (PendingReply::Readdir(reply), VfsReply::Listing(listing)) => {
            encode_listing(reply, &listing, kinds)
        }
        (PendingReply::Readlink(reply), VfsReply::LinkTarget(target)) => {
            encoded(reply.readlink(target.as_bytes()))
        }
        (PendingReply::Empty(reply), VfsReply::Done) => plain_reply(reply.ok()),
        (token, unexpected) => {
            #[cfg(not(test))]
            drop(unexpected);
            Answer::Unexpected {
                reply: token.error(Errno::EIO),
                #[cfg(test)]
                grant: granted_resource(Ok(unexpected)),
            }
        }
    }
}

fn plan_entry(root: NodeId, reply: ReplyTo<shape::Entry>, attributes: &Attributes) -> Answer {
    let converted = swap_node_id(root, attributes.node.0)
        .ok_or(Errno::EIO)
        .and_then(|ino| convert::attributes_to_entry(ino, attributes));
    match converted {
        Ok(entry) => plain_reply(reply.entry(entry.node, entry.generation, &entry.attr)),
        Err(errno) => replaced_reply(reply.error(errno)),
    }
}

fn encode_listing(
    reply: ReplyTo<shape::Readdir>,
    listing: &Listing,
    kinds: Option<DirectoryKinds<'_>>,
) -> Answer {
    let (mut entries, listing_state) = convert::listing_entries(listing);
    if let Some(kinds) = kinds {
        let count = match reply.directory_fit(&entries, listing_state) {
            Ok(count) => count,
            Err(error) => {
                return replaced_reply(reply.error(convert::encode_error_to_errno(error)));
            }
        };
        if count > 0 {
            let kinds = match kinds(count) {
                Ok(kinds) if kinds.len() == count => kinds,
                Ok(_) => return replaced_reply(reply.error(errno::for_error(VfsError::Protocol))),
                Err(error) => return replaced_reply(reply.error(errno::for_error(error))),
            };
            for (entry, kind) in entries.iter_mut().zip(kinds) {
                entry.kind = kind
                    .and_then(|kind| convert::node_kind(kind).ok())
                    .or(entry.kind);
            }
        }
    }
    encoded(reply.directory(entries, listing_state))
}

fn encoded<S>(result: Result<Reply, Refused<S>>) -> Answer {
    match result {
        Ok(reply) => plain_reply(reply),
        Err(refused) => replaced_reply(
            refused
                .reply
                .error(convert::encode_error_to_errno(refused.error)),
        ),
    }
}

fn plain_reply(reply: Reply) -> Answer {
    Answer::Encoded {
        reply,
        replaced: false,
    }
}

fn replaced_reply(reply: Reply) -> Answer {
    Answer::Encoded {
        reply,
        replaced: true,
    }
}
