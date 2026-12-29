// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixed status replies, unpadded fetch replies, and file assembly.

use ironafs_proto::fs::{self, FetchPlan, FetchStatus, FileAssembly, StatusRecord, StatusReply};
use ironafs_proto::{
    DataVersion, Decision, ErrorKind, FileId, ObjectKind, Operation, ProtectionId, TimeOutOfRange,
    Uniquifier, Vnode, VolumeId,
};

use super::invariants::fs::{CHUNK, check_status, encode_fetch};
use super::support::{capture, fixture, put_word};

const STATUS: &str = "fs/fs-fetch-status-directory.reply.hex";
const LINK10: &str = "fs/fs-fetch-data64-count-10.reply.hex";
const LINK11: &str = "fs/fs-fetch-data64-count-11.reply.hex";
const FILE40: &str = "fs/fs-fetch-data64-count-40.reply.hex";
const FID: FileId = FileId {
    volume: VolumeId(0x2000_0007),
    vnode: Vnode(1),
    uniquifier: Uniquifier(1),
};

fn status(kind: u32, length: u32, version: u32) -> Vec<u8> {
    let mut bytes = capture(STATUS);
    for (word, value) in [(1, kind), (3, length), (4, version)] {
        put_word(&mut bytes, word, value);
    }
    bytes
}

fn reply(kind: u32, length: u32, version: u32, count: u32) -> Vec<u8> {
    let data = vec![0x61; usize::try_from(count).unwrap()];
    encode_fetch(&data, &status(kind, length, version))
}

fn planning(length: u32) -> StatusReply {
    FetchStatus::new(FID)
        .unwrap()
        .decode(&status(1, length, 3))
        .unwrap()
}

fn plan(kind: ObjectKind, length: u32, offset: u32) -> FetchPlan {
    FetchPlan::new(FID, kind, u64::from(length), u64::from(offset)).unwrap()
}

#[test]
fn fetch_status_request_is_canonical_and_volume_ids_are_checked() {
    assert_eq!(
        (
            fs::SERVICE_ID,
            fs::PORT,
            FetchStatus::REQUEST_CAP,
            FetchStatus::REPLY_CAP
        ),
        (1, 7000, 64, 1024)
    );
    assert_eq!(
        FetchStatus::new(FID).unwrap().encode().unwrap(),
        capture("fs/fs-fetch-status.request.hex")
    );
    for (volume, error) in [
        (0, ErrorKind::RequestInvalid),
        (1 << 31, ErrorKind::RangeNotSupported),
    ] {
        let fid = FileId {
            volume: VolumeId(volume),
            ..FID
        };
        assert_eq!(FetchStatus::new(fid).unwrap_err().kind, error);
        assert_eq!(
            FetchPlan::new(fid, ObjectKind::File, 1, 0)
                .unwrap_err()
                .kind,
            error
        );
    }
    let max_ids = FileId {
        volume: VolumeId(0x7fff_ffff),
        vnode: Vnode(u32::MAX),
        uniquifier: Uniquifier(1 << 31),
    };
    assert_eq!(
        FetchStatus::new(max_ids).unwrap().encode().unwrap(),
        fixture("000000847fffffffffffffff80000000")
    );
    let _: ProtectionId = ProtectionId(-1);
}

