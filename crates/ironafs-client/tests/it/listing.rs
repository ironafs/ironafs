// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole root listings and refusals through the scripted datagram owner.

use std::{net::Ipv4Addr, rc::Rc, sync::Arc, time::Duration};

use ironafs_client::{Close, ListingError, ListingRequest, Owner, PublishError, Server};
use ironafs_proto::{
    Error, ErrorKind, Procedure,
    directory::{DirError, DirErrorKind, DirLocation},
};
use ironafs_rx::{ConnId, NoReplyCause, NotSentCause, Peer, RpcError};
use ironafs_test_support::Flag;

use super::script::{
    Draw, LOCAL, Script, Time, answer, call, callback, cell, open, owner, packet, policy, reply,
};

mod fixture;
mod path;

use fixture::{FILE, Frames, STATUS_START, VL, endpoint, patch};

const CALLS: [u32; 4] = [1, 2, 1, 2];
const PROCEDURES: [Procedure; 4] = [
    Procedure::GetEntryByName,
    Procedure::GetAddrs,
    Procedure::FetchStatus,
    Procedure::FetchData64,
];

fn inputs<'a>(time: &Time, frames: &'a Frames, cancel: Arc<Flag>) -> ListingRequest<'a> {
    ListingRequest {
        volume: frames.name,
        location: VL,
        location_loopback_only: false,
        file_addresses: &[FILE],
        deadline: time.deadline(),
        cancel,
    }
}

fn driver() -> Script {
    let script = Script::default();
    script.allow_peer(endpoint(0).0);
    script
}

#[track_caller]
fn assert_requests(script: &Script, frames: &Frames, expected: &[(usize, u32)]) {
    assert_request_bodies(
        script,
        expected
            .iter()
            .map(|&(step, call)| (step, call, frames.requests[step].as_slice())),
    );
}

#[track_caller]
fn assert_request_bodies<'a>(
    script: &Script,
    expected: impl IntoIterator<Item = (usize, u32, &'a [u8])>,
) {
    let expected: Vec<_> = expected.into_iter().collect();
    let actual: Vec<_> = script
        .writes()
        .into_iter()
        .zip(script.destinations())
        .filter(|(bytes, _)| bytes[20] == 1 && bytes[21] == 5)
        .collect();
    assert_eq!(actual.len(), expected.len());
    for ((bytes, destination), (step, call, body)) in actual.iter().zip(expected) {
        let (address, service, connection) = endpoint(step);
        assert_eq!(*destination, address);
        let serial = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
        assert_eq!(
            bytes,
            &packet([42, connection, call, 1, serial], 1, 5, service, body),
        );
    }
}

#[track_caller]
fn assert_closed(owner: &mut Owner<'_, Script>, time: &Time, file: bool) {
    let mut vl = call(ConnId(1), time.deadline(), None);
    vl.server = Server::Location;
    assert_eq!(
        owner.begin(vl),
        Err(RpcError::NotSent(NotSentCause::Closed))
    );
    if file {
        let fs = call(ConnId(4), time.deadline(), None);
        assert_eq!(
            owner.begin(fs),
            Err(RpcError::NotSent(NotSentCause::Closed))
        );
    }
}

#[track_caller]
fn refuses(frames: &Frames, step: usize, verdict: ListingError) {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    for (step, number) in CALLS.into_iter().enumerate() {
        frames.queue(&script, step, number);
    }
    assert_eq!(
        owner.list_root(&inputs(&time, frames, Arc::new(Flag::default()))),
        Err(verdict),
        "step {step}",
    );
    let expected: Vec<_> = CALLS.into_iter().enumerate().take(step + 1).collect();
    assert_requests(&script, frames, &expected);
    assert_closed(&mut owner, &time, step >= 2);
}

fn names() -> Vec<Vec<u8>> {
    [b".".as_slice(), b"..", b"small.txt", b"mid.bin", b"big.bin"]
        .into_iter()
        .map(<[u8]>::to_vec)
        .collect()
}

