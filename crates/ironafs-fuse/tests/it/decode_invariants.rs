// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-input invariants for the FUSE codec tests and fuzz target
//! (fuse-codec.md 10.4).

use ironafs_fuse::errno::for_read_only_mount;
use ironafs_fuse::init::InitConfig;
use ironafs_fuse::request::{DecodeError, Header, Malformed, Read, Request};
use ironafs_fuse::session::Session;
use ironafs_fuse::{Errno, NotDecodedOpcode};

/// The size of the input header (fuse-codec.md 5.1, point 2).
const HEADER_SIZE: usize = 40;
/// The fuzz input budget (fuse-codec.md 10.4).
const INPUT_CAP: usize = 4096;
/// The most bytes a READDIR may ask for (fuse-codec.md 5.2).
pub(super) const SIZE_CAP: u32 = 1_048_576;

type Decoded<'a> = Result<(Header, Request<'a>), DecodeError>;

/// Decodes inputs within the harness budget twice in each phase, checks
/// that the outcomes agree, and checks what was accepted against the wire
/// bytes ([`assert_wire_values`]). Returns the phase outcomes for stable
/// replay, or `None` for an input over the budget.
///
/// # Panics
///
/// Panics if the fixture cannot negotiate, the outcomes differ within a
/// phase, or a decoded value differs from the wire bytes.
#[track_caller]
pub(super) fn check_input(input: &[u8]) -> Option<(Decoded<'_>, Decoded<'_>)> {
    if input.len() > INPUT_CAP {
        return None;
    }
    // A decode can leave a reply pending. Start each decode in a fresh session.
    let decode_negotiated = || {
        let mut session = Session::new();
        settle(&mut session, 40);
        session.decode(input)
    };
    let before = Session::new().decode(input);
    assert_same_decode(&before, &Session::new().decode(input));
    let after = decode_negotiated();
    assert_same_decode(&after, &decode_negotiated());
    for (_, request) in [&before, &after].into_iter().flatten() {
        assert_wire_values(input, request);
    }
    Some((before, after))
}

/// Compares decode outcomes without their session-specific reply tokens.
#[track_caller]
fn assert_same_decode(first: &Decoded<'_>, second: &Decoded<'_>) {
    let same = match (first, second) {
        (Ok((first_header, first)), Ok((second_header, second))) => {
            first_header == second_header
                && match first {
                    Request::Init { reply } => matches!(
                        second,
                        Request::Init { reply: other } if reply.request() == other.request()
                    ),
                    Request::Destroy { reply: _ } => {
                        matches!(second, Request::Destroy { reply: _ })
                    }
                    Request::Lookup { name, reply: _ } => matches!(
                        second,
                        Request::Lookup { name: other, reply: _ } if name == other
                    ),
                    Request::Forget { nlookup } => {
                        matches!(second, Request::Forget { nlookup: other } if nlookup == other)
                    }
                    Request::BatchForget(batch) => matches!(
                        second,
                        Request::BatchForget(other) if batch.iter().eq(other.iter())
                    ),
                    Request::Getattr { fh, reply: _ } => {
                        matches!(second, Request::Getattr { fh: other, reply: _ } if fh == other)
                    }
                    Request::Statx {
                        fh,
                        flags,
                        mask,
                        reply: _,
                    } => matches!(
                        second,
                        Request::Statx { fh: other_fh, flags: other_flags, mask: other_mask, reply: _ }
                            if (fh, flags, mask) == (other_fh, other_flags, other_mask)
                    ),
                    Request::Readlink { reply: _ } => {
                        matches!(second, Request::Readlink { reply: _ })
                    }
                    Request::Open { open, reply: _ } => {
                        matches!(second, Request::Open { open: other, reply: _ } if open == other)
                    }
                    Request::Opendir { open, reply: _ } => matches!(
                        second,
                        Request::Opendir { open: other, reply: _ } if open == other
                    ),
                    Request::Read { read, reply: _ } => {
                        matches!(second, Request::Read { read: other, reply: _ } if read == other)
                    }
                    Request::Readdir { read, reply: _ } => matches!(
                        second,
                        Request::Readdir { read: other, reply: _ } if read == other
                    ),
                    Request::Release { release, reply: _ } => matches!(
                        second,
                        Request::Release { release: other, reply: _ } if release == other
                    ),
                    Request::Releasedir { release, reply: _ } => matches!(
                        second,
                        Request::Releasedir { release: other, reply: _ } if release == other
                    ),
                    Request::Flush {
                        fh,
                        lock_owner,
                        reply: _,
                    } => matches!(
                        second,
                        Request::Flush { fh: other_fh, lock_owner: other_owner, reply: _ }
                            if (fh, lock_owner) == (other_fh, other_owner)
                    ),
                    Request::Statfs { reply: _ } => matches!(second, Request::Statfs { reply: _ }),
                    Request::Access { mask, reply: _ } => {
                        matches!(second, Request::Access { mask: other, reply: _ } if mask == other)
                    }
                    Request::Interrupt { target } => {
                        matches!(second, Request::Interrupt { target: other } if target == other)
                    }
                    Request::NotDecoded { opcode, reply: _ } => matches!(
                        second,
                        Request::NotDecoded { opcode: other, reply: _ } if opcode == other
                    ),
                    Request::NotifyReply => matches!(second, Request::NotifyReply),
                    Request::Unknown { opcode, reply: _ } => matches!(
                        second,
                        Request::Unknown { opcode: other, reply: _ } if opcode == other
                    ),
                }
        }
        (Err(DecodeError::Frame(first)), Err(DecodeError::Frame(second))) => first == second,
        (Err(DecodeError::Request(first)), Err(DecodeError::Request(second))) => {
            first.header == second.header && first.malformed == second.malformed
        }
        _ => false,
    };
    assert!(same, "the same input gave another result");
}