#[test]
fn status_reads_only_qualified_fields_and_hands_on_records() {
    let wire = capture(STATUS);
    let request = FetchStatus::new(FID).unwrap();
    let response = request.decode(&wire).unwrap();
    let record = request.decode_record(&wire).unwrap();
    assert_eq!(record, StatusRecord::Known(response));
    assert_eq!(record.extent(), Some((2048, DataVersion(21))));
    let value = response.status;
    assert_eq!(response.fid, FID);
    assert_eq!(value.kind(), ObjectKind::Directory);
    assert_eq!(value.extent(), Some((2048, DataVersion(21))));
    assert_eq!(value.link_count(), 2);
    assert_eq!(value.permissions(), 0o777);
    assert_eq!(value.owner().resolved(), Some(ProtectionId(0)));
    assert_eq!(value.group().resolved(), Some(ProtectionId(0)));
    assert_eq!(value.client_mtime().unwrap().seconds(), 0x6500_0000);
    assert_eq!(value.client_mtime().unwrap().subsec_nanos(), 0);
    assert_eq!(
        value.grants().decision(Operation::Lookup),
        Decision::Granted
    );
    assert_eq!(
        value.grants().decision(Operation::Search),
        Decision::Granted
    );
    assert!(value.rights_report().unwrap().letters().eq(['r', 'l']));
    assert_eq!(response.callback, wire[84..96]);
    assert_eq!(response.volume_sync, wire[96..120]);

    for word in [0, 5, 10, 11, 12, 14] {
        for other in [0, 1 << 31, u32::MAX] {
            let mut changed = wire.clone();
            put_word(&mut changed, word, other);
            let observed = request.decode(&changed).unwrap().status;
            assert_eq!(observed.extent(), value.extent());
            assert_eq!(observed.kind(), value.kind());
            assert_eq!(observed.link_count(), value.link_count());
            assert_eq!(observed.permissions(), value.permissions());
            assert_eq!(observed.owner(), value.owner());
            assert_eq!(observed.group(), value.group());
            assert_eq!(observed.grants(), value.grants());
            assert_eq!(observed.rights_report(), value.rights_report());
            assert_eq!(observed.client_mtime(), value.client_mtime());
        }
    }
    let mut opaque = wire;
    opaque[84..].fill(0xff);
    let response = request.decode(&opaque).unwrap();
    assert_eq!(response.callback, [0xff; 12]);
    assert_eq!(response.volume_sync, [0xff; 24]);
    assert_eq!(response.status, value);
}

#[test]
fn status_rejects_bad_extent_or_kind_at_the_correct_boundary() {
    let request = FetchStatus::new(FID).unwrap();
    for length in [0, 83, 119, 121, 1024, 1025] {
        let mut bytes = capture(STATUS);
        bytes.resize(length, 0);
        assert_eq!(
            request.decode(&bytes).unwrap_err().kind,
            ErrorKind::ReplyInvalid
        );
        assert_eq!(
            request.decode_record(&bytes).unwrap_err().kind,
            ErrorKind::ReplyInvalid,
            "frame length {length}"
        );
    }
    for kind in [0, 4, u32::MAX] {
        let mut bytes = status(kind, 40, 1);
        for (high_length, extent) in [(0, Some((40, DataVersion(1)))), (1, None)] {
            put_word(&mut bytes, 16, high_length);
            let refusal = request.decode(&bytes).unwrap_err();
            assert_eq!(refusal.kind, ErrorKind::UnknownFileType);
            let record = request.decode_record(&bytes).unwrap();
            assert_eq!(
                record,
                StatusRecord::UnknownKind {
                    raw_kind: kind,
                    extent,
                    refusal
                }
            );
            assert_eq!(
                record.extent(),
                extent,
                "kind {kind}, high length {high_length}"
            );
            assert_eq!(check_status(&bytes), Err(ErrorKind::UnknownFileType));
        }
    }
    for (word, value) in [(3, 1 << 31), (16, 1), (17, 1), (18, 1), (19, 1), (20, 1)] {
        let mut wire = status(1, 40, 1);
        put_word(&mut wire, word, value);
        let reply = request.decode(&wire).unwrap();
        assert_eq!(reply.status.extent(), None, "word {word}");
        assert_eq!(reply.status.kind(), ObjectKind::File);
        assert_eq!(
            FetchPlan::from_status(reply, 0).unwrap_err().kind,
            ErrorKind::ReplyInvalid
        );
    }
    let reply = request.decode(&status(1, 0x7fff_ffff, u32::MAX)).unwrap();
    assert_eq!(
        reply.status.extent(),
        Some((0x7fff_ffff, DataVersion(u64::from(u32::MAX))))
    );
    assert_eq!(
        FetchPlan::from_status(reply, 0).unwrap_err().kind,
        ErrorKind::RangeNotSupported
    );
}