fn protocol(step: usize, kind: ErrorKind, field: &'static str) -> ListingError {
    let error = Error {
        procedure: PROCEDURES[step],
        kind,
        field,
    };
    if step == 1 {
        ListingError::Address(error)
    } else {
        ListingError::Protocol(error)
    }
}

#[test]
fn root_lists_each_read_write_site_shape_in_record_order() {
    for shape in 0..4 {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let frames = Frames::new(shape);
        for (step, number) in CALLS.into_iter().enumerate() {
            frames.queue(&script, step, number);
        }
        assert_eq!(
            owner.list_root(&inputs(&time, &frames, Arc::new(Flag::default()))),
            Ok(names()),
            "entry shape {shape}",
        );
        assert_requests(&script, &frames, &[(0, 1), (1, 2), (2, 1), (3, 2)]);
        assert_closed(&mut owner, &time, true);
    }
}

#[test]
fn root_retries_crossed_first_status_then_sends_one_planned_fetch() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let mut frames = Frames::new(0);
    for (step, number) in [(0, 1), (1, 2)] {
        frames.queue(&script, step, number);
    }
    script.read(callback(1));
    script.read(callback(2));
    // If the crossed status reached planning, its denial would stop the read.
    patch(&mut frames.replies[2], 28, 1);
    patch(&mut frames.replies[2], 32, 1);
    frames.queue(&script, 2, 1);
    // Unequal planning masks still allow the reader's own fresh fetch.
    patch(&mut frames.replies[2], 32, 9);
    frames.queue(&script, 2, 2);
    let raw = STATUS_START - 2048 + 15 * 32 + 12;
    frames.replies[3][raw] = 0x85;
    frames.replies[3][8 + 160 + 101 * 2..8 + 162 + 101 * 2].fill(0);
    frames.replies[3][8 + 160 + 19 * 2..8 + 162 + 19 * 2].copy_from_slice(&[0, 15]);
    frames.queue(&script, 3, 3);
    let mut expected = names();
    expected[2][0] = 0x85;
    assert_eq!(
        owner.list_root(&inputs(&time, &frames, Arc::new(Flag::default()))),
        Ok(expected)
    );
    assert_eq!(owner.suspect_count(), 1);
    let writes = script.writes();
    assert_eq!(writes[5..7], [answer(1), answer(2)]);
    assert_requests(&script, &frames, &[(0, 1), (1, 2), (2, 1), (2, 2), (3, 3)]);
    assert_closed(&mut owner, &time, true);
}

#[test]
fn root_refuses_invalid_volume_name_unsent() {
    for name in [b"".as_slice(), b"/", b"\0", b"\x80", &[b'a'; 65]] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let frames = Frames::new(0);
        let mut input = inputs(&time, &frames, Arc::new(Flag::default()));
        input.volume = name;
        assert_eq!(
            owner.list_root(&input),
            Err(protocol(0, ErrorKind::NameInvalid, "name"))
        );
        assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
    }
}

#[test]
fn root_refuses_invalid_location_entry_before_resolving() {
    use ErrorKind::{Offline, ReplyInvalid, VlEntryMismatch};
    for (offset, value, kind, field) in [
        (0, 128, ReplyInvalid, "name words"),
        (0, 122, VlEntryMismatch, "name"),
        (260, 14, ReplyInvalid, "site count"),
        (260, 4, Offline, "site flags"),
        (260, 0, Offline, "site flags"),
        (940, 0x12, Offline, "site flags"),
        (940, 0x16, Offline, "site flags"),
        (1008, 0x5000, Offline, "site flags"),
        (992, 0, Offline, "volume id"),
        (992, 0x8000_0000, ReplyInvalid, "volume id"),
        (268, 0x1_0000, ReplyInvalid, "identity"),
        (272, 0x1_0000, ReplyInvalid, "identity"),
        (276, 0x81, ReplyInvalid, "identity"),
    ] {
        let mut frames = Frames::new(0);
        patch(&mut frames.replies[0], offset, value);
        refuses(&frames, 0, protocol(0, kind, field));
    }
    let mut frames = Frames::new(0);
    for word in frames.replies[0][36..260].as_chunks_mut::<4>().0 {
        word.copy_from_slice(&[0, 0, 0, b'x']);
    }
    refuses(&frames, 0, protocol(0, ReplyInvalid, "name words"));
    let mut frames = Frames::new(0);
    frames.replies[0].push(0);
    refuses(&frames, 0, protocol(0, ReplyInvalid, "reply"));
}

