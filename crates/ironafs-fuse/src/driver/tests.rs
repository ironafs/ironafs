// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Thread-free unit tests for the `/dev/fuse` driver's pure decision
//! functions (`decide_request`, `plan_answer`, `swap_node_id`).

use core::num::NonZeroU32;

use ironafs_test_support::ScriptedCore;
use ironafs_time::WallTime;
use ironafs_vfs::{
    AccessMask, Attestation, Attributes, ByteRange, Completion, Cookie, DirectoryEntry, Displayed,
    EntryName, Extensions, FileSize, HandleCap, IgnoredExtensions, LinkTarget, Listing,
    ListingBudget, Mode, Name, NodeId, NodeKind, Promise, ReadData, Reply as VfsReply, RequestId,
    StatusChange, VfsError,
};

use super::answer::{AnswerPlan, OpenToken, Undo, plan_answer};
use super::convert::MIN_LISTING_BUDGET;
use super::reader::{BindingOp, CallerOp, Decision, ExpectedHandle, HandleOp, decide_request};
use super::{DRIVER_ID_FLOOR, DriverError, HandleKind, PendingReply, swap_node_id};
use crate::Errno;
use crate::init::{ALLOWED, DIRECT_IO_ALLOW_MMAP, INIT_EXT, InitConfig, InitRefused};
use crate::reply::{InitAnswer, ReplyTo, shape};
use crate::request::Request;
use crate::session::Session;

fn frame(opcode: u32, unique: u64, nodeid: u64, body: &[u8]) -> Vec<u8> {
    let len = u32::try_from(40 + body.len()).unwrap();
    [
        &len.to_le_bytes()[..],
        &opcode.to_le_bytes(),
        &unique.to_le_bytes(),
        &nodeid.to_le_bytes(),
        &1000u32.to_le_bytes(),
        &100u32.to_le_bytes(),
        &42u32.to_le_bytes(),
        &[0; 4],
        body,
    ]
    .concat()
}

fn ready_session(minor: u32) -> Session {
    let mut session = Session::new();
    let body = [7u32, minor, 4096, 0].map(u32::to_le_bytes).concat();
    let bytes = frame(26, 1, 0, &body);
    let (_, Request::Init { reply }) = session.decode(&bytes).unwrap() else {
        panic!("init decode failed");
    };
    let config = InitConfig::new(0, crate::MAX_DATA, 64, 48, 1).unwrap();
    session.finish(reply.answer(&config).0).unwrap();
    session
}

fn reply_error(reply: &crate::reply::Reply) -> i32 {
    i32::from_le_bytes(reply.as_bytes()[4..8].try_into().unwrap())
}

fn sample_attrs(node: NodeId, kind: NodeKind) -> Attributes {
    let ts = WallTime::from_unix(1_700_000_000, 0).unwrap();
    Attributes {
        node,
        kind,
        size: FileSize::new(12).unwrap(),
        links: 1,
        mode: Mode::new(0o6755).unwrap(),
        owner: Displayed::Posix(NonZeroU32::new(1000).unwrap()),
        group: Displayed::Unmapped,
        accessed: ts,
        modified: ts,
        changed: ts,
        created: None,
        data_version: 1,
        status_change: StatusChange::None,
        promise: Promise::none(),
        extensions: Extensions::new(),
    }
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
        let bytes = frame(17, unique, 1, &[]);
        let (header, request) = session.decode(&bytes).unwrap();
        let error = decide_request(root, header, request).unwrap_err();
        assert!(matches!(error, DriverError::RequestIdOutOfRange(id) if id == unique));
    }
    let bytes = frame(17, DRIVER_ID_FLOOR - 1, 1, &[]);
    let (header, request) = session.decode(&bytes).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::ReplyNow(_)
    ));
}

