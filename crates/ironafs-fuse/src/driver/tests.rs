// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Thread-free unit tests for the `/dev/fuse` driver's pure decision
//! functions (`decide_request`, `plan_answer`, `swap_node_id`).

use ironafs_test_support::ScriptedCore;
use ironafs_time::WallTime;
use ironafs_vfs::{
    AccessMask, Attestation, ByteRange, Completion, Cookie, DirectoryEntry, EntryName, Extensions,
    HandleCap, IgnoredExtensions, LinkTarget, Listing, ListingBudget, Name, NodeId, NodeKind,
    ReadData, Reply as VfsReply, RequestId, VfsError,
};

use super::answer::{AnswerPlan, Undo, plan_answer};
use super::convert::MIN_LISTING_BUDGET;
use super::decision::{BindingOp, CallerOp, Decision, ExpectedHandle, HandleCall, HandleOp};
use super::driver_support::{
    access_frame, destroy_frame, forget_frame, frame, getattr_frame, init_frame, interrupt_frame,
    lookup_frame, make_attrs, notify_reply_frame, open_frame, read_frame, readdir_frame,
    release_frame, releasedir_frame, reply_header, statfs_frame, statx_frame,
};
use super::encoding::OpenToken;
use super::reader::decide_request;
use super::{DRIVER_ID_FLOOR, DriverError, HandleKind, PendingReply, swap_node_id};
use crate::Errno;
use crate::init::{ALLOWED, DIRECT_IO_ALLOW_MMAP, DRIVER_INIT_CONFIG, INIT_EXT, InitRefused};
use crate::reply::{InitAnswer, ReplyTo, shape};
use crate::request::Request;
use crate::session::Session;

fn ready_session(minor: u32) -> Session {
    let mut session = Session::new();
    let bytes = init_frame(1, minor, 0, 0);
    let (_, Request::Init { reply }) = session.decode(&bytes).unwrap() else {
        panic!("init decode failed");
    };
    session.finish(reply.answer(&DRIVER_INIT_CONFIG).0).unwrap();
    session
}

fn reply_error(reply: &crate::reply::Reply) -> i32 {
    reply_header(reply.as_bytes()).1
}

fn completion(outcome: Result<VfsReply, VfsError>) -> Completion {
    Completion {
        outcome,
        ignored_extensions: IgnoredExtensions::default(),
    }
}

fn sample_handle() -> HandleCap {
    let core = ScriptedCore::new(7);
    let binding = core.attach();
    let caller = core
        .mint_caller(binding, Attestation::FuseUid { uid: 1000 })
        .unwrap();
    core.open_handle(binding, &caller, NodeId(2)).unwrap()
}

#[test]
fn swap_node_id_is_self_inverse_and_rejects_zero() {
    assert_eq!(swap_node_id(NodeId(0), 1), None);
    assert_eq!(swap_node_id(NodeId(0), 2), None);
    assert_eq!(swap_node_id(NodeId(1), 0), None);
    assert_eq!(swap_node_id(NodeId(100), 0), None);

    assert_eq!(swap_node_id(NodeId(1), 1), Some(1));
    assert_eq!(swap_node_id(NodeId(1), 42), Some(42));

    let root = NodeId(100);
    assert_eq!(swap_node_id(root, 1), Some(100));
    assert_eq!(swap_node_id(root, 100), Some(1));
    assert_eq!(swap_node_id(root, 42), Some(42));
    for id in [1, 2, 99, 100, 101, u64::MAX] {
        let swapped = swap_node_id(root, id).unwrap();
        assert_eq!(swap_node_id(root, swapped), Some(id));
    }
}

#[test]
fn decide_request_rejects_upper_half_unique() {
    let mut session = ready_session(46);
    let root = NodeId(100);
    for unique in [DRIVER_ID_FLOOR, u64::MAX] {
        let bytes = statfs_frame(unique, 1);
        let (header, request) = session.decode(&bytes).unwrap();
        let error = decide_request(root, header, request).unwrap_err();
        assert!(matches!(error, DriverError::RequestIdOutOfRange(id) if id == unique));
    }
    let bytes = statfs_frame(DRIVER_ID_FLOOR - 1, 1);
    let (header, request) = session.decode(&bytes).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::ReplyNow(_)
    ));
}

