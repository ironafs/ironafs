// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Channel-device tests for the `/dev/fuse` driver with [`ScriptedCore`]:
//! full read-only flows, out-of-order completions, cancellation, overload,
//! handle/node isolation, undo on failed sends, set-id/special barriers,
//! INIT flag guarantees and teardown.

use std::io;
use std::sync::Arc;

use ironafs_test_support::ScriptedCore;
use ironafs_vfs::{
    AccessMask, Attestation, BindingId, CallerCap, Completion, ContextId, Core, Ingress,
    LinkTarget, Name, NodeId, NodeKind, RequestId, VfsError,
};

use super::driver_support::{
    ChannelDevice, ChannelPeer, ENODEV_CODE, Gate, SendHook, ServeHandle, TestAttachment,
    access_frame, destroy_frame, forget_frame, getattr_frame, init_frame, interrupt_frame,
    lookup_frame, make_attrs, negotiate_default, notify_reply_frame, open_frame, opendir_frame,
    parse_dirents, read_frame, readdir_frame, readlink_frame, release_frame, releasedir_frame,
    reply_header, setxattr_frame, statfs_frame, statx_frame,
};
use super::{Attachment, Device, DriverError, EndReason, serve};
use crate::init::{ALLOWED, DIRECT_IO_ALLOW_MMAP, INIT_EXT, NEVER};
use crate::{Errno, MAX_DATA};

const ROOT: NodeId = NodeId(100);
const FILE: NodeId = NodeId(2);
const FILE_BYTES: &[u8] = b"hello ironafs\n";

fn setup_basic_tree() -> (
    Arc<ScriptedCore>,
    BindingId,
    Arc<TestAttachment>,
    ChannelPeer,
    ServeHandle,
) {
    let core = Arc::new(ScriptedCore::new(11));
    let binding = core.attach();
    core.script_directory(make_attrs(ROOT, NodeKind::Directory, 0o755))
        .unwrap();
    core.script_file(make_attrs(FILE, NodeKind::File, 0o644), FILE_BYTES.to_vec())
        .unwrap();
    core.script_link(ROOT, Name::new(b"hello.txt").unwrap(), FILE)
        .unwrap();
    core.set_root(binding, ROOT).unwrap();
    let attachment = TestAttachment::new(Arc::clone(&core), binding, ROOT);
    let (device, peer) = ChannelDevice::pair();
    let handle = ServeHandle::spawn(device, Arc::clone(&attachment));
    (core, binding, attachment, peer, handle)
}