#[test]
fn status_permissions_display_ids_and_wt1_have_independent_refusals() {
    let request = FetchStatus::new(FID).unwrap();
    for (word, seconds) in [
        (0, Some(0)),
        (1, Some(1)),
        (981_173_106, Some(981_173_106)),
        (0x7fff_ffff, Some(0x7fff_ffff)),
        (1 << 31, None),
        (u32::MAX, None),
    ] {
        let mut wire = capture(STATUS);
        for (at, v) in [
            (6, 1001),
            (15, 0x8000_0000),
            (9, 0o1_7755),
            (8, 1),
            (13, word),
        ] {
            put_word(&mut wire, at, v);
        }
        let reply = request.decode(&wire).unwrap();
        let value = reply.status;
        assert_eq!(value.owner().resolved(), Some(ProtectionId(1001)));
        assert_eq!(value.group().raw(), 0x8000_0000);
        assert_eq!(value.group().resolved(), None);
        assert_eq!(value.permissions(), 0o755);
        assert_eq!(value.mode_high_bits(), 1);
        assert_eq!(
            value.grants().decision(Operation::Lookup),
            Decision::Undecided
        );
        assert_eq!(value.rights_report(), None);
        assert_eq!(value.extent(), Some((2048, DataVersion(21))));
        assert_eq!(
            value
                .client_mtime()
                .map(|time| (time.seconds(), time.subsec_nanos())),
            seconds.map(|s| (s, 0)).ok_or(TimeOutOfRange)
        );
        assert_eq!(reply.callback, wire[84..96]);
    }
    let mut wire = capture(STATUS);
    put_word(&mut wire, 6, 0x8000_0000);
    let decoded = request.decode(&wire).unwrap().status;
    assert_eq!(decoded.owner().raw(), 0x8000_0000);
    assert_eq!(decoded.owner().resolved(), None);
}

#[test]
fn fetch_requests_follow_the_checked_plan_and_observed_words() {
    let fid = FileId {
        vnode: Vnode(2),
        uniquifier: Uniquifier(2),
        ..FID
    };
    let file = FetchPlan::new(fid, ObjectKind::File, 40, 0).unwrap();
    assert_eq!(
        file.encode().unwrap(),
        capture("fs/fs-fetch-data64-file.request.hex")
    );
    let fid = FileId {
        volume: VolumeId(0x2000_0004),
        ..fid
    };
    let dir = FetchPlan::new(fid, ObjectKind::Directory, 2048, 0).unwrap();
    assert_eq!(
        dir.encode().unwrap(),
        capture("fs/fs-fetch-data64-whole.request.hex")
    );
    assert_eq!(dir.data_cap(), 2048);
    assert_eq!(dir.reply_cap(), 4096);
    for (kind, length, offset, cap) in [
        (ObjectKind::File, 0, 0, 0),
        (ObjectKind::File, CHUNK + 1, 0, CHUNK),
        (ObjectKind::File, CHUNK + 1, CHUNK, 1),
        (ObjectKind::Link, 4096, 0, 4096),
        (ObjectKind::File, 4_194_304, 3_932_160, CHUNK),
        (ObjectKind::File, 4_194_305, 4_194_304, 1),
        (ObjectKind::File, 2_147_221_504, 2_146_959_360, CHUNK),
    ] {
        let request = plan(kind, length, offset);
        let encoded = request.encode().unwrap();
        assert_eq!(
            encoded[16..24],
            [0, 0, 0, 0]
                .into_iter()
                .chain(offset.to_be_bytes())
                .collect::<Vec<_>>()
        );
        assert_eq!(encoded[24..32], [0, 0, 0, 0, 0, 4, 0, 0]);
        assert_eq!(request.data_cap(), u64::from(cap));
        assert_eq!(request.reply_cap(), u64::from(cap) + 2048);
    }
    assert_eq!((FetchPlan::REQUEST_CAP, fs::REPLY_MAX), (64, 1_050_624));
}

#[test]
fn fetch_plan_rejects_bad_lengths_offsets_and_overflow() {
    for (kind, length, offset, error) in [
        (ObjectKind::Directory, 0, 0, ErrorKind::BadLength),
        (ObjectKind::Directory, 2047, 0, ErrorKind::BadLength),
        (ObjectKind::Directory, 2049, 0, ErrorKind::BadLength),
        (ObjectKind::Directory, 53_248, 0, ErrorKind::BadLength),
        (
            ObjectKind::Directory,
            2048,
            u64::from(CHUNK),
            ErrorKind::RangeNotSupported,
        ),
        (ObjectKind::Link, 0, 0, ErrorKind::ReplyInvalid),
        (ObjectKind::Link, 4097, 0, ErrorKind::SymlinkTooLong),
        (ObjectKind::Link, 10, 1, ErrorKind::RangeNotSupported),
        (
            ObjectKind::File,
            2_147_221_505,
            0,
            ErrorKind::RangeNotSupported,
        ),
        (
            ObjectKind::File,
            u64::from(CHUNK),
            1,
            ErrorKind::RangeNotSupported,
        ),
        (
            ObjectKind::File,
            u64::from(CHUNK),
            u64::from(CHUNK),
            ErrorKind::RangeNotSupported,
        ),
        (ObjectKind::File, 0, u64::MAX, ErrorKind::RequestInvalid),
    ] {
        assert_eq!(
            FetchPlan::new(FID, kind, length, offset).unwrap_err().kind,
            error,
            "{kind:?}, {length}, {offset}"
        );
    }
    let reaches_signed_limit =
        FetchPlan::new(FID, ObjectKind::File, 2_147_221_505, 2_147_221_504).unwrap_err();
    assert_eq!(reaches_signed_limit.kind, ErrorKind::RangeNotSupported);
    assert_eq!(reaches_signed_limit.field, "offset + length");
    assert_eq!(plan(ObjectKind::Directory, 51_200, 0).data_cap(), 51_200);
}