#[test]
fn decide_request_handles_init_and_refused_init() {
    let root = NodeId(100);

    let mut init_session = Session::new();
    let bytes = init_frame(1, 46, u32::MAX, u32::MAX);
    let (header, request) = init_session.decode(&bytes).unwrap();
    let Decision::Init { answer, .. } = decide_request(root, header, request).unwrap() else {
        panic!("expected Init");
    };
    let InitAnswer::Ready(negotiated) = answer else {
        panic!("expected Ready: {answer:?}");
    };
    assert_eq!(negotiated.flags(), ALLOWED);
    assert!(!negotiated.flags().contains(DIRECT_IO_ALLOW_MMAP));
    assert!(negotiated.flags().contains(INIT_EXT));

    let mut old_session = Session::new();
    let old_bytes = init_frame(1, 22, 0, 0);
    let (header, request) = old_session.decode(&old_bytes).unwrap();
    let Decision::Init { reply, answer, .. } = decide_request(root, header, request).unwrap()
    else {
        panic!("expected Init");
    };
    assert_eq!(
        answer,
        InitAnswer::Refused(InitRefused::MinorBelowFloor { minor: 22 })
    );
    assert_eq!(reply_error(&reply), -Errno::EPROTO.get());
}

#[test]
fn decide_request_handles_destroy_immediate_and_binding_ops() {
    let root = NodeId(100);
    let mut session = ready_session(46);

    let flush = frame(25, 2, 1, 1000, &[0; 24]);
    let (header, request) = session.decode(&flush).unwrap();
    let Decision::ReplyNow(reply) = decide_request(root, header, request).unwrap() else {
        panic!("expected ReplyNow");
    };
    assert_eq!(reply_error(&reply), 0);

    let statfs = statfs_frame(3, 1);
    let (header, request) = session.decode(&statfs).unwrap();
    let Decision::ReplyNow(reply) = decide_request(root, header, request).unwrap() else {
        panic!("expected ReplyNow");
    };
    assert_eq!(reply_error(&reply), -Errno::EOPNOTSUPP.get());

    let write = frame(16, 4, 1, 1000, &[0; 4]);
    let (header, request) = session.decode(&write).unwrap();
    let Decision::ReplyNow(reply) = decide_request(root, header, request).unwrap() else {
        panic!("expected ReplyNow");
    };
    assert_eq!(reply_error(&reply), -Errno::EROFS.get());

    let unknown = frame(999, 5, 1, 1000, &[]);
    let (header, request) = session.decode(&unknown).unwrap();
    let Decision::ReplyNow(reply) = decide_request(root, header, request).unwrap() else {
        panic!("expected ReplyNow");
    };
    assert_eq!(reply_error(&reply), -Errno::EOPNOTSUPP.get());

    let destroy = destroy_frame(6);
    let (header, request) = session.decode(&destroy).unwrap();
    let Decision::Destroy(reply) = decide_request(root, header, request).unwrap() else {
        panic!("expected Destroy");
    };
    assert_eq!(reply_error(&reply), 0);

    let forget = forget_frame(7, 1, 3);
    let (header, request) = session.decode(&forget).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Binding(BindingOp::Forget {
            node: NodeId(100),
            count: 3
        })
    ));
    let forget_zero = forget_frame(8, 0, 1);
    let (header, request) = session.decode(&forget_zero).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Ignore
    ));

    let intr = interrupt_frame(9, 55);
    let (header, request) = session.decode(&intr).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Binding(BindingOp::Cancel(RequestId(55)))
    ));
    let intr_hi = interrupt_frame(10, u64::MAX);
    let (header, request) = session.decode(&intr_hi).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Ignore
    ));

    let pending_before = session.pending();
    let notify_reply = notify_reply_frame(11, b"ignored");
    let (header, request) = session.decode(&notify_reply).unwrap();
    assert_eq!(session.pending(), pending_before);
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Ignore
    ));
}

