// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pure dispatch and argument conversion for decoded FUSE requests.

use ironafs_vfs::{
    AccessMask, ByteRange, Cookie, ListingBudget, Name, NodeId, Open as VfsOpen, RequestId,
};

use super::{DRIVER_ID_FLOOR, HandleKind, PendingReply, convert, swap_node_id};
use crate::init::{DRIVER_INIT_CONFIG, InitRequest};
use crate::reply::{InitAnswer, Reply, ReplyTo, shape};
use crate::request::{self, ForgetBatch, Header, Request};
use crate::{Errno, errno};

/// A caller operation to submit to [`Core`](ironafs_vfs::Core).
#[derive(Debug, PartialEq, Eq)]
pub(super) enum CallerOp {
    Lookup { parent: NodeId, name: Name },
    GetAttributes { node: NodeId },
    Access { node: NodeId, mask: AccessMask },
    Open(VfsOpen),
    OpenDirectory { node: NodeId },
    ReadLink { node: NodeId },
}

/// Which handle kind the threaded binding accepts.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ExpectedHandle {
    Any,
    File,
    Directory,
}

#[cfg(test)]
impl ExpectedHandle {
    pub(super) const fn matches(self, kind: HandleKind) -> bool {
        match self {
            Self::Any => true,
            Self::File => matches!(kind, HandleKind::File),
            Self::Directory => matches!(kind, HandleKind::Directory),
        }
    }
}

/// A handle operation to submit to [`Core`](ironafs_vfs::Core).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HandleOp {
    GetInformation,
    Read(ByteRange),
    ReadDirectory {
        cookie: Cookie,
        budget: ListingBudget,
    },
}

/// A no-reply binding operation to call on [`Core`](ironafs_vfs::Core).
#[derive(Debug)]
pub(super) enum BindingOp<'a> {
    Forget { node: NodeId, count: u64 },
    BatchForget(ForgetBatch<'a>),
    Cancel(RequestId),
}

/// Pure decision for one decoded FUSE request.
#[derive(Debug)]
pub(super) enum Decision<'a> {
    ReplyNow(Reply),
    Init {
        offered: InitRequest,
        reply: Reply,
        answer: InitAnswer,
    },
    Destroy(Reply),
    Caller {
        op: CallerOp,
        reply: PendingReply,
    },
    Handle(HandleCall),
    Release {
        fh: u64,
        kind: HandleKind,
        reply: ReplyTo<shape::Empty>,
    },
    Binding(BindingOp<'a>),
    Ignore,
}

/// Decides whether a decoded request is answered immediately or forwarded
/// to the core, without touching locks, I/O or threads.
pub(super) fn decide_request(
    root: NodeId,
    header: Header,
    request: Request<'_>,
    direct: bool,
) -> Decision<'_> {
    match request {
        Request::Init { reply } => {
            let offered = *reply.request();
            let (reply, answer) = reply.answer(&DRIVER_INIT_CONFIG);
            Decision::Init {
                offered,
                reply,
                answer,
            }
        }
        Request::Destroy { reply } => Decision::Destroy(reply.ok()),
        Request::Flush { reply, .. } => Decision::ReplyNow(reply.ok()),
        Request::Statfs { reply } => Decision::ReplyNow(reply.error(Errno::EOPNOTSUPP)),
        Request::NotDecoded { opcode, reply } => {
            Decision::ReplyNow(reply.error(errno::for_read_only_mount(opcode)))
        }
        Request::Unknown { reply, .. } => Decision::ReplyNow(reply.error(Errno::EOPNOTSUPP)),
        Request::NotifyReply => Decision::Ignore,
        Request::Forget { nlookup } => match swap_node_id(root, header.nodeid) {
            Some(node) => Decision::Binding(BindingOp::Forget {
                node: NodeId(node),
                count: nlookup,
            }),
            None => Decision::Ignore,
        },
        Request::BatchForget(batch) => Decision::Binding(BindingOp::BatchForget(batch)),
        Request::Interrupt { target } => {
            if target < DRIVER_ID_FLOOR {
                Decision::Binding(BindingOp::Cancel(RequestId(target)))
            } else {
                Decision::Ignore
            }
        }
        other => decide_core_request(root, header.nodeid, other, direct),
    }
}