#[test]
fn fetch_reply_is_unpadded_and_borrowed_for_every_count_residue() {
    for (text, data, kind, version) in [
        (LINK10, &b"#vol.demo."[..], ObjectKind::Link, 0),
        (LINK11, &b"%vol.demo2."[..], ObjectKind::Link, 0),
        (
            FILE40,
            &b"Forty octets of made-up fixture text...\n"[..],
            ObjectKind::File,
            1,
        ),
    ] {
        let bytes = capture(text);
        let expected = data;
        let accepted = plan(kind, u32::try_from(expected.len()).unwrap(), 0)
            .decode(&bytes)
            .unwrap();
        assert_eq!(accepted.data(), expected);
        assert_eq!(accepted.data_version(), DataVersion(version));
        assert_eq!(
            accepted.status_reply().callback,
            bytes[8 + expected.len() + 84..8 + expected.len() + 96]
        );
    }
    for size in 0..=15 {
        let bytes = reply(1, size, 91, size);
        let decoded = plan(ObjectKind::File, size, 0).decode(&bytes).unwrap();
        assert_eq!(decoded.data().as_ptr(), bytes[8..].as_ptr());
        assert_eq!(decoded.data().len(), usize::try_from(size).unwrap());
        assert_eq!(decoded.data_version(), DataVersion(91));
    }
}

#[test]
fn fetch_framing_checks_minimum_prefix_count_and_exact_size_in_order() {
    let plan = plan(ObjectKind::Link, 11, 0);
    let mut bytes = capture(LINK11);
    put_word(&mut bytes, 1, u32::MAX);
    assert_eq!(plan.decode(&bytes[..127]).unwrap_err().field, "reply");
    put_word(&mut bytes, 0, 1);
    assert_eq!(plan.decode(&bytes).unwrap_err().field, "count prefix");
    put_word(&mut bytes, 0, 0);
    assert_eq!(
        plan.decode(&bytes).unwrap_err().kind,
        ErrorKind::FetchLengthMismatch
    );
    put_word(&mut bytes, 1, 11);
    assert_eq!(
        plan.decode(&bytes[..138]).unwrap_err().kind,
        ErrorKind::ReplyInvalid
    );
    bytes.insert(19, 0);
    assert_eq!(
        plan.decode(&bytes).unwrap_err().kind,
        ErrorKind::ReplyInvalid
    );
    bytes.resize(2060, 0);
    assert_eq!(
        plan.decode(&bytes).unwrap_err().kind,
        ErrorKind::ReplyInvalid
    );
}

#[test]
fn symbolic_link_plan_checks_status_and_prefers_kind_over_length() {
    let request = FetchStatus::new(FID).unwrap();
    for (kind, mode, length) in [(1, 0o755, 4), (2, 0o755, 2048), (3, 0o644, 4)] {
        let mut wire = status(kind, length, 3);
        put_word(&mut wire, 9, mode);
        let reply = request.decode(&wire).unwrap();
        assert_eq!(
            FetchPlan::for_symbolic_link(reply).unwrap_err().kind,
            ErrorKind::FetchObjectMismatch,
            "wire kind {kind}, mode {mode:o}"
        );
    }

    let mut wire = status(3, 4, 3);
    put_word(&mut wire, 9, 0o755);
    let plan = FetchPlan::for_symbolic_link(request.decode(&wire).unwrap()).unwrap();
    let reply = encode_fetch(b"path", &wire);
    assert_eq!(plan.decode(&reply).unwrap().data(), b"path");

    put_word(&mut wire, 3, 3);
    put_word(&mut wire, 9, 0o644);
    let reply = encode_fetch(b"pat", &wire);
    assert_eq!(
        plan.decode(&reply).unwrap_err().kind,
        ErrorKind::FetchObjectMismatch
    );
}