#[test]
fn decide_request_routes_caller_ops() {
    let root = NodeId(100);
    let mut session = ready_session(46);

    let lookup = lookup_frame(2, 1, 1000, b"hello");
    let (header, request) = session.decode(&lookup).unwrap();
    let Decision::Caller { op, reply } = decide_request(root, header, request).unwrap() else {
        panic!("expected Caller");
    };
    assert_eq!(
        op,
        CallerOp::Lookup {
            parent: NodeId(100),
            name: Name::new(b"hello").unwrap(),
        }
    );
    assert!(matches!(reply, PendingReply::Entry(_)));

    let lookup_zero = lookup_frame(3, 0, 1000, b"hello");
    let (header, request) = session.decode(&lookup_zero).unwrap();
    let Decision::ReplyNow(reply) = decide_request(root, header, request).unwrap() else {
        panic!("expected ReplyNow");
    };
    assert_eq!(reply_error(&reply), -Errno::ESTALE.get());

    let getattr_node = getattr_frame(5, 100, 1000, None);
    let (header, request) = session.decode(&getattr_node).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Caller {
            op: CallerOp::GetAttributes { node: NodeId(1) },
            reply: PendingReply::Attr(_),
        }
    ));

    let open_wr = open_frame(7, 1, 1000, 1);
    let (header, request) = session.decode(&open_wr).unwrap();
    let Decision::ReplyNow(reply) = decide_request(root, header, request).unwrap() else {
        panic!("expected ReplyNow");
    };
    assert_eq!(reply_error(&reply), -Errno::EROFS.get());

    let access = access_frame(8, 1, 1000, 5);
    let (header, request) = session.decode(&access).unwrap();
    let Decision::Caller { op, .. } = decide_request(root, header, request).unwrap() else {
        panic!("expected Caller");
    };
    assert_eq!(
        op,
        CallerOp::Access {
            node: NodeId(100),
            mask: AccessMask::from_bits(AccessMask::READ | AccessMask::EXECUTE).unwrap(),
        }
    );
}

#[test]
fn decide_request_routes_handle_and_release_ops() {
    let root = NodeId(100);
    let mut session = ready_session(46);

    let getattr_fh = getattr_frame(4, 1, 1000, Some(7));
    let (header, request) = session.decode(&getattr_fh).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Handle(HandleCall {
            fh: 7,
            expected: ExpectedHandle::Any,
            op: HandleOp::GetInformation,
            reply: PendingReply::Attr(_),
        })
    ));

    let statx_fh = statx_frame(6, 1, 1000, Some(8));
    let (header, request) = session.decode(&statx_fh).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Handle(HandleCall {
            fh: 8,
            expected: ExpectedHandle::Any,
            op: HandleOp::GetInformation,
            reply: PendingReply::Statx(_),
        })
    ));

    let read_req = read_frame(9, 1, 1000, 9, 16, 64);
    let (header, request) = session.decode(&read_req).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Handle(HandleCall {
            fh: 9,
            expected: ExpectedHandle::File,
            op: HandleOp::Read(range),
            reply: PendingReply::Data(_),
        }) if range == ByteRange::new(16, 64).unwrap()
    ));

    let readdir_req = readdir_frame(10, 1, 1000, 9, 16, 64);
    let (header, request) = session.decode(&readdir_req).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Handle(HandleCall {
            fh: 9,
            expected: ExpectedHandle::Directory,
            op: HandleOp::ReadDirectory { cookie, budget },
            reply: PendingReply::Readdir(_),
        }) if cookie == Cookie(16)
            && budget == ListingBudget::new(u64::from(MIN_LISTING_BUDGET)).unwrap()
    ));

    let rel = release_frame(11, 1, 9);
    let (header, request) = session.decode(&rel).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Release {
            fh: 9,
            kind: HandleKind::File,
            ..
        }
    ));
    let reldir = releasedir_frame(12, 1, 9);
    let (header, request) = session.decode(&reldir).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Release {
            fh: 9,
            kind: HandleKind::Directory,
            ..
        }
    ));
}