#[test]
fn full_session_walks_init_to_destroy_and_leaves_clean_core() {
    let (core, binding, _, peer, handle) = setup_basic_tree();
    let link = NodeId(3);
    let link_attrs = make_attrs(link, NodeKind::SymbolicLink, 0o777);
    let target = LinkTarget::new(b"hello.txt").unwrap();
    core.script_symlink(link_attrs, target).unwrap();
    let link_name = Name::new(b"link").unwrap();
    core.script_link(ROOT, link_name, link).unwrap();
    peer.device().arm_eintr_once();
    negotiate_default(&peer);

    // LOOKUP "hello.txt" under FUSE root 1 (swapped to core NodeId(100)).
    peer.send_request(lookup_frame(2, 1, 1000, b"hello.txt"));
    let reply = peer.recv_reply();
    assert_eq!(reply_header(&reply), (144, 0, 2));
    let file_ino = u64::from_le_bytes(reply[16..24].try_into().unwrap());
    assert_eq!(file_ino, FILE.0);

    // GETATTR without handle on FUSE root 1 -> swapped ino 1.
    peer.send_request(getattr_frame(3, 1, 1000, None));
    let reply = peer.recv_reply();
    assert_eq!(reply_header(&reply), (120, 0, 3));
    assert_eq!(u64::from_le_bytes(reply[32..40].try_into().unwrap()), 1);

    // OPENDIR + READDIR to the end + RELEASEDIR on FUSE root 1.
    peer.send_request(opendir_frame(4, 1, 1000, 0));
    let reply = peer.recv_reply();
    assert_eq!(reply_header(&reply), (32, 0, 4));
    let dir_fh = u64::from_le_bytes(reply[16..24].try_into().unwrap());
    assert_eq!(u32::from_le_bytes(reply[24..28].try_into().unwrap()), 0);

    peer.send_request(readdir_frame(5, 1, 1000, dir_fh, 0, 4096));
    let reply = peer.recv_reply();
    assert_eq!(reply_header(&reply).1, 0);
    let entries = parse_dirents(&reply);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].3, b"hello.txt");
    assert_eq!(entries[0].2, 8);
    assert_eq!(entries[1].3, b"link");
    assert_eq!(entries[1].2, 10);
    let next_cookie = entries[1].1;

    peer.send_request(readdir_frame(6, 1, 1000, dir_fh, next_cookie, 4096));
    let reply = peer.recv_reply();
    assert_eq!(reply_header(&reply), (16, 0, 6));

    peer.send_request(releasedir_frame(7, 1, dir_fh));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 7));

    // OPEN + READ + RELEASE on file.
    peer.send_request(open_frame(8, file_ino, 1000, 0));
    let reply = peer.recv_reply();
    assert_eq!(reply_header(&reply), (32, 0, 8));
    let file_fh = u64::from_le_bytes(reply[16..24].try_into().unwrap());
    assert_eq!(u32::from_le_bytes(reply[24..28].try_into().unwrap()), 1);

    peer.send_request(read_frame(9, file_ino, 1000, file_fh, 0, 4096));
    let reply = peer.recv_reply();
    assert_eq!(reply_header(&reply).1, 0);
    assert_eq!(&reply[16..], FILE_BYTES);

    peer.send_request(release_frame(10, file_ino, file_fh));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 10));

    // LOOKUP + READLINK on symlink.
    peer.send_request(lookup_frame(15, 1, 1000, b"link"));
    let reply = peer.recv_reply();
    assert_eq!(reply_header(&reply), (144, 0, 15));
    let link_ino = u64::from_le_bytes(reply[16..24].try_into().unwrap());
    assert_eq!(link_ino, link.0);

    peer.send_request(readlink_frame(16, link_ino, 1000));
    let reply = peer.recv_reply();
    assert_eq!(reply_header(&reply), (25, 0, 16));
    assert_eq!(&reply[16..], b"hello.txt");

    peer.send_request(forget_frame(11, file_ino, 1));
    peer.send_request(forget_frame(17, link_ino, 1));
    peer.send_request(notify_reply_frame(14, b"ignored"));
    // Synchronize past FORGET and NOTIFY_REPLY with one GETATTR before checking core state.
    peer.send_request(getattr_frame(12, 1, 1000, None));
    assert_eq!(reply_header(&peer.recv_reply()), (120, 0, 12));

    assert_eq!(core.held_refs(binding, ROOT), 1);
    assert_eq!(core.held_refs(binding, FILE), 0);
    assert_eq!(core.held_refs(binding, link), 0);
    assert_eq!(core.open_handles(binding), 0);
    assert_eq!(core.open_requests(binding), [] as [RequestId; 0]);
    assert_eq!(core.layer_faults(binding), 0);

    peer.send_request(destroy_frame(13));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 13));
    let ended = handle.join().unwrap();
    assert_eq!(ended.reason, EndReason::Destroy);
    assert!(ended.negotiated.is_some());
    assert_eq!(core.held_refs(binding, ROOT), 0);
    assert_eq!(core.open_handles(binding), 0);
    assert_eq!(core.open_requests(binding), [] as [RequestId; 0]);
}

#[test]
fn init_reply_sets_driver_limits() {
    let (_, _, _, peer, handle) = setup_basic_tree();
    // Kernel offers max_readahead 131_072; the driver must settle 0, 64, 48, MAX_DATA, 1.
    let flags = u32::try_from(INIT_EXT.bits()).unwrap();
    peer.send_request(init_frame(1, 46, flags, 1 << 6));
    let reply = peer.recv_reply();
    assert_eq!(reply_header(&reply), (80, 0, 1));

    // Offsets after the 16-byte reply header follow fuse_init_out (docs/specs/fuse-codec.md 5.1).
    let max_readahead = u32::from_le_bytes(reply[24..28].try_into().unwrap());
    let max_background = u16::from_le_bytes(reply[32..34].try_into().unwrap());
    let congestion_threshold = u16::from_le_bytes(reply[34..36].try_into().unwrap());
    let max_write = u32::from_le_bytes(reply[36..40].try_into().unwrap());
    let time_gran = u32::from_le_bytes(reply[40..44].try_into().unwrap());
    assert_eq!(max_readahead, 0);
    assert_eq!(max_background, 64);
    assert_eq!(congestion_threshold, 48);
    assert_eq!(max_write, MAX_DATA);
    assert_eq!(time_gran, 1);

    peer.send_request(destroy_frame(2));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 2));
    assert_eq!(handle.join().unwrap().reason, EndReason::Destroy);
}

#[test]
fn large_setxattr_answers_not_supported_and_next_request_works() {
    let (_, _, _, peer, handle) = setup_basic_tree();
    negotiate_default(&peer);

    let value = vec![b'x'; 65_536];
    let xattr = setxattr_frame(2, 1, 1000, b"user.ironafs_probe", &value);
    peer.send_request(xattr);
    assert_eq!(
        reply_header(&peer.recv_reply()),
        (16, -Errno::EOPNOTSUPP.get(), 2)
    );

    peer.send_request(getattr_frame(3, 1, 1000, None));
    assert_eq!(reply_header(&peer.recv_reply()), (120, 0, 3));

    let offered = peer
        .device()
        .min_receive_buffer()
        .expect("device receive must have been called");
    let expected_min = usize::try_from(MAX_DATA).unwrap() + 4096;
    assert!(
        offered >= expected_min,
        "receive buffer {offered} is smaller than {expected_min}"
    );

    peer.send_request(destroy_frame(4));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 4));
    assert_eq!(handle.join().unwrap().reason, EndReason::Destroy);
}