#[test]
fn root_refuses_unusable_address_before_file_service() {
    use ErrorKind::{Offline, ReplyInvalid};
    for (offset, value, kind, field) in [
        (0, 0x0123_4568, ReplyInvalid, "identity"),
        (4, 65536, ReplyInvalid, "identity"),
        (8, 65536, ReplyInvalid, "identity"),
        (12, 129, ReplyInvalid, "identity"),
        (44, 2, ReplyInvalid, "address count"),
        (48, 2, ReplyInvalid, "address count"),
        (52, 2, ReplyInvalid, "address count"),
        (56, 0x0000_0042, Offline, "unusable site address"),
        (56, 0x7f00_0001, Offline, "unusable site address"),
        (56, 0xa9fe_0001, Offline, "unusable site address"),
        (56, 0xe000_0001, Offline, "unusable site address"),
        (56, 0xf000_0001, Offline, "unusable site address"),
        (56, 0xc000_0212, Offline, "site address outside allowed set"),
    ] {
        let mut frames = Frames::new(0);
        patch(&mut frames.replies[1], offset, value);
        refuses(&frames, 1, protocol(1, kind, field));
    }
    let mut frames = Frames::new(0);
    frames.replies[1].extend_from_slice(&[192, 0, 2, 18]);
    refuses(&frames, 1, protocol(1, ReplyInvalid, "reply"));
}

#[test]
fn root_uses_loopback_only_with_a_loopback_location_set() {
    let loopback = Ipv4Addr::LOCALHOST;
    for (location, loopback_only) in [(loopback, true), (loopback, false), (VL, true)] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let mut frames = Frames::new(0);
        patch(&mut frames.replies[1], 56, u32::from(loopback));
        let mut request = inputs(&time, &frames, Arc::new(Flag::default()));
        request.location = location;
        request.location_loopback_only = loopback_only;
        let file_addresses = [loopback];
        request.file_addresses = &file_addresses;
        for (step, number) in CALLS.into_iter().enumerate() {
            let (port, address) = if step < 2 {
                (7003, location)
            } else {
                (7000, loopback)
            };
            let destination = Peer((address, port).into());
            let (_, service, connection) = endpoint(step);
            if step == 0 || step == 2 {
                script.allow_peer(destination);
            }
            frames.queue_from(&script, step, number, (destination, service, connection));
        }
        let allowed = location == loopback && loopback_only;
        let expected = if allowed {
            Ok(names())
        } else {
            Err(protocol(1, ErrorKind::Offline, "unusable site address"))
        };
        assert_eq!(
            owner.list_root(&request),
            expected,
            "{location}, {loopback_only}"
        );
        assert_eq!(draw.calls(), if allowed { 2 } else { 1 });
        assert_closed(&mut owner, &time, allowed);
    }
}

#[test]
fn root_checks_status_before_sending_the_fetch() {
    use ErrorKind::{BadLength, FetchObjectMismatch, ReplyInvalid, UnknownFileType};
    for (offset, value, procedure, kind, field) in [
        (4, 0, 2, UnknownFileType, "status.kind"),
        (4, 1, 2, FetchObjectMismatch, "kind"),
        (4, 3, 2, FetchObjectMismatch, "kind"),
        (12, 0x8000_0000, 3, ReplyInvalid, "planning extent"),
        (12, 0, 3, BadLength, "object length"),
        (12, 2047, 3, BadLength, "object length"),
        (12, 2049, 3, BadLength, "object length"),
        (12, 53248, 3, BadLength, "object length"),
        (64, 1, 3, ReplyInvalid, "planning extent"),
        (68, 1, 3, ReplyInvalid, "planning extent"),
        (72, 1, 3, ReplyInvalid, "planning extent"),
        (76, 1, 3, ReplyInvalid, "planning extent"),
        (80, 1, 3, ReplyInvalid, "planning extent"),
    ] {
        let mut frames = Frames::new(0);
        patch(&mut frames.replies[2], offset, value);
        let verdict = if procedure == 3 {
            ListingError::Plan(Error {
                procedure: Procedure::FetchData64,
                kind,
                field,
            })
        } else {
            protocol(procedure, kind, field)
        };
        refuses(&frames, 2, verdict);
    }
    let mut frames = Frames::new(0);
    frames.replies[2].push(0);
    refuses(&frames, 2, protocol(2, ReplyInvalid, "reply"));
    let mut frames = Frames::new(0);
    patch(&mut frames.replies[2], 28, 1);
    patch(&mut frames.replies[2], 32, 1);
    refuses(&frames, 2, ListingError::Denied(Procedure::FetchStatus));
}