#[test]
fn plan_answer_undoes_granted_resources_when_token_is_missing() {
    let root = NodeId(100);
    assert!(matches!(
        plan_answer(root, None, completion(Ok(VfsReply::Done))),
        AnswerPlan::Drop(Undo::None)
    ));
    assert!(matches!(
        plan_answer(root, None, completion(Err(VfsError::NotFound))),
        AnswerPlan::Drop(Undo::None)
    ));
    let attrs = make_attrs(NodeId(7), NodeKind::File, 0o6755);
    assert!(matches!(
        plan_answer(root, None, completion(Ok(VfsReply::Entry(attrs.clone())))),
        AnswerPlan::Drop(Undo::Forget(NodeId(7)))
    ));
    assert!(matches!(
        plan_answer(
            root,
            None,
            completion(Ok(VfsReply::Opened {
                handle: sample_handle(),
                entry: attrs,
                created: false,
            })),
        ),
        AnswerPlan::Drop(Undo::ReleaseFile(_))
    ));
    assert!(matches!(
        plan_answer(
            root,
            None,
            completion(Ok(VfsReply::DirectoryOpened(sample_handle()))),
        ),
        AnswerPlan::Drop(Undo::ReleaseDirectory(_))
    ));
}

#[test]
fn plan_answer_handles_lookup_success_and_refusals_with_undo() {
    let root = NodeId(100);

    // Valid LOOKUP swaps NodeId(1) -> FUSE 100, clears set-id bits, and arms on_fail_undo.
    let attrs = make_attrs(NodeId(1), NodeKind::File, 0o6755);
    let plan = plan_answer(
        root,
        Some(PendingReply::Entry(ReplyTo::<shape::Entry>::new(0, 7, 0))),
        completion(Ok(VfsReply::Entry(attrs))),
    );
    let AnswerPlan::Reply {
        reply,
        immediate_undo,
        on_fail_undo,
    } = plan
    else {
        panic!("expected Reply");
    };
    assert_eq!(reply_error(&reply), 0);
    assert_eq!(
        u64::from_le_bytes(reply.as_bytes()[16..24].try_into().unwrap()),
        100
    );
    assert_eq!(
        u32::from_le_bytes(reply.as_bytes()[116..120].try_into().unwrap()),
        0o100_755
    );
    assert!(matches!(immediate_undo, Undo::None));
    assert!(matches!(on_fail_undo, Undo::Forget(NodeId(1))));

    // Special node, NodeId(0), and negative time all reply EIO and undo immediately.
    let mut neg_time = make_attrs(NodeId(9), NodeKind::File, 0o6755);
    neg_time.modified = WallTime::from_unix(-1, 0).unwrap();
    for bad in [
        make_attrs(NodeId(8), NodeKind::Special, 0o6755),
        make_attrs(NodeId(0), NodeKind::File, 0o6755),
        neg_time,
    ] {
        let node = bad.node;
        let plan = plan_answer(
            root,
            Some(PendingReply::Entry(ReplyTo::<shape::Entry>::new(0, 8, 0))),
            completion(Ok(VfsReply::Entry(bad))),
        );
        let AnswerPlan::Reply {
            reply,
            immediate_undo,
            on_fail_undo,
        } = plan
        else {
            panic!("expected Reply");
        };
        assert_eq!(reply_error(&reply), -Errno::EIO.get());
        assert!(matches!(immediate_undo, Undo::Forget(id) if id == node));
        assert!(matches!(on_fail_undo, Undo::None));
    }
}

#[test]
fn plan_answer_serves_statx_with_a_missing_time() {
    let root = NodeId(100);
    let sample = make_attrs(NodeId(2), NodeKind::File, 0o644);
    assert_eq!(sample.accessed, Some(sample.modified));
    assert_eq!(sample.changed, Some(sample.modified));
    let mut attrs = sample;
    attrs.changed = None;

    let AnswerPlan::Reply {
        reply,
        immediate_undo: Undo::None,
        on_fail_undo: Undo::None,
    } = plan_answer(
        root,
        Some(PendingReply::Statx(ReplyTo::<shape::Statx>::new(0, 7, 0))),
        completion(Ok(VfsReply::Attributes(attrs))),
    )
    else {
        panic!("expected a reply without undo");
    };
    assert_eq!(reply_header(reply.as_bytes()), (304, 0, 7));
    // Basic fields without the change time.
    assert_eq!(reply.as_bytes()[48..52], 0x77f_u32.to_le_bytes());
}