#[test]
fn out_of_order_completions_match_their_own_requests() {
    let (core, binding, attachment, peer, handle) = setup_basic_tree();
    negotiate_default(&peer);

    core.hold_requests(binding, true);
    peer.send_request(getattr_frame(2, 1, 1000, None));
    peer.send_request(lookup_frame(3, 1, 1000, b"hello.txt"));
    peer.send_request(opendir_frame(4, 1, 1000, 0));
    attachment.wait_open_requests(3);

    // Release in reverse order: 4, then 3, then 2.
    assert_eq!(
        core.submit_held(binding, RequestId(4)),
        ironafs_test_support::SubmitOutcome::Delivered
    );
    let r4 = peer.recv_reply();
    assert_eq!(reply_header(&r4), (32, 0, 4));
    let dir_fh = u64::from_le_bytes(r4[16..24].try_into().unwrap());

    assert_eq!(
        core.submit_held(binding, RequestId(3)),
        ironafs_test_support::SubmitOutcome::Delivered
    );
    let r3 = peer.recv_reply();
    assert_eq!(reply_header(&r3), (144, 0, 3));

    assert_eq!(
        core.submit_held(binding, RequestId(2)),
        ironafs_test_support::SubmitOutcome::Delivered
    );
    let r2 = peer.recv_reply();
    assert_eq!(reply_header(&r2), (120, 0, 2));

    core.hold_requests(binding, false);
    peer.send_request(releasedir_frame(5, 1, dir_fh));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 5));
    peer.send_request(destroy_frame(6));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 6));
    assert_eq!(handle.join().unwrap().reason, EndReason::Destroy);
}

#[test]
fn interrupt_of_held_read_answers_once_with_eintr() {
    let (core, binding, attachment, peer, handle) = setup_basic_tree();
    negotiate_default(&peer);

    peer.send_request(lookup_frame(2, 1, 1000, b"hello.txt"));
    assert_eq!(reply_header(&peer.recv_reply()).1, 0);
    peer.send_request(open_frame(3, FILE.0, 1000, 0));
    let open_reply = peer.recv_reply();
    let fh = u64::from_le_bytes(open_reply[16..24].try_into().unwrap());

    core.hold_requests(binding, true);
    peer.send_request(read_frame(4, FILE.0, 1000, fh, 0, 64));
    attachment.wait_open_requests(1);

    peer.send_request(interrupt_frame(5, 4));
    assert_eq!(
        reply_header(&peer.recv_reply()),
        (16, -Errno::EINTR.get(), 4)
    );

    // A second request confirms no duplicate reply was emitted for unique 4.
    core.hold_requests(binding, false);
    peer.send_request(release_frame(6, FILE.0, fh));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 6));
    peer.send_request(destroy_frame(7));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 7));
    assert_eq!(handle.join().unwrap().reason, EndReason::Destroy);
}

#[test]
fn full_core_table_answers_eagain_and_later_request_succeeds() {
    let (core, binding, attachment, peer, handle) = setup_basic_tree();
    core.set_max_open_requests(1);
    negotiate_default(&peer);

    core.hold_requests(binding, true);
    peer.send_request(getattr_frame(2, 1, 1000, None));
    attachment.wait_open_requests(1);

    peer.send_request(getattr_frame(3, 1, 1000, None));
    assert_eq!(
        reply_header(&peer.recv_reply()),
        (16, -Errno::EAGAIN.get(), 3)
    );
    assert_eq!(core.busy_refusals(binding), 1);

    core.hold_requests(binding, false);
    let _ = core.submit_held(binding, RequestId(2));
    assert_eq!(reply_header(&peer.recv_reply()), (120, 0, 2));

    peer.send_request(getattr_frame(4, 1, 1000, None));
    assert_eq!(reply_header(&peer.recv_reply()), (120, 0, 4));

    peer.send_request(destroy_frame(5));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 5));
    assert_eq!(handle.join().unwrap().reason, EndReason::Destroy);
}

#[test]
fn release_right_after_read_preserves_read_answer() {
    let (core, binding, _, peer, handle) = setup_basic_tree();
    negotiate_default(&peer);

    peer.send_request(lookup_frame(2, 1, 1000, b"hello.txt"));
    assert_eq!(reply_header(&peer.recv_reply()).1, 0);
    peer.send_request(open_frame(3, FILE.0, 1000, 0));
    let fh = u64::from_le_bytes(peer.recv_reply()[16..24].try_into().unwrap());

    // Queue READ and RELEASE back-to-back without waiting between them.
    peer.send_request(read_frame(4, FILE.0, 1000, fh, 0, 64));
    peer.send_request(release_frame(5, FILE.0, fh));

    let first = peer.recv_reply();
    let second = peer.recv_reply();
    let (read_reply, rel_reply) = if reply_header(&first).2 == 4 {
        (first, second)
    } else {
        (second, first)
    };
    assert_eq!(reply_header(&read_reply).1, 0);
    assert_eq!(&read_reply[16..], FILE_BYTES);
    assert_eq!(reply_header(&rel_reply), (16, 0, 5));
    assert_eq!(core.open_handles(binding), 0);

    peer.send_request(destroy_frame(6));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 6));
    assert_eq!(handle.join().unwrap().reason, EndReason::Destroy);
}