#[test]
fn fetch_checks_reply_status_before_serving_any_data() {
    for (planned_kind, planned, reported_kind, length, count, error) in [
        (
            ObjectKind::File,
            40,
            2,
            41,
            40,
            ErrorKind::FetchLengthMismatch,
        ),
        (
            ObjectKind::File,
            40,
            2,
            40,
            40,
            ErrorKind::FetchObjectMismatch,
        ),
        (
            ObjectKind::File,
            40,
            1,
            39,
            39,
            ErrorKind::FetchLengthMismatch,
        ),
        (
            ObjectKind::Link,
            11,
            3,
            10,
            10,
            ErrorKind::FetchLengthMismatch,
        ),
        (ObjectKind::Link, 11, 3, 0, 0, ErrorKind::ReplyInvalid),
        (
            ObjectKind::Directory,
            4096,
            2,
            2048,
            2048,
            ErrorKind::FetchLengthMismatch,
        ),
        (
            ObjectKind::File,
            CHUNK + 1,
            1,
            2_147_221_505,
            CHUNK,
            ErrorKind::FetchLengthMismatch,
        ),
        (
            ObjectKind::File,
            CHUNK,
            1,
            CHUNK + 1,
            CHUNK,
            ErrorKind::FetchLengthMismatch,
        ),
        (
            ObjectKind::File,
            CHUNK,
            1,
            CHUNK - 1,
            CHUNK - 1,
            ErrorKind::FetchLengthMismatch,
        ),
        (
            ObjectKind::Directory,
            2048,
            1,
            2048,
            2048,
            ErrorKind::FetchObjectMismatch,
        ),
        (
            ObjectKind::File,
            40,
            4,
            40,
            40,
            ErrorKind::FetchObjectMismatch,
        ),
        (
            ObjectKind::File,
            40,
            4,
            40,
            39,
            ErrorKind::FetchLengthMismatch,
        ),
    ] {
        let bytes = reply(reported_kind, length, 2, count);
        assert_eq!(
            plan(planned_kind, planned, 0)
                .decode(&bytes)
                .unwrap_err()
                .kind,
            error
        );
    }
}

#[test]
fn fetch_requires_extent_and_preserves_independent_time_refusal() {
    let mut wire = reply(1, 2, 2, 2);
    put_word(&mut wire[10..], 16, 1);
    assert_eq!(
        plan(ObjectKind::File, 2, 0).decode(&wire).unwrap_err().kind,
        ErrorKind::ReplyInvalid
    );
    put_word(&mut wire[10..], 16, 0);
    put_word(&mut wire[10..], 13, 1 << 31);
    let accepted = plan(ObjectKind::File, 2, 0).decode(&wire).unwrap();
    assert_eq!(accepted.data(), b"aa");
    assert_eq!(
        accepted.status_reply().status.client_mtime(),
        Err(TimeOutOfRange)
    );
    let directory = reply(2, 2048, 21, 2048);
    assert_eq!(
        plan(ObjectKind::Directory, 2048, 0)
            .decode(&directory)
            .unwrap()
            .data()
            .len(),
        2048
    );
    let eof = plan(ObjectKind::File, CHUNK + 2, CHUNK);
    assert_eq!(eof.decode(&reply(1, CHUNK - 1, 1, 0)).unwrap().data(), []);
}

#[test]
fn assembly_covers_the_whole_plan_and_binds_the_reply_version() {
    let length = CHUNK + 11;
    let mut buffer = vec![0; usize::try_from(length).unwrap()];
    let mut assembly = FileAssembly::new(planning(length), &mut buffer).unwrap();
    assert_eq!(
        assembly.next_fetch().unwrap().unwrap().data_cap(),
        u64::from(CHUNK)
    );
    let first = reply(1, length, 4, CHUNK);
    assert_eq!(
        assembly.push(&first).unwrap().status.extent(),
        Some((u64::from(length), DataVersion(4)))
    );
    assert_eq!(assembly.next_fetch().unwrap().unwrap().data_cap(), 11);
    let mut final_reply = reply(1, length, 4, 11);
    final_reply[8..19].fill(b'b');
    assembly.push(&final_reply).unwrap();
    assert_eq!(assembly.next_fetch(), Ok(None));
    let (data, version) = assembly.finish().unwrap();
    assert_eq!(version, DataVersion(4));
    assert_eq!(data.len(), usize::try_from(length).unwrap());
    assert!(
        data[..usize::try_from(CHUNK).unwrap()]
            .iter()
            .all(|octet| *octet == b'a')
    );
    assert!(data.ends_with(&[b'b'; 11]));

    let mut empty = FileAssembly::new(planning(0), &mut []).unwrap();
    assert_eq!(empty.next_fetch().unwrap().unwrap().data_cap(), 0);
    empty.push(&reply(1, 0, 7, 0)).unwrap();
    assert_eq!(empty.finish(), Ok((&[][..], DataVersion(7))));
}

