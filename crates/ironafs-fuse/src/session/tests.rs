// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for a connection's codec state (fuse-codec.md 5.6, point 3).

use ironafs_vfs::Name;

use super::{FinishError, Session};
use crate::errno::Errno;
use crate::init::InitConfig;
use crate::reply::{DirEntry, EncodeError, InitAnswer, Kind, Listing, ReplyTo, shape};
use crate::request::{DecodeError, Malformed, Request};

/// A request with this opcode, unique and body, on node 1 from process 0.
fn frame(opcode: u32, unique: u64, body: &[u8]) -> Vec<u8> {
    frame_from(opcode, unique, 1, 0, body)
}

/// A request for this node from this process.
fn frame_from(opcode: u32, unique: u64, nodeid: u64, pid: u32, body: &[u8]) -> Vec<u8> {
    let len = u32::try_from(40 + body.len()).unwrap();
    [
        &len.to_le_bytes()[..],
        &opcode.to_le_bytes(),
        &unique.to_le_bytes(),
        &nodeid.to_le_bytes(),
        &[0; 8], // uid, gid
        &pid.to_le_bytes(),
        &[0; 4], // total_extlen, padding
        body,
    ]
    .concat()
}

/// An INIT at 7.`minor` with no flags.
fn init(unique: u64, minor: u32) -> Vec<u8> {
    let body = [7u32, minor, 4096, 0].map(u32::to_le_bytes).concat();
    frame(26, unique, &body)
}

fn config() -> InitConfig {
    InitConfig::new(4096, 131_072, 12, 9, 1).unwrap()
}

/// A session whose INIT at 7.`minor` was answered and finished.
pub(crate) fn ready(minor: u32) -> Session {
    let mut session = Session::new();
    let bytes = init(1, minor);
    let Ok((_, Request::Init { reply })) = session.decode(&bytes) else {
        panic!("init refused");
    };
    let (reply, answer) = reply.answer(&config());
    assert!(matches!(answer, InitAnswer::Ready(_)));
    session.finish(reply).unwrap();
    session
}

