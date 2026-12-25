// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Properties of request decoding over seeded random input
//! (fuse-codec.md 10.2): it never panics, and what it accepts it reports
//! faithfully.

use ironafs_fuse::request::{DecodeError, Header, Request};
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
        let len = u32::try_from(40 + self.body.len()).unwrap();
        [
            &len.to_le_bytes()[..],
            &self.header.opcode.to_le_bytes(),
            &self.header.unique.to_le_bytes(),
            &self.header.nodeid.to_le_bytes(),
            &self.header.uid.to_le_bytes(),
            &self.header.gid.to_le_bytes(),
            &self.header.pid.to_le_bytes(),
            &self.extlen.to_le_bytes(),
            &[0, 0],
            &self.body,
        ]
        .concat()
    }
}

impl Framed {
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
        let bytes = self.bytes();
        match self.decode(&bytes) {
            Ok((_, Request::Readdir { .. })) => source.mark_label("a readdir"),
            Ok((_, Request::NotDecoded { .. })) => source.mark_label("not decoded"),
            _ => {}
        }
        self
    }
}

/// The id the reply of a LOOKUP, a READDIR, a `NOTIFY_REPLY` or a request
/// that is not decoded carries.
fn reply_unique(request: &Request<'_>) -> Option<u64> {
    match request {
        Request::Lookup { reply, .. } => Some(reply.unique()),
        Request::Readdir { reply, .. } => Some(reply.unique()),
        Request::NotDecoded { reply, .. } | Request::NotifyReply { reply } => Some(reply.unique()),
        _ => None,
    }
}

#[test]
fn decode_reports_framed_requests_faithfully() {
    Property::new("decode keeps the header and the values of a framed request")
        .cases(4096)
        .require_label("a readdir", 50)
        .require_label("not decoded", 50)
        .check(
            |source| Framed::generate(source).mark(source),
            |framed| {
                let bytes = framed.bytes();
                match framed.decode(&bytes) {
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