#[test]
fn unsent_lookup_reply_leaves_no_reference() {
    let (core, binding, _, peer, handle) = setup_basic_tree();
    negotiate_default(&peer);

    let failed = Gate::new();
    peer.device().arm_send_hook(
        2,
        SendHook::Fail {
            error: io::Error::from(io::ErrorKind::NotFound),
            triggered: Arc::clone(&failed),
        },
    );
    peer.send_request(lookup_frame(2, 1, 1000, b"hello.txt"));
    failed.wait("lookup ENOENT send");

    // Synchronize past the answerer's undo forget with a follow-up request.
    peer.send_request(getattr_frame(3, 1, 1000, None));
    assert_eq!(reply_header(&peer.recv_reply()), (120, 0, 3));
    assert_eq!(core.held_refs(binding, FILE), 0);
    assert_eq!(core.held_refs(binding, ROOT), 1);

    peer.send_request(destroy_frame(4));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 4));
    assert_eq!(handle.join().unwrap().reason, EndReason::Destroy);
}

#[test]
fn unsent_open_and_opendir_replies_leave_no_handle() {
    let (core, binding, _, peer, handle) = setup_basic_tree();
    negotiate_default(&peer);

    peer.send_request(lookup_frame(2, 1, 1000, b"hello.txt"));
    assert_eq!(reply_header(&peer.recv_reply()).1, 0);

    let open_failed = Gate::new();
    peer.device().arm_send_hook(
        3,
        SendHook::Fail {
            error: io::Error::from(io::ErrorKind::NotFound),
            triggered: Arc::clone(&open_failed),
        },
    );
    peer.send_request(open_frame(3, FILE.0, 1000, 0));
    open_failed.wait("open ENOENT send");

    let opendir_failed = Gate::new();
    peer.device().arm_send_hook(
        4,
        SendHook::Fail {
            error: io::Error::from(io::ErrorKind::NotFound),
            triggered: Arc::clone(&opendir_failed),
        },
    );
    peer.send_request(opendir_frame(4, 1, 1000, 0));
    opendir_failed.wait("opendir ENOENT send");

    peer.send_request(getattr_frame(5, 1, 1000, None));
    assert_eq!(reply_header(&peer.recv_reply()), (120, 0, 5));
    assert_eq!(core.open_handles(binding), 0);

    peer.send_request(destroy_frame(6));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 6));
    assert_eq!(handle.join().unwrap().reason, EndReason::Destroy);
}

#[test]
fn peer_close_while_requests_held_returns_ok() {
    let (core, binding, attachment, peer, handle) = setup_basic_tree();
    negotiate_default(&peer);

    core.hold_requests(binding, true);
    peer.send_request(getattr_frame(2, 1, 1000, None));
    peer.send_request(lookup_frame(3, 1, 1000, b"hello.txt"));
    attachment.wait_open_requests(2);

    drop(peer);
    let ended = handle.join().unwrap();
    assert_eq!(ended.reason, EndReason::Eof);
    assert_eq!(core.open_requests(binding), [] as [RequestId; 0]);
    assert_eq!(core.held_refs(binding, ROOT), 0);
}