#[test]
fn assembly_discards_changed_or_incomplete_objects() {
    let length = CHUNK + 11;
    let mut buffer = vec![0; usize::try_from(length).unwrap()];
    assert_eq!(
        FileAssembly::new(planning(length), &mut buffer[..1])
            .unwrap_err()
            .kind,
        ErrorKind::RequestInvalid
    );
    for (initial_len, final_len, version, count, error) in [
        (Some(length), length, 5, 11, ErrorKind::FetchObjectMismatch),
        (
            Some(length),
            length - 1,
            4,
            10,
            ErrorKind::FetchObjectMismatch,
        ),
        (
            Some(length - 1),
            length - 1,
            4,
            10,
            ErrorKind::FetchLengthMismatch,
        ),
        (None, 4_194_305, 4, CHUNK, ErrorKind::FetchLengthMismatch),
    ] {
        let mut assembly = FileAssembly::new(planning(length), &mut buffer).unwrap();
        if let Some(initial_len) = initial_len {
            assembly.push(&reply(1, initial_len, 4, CHUNK)).unwrap();
        }
        assert_eq!(
            assembly
                .push(&reply(1, final_len, version, count))
                .unwrap_err()
                .kind,
            error,
            "reply length {final_len}, version {version}"
        );
        assert_eq!(
            assembly.next_fetch().unwrap_err().kind,
            ErrorKind::FetchLengthMismatch
        );
        assert_eq!(
            assembly.finish().unwrap_err().kind,
            ErrorKind::FetchLengthMismatch
        );
    }
    let mut assembly = FileAssembly::new(planning(length), &mut buffer).unwrap();
    let oversized = reply(1, 4_194_305, 4, CHUNK);
    let error = assembly
        .next_fetch()
        .unwrap()
        .unwrap()
        .decode(&oversized)
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::FetchLengthMismatch);
    assert_eq!(error.field, "object length");

    assembly.push(&reply(1, length, 4, CHUNK)).unwrap();
    assert_eq!(
        assembly.finish().unwrap_err().kind,
        ErrorKind::FetchLengthMismatch
    );
}

#[test]
fn assembly_refuses_an_agreed_length_longer_than_a_full_chunk_plan() {
    let length = 2 * CHUNK;
    let mut buffer = vec![0; usize::try_from(length).unwrap()];
    let mut assembly = FileAssembly::new(planning(length), &mut buffer).unwrap();
    let bytes = reply(1, length + 1, 4, CHUNK);
    assembly.push(&bytes).unwrap();
    assembly.push(&bytes).unwrap();
    assert_eq!(
        assembly.finish().unwrap_err().kind,
        ErrorKind::FetchLengthMismatch
    );
}

#[test]
fn assembly_checks_destination_size_before_allocation() {
    for (kind, length, expected) in [
        (1, 0, Ok(0)),
        (1, 4_194_304, Ok(4_194_304)),
        (1, 4_194_305, Err(ErrorKind::RangeNotSupported)),
        (1, (1 << 31) - 1, Err(ErrorKind::RangeNotSupported)),
        (1, 1 << 31, Err(ErrorKind::ReplyInvalid)),
        (2, 2048, Err(ErrorKind::RangeNotSupported)),
        (3, 10, Err(ErrorKind::RangeNotSupported)),
    ] {
        let reply = FetchStatus::new(FID)
            .unwrap()
            .decode(&status(kind, length, 3))
            .unwrap();
        assert_eq!(
            FileAssembly::buffer_len(reply).map_err(|error| error.kind),
            expected
        );
        if let Err(expected) = expected {
            assert_eq!(
                FileAssembly::new(reply, &mut []).unwrap_err().kind,
                expected
            );
        }
    }
}

#[test]
fn assembly_finish_requires_all_planned_octets_even_at_reply_eof() {
    let length = CHUNK + 1;
    let mut buffer = vec![0; usize::try_from(length).unwrap()];
    let mut assembly = FileAssembly::new(planning(length), &mut buffer).unwrap();
    assembly.push(&reply(1, CHUNK, 4, CHUNK)).unwrap();
    assert_eq!(
        assembly.finish().unwrap_err().kind,
        ErrorKind::FetchLengthMismatch
    );
}

