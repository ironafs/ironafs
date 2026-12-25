// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Properties of request decoding over seeded random input
//! (fuse-codec.md 10.2): it never panics, and what it accepts it reports
//! faithfully.

use ironafs_fuse::NotDecodedOpcode;
use ironafs_fuse::request::{DecodeError, Header, Malformed, Request};
use ironafs_fuse::session::Session;
use ironafs_test_support::{Property, Source};

use super::decode_invariants::{assert_wire_values, settle};

#[test]
fn decode_never_panics_on_any_bytes() {
    Property::new("decode returns on any bytes")
        .cases(4096)
        .check(
            |source| (source.bytes(0..=200), source.bool()),
            |(bytes, negotiated)| {
                let mut session = Session::new();
                if *negotiated {
                    settle(&mut session, 40);
                }
                let _ = session.decode(bytes);
            },
        );
}

/// A request with a well-formed header around a random body.
#[derive(Debug)]
struct Framed {
    header: Header,
    extlen: u16,
    body: Vec<u8>,
    /// The minor the session is at, or 0 before INIT.
    minor: u32,
}

/// A request with this header, `total_extlen` and body (fuse-codec.md 5.1,
/// point 2).
pub(super) fn frame(header: &Header, extlen: u16, body: &[u8]) -> Vec<u8> {
    let len = u32::try_from(40 + body.len()).unwrap();
    [
        &len.to_le_bytes()[..],
        &header.opcode.to_le_bytes(),
        &header.unique.to_le_bytes(),
        &header.nodeid.to_le_bytes(),
        &header.uid.to_le_bytes(),
        &header.gid.to_le_bytes(),
        &header.pid.to_le_bytes(),
        &extlen.to_le_bytes(),
        &[0, 0],
        body,
    ]
    .concat()
}

/// What the specification makes of a framed request.
#[derive(Debug, PartialEq, Eq)]
enum Expected {
    /// Refused, for the first of these that the decoder checks.
    Refused(Vec<Malformed>),
    /// Accepted as a READDIR.
    Readdir,
    /// Named, with its body unread.
    NotDecoded,
    /// `NOTIFY_REPLY`, likewise.
    NotifyReply,
    /// A number the interface does not define.
    Unknown,
    /// An opcode whose body this property does not judge.
    Unjudged,
}

/// A READDIR body (fuse-codec.md 5.1, point 4) around the size cap, with
/// known or unknown `read_flags`.
fn readdir_body(source: &mut Source) -> Vec<u8> {
    let size = if source.bool() {
        u32::try_from(source.u64_in(0..=1_048_576)).unwrap()
    } else {
        u32::try_from(source.u64_in(1_048_575..=1_048_578)).unwrap()
    };
    let read_flags: u32 = *source.pick(&[0, 2, 1]);
    [
        &source.u64().to_le_bytes()[..], // fh
        &source.u64().to_le_bytes(),     // offset
        &size.to_le_bytes(),
        &read_flags.to_le_bytes(),
        &source.u64().to_le_bytes(), // lock_owner
        &source.u32().to_le_bytes(), // flags
        &source.u32().to_le_bytes(), // padding
    ]
    .concat()
}

impl Framed {
    fn generate(source: &mut Source) -> Self {
        let readdir = source.weighted(&[3, 1]) == 1;
        let opcode = if readdir {
            28
        } else if source.bool() {
            u32::try_from(source.u64_in(0..=60)).unwrap()
        } else {
            source.u32()
        };
        Self {
            header: Header {
                opcode,
                unique: source.u64(),
                nodeid: source.u64(),
                uid: source.u32(),
                gid: source.u32(),
                pid: source.u32(),
            },
            extlen: if source.bool() { 0 } else { source.u16() },
            body: if readdir {
                readdir_body(source)
            } else {
                source.bytes(0..=300)
            },
            minor: u32::try_from(source.u64_in(0..=46)).unwrap(),
        }
    }

    fn bytes(&self) -> Vec<u8> {
        frame(&self.header, self.extlen, &self.body)
    }