#[test]
fn decide_request_handles_init_and_refused_init() {
    let root = NodeId(100);

    let mut body = [
        7u32,
        46,
        131_072,
        u32::MAX,
        u32::try_from(u64::MAX >> 32).unwrap(),
    ]
    .map(u32::to_le_bytes)
    .concat();
    body.resize(64, 0);
    let mut init_session = Session::new();
    let bytes = frame(26, 1, 0, &body);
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
    let old_body = [7u32, 22, 4096, 0].map(u32::to_le_bytes).concat();
    let old_bytes = frame(26, 1, 0, &old_body);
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

    let flush = frame(25, 2, 1, &[0; 24]);
    let (header, request) = session.decode(&flush).unwrap();
    let Decision::ReplyNow(reply) = decide_request(root, header, request).unwrap() else {
        panic!("expected ReplyNow");
    };
    assert_eq!(reply_error(&reply), 0);

    let statfs = frame(17, 3, 1, &[]);
    let (header, request) = session.decode(&statfs).unwrap();
    let Decision::ReplyNow(reply) = decide_request(root, header, request).unwrap() else {
        panic!("expected ReplyNow");
    };
    assert_eq!(reply_error(&reply), -Errno::EOPNOTSUPP.get());

    let write = frame(16, 4, 1, &[0; 4]);
    let (header, request) = session.decode(&write).unwrap();
    let Decision::ReplyNow(reply) = decide_request(root, header, request).unwrap() else {
        panic!("expected ReplyNow");
    };
    assert_eq!(reply_error(&reply), -Errno::EROFS.get());

    let unknown = frame(999, 5, 1, &[]);
    let (header, request) = session.decode(&unknown).unwrap();
    let Decision::ReplyNow(reply) = decide_request(root, header, request).unwrap() else {
        panic!("expected ReplyNow");
    };
    assert_eq!(reply_error(&reply), -Errno::EOPNOTSUPP.get());

    let destroy = frame(38, 6, 0, &[]);
    let (header, request) = session.decode(&destroy).unwrap();
    let Decision::Destroy(reply) = decide_request(root, header, request).unwrap() else {
        panic!("expected Destroy");
    };
    assert_eq!(reply_error(&reply), 0);

    let forget = frame(2, 7, 1, &3u64.to_le_bytes());
    let (header, request) = session.decode(&forget).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Binding(BindingOp::Forget {
            node: NodeId(100),
            count: 3
        })
    ));
    let forget_zero = frame(2, 8, 0, &1u64.to_le_bytes());
    let (header, request) = session.decode(&forget_zero).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Ignore
    ));

    let intr = frame(36, 9, 0, &55u64.to_le_bytes());
    let (header, request) = session.decode(&intr).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Binding(BindingOp::Cancel(RequestId(55)))
    ));
    let intr_hi = frame(36, 10, 0, &u64::MAX.to_le_bytes());
    let (header, request) = session.decode(&intr_hi).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Ignore
    ));

    let pending_before = session.pending();
    let notify_reply = frame(41, 11, 0, b"ignored");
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

    let lookup = frame(1, 2, 1, b"hello\0");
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

    let lookup_zero = frame(1, 3, 0, b"hello\0");
    let (header, request) = session.decode(&lookup_zero).unwrap();
    let Decision::ReplyNow(reply) = decide_request(root, header, request).unwrap() else {
        panic!("expected ReplyNow");
    };
    assert_eq!(reply_error(&reply), -Errno::ESTALE.get());

    let getattr_node = frame(3, 5, 100, &[0; 16]);
    let (header, request) = session.decode(&getattr_node).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Caller {
            op: CallerOp::GetAttributes { node: NodeId(1) },
            reply: PendingReply::Attr(_),
        }
    ));

    let open_wr = frame(14, 7, 1, &[&1u32.to_le_bytes()[..], &[0; 4]].concat());
    let (header, request) = session.decode(&open_wr).unwrap();
    let Decision::ReplyNow(reply) = decide_request(root, header, request).unwrap() else {
        panic!("expected ReplyNow");
    };
    assert_eq!(reply_error(&reply), -Errno::EROFS.get());

    let access = frame(34, 8, 1, &[&5u32.to_le_bytes()[..], &[0; 4]].concat());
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

    let getattr_fh = frame(
        3,
        4,
        1,
        &[&1u32.to_le_bytes()[..], &[0; 4], &7u64.to_le_bytes()].concat(),
    );
    let (header, request) = session.decode(&getattr_fh).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Handle {
            fh: 7,
            expected: ExpectedHandle::Any,
            op: HandleOp::GetInformation,
            reply: PendingReply::Attr(_),
        }
    ));

    let statx_fh = frame(
        52,
        6,
        1,
        &[
            &1u32.to_le_bytes()[..],
            &[0; 4],
            &8u64.to_le_bytes(),
            &[0; 8],
        ]
        .concat(),
    );
    let (header, request) = session.decode(&statx_fh).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Handle {
            fh: 8,
            expected: ExpectedHandle::Any,
            op: HandleOp::GetInformation,
            reply: PendingReply::Statx(_),
        }
    ));

    let read_body = [
        &9u64.to_le_bytes()[..],
        &16u64.to_le_bytes(),
        &64u32.to_le_bytes(),
        &[0; 20],
    ]
    .concat();
    let read_req = frame(15, 9, 1, &read_body);
    let (header, request) = session.decode(&read_req).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Handle {
            fh: 9,
            expected: ExpectedHandle::File,
            op: HandleOp::Read(range),
            reply: PendingReply::Data(_),
        } if range == ByteRange::new(16, 64).unwrap()
    ));

    let readdir_req = frame(28, 10, 1, &read_body);
    let (header, request) = session.decode(&readdir_req).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Handle {
            fh: 9,
            expected: ExpectedHandle::Directory,
            op: HandleOp::ReadDirectory { cookie, budget },
            reply: PendingReply::Readdir(_),
        } if cookie == Cookie(16)
            && budget == ListingBudget::new(u64::from(MIN_LISTING_BUDGET)).unwrap()
    ));

    let rel_body = [&9u64.to_le_bytes()[..], &[0; 16]].concat();
    let rel = frame(18, 11, 1, &rel_body);
    let (header, request) = session.decode(&rel).unwrap();
    assert!(matches!(
        decide_request(root, header, request).unwrap(),
        Decision::Release {
            fh: 9,
            kind: HandleKind::File,
            ..
        }
    ));
    let reldir = frame(29, 12, 1, &rel_body);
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
    let attrs = sample_attrs(NodeId(7), NodeKind::File);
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
    let attrs = sample_attrs(NodeId(1), NodeKind::File);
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
    let mut neg_time = sample_attrs(NodeId(9), NodeKind::File);
    neg_time.modified = WallTime::from_unix(-1, 0).unwrap();
    for bad in [
        sample_attrs(NodeId(8), NodeKind::Special),
        sample_attrs(NodeId(0), NodeKind::File),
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
fn plan_answer_handles_open_and_opendir() {
    let root = NodeId(100);

    // OPEN and OPENDIR produce AnswerPlan::Open.
    let open_plan = plan_answer(
        root,
        Some(PendingReply::Open(ReplyTo::<shape::Open>::new(0, 1, 0))),
        completion(Ok(VfsReply::Opened {
            handle: sample_handle(),
            entry: sample_attrs(NodeId(2), NodeKind::File),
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

    // READDIR encodes unknown/special kinds as type 0 and refuses emptied continues with EINVAL.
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

    // Mismatched reply carrying Entry or HandleCap answers EIO and undoes immediately.
    let AnswerPlan::Reply {
        reply,
        immediate_undo,
        ..
    } = plan_answer(
        root,
        Some(PendingReply::Empty(ReplyTo::<shape::Empty>::new(0, 6, 0))),
        completion(Ok(VfsReply::Opened {
            handle: sample_handle(),
            entry: sample_attrs(NodeId(2), NodeKind::File),
            created: false,
        })),
    )
    else {
        panic!("expected Reply");
    };
    assert_eq!(reply_error(&reply), -Errno::EIO.get());
    assert!(matches!(immediate_undo, Undo::ReleaseFile(_)));
}