#[test]
fn root_reports_denial_before_an_invalid_plan_length() {
    let mut frames = Frames::new(0);
    patch(&mut frames.replies[2], 12, 26 * 2048);
    patch(&mut frames.replies[2], 28, 1);
    patch(&mut frames.replies[2], 32, 1);
    refuses(&frames, 2, ListingError::Denied(Procedure::FetchStatus));
}

#[test]
fn root_checks_data_framing_kind_and_both_lengths() {
    use ErrorKind::{FetchLengthMismatch, FetchObjectMismatch, ReplyInvalid, UnknownFileType};
    for (offset, value, kind, field) in [
        (0, 1, ReplyInvalid, "count prefix"),
        (4, 2049, FetchLengthMismatch, "data cap"),
        (4, 2047, ReplyInvalid, "reply"),
        (STATUS_START + 4, 0, UnknownFileType, "status.kind"),
        (STATUS_START + 4, 1, FetchObjectMismatch, "kind"),
        (
            STATUS_START + 12,
            0x8000_0000,
            ReplyInvalid,
            "status extent",
        ),
        (STATUS_START + 64, 1, ReplyInvalid, "status extent"),
        (STATUS_START + 68, 1, ReplyInvalid, "status extent"),
        (STATUS_START + 72, 1, ReplyInvalid, "status extent"),
        (STATUS_START + 76, 1, ReplyInvalid, "status extent"),
        (STATUS_START + 80, 1, ReplyInvalid, "status extent"),
        (STATUS_START + 12, 2047, FetchLengthMismatch, "length"),
        (STATUS_START + 12, 4096, FetchLengthMismatch, "length"),
    ] {
        let mut frames = Frames::new(0);
        patch(&mut frames.replies[3], offset, value);
        refuses(&frames, 3, protocol(3, kind, field));
    }
    let mut frames = Frames::new(0);
    frames.replies[3].truncate(127);
    refuses(&frames, 3, protocol(3, ReplyInvalid, "reply"));
    let mut frames = Frames::new(0);
    frames.replies[3].push(0);
    refuses(&frames, 3, protocol(3, ReplyInvalid, "reply"));
    let mut frames = Frames::new(0);
    patch(&mut frames.replies[2], 12, 4096);
    refuses(&frames, 3, protocol(3, FetchLengthMismatch, "length"));
}

#[test]
fn root_requires_a_grant_from_the_data_reply() {
    let mut frames = Frames::new(0);
    patch(&mut frames.replies[3], STATUS_START + 28, 1);
    refuses(&frames, 3, ListingError::Undecided);
    patch(&mut frames.replies[3], STATUS_START + 32, 1);
    refuses(&frames, 3, ListingError::Denied(Procedure::FetchData64));
}