fn decide_core_request(
    root: NodeId,
    nodeid: u64,
    request: Request<'_>,
    direct: bool,
) -> Decision<'_> {
    match request {
        Request::Lookup { name, reply } => {
            decide_on_node(root, nodeid, PendingReply::Entry(reply), |parent| {
                Ok(CallerOp::Lookup { parent, name })
            })
        }
        Request::Getattr {
            fh: Some(fh),
            reply,
        } => Decision::Handle(HandleCall {
            fh,
            #[cfg(test)]
            expected: ExpectedHandle::Any,
            op: HandleOp::GetInformation,
            reply: PendingReply::Attr(reply),
        }),
        Request::Getattr { fh: None, reply } => {
            decide_on_node(root, nodeid, PendingReply::Attr(reply), |node| {
                Ok(CallerOp::GetAttributes { node })
            })
        }
        Request::Statx {
            fh: Some(fh),
            reply,
            ..
        } => Decision::Handle(HandleCall {
            fh,
            #[cfg(test)]
            expected: ExpectedHandle::Any,
            op: HandleOp::GetInformation,
            reply: PendingReply::Statx(reply),
        }),
        Request::Statx {
            fh: None, reply, ..
        } => decide_on_node(root, nodeid, PendingReply::Statx(reply), |node| {
            Ok(CallerOp::GetAttributes { node })
        }),
        Request::Readlink { reply } => {
            decide_on_node(root, nodeid, PendingReply::Readlink(reply), |node| {
                Ok(CallerOp::ReadLink { node })
            })
        }
        Request::Access { mask, reply } => {
            decide_on_node(root, nodeid, PendingReply::Empty(reply), |node| {
                let mask = convert::access_mask(mask)?;
                Ok(CallerOp::Access { node, mask })
            })
        }
        Request::Open { open, reply } => {
            decide_on_node(root, nodeid, PendingReply::Open(reply), |node| {
                convert::open_request(node, open).map(CallerOp::Open)
            })
        }
        Request::Opendir { open, reply } => {
            decide_on_node(root, nodeid, PendingReply::Opendir(reply), |node| {
                convert::check_opendir(open)?;
                Ok(CallerOp::OpenDirectory { node })
            })
        }
        Request::Read { read, reply } => match convert::read_range(&read) {
            Ok(range) => Decision::Handle(HandleCall {
                fh: read.fh,
                #[cfg(test)]
                expected: ExpectedHandle::File,
                op: HandleOp::Read(range),
                reply: PendingReply::Data(reply),
            }),
            Err(errno) => Decision::ReplyNow(reply.error(errno)),
        },
        Request::Readdir { read, reply } => match readdir_request(&read, direct) {
            Ok((cookie, budget)) => Decision::Handle(HandleCall {
                fh: read.fh,
                #[cfg(test)]
                expected: ExpectedHandle::Directory,
                op: HandleOp::ReadDirectory { cookie, budget },
                reply: PendingReply::Readdir(reply),
            }),
            Err(errno) => Decision::ReplyNow(reply.error(errno)),
        },
        Request::Release { release, reply } => Decision::Release {
            fh: release.fh,
            kind: HandleKind::File,
            reply,
        },
        Request::Releasedir { release, reply } => Decision::Release {
            fh: release.fh,
            kind: HandleKind::Directory,
            reply,
        },
        Request::Init { .. }
        | Request::Destroy { .. }
        | Request::Flush { .. }
        | Request::Statfs { .. }
        | Request::NotDecoded { .. }
        | Request::Unknown { .. }
        | Request::NotifyReply
        | Request::Forget { .. }
        | Request::BatchForget(_)
        | Request::Interrupt { .. } => Decision::Ignore,
    }
}

fn decide_on_node(
    root: NodeId,
    nodeid: u64,
    reply: PendingReply,
    op: impl FnOnce(NodeId) -> Result<CallerOp, Errno>,
) -> Decision<'static> {
    let Some(node) = swap_node_id(root, nodeid) else {
        return Decision::ReplyNow(reply.error(Errno::ESTALE));
    };
    match op(NodeId(node)) {
        Ok(op) => Decision::Caller { op, reply },
        Err(errno) => Decision::ReplyNow(reply.error(errno)),
    }
}

fn readdir_request(read: &request::Read, direct: bool) -> Result<(Cookie, ListingBudget), Errno> {
    if direct {
        if read.size < crate::reply::MAX_DIRENT_SIZE {
            return Err(Errno::EINVAL);
        }
        let budget = ListingBudget::new(u64::from(read.size)).map_err(errno::for_error)?;
        Ok((Cookie(read.offset), budget))
    } else {
        convert::readdir_request(read)
    }
}

/// Visits each translated node in a batch without allocating a second list.
pub(super) fn batch_forget(
    root: NodeId,
    batch: &ForgetBatch<'_>,
    mut forget: impl FnMut(NodeId, u64),
) {
    for item in batch.iter() {
        if let Some(node) = swap_node_id(root, item.node) {
            forget(NodeId(node), item.nlookup);
        }
    }
}
/// A handle operation with its handle number and reply token.
#[derive(Debug)]
pub(super) struct HandleCall {
    pub(super) fh: u64,
    #[cfg(test)]
    pub(super) expected: ExpectedHandle,
    pub(super) op: HandleOp,
    pub(super) reply: PendingReply,
}