#[test]
fn unknown_node_guessed_handle_and_wrong_kind_answer_stale() {
    let (_, _, _, peer, handle) = setup_basic_tree();
    negotiate_default(&peer);

    // Unknown node and node 0.
    peer.send_request(getattr_frame(2, 9999, 1000, None));
    assert_eq!(
        reply_header(&peer.recv_reply()),
        (16, -Errno::ESTALE.get(), 2)
    );
    peer.send_request(getattr_frame(3, 0, 1000, None));
    assert_eq!(
        reply_header(&peer.recv_reply()),
        (16, -Errno::ESTALE.get(), 3)
    );

    // Guessed handles: GETATTR/STATX/READ/READDIR answer ESTALE; RELEASE answers ok.
    peer.send_request(getattr_frame(4, 1, 1000, Some(77)));
    assert_eq!(
        reply_header(&peer.recv_reply()),
        (16, -Errno::ESTALE.get(), 4)
    );
    peer.send_request(statx_frame(5, 1, 1000, Some(77)));
    assert_eq!(
        reply_header(&peer.recv_reply()),
        (16, -Errno::ESTALE.get(), 5)
    );
    peer.send_request(read_frame(6, 1, 1000, 77, 0, 64));
    assert_eq!(
        reply_header(&peer.recv_reply()),
        (16, -Errno::ESTALE.get(), 6)
    );
    peer.send_request(release_frame(7, 1, 77));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 7));

    // Open one file handle and one directory handle and cross-check kinds.
    peer.send_request(lookup_frame(8, 1, 1000, b"hello.txt"));
    assert_eq!(reply_header(&peer.recv_reply()).1, 0);
    peer.send_request(open_frame(9, FILE.0, 1000, 0));
    let file_fh = u64::from_le_bytes(peer.recv_reply()[16..24].try_into().unwrap());
    peer.send_request(opendir_frame(10, 1, 1000, 0));
    let dir_fh = u64::from_le_bytes(peer.recv_reply()[16..24].try_into().unwrap());

    // Wrong kind answers ESTALE and leaves the slot intact.
    peer.send_request(readdir_frame(11, FILE.0, 1000, file_fh, 0, 4096));
    assert_eq!(
        reply_header(&peer.recv_reply()),
        (16, -Errno::ESTALE.get(), 11)
    );
    peer.send_request(releasedir_frame(12, FILE.0, file_fh));
    assert_eq!(
        reply_header(&peer.recv_reply()),
        (16, -Errno::ESTALE.get(), 12)
    );
    peer.send_request(read_frame(13, 1, 1000, dir_fh, 0, 64));
    assert_eq!(
        reply_header(&peer.recv_reply()),
        (16, -Errno::ESTALE.get(), 13)
    );
    peer.send_request(release_frame(14, 1, dir_fh));
    assert_eq!(
        reply_header(&peer.recv_reply()),
        (16, -Errno::ESTALE.get(), 14)
    );

    // Both handles are still usable; GETATTR/STATX accept directory handles too.
    peer.send_request(getattr_frame(15, 1, 1000, Some(dir_fh)));
    assert_eq!(reply_header(&peer.recv_reply()), (120, 0, 15));
    peer.send_request(statx_frame(16, 1, 1000, Some(dir_fh)));
    assert_eq!(reply_header(&peer.recv_reply()), (304, 0, 16));
    peer.send_request(read_frame(17, FILE.0, 1000, file_fh, 0, 64));
    assert_eq!(&peer.recv_reply()[16..], FILE_BYTES);

    peer.send_request(destroy_frame(18));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 18));
    assert_eq!(handle.join().unwrap().reason, EndReason::Destroy);
}

#[test]
fn two_users_get_their_own_rights_and_bytes() {
    let (core, _, _, peer, handle) = setup_basic_tree();
    core.script_context(Attestation::FuseUid { uid: 1000 }, ContextId(1));
    core.script_context(Attestation::FuseUid { uid: 2000 }, ContextId(2));
    core.script_file_bytes(FILE, ContextId(1), b"alice-data".to_vec())
        .unwrap();
    core.script_access(FILE, ContextId(2), AccessMask::from_bits(0).unwrap());
    negotiate_default(&peer);

    // User 1000 looks up, opens and reads its bytes.
    peer.send_request(lookup_frame(2, 1, 1000, b"hello.txt"));
    assert_eq!(reply_header(&peer.recv_reply()).1, 0);
    peer.send_request(open_frame(3, FILE.0, 1000, 0));
    let fh = u64::from_le_bytes(peer.recv_reply()[16..24].try_into().unwrap());
    peer.send_request(read_frame(4, FILE.0, 1000, fh, 0, 64));
    assert_eq!(&peer.recv_reply()[16..], b"alice-data");

    // User 2000 has no read right on FILE: ACCESS and OPEN both answer EACCES.
    peer.send_request(lookup_frame(5, 1, 2000, b"hello.txt"));
    assert_eq!(reply_header(&peer.recv_reply()).1, 0);
    peer.send_request(access_frame(6, FILE.0, 2000, 4));
    assert_eq!(
        reply_header(&peer.recv_reply()),
        (16, -Errno::EACCES.get(), 6)
    );
    peer.send_request(open_frame(7, FILE.0, 2000, 0));
    assert_eq!(
        reply_header(&peer.recv_reply()),
        (16, -Errno::EACCES.get(), 7)
    );

    peer.send_request(destroy_frame(8));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 8));
    assert_eq!(handle.join().unwrap().reason, EndReason::Destroy);
}

#[test]
fn forget_and_interrupt_are_served_while_core_table_is_full() {
    let (core, binding, attachment, peer, handle) = setup_basic_tree();
    core.set_max_open_requests(1);
    negotiate_default(&peer);

    peer.send_request(lookup_frame(2, 1, 1000, b"hello.txt"));
    assert_eq!(reply_header(&peer.recv_reply()).1, 0);
    assert_eq!(core.held_refs(binding, FILE), 1);

    core.hold_requests(binding, true);
    peer.send_request(getattr_frame(3, 1, 1000, None));
    attachment.wait_open_requests(1);

    // Confirm table is full.
    peer.send_request(getattr_frame(4, 1, 1000, None));
    assert_eq!(
        reply_header(&peer.recv_reply()),
        (16, -Errno::EAGAIN.get(), 4)
    );

    // FORGET and INTERRUPT both pass while the table is full.
    peer.send_request(forget_frame(5, FILE.0, 1));
    peer.send_request(interrupt_frame(6, 3));
    assert_eq!(
        reply_header(&peer.recv_reply()),
        (16, -Errno::EINTR.get(), 3)
    );
    assert_eq!(core.held_refs(binding, FILE), 0);

    peer.send_request(destroy_frame(7));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 7));
    assert_eq!(handle.join().unwrap().reason, EndReason::Destroy);
}