#[test]
fn range_assembly_refuses_wrong_buffer_size() {
    let status = planning(10);
    assert_eq!(FileAssembly::range_buffer_len(status, 3, 2), Ok(2));
    for size in [1, 3] {
        assert_eq!(
            FileAssembly::new_range(status, 3, 2, &mut [0; 3][..size])
                .unwrap_err()
                .kind,
            ErrorKind::RequestInvalid
        );
    }
}

#[test]
fn range_assembly_refuses_nonfiles_and_unresolved_extents() {
    let request = FetchStatus::new(FID).unwrap();
    let mut unresolved = status(1, 10, 3);
    put_word(&mut unresolved, 16, 1);
    for (bytes, expected) in [
        (status(2, 2048, 3), ErrorKind::RangeNotSupported),
        (status(3, 10, 3), ErrorKind::RangeNotSupported),
        (unresolved, ErrorKind::ReplyInvalid),
    ] {
        let status = request.decode(&bytes).unwrap();
        assert_eq!(
            FileAssembly::range_buffer_len(status, 0, 0)
                .unwrap_err()
                .kind,
            expected
        );
        assert_eq!(
            FileAssembly::new_range(status, 0, 0, &mut [])
                .unwrap_err()
                .kind,
            expected
        );
    }
}

#[test]
fn range_assembly_clips_max_length_from_inside_file() {
    let plan = planning(10);
    assert_eq!(FileAssembly::range_buffer_len(plan, 7, u64::MAX), Ok(3));
    let mut buffer = [0; 3];
    let mut assembly = FileAssembly::new_range(plan, 7, u64::MAX, &mut buffer).unwrap();
    let frame = encode_fetch(b"789", &status(1, 10, 3));
    assembly.push(&frame).unwrap();
    assert_eq!(assembly.finish(), Ok((&b"789"[..], DataVersion(3))));
}

#[test]
fn exact_plan_checks_bounds_and_proof_keeps_its_cap_at_zero() {
    let status = planning(524_293);
    for (offset, wanted, expected) in [
        (17, 0, ErrorKind::RequestInvalid),
        (17, 262_145, ErrorKind::RangeNotSupported),
        (524_290, 4, ErrorKind::RangeNotSupported),
        (u64::MAX, 1, ErrorKind::RequestInvalid),
    ] {
        assert_eq!(
            FetchPlan::exact(status, offset, wanted).unwrap_err().kind,
            expected
        );
    }
    let exact = FetchPlan::exact(status, 524_290, 3).unwrap();
    assert!(exact.matches_status(status));
    assert!(!exact.matches_status(planning(524_294)));
    assert_eq!((exact.data_cap(), exact.reply_cap()), (3, 2051));
    assert_eq!(
        exact.encode().unwrap(),
        fixture("0001000120000007000000010000000100000000000800020000000000000003")
    );
    let empty = planning(0);
    let proof = FetchPlan::read_proof(empty).unwrap();
    assert!(proof.matches_status(empty));
    assert!(!proof.matches_status(status));
    assert_eq!((proof.data_cap(), proof.reply_cap()), (1, 2049));
    assert_eq!(
        proof.encode().unwrap(),
        fixture("0001000120000007000000010000000100000000000000000000000000000001")
    );
}

#[test]
fn range_assembly_refuses_finish_before_last_span() {
    let length = 2 * CHUNK + 5;
    let mut buffer = vec![0; CHUNK as usize + 2];
    let mut assembly =
        FileAssembly::new_range(planning(length), 17, u64::from(CHUNK) + 2, &mut buffer).unwrap();
    assembly.push(&reply(1, length, 3, CHUNK)).unwrap();
    assert_eq!(assembly.next_fetch().unwrap().unwrap().data_cap(), 2);
    assert_eq!(
        assembly.finish().unwrap_err().kind,
        ErrorKind::FetchLengthMismatch
    );
}