#[track_caller]
fn refused(session: &mut Session, bytes: &[u8]) -> Malformed {
    match session.decode(bytes) {
        Err(DecodeError::Request(error)) => error.malformed,
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_frame_decoded_twice_is_refused_the_second_time() {
    let mut session = ready(40);
    let getattr = frame(3, 9, &[0; 16]);
    let Ok((_, Request::Getattr { reply, .. })) = session.decode(&getattr) else {
        panic!("first decode refused");
    };
    match session.decode(&getattr) {
        Err(DecodeError::Request(error)) => {
            assert_eq!(error.malformed, Malformed::DuplicateUnique);
            assert_eq!(error.errno(), None);
            assert_eq!(error.into_reply(), None);
        }
        other => panic!("second decode not refused: {other:?}"),
    }
    // Once the first is answered, the id may come again.
    session.finish(reply.error(crate::Errno::EIO)).unwrap();
    assert!(session.decode(&getattr).is_ok());
}

#[test]
fn a_duplicate_of_a_refused_request_is_refused_too() {
    let mut session = ready(40);
    let short = frame(3, 9, &[0; 15]);
    assert!(matches!(
        refused(&mut session, &short),
        Malformed::BodyLength { .. }
    ));
    assert_eq!(refused(&mut session, &short), Malformed::DuplicateUnique);
}

#[test]
fn requests_without_a_reply_take_no_id() {
    let mut session = ready(40);
    let forget = frame(2, 9, &3u64.to_le_bytes());
    assert!(session.decode(&forget).is_ok());
    assert!(session.decode(&forget).is_ok());
    assert_eq!(session.pending(), 0);
}

/// A `NOTIFY_REPLY` as a kernel sent it (fuse-codec.md 12.1, FM12), for a
/// file with nothing cached: its `unique` is the notification's tag.
const NOTIFY_REPLY: [u8; 80] = {
    let mut bytes = [0; 80];
    bytes[0] = 80; // len
    bytes[4] = 41; // opcode
    bytes[8] = 0x03; // unique 0x7703
    bytes[9] = 0x77;
    bytes[16] = 3; // nodeid
    bytes[32] = 1; // pid
    bytes
};

#[test]
fn a_notify_reply_takes_no_reply_and_no_id() {
    let mut session = ready(39);
    for _ in 0..2 {
        let (_, request) = session.decode(&NOTIFY_REPLY).unwrap();
        assert_eq!(request, Request::NotifyReply);
        assert_eq!(session.pending(), 0);
    }
    // Refused for its extensions, it is owed nothing either.
    let mut extended = NOTIFY_REPLY;
    extended[36] = 1; // total_extlen
    match session.decode(&extended) {
        Err(DecodeError::Request(error)) => {
            assert_eq!(error.malformed, Malformed::Extensions);
            assert_eq!(error.into_reply(), None);
        }
        other => panic!("not refused: {other:?}"),
    }
    assert_eq!(session.pending(), 0);
    // Refused before INIT, it is still owed nothing.
    let mut session = Session::new();
    match session.decode(&NOTIFY_REPLY) {
        Err(DecodeError::Request(error)) => {
            assert_eq!(error.malformed, Malformed::BeforeInit);
            assert_eq!(error.into_reply(), None);
        }
        other => panic!("not refused: {other:?}"),
    }
    assert_eq!(session.pending(), 0);
}

#[test]
fn finish_refuses_a_reply_of_another_session() {
    let mut first = ready(40);
    let mut second = ready(40);
    let getattr = frame(3, 9, &[0; 16]);
    let Ok((_, Request::Getattr { reply, .. })) = first.decode(&getattr) else {
        panic!("refused");
    };
    assert!(second.decode(&getattr).is_ok());
    assert_eq!(
        second
            .finish(reply.error(crate::Errno::EIO))
            .unwrap_err()
            .error,
        FinishError::OtherSession
    );
    assert_eq!(second.pending(), 1);
}

#[test]
fn the_phase_moves_only_when_a_settled_init_is_finished() {
    let mut session = Session::new();
    let bytes = init(1, 40);
    let Ok((_, Request::Init { reply })) = session.decode(&bytes) else {
        panic!("init refused");
    };
    let (reply, _) = reply.answer(&config());
    // Before the reply is finished, the session still awaits INIT.
    assert_eq!(session.minor(), None);
    assert_eq!(
        refused(&mut session, &frame(3, 2, &[0; 16])),
        Malformed::BeforeInit
    );
    session.finish(reply).unwrap();
    assert_eq!(session.minor(), Some(40));
}

#[test]
fn init_answers_in_the_shape_its_major_allows() {
    // Major 7: the INIT reply.
    let mut session = Session::new();
    let bytes = init(1, 46);
    let Ok((_, Request::Init { reply })) = session.decode(&bytes) else {
        panic!("refused");
    };
    let (reply, answer) = reply.answer(&config());
    assert!(matches!(answer, InitAnswer::Ready(negotiated) if negotiated.minor() == 46));
    assert_eq!(session.finish(reply).unwrap().len(), 80);

    // A newer major: the major alone, and the session still awaits INIT.
    let mut session = Session::new();
    let bytes = frame(26, 1, &8u32.to_le_bytes());
    let Ok((_, Request::Init { reply })) = session.decode(&bytes) else {
        panic!("refused");
    };
    let (reply, answer) = reply.answer(&config());
    assert_eq!(answer, InitAnswer::NewInitAwaited);
    let written = session.finish(reply).unwrap();
    assert_eq!(written.len(), 20);
    assert_eq!(written[16..20], 7u32.to_le_bytes());
    assert_eq!(session.minor(), None);

    // Below the floor: EPROTO.
    let mut session = Session::new();
    let bytes = init(1, 22);
    let Ok((_, Request::Init { reply })) = session.decode(&bytes) else {
        panic!("refused");
    };
    let (reply, answer) = reply.answer(&config());
    assert!(matches!(answer, InitAnswer::Refused(_)));
    let written = session.finish(reply).unwrap();
    assert_eq!(written[4..8], (-71i32).to_le_bytes());
    assert_eq!(session.minor(), None);
}

#[test]
fn statx_needs_7_39() {
    let body = [0u8; 24];
    let mut session = ready(38);
    let statx = frame(52, 9, &body);
    match session.decode(&statx) {
        Err(DecodeError::Request(error)) => {
            assert_eq!(error.malformed, Malformed::AboveMinor);
            assert_eq!(error.errno(), Some(crate::Errno::EOPNOTSUPP));
        }
        other => panic!("not refused: {other:?}"),
    }
    let mut session = ready(39);
    assert!(matches!(
        session.decode(&statx),
        Ok((_, Request::Statx { .. }))
    ));
}

#[test]
fn a_second_init_while_one_is_pending_is_refused() {
    let mut session = Session::new();
    let first = init(1, 40);
    let second = init(2, 46);
    let Ok((_, Request::Init { reply })) = session.decode(&first) else {
        panic!("first init refused");
    };
    let refusal = match session.decode(&second) {
        Err(DecodeError::Request(error)) => {
            assert_eq!(error.malformed, Malformed::InitPending);
            assert_eq!(error.errno(), Some(crate::Errno::EIO));
            error.into_reply().unwrap()
        }
        other => panic!("second init not refused: {other:?}"),
    };
    // The refusal answers the second INIT and settles nothing.
    session.finish(refusal).unwrap();
    assert_eq!(session.minor(), None);
    assert_eq!(refused(&mut session, &init(3, 46)), Malformed::InitPending);
    let (reply, _) = reply.answer(&config());
    session.finish(reply).unwrap();
    assert_eq!(session.minor(), Some(40));

    // After negotiation a pending refusal does not hold the INIT guard.
    assert_eq!(refused(&mut session, &init(4, 40)), Malformed::InitAgain);
    assert_eq!(refused(&mut session, &init(5, 40)), Malformed::InitAgain);
}

#[test]
fn a_new_init_may_follow_a_finished_major_only_reply() {
    let mut session = Session::new();
    let newer = frame(26, 1, &8u32.to_le_bytes());
    let Ok((_, Request::Init { reply })) = session.decode(&newer) else {
        panic!("refused");
    };
    session.finish(reply.answer(&config()).0).unwrap();
    let Ok((_, Request::Init { reply })) = session.decode(&init(2, 46)) else {
        panic!("the kernel's new init refused");
    };
    session.finish(reply.answer(&config()).0).unwrap();
    assert_eq!(session.minor(), Some(46));
}

#[test]
fn a_no_reply_request_with_a_pending_id_is_refused() {
    let mut session = ready(40);
    assert!(session.decode(&frame(3, 9, &[0; 16])).is_ok());
    let requests: [(u32, &[u8]); 3] = [
        (2, &3u64.to_le_bytes()),
        (36, &5u64.to_le_bytes()),
        (41, &[0; 40]),
    ];
    for (opcode, body) in requests {
        match session.decode(&frame(opcode, 9, body)) {
            Err(DecodeError::Request(error)) => {
                assert_eq!(error.malformed, Malformed::DuplicateUnique, "{opcode}");
                assert_eq!(error.into_reply(), None);
            }
            other => panic!("opcode {opcode} not refused: {other:?}"),
        }
    }
}

#[test]
fn pending_cap_precedes_a_second_init() {
    let mut session = Session::new();
    assert!(matches!(
        session.decode(&init(1, 40)),
        Ok((_, Request::Init { .. }))
    ));
    let cap = u64::try_from(super::MAX_PENDING).unwrap();
    for unique in 2..=cap {
        assert_eq!(
            refused(&mut session, &init(unique, 40)),
            Malformed::InitPending
        );
    }
    assert_eq!(
        refused(&mut session, &init(cap + 1, 40)),
        Malformed::Overloaded
    );
    assert_eq!(session.pending(), super::MAX_PENDING);
}

#[test]
fn a_request_that_is_not_decoded_is_owed_its_refusal() {
    let mut session = ready(39);
    // A WRITE, and a number outside the table.
    for (opcode, unique, errno) in [(16, 9, Errno::EROFS), (4095, 10, Errno::EOPNOTSUPP)] {
        let bytes = frame(opcode, unique, &[]);
        let reply = match session.decode(&bytes) {
            Ok((_, Request::NotDecoded { reply, .. } | Request::Unknown { reply, .. })) => reply,
            other => panic!("opcode {opcode}: {other:?}"),
        };
        assert_eq!(session.pending(), 1, "{opcode}");
        let bytes = session.finish(reply.error(errno)).unwrap();
        assert_eq!(bytes[8..16], u64::to_le_bytes(unique), "{opcode}");
        assert_eq!(session.pending(), 0, "{opcode}");
    }
}

#[test]
fn decode_refuses_past_the_pending_cap() {
    let mut session = ready(40);
    let cap = super::MAX_PENDING;
    assert_eq!(cap, 4096);
    for unique in 0..u64::try_from(cap).unwrap() {
        assert!(session.decode(&frame(3, 1000 + unique, &[0; 16])).is_ok());
    }
    assert_eq!(session.pending(), cap);
    match session.decode(&frame(3, 99, &[0; 16])) {
        Err(DecodeError::Request(error)) => {
            assert_eq!(error.malformed, Malformed::Overloaded);
            assert_eq!(error.into_reply(), None);
        }
        other => panic!("not refused: {other:?}"),
    }
    assert_eq!(session.pending(), cap);
    // A request that takes no reply still decodes.
    assert!(session.decode(&frame(2, 99, &3u64.to_le_bytes())).is_ok());
}

#[test]
fn a_wrong_session_finish_hands_the_reply_back() {
    let mut first = ready(40);
    let mut second = ready(40);
    let getattr = frame(3, 9, &[0; 16]);
    let Ok((_, Request::Getattr { reply, .. })) = first.decode(&getattr) else {
        panic!("refused");
    };
    let refused = second.finish(reply.error(crate::Errno::EIO)).unwrap_err();
    assert_eq!(refused.error, FinishError::OtherSession);
    assert_eq!(first.finish(refused.reply).unwrap().len(), 16);
    assert_eq!(first.pending(), 0);
}

#[test]
fn a_malformed_init_owed_a_reply_holds_the_init_guard() {
    let mut session = Session::new();
    // A malformed INIT: refused, but owed its error reply.
    let malformed = frame(26, 1, &[7, 0, 0, 0, 40, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    let refusal = match session.decode(&malformed) {
        Err(DecodeError::Request(error)) => {
            assert_eq!(error.malformed, Malformed::InitBody);
            error.into_reply().unwrap()
        }
        other => panic!("not refused: {other:?}"),
    };
    // While that reply is owed, a valid INIT is refused too.
    let pending = match session.decode(&init(2, 40)) {
        Err(DecodeError::Request(error)) => {
            assert_eq!(error.malformed, Malformed::InitPending);
            error.into_reply().unwrap()
        }
        other => panic!("second init not refused: {other:?}"),
    };
    session.finish(refusal).unwrap();
    session.finish(pending).unwrap();
    assert_eq!(session.minor(), None);
    // With nothing owed, the kernel's next INIT negotiates.
    let Ok((_, Request::Init { reply })) = session.decode(&init(3, 40)) else {
        panic!("third init refused");
    };
    session.finish(reply.answer(&config()).0).unwrap();
    assert_eq!(session.minor(), Some(40));
}

/// A READDIR of 4,096 bytes as a kernel sent it (fuse-codec.md 12.1): its
/// `flags` are the directory's `open(2)` flags, and only the id, node,
/// handle, offset and calling process differ from one to the next. The
/// process is always 8 here.
fn recorded_readdir(unique: u64, nodeid: u64, offset: u64) -> Vec<u8> {
    let body = [
        &(nodeid + 1000).to_le_bytes()[..], // fh
        &offset.to_le_bytes(),              // offset
        &[0, 0x10, 0, 0],                   // size
        &[0; 12],                           // read_flags, lock_owner
        &[0x00, 0x80, 0x01, 0, 0, 0, 0, 0], // flags, padding
    ]
    .concat();
    frame_from(28, unique, nodeid, 8, &body)
}

/// Decodes a READDIR, returning the offset it asks from and its reply.
#[track_caller]
fn readdir(session: &mut Session, bytes: &[u8]) -> (u64, ReplyTo<shape::Readdir>) {
    let Ok((_, Request::Readdir { read, reply })) = session.decode(bytes) else {
        panic!("readdir refused");
    };
    (read.offset, reply)
}

/// The records a kernel accepted for a directory, a regular file and a
/// symbolic link, and whose entries a program then read back
/// (fuse-codec.md 12.1, FM6).
const RECORDED_RECORDS: [u8; 96] = [
    0x0f, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, // ino 15, off 2
    4, 0, 0, 0, 4, 0, 0, 0, b'a', b's', b'-', b'd', 0, 0, 0, 0, // directory
    0x10, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, // ino 16, off 3
    4, 0, 0, 0, 8, 0, 0, 0, b'a', b's', b'-', b'f', 0, 0, 0, 0, // file
    0x11, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, // ino 17, off 4
    4, 0, 0, 0, 10, 0, 0, 0, b'a', b's', b'-', b'l', 0, 0, 0, 0, // link
];

#[test]
fn a_recorded_readdir_is_answered_with_the_recorded_records() {
    let names = [b"as-d", b"as-f", b"as-l"].map(|name| Name::new(name).unwrap());
    let kinds = [Kind::Directory, Kind::File, Kind::Symlink];
    let mut session = ready(39);
    let (offset, reply) = readdir(&mut session, &recorded_readdir(8, 13, 0));
    assert_eq!(offset, 0);
    let entries = (2..)
        .zip(names.iter().zip(kinds))
        .map(|(next, (name, kind))| DirEntry {
            ino: next + 13,
            next,
            kind: Some(kind),
            name,
        });
    let reply = reply.directory(entries, Listing::Ended).unwrap();
    let head = [112, 0, 0, 0, 0, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0];
    assert_eq!(
        session.finish(reply).unwrap(),
        [&head[..], &RECORDED_RECORDS].concat()
    );
    assert_eq!(session.pending(), 0);
}

#[test]
fn a_cookie_comes_back_as_a_later_offset() {
    // The cookie of an entry that is not the reply's last, over `i64::MAX`,
    // taken from the reply's bytes. That a kernel does send one back is FM2,
    // seen on a mount.
    let name = Name::new(b"top-1").unwrap();
    let cookies = [0x8000_0000_0000_0010, 0x20];
    let mut session = ready(39);
    let (_, reply) = readdir(&mut session, &recorded_readdir(82, 5, 0));
    let entries = cookies.map(|next| DirEntry {
        ino: 31,
        next,
        kind: Some(Kind::File),
        name: &name,
    });
    let reply = reply.directory(entries, Listing::Ended).unwrap();
    let bytes = session.finish(reply).unwrap();
    // Two records of 32 bytes, so the first cookie is not the last.
    assert_eq!(bytes.len(), 16 + 2 * 32);
    assert_eq!(bytes[56..64], [0x20, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(bytes[24..32], [0x10, 0, 0, 0, 0, 0, 0, 0x80]);
    let cookie = u64::from_le_bytes(bytes[24..32].try_into().unwrap());
    let (offset, _) = readdir(&mut session, &recorded_readdir(84, 5, cookie));
    assert_eq!(offset, cookies[0]);
}

#[test]
fn the_end_of_a_listing_is_the_recorded_empty_reply() {
    // The requests are supplied here; that a kernel sends one for each
    // further call is FM3. Each is answered with the same empty reply.
    let mut session = ready(39);
    for unique in [0x5e, 0x60, 0x62] {
        let (_, reply) = readdir(&mut session, &recorded_readdir(unique, 6, 0));
        let bytes = session
            .finish(reply.directory([], Listing::Ended).unwrap())
            .unwrap();
        let low = u8::try_from(unique).unwrap();
        assert_eq!(bytes, [16, 0, 0, 0, 0, 0, 0, 0, low, 0, 0, 0, 0, 0, 0, 0]);
    }
}

#[test]
fn a_refused_listing_can_be_answered_with_the_recorded_einval() {
    let name = Name::new(&[b'a'; 255]).unwrap();
    let entry = DirEntry {
        ino: 40,
        next: 1,
        kind: Some(Kind::File),
        name: &name,
    };
    let mut bytes = recorded_readdir(0xb4, 8, 0);
    // A made-up size, one byte too small: the run's requests asked for 4,096.
    bytes[56..60].copy_from_slice(&279u32.to_le_bytes());
    let mut session = ready(39);
    let (_, reply) = readdir(&mut session, &bytes);
    let refused = reply.directory([entry], Listing::Ended).unwrap_err();
    assert_eq!(refused.error, EncodeError::DirectoryTooSmall);
    // The test names the error, as the layer will. FM5: these bytes, to a
    // listing's first READDIR, reached the program as an error, not an end.
    let reply = refused.reply.error(crate::Errno::EINVAL);
    assert_eq!(
        session.finish(reply).unwrap(),
        [
            16, 0, 0, 0, 0xea, 0xff, 0xff, 0xff, 0xb4, 0, 0, 0, 0, 0, 0, 0
        ]
    );
}

#[test]
fn an_init_replacement_keeps_its_session_and_request() {
    let bytes = init(9, 39);
    let mut owner = Session::new();
    let mut other = Session::new();
    let (_, Request::Init { reply }) = owner.decode(&bytes).unwrap() else {
        panic!("expected INIT");
    };
    other.decode(&bytes).unwrap();
    let replacement = reply.answer(&config()).0.into_error(Errno::EPROTO);
    let unfinished = other.finish(replacement).unwrap_err();
    assert_eq!(unfinished.error, FinishError::OtherSession);
    assert_eq!(owner.pending(), 1);
    assert_eq!(other.pending(), 1);
    assert_eq!(
        owner.finish(unfinished.reply).unwrap(),
        [16, 0, 0, 0, 185, 255, 255, 255, 9, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(owner.pending(), 0);
    assert_eq!(owner.minor(), None);
    assert!(matches!(
        owner.decode(&bytes),
        Ok((_, Request::Init { .. }))
    ));
}

impl super::DirectSession<'_> {
    pub(crate) fn occupied_storage(&self) -> [(usize, usize); 2] {
        let pending = &self.session.pending;
        let terminal = self.session.terminal.as_ref().unwrap();
        [
            (
                pending.capacity(),
                core::ptr::from_ref(pending.iter().next().unwrap()).addr(),
            ),
            (terminal.capacity(), terminal.as_ptr().addr()),
        ]
    }
}