#[test]
fn read_and_release_before_open_send_returns_succeed() {
    let (core, binding, attachment, peer, handle) = setup_basic_tree();
    negotiate_default(&peer);

    peer.send_request(lookup_frame(2, 1, 1000, b"hello.txt"));
    assert_eq!(reply_header(&peer.recv_reply()).1, 0);

    let entered = Gate::new();
    let release = Gate::new();
    peer.device().arm_send_hook(
        3,
        SendHook::PauseThen {
            entered: Arc::clone(&entered),
            release: Arc::clone(&release),
            error: None,
        },
    );
    peer.send_request(open_frame(3, FILE.0, 1000, 0));
    entered.wait("open send entered");

    // Both READ and RELEASE are processed by the reader while OPEN's send is still paused.
    peer.send_request(read_frame(4, FILE.0, 1000, 1, 0, 64));
    peer.send_request(release_frame(5, FILE.0, 1));
    attachment.wait_open_handles(0);
    release.open();

    let mut seen = [false; 3];
    for _ in 0..3 {
        let reply = peer.recv_reply();
        let (_, err, unique) = reply_header(&reply);
        assert_eq!(err, 0, "unique {unique}");
        match unique {
            3 => seen[0] = true,
            4 => {
                assert_eq!(&reply[16..], FILE_BYTES);
                seen[1] = true;
            }
            5 => seen[2] = true,
            other => panic!("unexpected unique {other}"),
        }
    }
    assert_eq!(seen, [true, true, true]);
    assert_eq!(core.open_handles(binding), 0);

    peer.send_request(destroy_frame(6));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 6));
    assert_eq!(handle.join().unwrap().reason, EndReason::Destroy);
}

#[test]
fn failed_open_send_while_read_in_flight_defers_undo() {
    let (core, binding, attachment, peer, handle) = setup_basic_tree();
    negotiate_default(&peer);

    peer.send_request(lookup_frame(2, 1, 1000, b"hello.txt"));
    assert_eq!(reply_header(&peer.recv_reply()).1, 0);

    let open_entered = Gate::new();
    let open_release = Gate::new();
    peer.device().arm_send_hook(
        3,
        SendHook::PauseThen {
            entered: Arc::clone(&open_entered),
            release: Arc::clone(&open_release),
            error: Some(io::Error::from(io::ErrorKind::NotFound)),
        },
    );
    let read_entered = Gate::new();
    let read_release = Gate::new();
    attachment.arm_read_pause(Arc::clone(&read_entered), Arc::clone(&read_release));

    peer.send_request(open_frame(3, FILE.0, 1000, 0));
    open_entered.wait("open send entered");
    peer.send_request(read_frame(4, FILE.0, 1000, 1, 0, 64));
    read_entered.wait("core.read entered");

    let polls_before = attachment.completion_poll_count();
    open_release.open();
    attachment.wait_completion_polls_above(polls_before);
    read_release.open();

    let read_reply = peer.recv_reply();
    assert_eq!(reply_header(&read_reply).2, 4);
    assert_eq!(&read_reply[16..], FILE_BYTES);

    // Handle 1 was removed and released by the reader's deferred undo.
    peer.send_request(read_frame(5, FILE.0, 1000, 1, 0, 64));
    assert_eq!(
        reply_header(&peer.recv_reply()),
        (16, -Errno::ESTALE.get(), 5)
    );
    assert_eq!(core.open_handles(binding), 0);

    peer.send_request(destroy_frame(6));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 6));
    assert_eq!(handle.join().unwrap().reason, EndReason::Destroy);
}

#[test]
fn special_node_lookup_fails_with_eio_and_leaves_no_reference() {
    let (core, binding, _, peer, handle) = setup_basic_tree();
    let special = NodeId(3);
    core.script_special(make_attrs(special, NodeKind::Special, 0o600))
        .unwrap();
    core.script_link(ROOT, Name::new(b"dev0").unwrap(), special)
        .unwrap();
    negotiate_default(&peer);

    // READDIR shows dev0 with type 0 (unknown), never a device type.
    peer.send_request(opendir_frame(2, 1, 1000, 0));
    let dir_fh = u64::from_le_bytes(peer.recv_reply()[16..24].try_into().unwrap());
    peer.send_request(readdir_frame(3, 1, 1000, dir_fh, 0, 4096));
    let entries = parse_dirents(&peer.recv_reply());
    let dev_entry = entries.iter().find(|entry| entry.3 == b"dev0").unwrap();
    assert_eq!(dev_entry.2, 0);

    // LOOKUP of the special node fails with EIO and drops its core reference.
    peer.send_request(lookup_frame(4, 1, 1000, b"dev0"));
    assert_eq!(reply_header(&peer.recv_reply()), (16, -Errno::EIO.get(), 4));
    assert_eq!(core.held_refs(binding, special), 0);

    peer.send_request(destroy_frame(5));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 5));
    assert_eq!(handle.join().unwrap().reason, EndReason::Destroy);
}