#[test]
fn assert_same_decode_rejects_different_forget_nlookup() {
    let header = Header {
        opcode: ironafs_fuse::opcode::Opcode::Forget as u32,
        unique: 1,
        nodeid: 2,
        uid: 0,
        gid: 0,
        pid: 0,
    };
    let first = Ok((header, Request::Forget { nlookup: 1 }));
    let second = Ok((header, Request::Forget { nlookup: 2 }));

    let panic = std::panic::catch_unwind(|| assert_same_decode(&first, &second))
        .expect_err("different nlookup values must fail the comparison");
    assert_eq!(
        panic.downcast_ref::<&str>().copied(),
        Some("the same input gave another result")
    );
}

/// Checks an accepted LOOKUP, READDIR or request that is not decoded
/// against the wire bytes (fuse-codec.md 10.2).
///
/// # Panics
///
/// Panics if a value differs from the wire bytes, or if a request that is
/// not decoded is answered with another error than `EROFS` or
/// `EOPNOTSUPP`, or a RENAME2 with another than `EINVAL`.
#[track_caller]
pub(super) fn assert_wire_values(input: &[u8], request: &Request<'_>) {
    match request {
        Request::Lookup { name, .. } => assert_lookup_name(input, name.as_bytes()),
        Request::Readdir { read, .. } => assert_readdir(input, read),
        Request::NotDecoded { opcode, .. } => {
            assert_eq!(wire_u32(input, 4), Some(*opcode as u32));
            let errno = for_read_only_mount(*opcode);
            let allowed = match opcode {
                NotDecodedOpcode::Rename2 => errno == Errno::EINVAL,
                _ => matches!(errno, Errno::EROFS | Errno::EOPNOTSUPP),
            };
            assert!(allowed, "{opcode:?} is answered {errno:?}");
        }
        _ => {}
    }
}

/// Why a READDIR with this body is refused, if it is, in the order of
/// fuse-codec.md 5.4: 40 bytes, no `read_flags` but bit 1, and a size of at
/// most 1 MiB.
pub(super) fn readdir_refusal(body: &[u8]) -> Option<Malformed> {
    let found = body.len();
    if found != 40 {
        let expected = 40;
        return Some(Malformed::BodyLength { expected, found });
    }
    if !matches!(wire_u32(body, 20), Some(0 | 2)) {
        return Some(Malformed::UnknownFlags);
    }
    if wire_u32(body, 16) > Some(SIZE_CAP) {
        return Some(Malformed::OutOfRange);
    }
    None
}

/// Checks a decoded READDIR against its body (fuse-codec.md 5.1, point 4).
///
/// # Panics
///
/// Panics if the body is one to refuse or a field differs from the wire
/// bytes.
#[track_caller]
fn assert_readdir(input: &[u8], read: &Read) {
    let body = input.get(HEADER_SIZE..).unwrap_or_default();
    assert_eq!(readdir_refusal(body), None);
    assert_eq!(wire_u64(input, 40), Some(read.fh));
    assert_eq!(wire_u64(input, 48), Some(read.offset));
    assert_eq!(wire_u32(input, 56), Some(read.size));
    // Bit 1 of `read_flags` says `lock_owner` is set.
    let lock_owner = wire_u64(input, 64).filter(|_| wire_u32(input, 60) == Some(2));
    assert_eq!(read.lock_owner, lock_owner);
    assert_eq!(wire_u32(input, 72), Some(read.flags));
}

/// The `N` bytes at `offset`, if the input holds them.
fn wire<const N: usize>(input: &[u8], offset: usize) -> Option<[u8; N]> {
    input.get(offset..)?.first_chunk().copied()
}

/// The little-endian u32 at `offset`, if the input holds it.
fn wire_u32(input: &[u8], offset: usize) -> Option<u32> {
    wire(input, offset).map(u32::from_le_bytes)
}

/// The little-endian u64 at `offset`, if the input holds it.
fn wire_u64(input: &[u8], offset: usize) -> Option<u64> {
    wire(input, offset).map(u64::from_le_bytes)
}

/// Checks that the decoded LOOKUP name is the wire body before its NUL.
///
/// # Panics
///
/// Panics if the input has no terminating NUL or the name bytes differ.
#[track_caller]
fn assert_lookup_name(input: &[u8], name: &[u8]) {
    let wire_name = input
        .get(HEADER_SIZE..)
        .and_then(|body| body.strip_suffix(&[0]));
    assert_eq!(Some(name), wire_name);
}

/// Answers and finishes an INIT at 7.`minor`, through the public API.
///
/// # Panics
///
/// Panics if the fixture fails to negotiate the requested minor.
#[cfg_attr(
    not(test),
    expect(
        clippy::expect_used,
        clippy::panic,
        reason = "a failure to settle the fixed INIT fixture is a test failure"
    )
)]
#[track_caller]
pub(super) fn settle(session: &mut Session, minor: u32) {
    let body = [7u32, minor, 4096, 0].map(u32::to_le_bytes).concat();
    let init = [
        56u32.to_le_bytes().as_slice(),
        &26u32.to_le_bytes(),
        &[0; 32],
        &body,
    ]
    .concat();
    let Ok((_, Request::Init { reply })) = session.decode(&init) else {
        panic!("INIT fixture refused");
    };
    let config = InitConfig::new(4096, 131_072, 12, 9, 1).expect("valid INIT config");
    session
        .finish(reply.answer(&config).0)
        .expect("INIT reply belongs to this session");
    assert_eq!(session.minor(), Some(minor));
}