#[test]
fn root_refuses_a_bad_directory_without_delivering_any_name() {
    use DirErrorKind::{
        BadTag, DotWrong, IndexIntoHeader, IndexOutOfRange, LegacyFormat, NameEmpty, NameHasSlash,
        PageCountMismatch, RecordReused, SelfEntry, WrongBucket,
    };
    use DirLocation::{Offset, Page, Record};
    for (at, value, kind, location) in [
        (1, 0, LegacyFormat, Page(0)),
        (1, 2, PageCountMismatch, Page(0)),
        (3, 0, BadTag, Page(0)),
        (179, 64, IndexOutOfRange, Offset(178)),
        (179, 12, IndexIntoHeader, Offset(178)),
        (17 * 32 + 3, 17, RecordReused, Offset(546)),
        (17 * 32 + 12, 0, NameEmpty, Record(17)),
        (17 * 32 + 12, b'/', NameHasSlash, Record(17)),
        (17 * 32 + 12, b'x', WrongBucket, Record(17)),
        (13 * 32 + 7, 9, DotWrong, Record(13)),
    ] {
        let mut frames = Frames::new(0);
        frames.replies[3][8 + at] = value;
        refuses(
            &frames,
            3,
            ListingError::Directory(DirError {
                kind,
                location: Some(location),
            }),
        );
    }
    let mut frames = Frames::new(0);
    patch(&mut frames.replies[3], 8 + 17 * 32 + 4, 1);
    patch(&mut frames.replies[3], 8 + 17 * 32 + 8, 1);
    refuses(
        &frames,
        3,
        ListingError::Directory(DirError {
            kind: SelfEntry,
            location: Some(Record(17)),
        }),
    );
}

#[test]
fn root_refuses_crossed_fetch_and_publication_without_retry() {
    for reset in [false, true] {
        for after_fetch in [false, true] {
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
            let mut owner = owner(&time, &draw, &cell, script.clone());
            let frames = Frames::new(0);
            let suspect = if reset {
                callback(2)
            } else {
                packet([81, 12, 1, 1, 1], 1, 5, 1, &[0, 0, 0, 204])
            };
            for (step, number) in [(0, 1), (1, 2), (2, 1)] {
                frames.queue(&script, step, number);
            }
            if !after_fetch {
                script.read(suspect.clone());
            }
            frames.queue(&script, 3, 2);
            if after_fetch {
                script.read(suspect);
            }
            let verdict = if after_fetch {
                ListingError::Publish(PublishError::Stale)
            } else {
                ListingError::Stale(Procedure::FetchData64)
            };
            assert_eq!(
                owner.list_root(&inputs(&time, &frames, Arc::new(Flag::default()))),
                Err(verdict)
            );
            assert_requests(&script, &frames, &[(0, 1), (1, 2), (2, 1), (3, 2)]);
            assert_closed(&mut owner, &time, true);
        }
    }
}

#[test]
fn root_refuses_clock_deadline_and_cancel_at_each_reply_and_publication() {
    for (read, step) in [(1, 0), (2, 1), (3, 2), (5, 3), (6, 4)] {
        for cause in [
            NoReplyCause::ClockFailed,
            NoReplyCause::Deadline,
            NoReplyCause::Cancelled,
        ] {
            let (time, draw, cell, script) = (Rc::new(Time::new()), Draw::new(), cell(), driver());
            let mut owner = owner(&time, &draw, &cell, script.clone());
            let cancel = Arc::new(Flag::default());
            let frames = Frames::new(0);
            for (step, number) in CALLS.into_iter().enumerate() {
                frames.queue(&script, step, number);
            }
            let (at, flag) = (time.clone(), cancel.clone());
            script.before_read(read, move || match cause {
                NoReplyCause::ClockFailed => at.samples([None]),
                NoReplyCause::Deadline => at.advance(Duration::from_secs(120)),
                NoReplyCause::Cancelled => flag.fire(),
                _ => panic!("unexpected test case"),
            });
            let verdict = if step == 4 {
                ListingError::Publish(PublishError::Refused(match cause {
                    NoReplyCause::ClockFailed => NotSentCause::ClockFailed,
                    NoReplyCause::Deadline => NotSentCause::Deadline,
                    NoReplyCause::Cancelled => NotSentCause::Cancelled,
                    _ => panic!("unexpected test case"),
                }))
            } else {
                ListingError::NoReply(PROCEDURES[step], cause)
            };
            assert_eq!(
                owner.list_root(&inputs(&time, &frames, cancel)),
                Err(verdict),
                "step {step}"
            );
            let expected: Vec<_> = CALLS.into_iter().enumerate().take(step + 1).collect();
            assert_requests(&script, &frames, &expected);
            assert_closed(&mut owner, &time, step >= 2);
        }
    }
}