#[test]
fn setuid_and_setgid_bits_are_never_shown() {
    let (core, _, _, peer, handle) = setup_basic_tree();
    let suid = NodeId(4);
    core.script_file(make_attrs(suid, NodeKind::File, 0o6755), b"bin".to_vec())
        .unwrap();
    core.script_link(ROOT, Name::new(b"suid").unwrap(), suid)
        .unwrap();
    negotiate_default(&peer);

    peer.send_request(lookup_frame(2, 1, 1000, b"suid"));
    let entry = peer.recv_reply();
    assert_eq!(
        u32::from_le_bytes(entry[116..120].try_into().unwrap()),
        0o100_755
    );

    peer.send_request(getattr_frame(3, suid.0, 1000, None));
    let attr = peer.recv_reply();
    assert_eq!(
        u32::from_le_bytes(attr[92..96].try_into().unwrap()),
        0o100_755
    );

    peer.send_request(statx_frame(4, suid.0, 1000, None));
    let statx = peer.recv_reply();
    assert_eq!(
        u16::from_le_bytes(statx[76..78].try_into().unwrap()),
        0o100_755
    );

    peer.send_request(destroy_frame(5));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 5));
    assert_eq!(handle.join().unwrap().reason, EndReason::Destroy);
}

#[test]
fn destroy_while_requests_held_returns_ok() {
    let (core, binding, attachment, peer, handle) = setup_basic_tree();
    negotiate_default(&peer);

    core.hold_requests(binding, true);
    peer.send_request(getattr_frame(2, 1, 1000, None));
    attachment.wait_open_requests(1);

    peer.send_request(destroy_frame(3));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 3));
    let ended = handle.join().unwrap();
    assert_eq!(ended.reason, EndReason::Destroy);
    assert_eq!(core.open_requests(binding), [] as [RequestId; 0]);
}

#[test]
fn reader_enodev_on_immediate_reply_ends_cleanly() {
    let (core, binding, _, peer, handle) = setup_basic_tree();
    negotiate_default(&peer);

    let failed = Gate::new();
    peer.device().arm_send_hook(
        2,
        SendHook::Fail {
            error: io::Error::from_raw_os_error(ENODEV_CODE),
            triggered: Arc::clone(&failed),
        },
    );
    peer.send_request(statfs_frame(2, 1));
    failed.wait("reader ENODEV send");

    let ended = handle.join().unwrap();
    assert_eq!(ended.reason, EndReason::DeviceGone);
    assert!(ended.negotiated.is_some());
    assert_eq!(core.held_refs(binding, ROOT), 0);
    assert_eq!(core.open_requests(binding), [] as [RequestId; 0]);
}

#[test]
fn reader_enodev_on_init_reply_ends_cleanly() {
    let (core, binding, _, peer, handle) = setup_basic_tree();

    let failed = Gate::new();
    peer.device().arm_send_hook(
        1,
        SendHook::Fail {
            error: io::Error::from_raw_os_error(ENODEV_CODE),
            triggered: Arc::clone(&failed),
        },
    );
    let flags = u32::try_from(INIT_EXT.bits()).unwrap();
    peer.send_request(init_frame(1, 46, flags, 1 << 6));
    failed.wait("init ENODEV send");

    let ended = handle.join().unwrap();
    assert_eq!(ended.reason, EndReason::DeviceGone);
    assert!(ended.offered.is_some());
    assert!(ended.negotiated.is_some());
    assert_eq!(core.held_refs(binding, ROOT), 0);
    assert_eq!(core.open_requests(binding), [] as [RequestId; 0]);
}