#[test]
fn plan_answer_refuses_negative_getattr_and_serves_negative_statx() {
    let root = NodeId(100);
    let mut neg = make_attrs(NodeId(2), NodeKind::File, 0o644);
    neg.accessed = None;
    neg.modified = WallTime::from_unix(-2_147_483_648, 0).unwrap();
    neg.changed = None;
    neg.created = Some(WallTime::from_unix(-1, 500_000_000).unwrap());

    // GETATTR refuses negative times with EIO.
    let AnswerPlan::Reply {
        reply,
        immediate_undo: Undo::None,
        on_fail_undo: Undo::None,
    } = plan_answer(
        root,
        Some(PendingReply::Attr(ReplyTo::<shape::Attr>::new(0, 8, 0))),
        completion(Ok(VfsReply::Attributes(neg.clone()))),
    )
    else {
        panic!("expected GETATTR error reply");
    };
    assert_eq!(reply_header(reply.as_bytes()), (16, -Errno::EIO.get(), 8));

    // STATX encodes signed pre-1970 mtime (also into absent atime/ctime) and btime.
    let AnswerPlan::Reply {
        reply,
        immediate_undo: Undo::None,
        on_fail_undo: Undo::None,
    } = plan_answer(
        root,
        Some(PendingReply::Statx(ReplyTo::<shape::Statx>::new(0, 9, 0))),
        completion(Ok(VfsReply::Attributes(neg))),
    )
    else {
        panic!("expected STATX success reply");
    };
    let bytes = reply.as_bytes();
    assert_eq!(reply_header(bytes), (304, 0, 9));
    assert_eq!(bytes[48..52], 0xf5f_u32.to_le_bytes());
    let expected_modified = [
        0x00, 0x00, 0x00, 0x80, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    let expected_birth = [
        0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0x65, 0xcd, 0x1d, 0, 0, 0, 0,
    ];
    assert_eq!(bytes[112..128], expected_modified);
    assert_eq!(bytes[128..144], expected_birth);
    assert_eq!(bytes[144..160], expected_modified);
    assert_eq!(bytes[160..176], expected_modified);

    // Negative created alone does not cause LOOKUP or GETATTR to fail.
    let mut neg_birth_only = make_attrs(NodeId(3), NodeKind::File, 0o644);
    neg_birth_only.created = Some(WallTime::from_unix(-1, 0).unwrap());
    let AnswerPlan::Reply {
        reply,
        immediate_undo: Undo::None,
        on_fail_undo: Undo::Forget(NodeId(3)),
    } = plan_answer(
        root,
        Some(PendingReply::Entry(ReplyTo::<shape::Entry>::new(0, 10, 0))),
        completion(Ok(VfsReply::Entry(neg_birth_only.clone()))),
    )
    else {
        panic!("expected LOOKUP success reply");
    };
    assert_eq!(reply_header(reply.as_bytes()), (144, 0, 10));

    let AnswerPlan::Reply {
        reply,
        immediate_undo: Undo::None,
        on_fail_undo: Undo::None,
    } = plan_answer(
        root,
        Some(PendingReply::Attr(ReplyTo::<shape::Attr>::new(0, 11, 0))),
        completion(Ok(VfsReply::Attributes(neg_birth_only))),
    )
    else {
        panic!("expected GETATTR success reply");
    };
    assert_eq!(reply_header(reply.as_bytes()), (120, 0, 11));
}

#[test]
fn plan_answer_handles_open_and_opendir() {
    let root = NodeId(100);

    // OPEN and OPENDIR produce AnswerPlan::Open.
    let open_plan = plan_answer(
        root,
        Some(PendingReply::Open(ReplyTo::<shape::Open>::new(0, 1, 0))),
        completion(Ok(VfsReply::Opened {
            handle: sample_handle(),
            entry: make_attrs(NodeId(2), NodeKind::File, 0o6755),
            created: false,
        })),
    );
    assert!(matches!(
        open_plan,
        AnswerPlan::Open {
            token: OpenToken::File(_),
            ..
        }
    ));

    let opendir_plan = plan_answer(
        root,
        Some(PendingReply::Opendir(ReplyTo::<shape::Opendir>::new(
            0, 2, 0,
        ))),
        completion(Ok(VfsReply::DirectoryOpened(sample_handle()))),
    );
    assert!(matches!(
        opendir_plan,
        AnswerPlan::Open {
            token: OpenToken::Directory(_),
            ..
        }
    ));
}

#[test]
fn plan_answer_handles_data_readdir_readlink_and_mismatches() {
    let root = NodeId(100);

    // READ data over limit fails with EIO.
    let data = ReadData::new(vec![b'a'; 10], Extensions::new()).unwrap();
    let AnswerPlan::Reply { reply, .. } = plan_answer(
        root,
        Some(PendingReply::Data(ReplyTo::<shape::Data>::new(0, 3, 4))),
        completion(Ok(VfsReply::Data(data))),
    ) else {
        panic!("expected Reply");
    };
    assert_eq!(reply_error(&reply), -Errno::EIO.get());

    // READDIR encodes a special node with the unknown type.
    let listing = Listing::new(
        vec![
            DirectoryEntry {
                name: EntryName::Dot,
                display: 1,
                kind: Some(NodeKind::Directory),
                next: Cookie(1),
            },
            DirectoryEntry {
                name: EntryName::Name(Name::new(b"dev").unwrap()),
                display: 5,
                kind: Some(NodeKind::Special),
                next: Cookie(2),
            },
        ],
        true,
    )
    .unwrap();
    let AnswerPlan::Reply { reply, .. } = plan_answer(
        root,
        Some(PendingReply::Readdir(ReplyTo::<shape::Readdir>::new(
            0, 4, 4096,
        ))),
        completion(Ok(VfsReply::Listing(listing))),
    ) else {
        panic!("expected Reply");
    };
    assert_eq!(reply_error(&reply), 0);
    // Record type at header(16) + ino(8) + off(8) + namelen(4) = offset 36..40.
    assert_eq!(
        u32::from_le_bytes(reply.as_bytes()[36..40].try_into().unwrap()),
        0
    );

    // Removing the dot entry from a continuing page must not signal end of listing.
    let listing = Listing::new(
        vec![DirectoryEntry {
            name: EntryName::Dot,
            display: 1,
            kind: Some(NodeKind::Directory),
            next: Cookie(1),
        }],
        false,
    )
    .unwrap();
    let AnswerPlan::Reply {
        reply,
        immediate_undo: Undo::None,
        on_fail_undo: Undo::None,
    } = plan_answer(
        root,
        Some(PendingReply::Readdir(ReplyTo::<shape::Readdir>::new(
            0, 7, 4096,
        ))),
        completion(Ok(VfsReply::Listing(listing))),
    )
    else {
        panic!("expected READDIR error reply without undo");
    };
    assert_eq!(
        reply_header(reply.as_bytes()),
        (16, -Errno::EINVAL.get(), 7)
    );

    // READLINK encodes target bytes.
    let target = LinkTarget::new(b"../file").unwrap();
    let AnswerPlan::Reply { reply, .. } = plan_answer(
        root,
        Some(PendingReply::Readlink(ReplyTo::<shape::Readlink>::new(
            0, 5, 0,
        ))),
        completion(Ok(VfsReply::LinkTarget(target))),
    ) else {
        panic!("expected Reply");
    };
    assert_eq!(reply_error(&reply), 0);
    assert_eq!(&reply.as_bytes()[16..], b"../file");

    // A mismatched reply carrying a file handle answers EIO and releases the handle immediately.
    let AnswerPlan::Reply {
        reply,
        immediate_undo,
        ..
    } = plan_answer(
        root,
        Some(PendingReply::Empty(ReplyTo::<shape::Empty>::new(0, 6, 0))),
        completion(Ok(VfsReply::Opened {
            handle: sample_handle(),
            entry: make_attrs(NodeId(2), NodeKind::File, 0o6755),
            created: false,
        })),
    )
    else {
        panic!("expected Reply");
    };
    assert_eq!(reply_error(&reply), -Errno::EIO.get());
    assert!(matches!(immediate_undo, Undo::ReleaseFile(_)));
}