#[test]
fn root_refuses_without_current_policy() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    owner.close(Close::Policy(None));
    let frames = Frames::new(0);
    assert_eq!(
        owner.list_root(&inputs(&time, &frames, Arc::new(Flag::default()))),
        Err(ListingError::NotSent(
            Procedure::GetEntryByName,
            NotSentCause::Closed
        ))
    );
    assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
}

#[test]
fn root_finishes_clean_closing_before_opening_location() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    open(&mut owner, Server::File);
    owner.close(Close::Policy(None));
    owner.close(Close::Policy(Some(policy(&cell, false, false))));
    time.advance(Duration::from_millis(50));
    let frames = Frames::new(0);
    for (step, number) in CALLS.into_iter().enumerate() {
        let (peer, service, connection) = endpoint(step);
        frames.queue_from(&script, step, number, (peer, service, connection + 4));
    }
    assert_eq!(
        owner.list_root(&inputs(&time, &frames, Arc::new(Flag::default()))),
        Ok(names())
    );
    assert_eq!(draw.calls(), 3);
}

#[test]
fn root_finishes_overdue_closing_without_opening_location() {
    for finish_fails in [false, true] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        open(&mut owner, Server::File);
        owner.close(Close::ServiceLost);
        time.advance(Duration::from_millis(51));
        let frames = Frames::new(0);
        let request = inputs(&time, &frames, Arc::new(Flag::default()));
        if finish_fails {
            time.samples([None]);
        }
        assert_eq!(
            owner.list_root(&request),
            Err(ListingError::NotSent(
                Procedure::GetEntryByName,
                NotSentCause::Closed
            )),
            "finish sample fails: {finish_fails}",
        );
        assert_eq!(draw.calls(), 1);
        assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
    }
}

#[test]
fn root_refuses_before_opening_location_when_a_call_is_active() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut owner, Server::File);
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    let frames = Frames::new(0);
    assert_eq!(
        owner.list_root(&inputs(&time, &frames, Arc::new(Flag::default()))),
        Err(ListingError::NotSent(
            Procedure::GetEntryByName,
            NotSentCause::Admission
        ))
    );
    assert_eq!(draw.calls(), 1);
    assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
    script.read(reply(1, b"active"));
    owner.turn();
    assert_eq!(owner.take().unwrap().unwrap().reply.bytes, b"active");
}

#[test]
fn root_finishes_closing_before_refusing_an_active_call() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script);
    let fs = open(&mut owner, Server::File);
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    owner.close(Close::Policy(None));
    owner.close(Close::Policy(Some(policy(&cell, false, false))));
    let frames = Frames::new(0);
    assert_eq!(
        owner.list_root(&inputs(&time, &frames, Arc::new(Flag::default()))),
        Err(ListingError::NotSent(
            Procedure::GetEntryByName,
            NotSentCause::Admission
        )),
    );
    assert_eq!(draw.calls(), 1);
    // The still-staged active call does not stop the recovered VL permit.
    open(&mut owner, Server::Location);
}

#[test]
fn root_classifies_and_redacts_location_aborts() {
    let code = 424_242_i32;
    for (step, number) in CALLS.into_iter().enumerate().take(2) {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let frames = Frames::new(0);
        if step == 1 {
            frames.queue(&script, 0, 1);
        }
        let (source, service, connection) = endpoint(step);
        script.read_at(
            source,
            LOCAL,
            false,
            packet(
                [42, connection, number, 0, 5],
                4,
                0,
                service,
                &code.to_be_bytes(),
            ),
        );
        let error = owner
            .list_root(&inputs(&time, &frames, Arc::new(Flag::default())))
            .unwrap_err();
        assert!(!format!("{error:?}").contains(&code.to_string()));
        assert!(!error.to_string().contains(&code.to_string()));
        assert_eq!(error, protocol(step, ErrorKind::Aborted, "outcome"));
        let expected: Vec<_> = CALLS.into_iter().enumerate().take(step + 1).collect();
        assert_requests(&script, &frames, &expected);
        assert_closed(&mut owner, &time, false);
    }
}