#[test]
fn fatal_answerer_error_while_read_holds_handle_drops_cap_without_release() {
    let (core, binding, attachment, peer, handle) = setup_basic_tree();
    negotiate_default(&peer);

    peer.send_request(lookup_frame(2, 1, 1000, b"hello.txt"));
    assert_eq!(reply_header(&peer.recv_reply()).1, 0);
    peer.send_request(open_frame(3, FILE.0, 1000, 0));
    let fh = u64::from_le_bytes(peer.recv_reply()[16..24].try_into().unwrap());

    core.hold_requests(binding, true);
    peer.send_request(getattr_frame(4, 1, 1000, None));
    attachment.wait_open_requests(1);

    let send_failed = Gate::new();
    peer.device().arm_send_hook(
        4,
        SendHook::Fail {
            error: io::Error::new(io::ErrorKind::BrokenPipe, "broken"),
            triggered: Arc::clone(&send_failed),
        },
    );
    let read_entered = Gate::new();
    let read_release = Gate::new();
    attachment.arm_read_pause(Arc::clone(&read_entered), Arc::clone(&read_release));

    peer.send_request(read_frame(5, FILE.0, 1000, fh, 0, 64));
    read_entered.wait("core.read entered");

    assert_eq!(
        core.submit_held(binding, RequestId(4)),
        ironafs_test_support::SubmitOutcome::Delivered
    );
    send_failed.wait("fatal send error");
    attachment.wait_detached();

    read_release.open();
    assert!(matches!(handle.join(), Err(DriverError::Send(_))));
    assert_eq!(attachment.release_calls(), 0);
    assert_eq!(core.open_handles(binding), 0);
    assert_eq!(core.open_requests(binding), [] as [RequestId; 0]);
    assert_eq!(core.layer_faults(binding), 0);
}

#[test]
fn fatal_send_error_detaches_and_ends_both_threads() {
    let (_, _, attachment, peer, handle) = setup_basic_tree();
    negotiate_default(&peer);

    let failed = Gate::new();
    peer.device().arm_send_hook(
        2,
        SendHook::Fail {
            error: io::Error::new(io::ErrorKind::BrokenPipe, "broken"),
            triggered: Arc::clone(&failed),
        },
    );
    peer.send_request(getattr_frame(2, 1, 1000, None));
    failed.wait("fatal send error");
    attachment.wait_detached();

    // Host aborts/unmounts the device to wake reader from receive.
    drop(peer);
    assert!(matches!(handle.join(), Err(DriverError::Send(_))));
}

#[test]
fn short_send_error_is_fatal() {
    let (_, _, attachment, peer, handle) = setup_basic_tree();
    negotiate_default(&peer);

    let failed = Gate::new();
    peer.device().arm_send_hook(
        2,
        SendHook::ShortWrite {
            written: 4,
            triggered: Arc::clone(&failed),
        },
    );
    peer.send_request(getattr_frame(2, 1, 1000, None));
    failed.wait("short send");
    attachment.wait_detached();
    drop(peer);
    assert!(matches!(
        handle.join(),
        Err(DriverError::ShortSend {
            expected: 120,
            written: 4
        })
    ));
}

#[test]
fn init_never_offers_direct_io_allow_mmap() {
    let (_, _, _, peer, handle) = setup_basic_tree();
    let offer_low = u32::MAX;
    let offer_high = u32::try_from(u64::MAX >> 32).unwrap();
    peer.send_request(init_frame(1, 46, offer_low, offer_high));
    let reply = peer.recv_reply();
    assert_eq!(reply_header(&reply), (80, 0, 1));
    let flags_low = u32::from_le_bytes(reply[28..32].try_into().unwrap());
    let flags_high = u32::from_le_bytes(reply[48..52].try_into().unwrap());
    let selected = u64::from(flags_low) | (u64::from(flags_high) << 32);
    assert_eq!(selected & DIRECT_IO_ALLOW_MMAP.bits(), 0);
    assert_eq!(selected & NEVER.bits(), 0);
    assert_eq!(selected, ALLOWED.bits());

    peer.send_request(destroy_frame(2));
    assert_eq!(reply_header(&peer.recv_reply()), (16, 0, 2));
    let ended = handle.join().unwrap();
    let negotiated = ended.negotiated.unwrap();
    assert_eq!(negotiated.flags(), ALLOWED);
    assert!(negotiated.flags().contains(INIT_EXT));
}

struct UnusedDevice;

impl Device for UnusedDevice {
    fn receive(&self, _buffer: &mut [u8]) -> io::Result<usize> {
        panic!("serve must refuse root id 0 before reading from the device");
    }

    fn send(&self, _reply: &[u8]) -> io::Result<usize> {
        panic!("serve must refuse root id 0 before writing to the device");
    }
}

struct ZeroRootAttachment {
    core: ScriptedCore,
    binding: BindingId,
}

impl Attachment for ZeroRootAttachment {
    fn core(&self) -> &dyn Core {
        &self.core
    }

    fn binding(&self) -> BindingId {
        self.binding
    }

    fn root(&self) -> NodeId {
        NodeId(0)
    }

    fn ingress(&self, _request: RequestId) -> Result<Ingress, VfsError> {
        Err(VfsError::TimedOut)
    }

    fn attest(&self, _uid: u32) -> Result<CallerCap, VfsError> {
        Err(VfsError::Access)
    }

    fn next_completion(&self) -> Option<(RequestId, Completion)> {
        None
    }

    fn detach(&self) {}
}

#[test]
fn root_id_zero_is_refused_before_reading_device() {
    let core = ScriptedCore::new(1);
    let binding = core.attach();
    let attachment = ZeroRootAttachment { core, binding };
    assert!(matches!(
        serve(&UnusedDevice, &attachment),
        Err(DriverError::InvalidRoot)
    ));
}