#[test]
fn range_assembly_refuses_reuse_after_a_changed_second_span() {
    let length = 2 * CHUNK + 5;
    let mut buffer = vec![0; CHUNK as usize + 2];
    let mut assembly =
        FileAssembly::new_range(planning(length), 17, u64::from(CHUNK) + 2, &mut buffer).unwrap();
    assembly.push(&reply(1, length, 3, CHUNK)).unwrap();
    assert_eq!(
        assembly.push(&reply(1, length, 4, 2)).unwrap_err().kind,
        ErrorKind::FetchObjectMismatch
    );
    let next = assembly.next_fetch().unwrap_err().kind;
    let push = assembly.push(&reply(1, length, 3, 2)).unwrap_err().kind;
    let finish = assembly.finish().unwrap_err().kind;
    assert_eq!([next, push, finish], [ErrorKind::FetchLengthMismatch; 3]);
}

#[test]
fn range_assembly_refuses_push_after_end() {
    let mut buffer = [0; 2];
    let mut assembly = FileAssembly::new_range(planning(10), 5, 2, &mut buffer).unwrap();
    let frame = reply(1, 10, 3, 2);
    assembly.push(&frame).unwrap();
    assert_eq!(assembly.next_fetch(), Ok(None));
    assert_eq!(
        assembly.push(&frame).unwrap_err().kind,
        ErrorKind::RequestInvalid
    );
    assert_eq!(
        assembly.finish().unwrap_err().kind,
        ErrorKind::FetchLengthMismatch
    );
}

#[test]
fn range_proof_compares_qualified_extent_at_every_length() {
    for (length, kind, fetched, version, count, expected) in [
        (4, 1, 5, 3, 1, Err(ErrorKind::FetchObjectMismatch)),
        (
            CHUNK + 4,
            1,
            CHUNK + 3,
            3,
            1,
            Err(ErrorKind::FetchObjectMismatch),
        ),
        (4, 1, 0, 3, 0, Err(ErrorKind::FetchObjectMismatch)),
        (4, 1, 4, 4, 1, Err(ErrorKind::FetchObjectMismatch)),
        (0, 1, 1, 3, 1, Err(ErrorKind::FetchObjectMismatch)),
        (0, 1, 0, 4, 0, Err(ErrorKind::FetchObjectMismatch)),
        (4, 1, 4, 3, 0, Err(ErrorKind::FetchLengthMismatch)),
        (0, 1, 0, 3, 1, Err(ErrorKind::FetchLengthMismatch)),
        (0, 1, 2, 3, 2, Err(ErrorKind::FetchLengthMismatch)),
        (0, 2, 0, 3, 0, Err(ErrorKind::FetchObjectMismatch)),
        (0, 1, 1 << 31, 3, 0, Err(ErrorKind::ReplyInvalid)),
        (4, 1, 4, 3, 1, Ok(())),
        (0, 1, 0, 3, 0, Ok(())),
    ] {
        let mut proof = FileAssembly::new_range(planning(length), u64::MAX, 1, &mut []).unwrap();
        assert_eq!(
            proof
                .push(&reply(kind, fetched, version, count))
                .map(|_| ())
                .map_err(|err| err.kind),
            expected
        );
        assert_eq!(
            proof.finish().map(|(data, _)| data).map_err(|err| err.kind),
            expected
                .map(|()| &[][..])
                .map_err(|_| ErrorKind::FetchLengthMismatch)
        );
    }
}

#[test]
fn mount_text_fetch_checks_kind_extent_and_version_before_exposing_text() {
    let request = FetchStatus::new(FID).unwrap();
    let mut planning = status(3, 4, 3);
    put_word(&mut planning, 9, 0o644);
    let plan = FetchPlan::for_mount_text(request.decode(&planning).unwrap()).unwrap();
    let text = b"%v.\0";
    assert_eq!(
        plan.decode(&encode_fetch(text, &planning)).unwrap().data(),
        text
    );

    let mut shortened = planning.clone();
    put_word(&mut shortened, 3, 3);
    assert_eq!(
        plan.decode(&encode_fetch(b"%v.", &shortened))
            .unwrap_err()
            .kind,
        ErrorKind::FetchLengthMismatch
    );

    for (word, changed, expected) in [
        (1, 1, ErrorKind::FetchObjectMismatch),
        (9, 0o645, ErrorKind::FetchObjectMismatch),
        (3, 3, ErrorKind::FetchLengthMismatch),
        (3, 1 << 31, ErrorKind::ReplyInvalid),
        (4, 4, ErrorKind::FetchObjectMismatch),
    ] {
        let mut fetched = planning.clone();
        put_word(&mut fetched, word, changed);
        let reply = encode_fetch(text, &fetched);
        assert_eq!(
            plan.decode(&reply).unwrap_err().kind,
            expected,
            "word {word}"
        );
    }
}

mod bulk;