#[test]
fn root_refuses_a_mismatched_fileserver_reply_and_redacts_the_abort() {
    for (step, number) in CALLS.into_iter().enumerate().skip(2) {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let frames = Frames::new(0);
        for (step, number) in CALLS.into_iter().enumerate().take(step) {
            frames.queue(&script, step, number);
        }
        let (source, service, connection) = endpoint(step);
        frames.queue_from(&script, step, number, (endpoint(0).0, service, connection));
        script.read_at(
            source,
            LOCAL,
            false,
            packet([42, connection + 4, number, 1, 5], 1, 4, service, &[0; 120]),
        );
        script.read_at(
            source,
            LOCAL,
            false,
            packet(
                [42, connection, number, 0, 5],
                4,
                0,
                service,
                &[0, 0, 0, 42],
            ),
        );
        let verdict = owner.list_root(&inputs(&time, &frames, Arc::new(Flag::default())));
        assert_eq!(verdict, Err(protocol(step, ErrorKind::Aborted, "outcome")));
        assert!(!format!("{verdict:?}").contains("42"));
        assert!(!verdict.unwrap_err().to_string().contains("42"));
        let expected: Vec<_> = CALLS.into_iter().enumerate().take(step + 1).collect();
        assert_requests(&script, &frames, &expected);
        assert_closed(&mut owner, &time, true);
    }
}

#[test]
fn root_refuses_an_rx_reply_over_each_call_cap() {
    for (step, cap) in [4096, 2048, 1024, 4096].into_iter().enumerate() {
        let mut frames = Frames::new(0);
        frames.replies[step].resize(cap + 1, 0);
        refuses(
            &frames,
            step,
            ListingError::NoReply(PROCEDURES[step], NoReplyCause::ReplyTooLarge),
        );
    }
}

#[test]
fn root_refuses_a_failed_close_sample_without_leaking_a_connection() {
    for server in [Server::Location, Server::File] {
        let (time, draw, cell, script) = (Rc::new(Time::new()), Draw::new(), cell(), driver());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let frames = Frames::new(0);
        for (step, number) in CALLS.into_iter().enumerate() {
            frames.queue(&script, step, number);
        }
        let clock = time.clone();
        let file = server == Server::File;
        let (read, good) = if file { (6, 1) } else { (2, 3) };
        script.before_read(read, move || {
            clock.samples((0..good).map(|_| Some(Duration::ZERO)).chain([None]));
        });
        assert_eq!(
            owner.list_root(&inputs(&time, &frames, Arc::new(Flag::default()))),
            Err(ListingError::Close(server, NotSentCause::ClockFailed))
        );
        let expected: Vec<_> = CALLS
            .into_iter()
            .enumerate()
            .take(if file { 4 } else { 2 })
            .collect();
        assert_requests(&script, &frames, &expected);
        assert_closed(&mut owner, &time, file);
    }
}

#[test]
fn root_refuses_chain_and_span_conflicts() {
    use DirErrorKind::{DuplicateName, NameUnterminated, RecordReused, SpanOverlap};
    use DirLocation::{Offset, Record};
    for (kind, location) in [
        (DuplicateName, Record(18)),
        (NameUnterminated, Record(17)),
        (SpanOverlap, Record(18)),
        (RecordReused, Offset(362)),
    ] {
        let mut frames = Frames::new(0);
        let page = &mut frames.replies[3][8..STATUS_START];
        match kind {
            DuplicateName => {
                page[15 * 32 + 3] = 18;
                page.copy_within(15 * 32..16 * 32, 18 * 32);
                page[18 * 32 + 3] = 0;
            }
            NameUnterminated => page[17 * 32 + 12..17 * 32 + 12 + 256].fill(b'a'),
            SpanOverlap => {
                page[(17 * 32 + 12)..=(18 * 32)].fill(b'a');
                page[179] = 0;
                page[160 + 109 * 2 + 1] = 17;
                page[17 * 32 + 3] = 18;
            }
            RecordReused => page[160 + 101 * 2 + 1] = 17,
            _ => panic!("unexpected test case"),
        }
        refuses(
            &frames,
            3,
            ListingError::Directory(DirError {
                kind,
                location: Some(location),
            }),
        );
    }
}