    /// What the request must decode to, from its fields alone
    /// (fuse-codec.md 5.4).
    fn expected(&self) -> Expected {
        let opcode = self.header.opcode;
        if self.minor < 23 {
            // Still before INIT, whose own body is not judged here.
            return if opcode == 26 {
                Expected::Unjudged
            } else {
                Expected::Refused(vec![Malformed::BeforeInit])
            };
        }
        if opcode == 26 {
            return Expected::Refused(vec![Malformed::InitAgain]);
        }
        if self.minor >= 38 && self.extlen != 0 {
            return Expected::Refused(vec![Malformed::Extensions]);
        }
        match opcode {
            28 => self.expected_readdir(),
            41 => Expected::NotifyReply,
            0 | 7 | 19 | 54.. => Expected::Unknown,
            _ if NotDecodedOpcode::ALL
                .iter()
                .any(|&listed| listed as u32 == opcode) =>
            {
                Expected::NotDecoded
            }
            _ => Expected::Unjudged,
        }
    }

    /// The same for a READDIR after INIT: 40 bytes, a size of at most 1 MiB
    /// and no `read_flags` but bit 1.
    fn expected_readdir(&self) -> Expected {
        let found = self.body.len();
        if found != 40 {
            let expected = 40;
            return Expected::Refused(vec![Malformed::BodyLength { expected, found }]);
        }
        let word = |at: usize| u32::from_le_bytes(self.body[at..at + 4].try_into().unwrap());
        let mut faults = Vec::new();
        if word(16) > 1_048_576 {
            faults.push(Malformed::OutOfRange);
        }
        if !matches!(word(20), 0 | 2) {
            faults.push(Malformed::UnknownFlags);
        }
        if faults.is_empty() {
            Expected::Readdir
        } else {
            Expected::Refused(faults)
        }
    }

    /// Decodes the framed bytes in a session at its minor.
    fn decode<'a>(&self, bytes: &'a [u8]) -> Result<(Header, Request<'a>), DecodeError> {
        let mut session = Session::new();
        if self.minor >= 23 {
            settle(&mut session, self.minor);
        }
        session.decode(bytes)
    }

    /// Marks which of the cases the property is about this one is.
    fn mark(self, source: &mut Source) -> Self {
        match self.expected() {
            Expected::Readdir if self.body[20] == 2 => {
                source.mark_label("a readdir with a lock owner");
            }
            Expected::Readdir => source.mark_label("a readdir without a lock owner"),
            Expected::Refused(_) if self.header.opcode == 28 => {
                source.mark_label("a refused readdir");
            }
            Expected::NotDecoded => source.mark_label("not decoded"),
            _ => {}
        }
        self
    }
}

/// Checks that the outcome is the one expected of the input.
#[track_caller]
fn assert_expected(expected: &Expected, outcome: &Result<(Header, Request<'_>), DecodeError>) {
    let holds = match (expected, outcome) {
        (Expected::Refused(faults), Err(DecodeError::Request(error))) => {
            faults.contains(&error.malformed)
        }
        (Expected::Readdir, Ok((_, Request::Readdir { .. })))
        | (Expected::NotDecoded, Ok((_, Request::NotDecoded { .. })))
        | (Expected::NotifyReply, Ok((_, Request::NotifyReply)))
        | (Expected::Unknown, Ok((_, Request::Unknown { .. })))
        | (Expected::Unjudged, _) => true,
        _ => false,
    };
    assert!(holds, "expected {expected:?}, not {outcome:?}");
}

/// The id the reply of a LOOKUP, a READDIR or a request that is not decoded
/// carries.
fn reply_unique(request: &Request<'_>) -> Option<u64> {
    match request {
        Request::Lookup { reply, .. } => Some(reply.unique()),
        Request::Readdir { reply, .. } => Some(reply.unique()),
        Request::NotDecoded { reply, .. } => Some(reply.unique()),
        _ => None,
    }
}

#[test]
fn decode_reports_framed_requests_faithfully() {
    Property::new("decode keeps the header and the values of a framed request")
        .cases(4096)
        .require_label("a readdir with a lock owner", 50)
        .require_label("a readdir without a lock owner", 50)
        .require_label("a refused readdir", 50)
        .require_label("not decoded", 50)
        .check(
            |source| Framed::generate(source).mark(source),
            |framed| {
                let bytes = framed.bytes();
                let outcome = framed.decode(&bytes);
                assert_expected(&framed.expected(), &outcome);
                match outcome {
                    Ok((header, request)) => {
                        assert_eq!(header, framed.header);
                        assert_wire_values(&bytes, &request);
                        if let Some(unique) = reply_unique(&request) {
                            assert_eq!(unique, framed.header.unique);
                        }
                    }
                    Err(DecodeError::Request(error)) => assert_eq!(error.header, framed.header),
                    Err(DecodeError::Frame(error)) => panic!("a framed request: {error:?}"),
                }
            },
        );
}