#[test]
fn root_stops_when_the_retried_status_is_crossed() {
    for reset in [false, true] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let frames = Frames::new(0);
        frames.queue(&script, 0, 1);
        frames.queue(&script, 1, 2);
        for number in 1..=2 {
            let suspect = if reset {
                callback(2)
            } else {
                packet([81, 12, number, 1, number], 1, 5, 1, &[0, 0, 0, 204])
            };
            script.read(suspect);
            frames.queue(&script, 2, number);
        }
        assert_eq!(
            owner.list_root(&inputs(&time, &frames, Arc::new(Flag::default()))),
            Err(ListingError::Stale(Procedure::FetchStatus)),
        );
        assert_requests(&script, &frames, &[(0, 1), (1, 2), (2, 1), (2, 2)]);
        assert_closed(&mut owner, &time, true);
    }
}

#[test]
fn root_checks_later_page_tag_and_the_page_edge_name_limit() {
    let mut frames = Frames::new(0);
    patch(&mut frames.replies[2], 12, 4096);
    let reply = &mut frames.replies[3];
    let mut later = vec![0; 2048];
    later[2..4].copy_from_slice(&[0x04, 0xd3]);
    reply.splice(STATUS_START..STATUS_START, later);
    patch(reply, 4, 4096);
    patch(reply, STATUS_START + 2048 + 12, 4096);
    reply[9] = 2;
    refuses(
        &frames,
        3,
        ListingError::Directory(DirError {
            kind: DirErrorKind::BadTag,
            location: Some(DirLocation::Page(1)),
        }),
    );

    let mut frames = Frames::new(0);
    let page = &mut frames.replies[3][8..STATUS_START];
    page[161] = 63;
    page[63 * 32 + 12..2047].fill(b'a');
    refuses(
        &frames,
        3,
        ListingError::Directory(DirError {
            kind: DirErrorKind::NameUnterminated,
            location: Some(DirLocation::Record(63)),
        }),
    );
}

#[test]
fn root_rejects_short_fetch_before_count_prefix() {
    let mut frames = Frames::new(0);
    frames.replies[3].truncate(127);
    patch(&mut frames.replies[3], 0, 1);
    refuses(&frames, 3, protocol(3, ErrorKind::ReplyInvalid, "reply"));
}

#[test]
fn root_checks_fetch_status_before_whole_length() {
    let mut frames = Frames::new(0);
    patch(&mut frames.replies[3], STATUS_START + 12, 4096);
    patch(&mut frames.replies[3], STATUS_START + 4, 1);
    refuses(
        &frames,
        3,
        protocol(3, ErrorKind::FetchLengthMismatch, "length"),
    );
}

#[test]
fn root_does_not_restart_a_crossed_planned_fetch() {
    let (time, draw, cell, script) = (Rc::new(Time::new()), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let frames = Frames::new(0);
    for (step, number) in [(0, 1), (1, 2), (2, 1)] {
        frames.queue(&script, step, number);
    }
    script.read(callback(2));
    frames.queue(&script, 3, 2);
    let clock = time.clone();
    script.before_read(6, move || {
        // Sample the last DATA, its ACK and the verdict. The next sample belongs to cleanup.
        clock.samples([Some(Duration::ZERO); 3].into_iter().chain([None]));
    });
    assert_eq!(
        owner.list_root(&inputs(&time, &frames, Arc::new(Flag::default()))),
        Err(ListingError::Stale(Procedure::FetchData64))
    );
    assert_requests(&script, &frames, &[(0, 1), (1, 2), (2, 1), (3, 2)]);
    assert_closed(&mut owner, &time, true);
}
