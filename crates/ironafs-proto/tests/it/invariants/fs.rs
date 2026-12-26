// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reference checks for the narrowed file-service rules in sections 5.4 and 5.7.

#![cfg_attr(
    not(test),
    expect(
        clippy::unwrap_used,
        reason = "failed assertions in the fuzz oracle are findings"
    )
)]

use ironafs_proto::fs::{FetchPlan, FetchStatus, FileAssembly, StatusReply};
use ironafs_proto::{
    DataVersion, Decision, ErrorKind, FileId, ObjectKind, Operation, ProtectionId, Uniquifier,
    Vnode, VolumeId,
};

use super::wire::{put_word, word, words};

use ErrorKind::{
    BadLength, FetchLengthMismatch, FetchObjectMismatch, RangeNotSupported, ReplyInvalid,
    SymlinkTooLong, UnknownFileType,
};

const FID: FileId = FileId {
    volume: VolumeId(1),
    vnode: Vnode(2),
    uniquifier: Uniquifier(3),
};
pub(crate) const CHUNK: u32 = 262_144;

fn status_kind(bytes: &[u8]) -> Result<ObjectKind, ErrorKind> {
    if bytes.len() != 120 {
        return Err(ReplyInvalid);
    }
    match word(bytes, 1) {
        1 => Ok(ObjectKind::File),
        2 => Ok(ObjectKind::Directory),
        3 => Ok(ObjectKind::Link),
        _ => Err(UnknownFileType),
    }
}

fn extent(bytes: &[u8]) -> Option<(u32, u32)> {
    let length = word(bytes, 3);
    (length < 0x8000_0000 && (16..21).all(|at| word(bytes, at) == 0))
        .then(|| (length, word(bytes, 4)))
}

#[track_caller]
fn check_status_fields(reply: StatusReply, bytes: &[u8], kind: ObjectKind) {
    let status = reply.status;
    assert_eq!(Some(reply.wire_status.as_slice()), bytes.get(..84));
    assert_eq!(reply.fid, FID);
    assert_eq!(status.kind(), kind);
    assert_eq!(status.link_count(), word(bytes, 2));
    assert_eq!(
        status.extent(),
        extent(bytes).map(|(len, version)| (u64::from(len), DataVersion(u64::from(version))))
    );
    for (id, at) in [(status.owner(), 6), (status.group(), 15)] {
        let raw = word(bytes, at);
        assert_eq!(id.raw(), raw);
        assert_eq!(id.resolved(), i32::try_from(raw).ok().map(ProtectionId));
    }

    let masks = [word(bytes, 7), word(bytes, 8)];
    let [a, b] = masks;
    assert_eq!(status.raw_masks(), masks);
    let mode = word(bytes, 9);
    assert_eq!(status.permissions(), mode % 512);
    assert_eq!(status.mode_high_bits(), (mode / 4096).count_ones());
    let timestamp = i32::try_from(word(bytes, 13)).ok();
    assert_eq!(
        status
            .client_mtime()
            .ok()
            .map(|time| (time.seconds(), time.subsec_nanos())),
        timestamp.map(|secs| (i64::from(secs), 0))
    );
    for op in [
        Operation::Lookup,
        Operation::ReadDirectory,
        Operation::Search,
        Operation::Read,
        Operation::Execute,
        Operation::ReadLink,
    ] {
        let decision = if a != b
            || kind != ObjectKind::Directory
            || !matches!(op, Operation::Lookup | Operation::ReadDirectory)
        {
            Decision::Undecided
        } else if a & 8 != 0 {
            Decision::Granted
        } else {
            Decision::Denied
        };
        assert_eq!(
            status.grants().decision(op),
            decision,
            "{kind:?}, {masks:?}, {mode:#o}, {op:?}"
        );
    }
    let report = status.rights_report().map(|report| {
        (
            report.letters().collect::<Vec<_>>(),
            report.has_unknown_bits(),
        )
    });
    let letters = "rwildka"
        .chars()
        .enumerate()
        .filter_map(|(bit, letter)| (a & (1 << bit) != 0).then_some(letter))
        .collect();
    assert_eq!(report, (a == b).then_some((letters, a > 127)));

    assert_eq!(encode_status(reply), bytes);
}

fn encode_status(reply: StatusReply) -> Vec<u8> {
    let status = reply.status;
    let mut bytes = reply.wire_status.to_vec();
    let kind = match status.kind() {
        ObjectKind::File => 1,
        ObjectKind::Directory => 2,
        ObjectKind::Link => 3,
    };
    let [first, second] = status.raw_masks();
    let mode = word(&bytes, 9) & !0o777;
    for (at, value) in [
        (1, kind),
        (2, status.link_count()),
        (6, status.owner().raw()),
        (7, first),
        (8, second),
        (9, mode | status.permissions()),
        (15, status.group().raw()),
    ] {
        put_word(&mut bytes, at, value);
    }
    if let Some((length, version)) = status.extent() {
        put_word(&mut bytes, 3, u32::try_from(length).unwrap());
        put_word(&mut bytes, 4, u32::try_from(version.0).unwrap());
    }
    if let Ok(time) = status.client_mtime() {
        put_word(&mut bytes, 13, u32::try_from(time.seconds()).unwrap());
    }
    bytes.extend(reply.callback);
    bytes.extend(reply.volume_sync);
    bytes
}

pub(crate) fn encode_fetch(data: &[u8], status: &[u8]) -> Vec<u8> {
    let mut encoded = words([0, u32::try_from(data.len()).unwrap()]);
    encoded.extend(data);
    encoded.extend(status);
    encoded
}

#[track_caller]
pub(crate) fn check_status(bytes: &[u8]) -> Result<(), ErrorKind> {
    let request = FetchStatus::new(FID).unwrap();
    let encoded = request.encode().unwrap();
    assert_eq!(encoded.len(), 16);
    assert!((0..4).map(|at| word(&encoded, at)).eq([
        132,
        FID.volume.0,
        FID.vnode.0,
        FID.uniquifier.0
    ]));
    let expected = status_kind(bytes);
    let actual = request.decode(bytes).map_err(|error| error.kind);
    assert_eq!(actual.map(|reply| reply.status.kind()), expected);
    if let Ok(reply) = actual {
        check_status_fields(reply, bytes, expected.unwrap());
        let expected_len = extent(bytes).ok_or(ReplyInvalid).and_then(|(length, _)| {
            let kind = expected.unwrap();
            valid_length(kind, length)?;
            if kind == ObjectKind::File {
                Ok(usize::try_from(length).unwrap())
            } else {
                Err(RangeNotSupported)
            }
        });
        assert_eq!(
            FileAssembly::buffer_len(reply).map_err(|err| err.kind),
            expected_len
        );
    }
    expected.map(|_| ())
}

fn valid_length(kind: ObjectKind, length: u32) -> Result<(), ErrorKind> {
    match kind {
        ObjectKind::Directory
            if length == 0 || length / 2048 > 25 || !length.is_multiple_of(2048) =>
        {
            Err(BadLength)
        }
        ObjectKind::Link if length == 0 => Err(ReplyInvalid),
        ObjectKind::Link if length > 4096 => Err(SymlinkTooLong),
        ObjectKind::File if length > 4_194_304 => Err(RangeNotSupported),
        _ => Ok(()),
    }
}

#[derive(Clone, Copy)]
pub(crate) struct FetchCase {
    pub(crate) kind: ObjectKind,
    pub(crate) length: u32,
    pub(crate) offset: u32,
}

impl FetchCase {
    fn cap(self) -> Result<u32, ErrorKind> {
        valid_length(self.kind, self.length)?;
        if self.offset == 0 {
            return Ok(if self.kind == ObjectKind::File {
                self.length.min(CHUNK)
            } else {
                self.length
            });
        }
        if self.kind != ObjectKind::File
            || !self.offset.is_multiple_of(CHUNK)
            || self.offset >= self.length
        {
            return Err(RangeNotSupported);
        }
        Ok((self.length - self.offset).min(CHUNK))
    }

    fn wanted(self) -> u32 {
        if self.kind == ObjectKind::Directory {
            999_999_999
        } else {
            CHUNK
        }
    }

    fn reference(self, bytes: &[u8], cap: u32) -> Result<(&[u8], &[u8]), ErrorKind> {
        if bytes.len() < 128 || word(bytes, 0) != 0 {
            return Err(ReplyInvalid);
        }
        let count = word(bytes, 1);
        if count > cap {
            return Err(FetchLengthMismatch);
        }
        let end = 8 + usize::try_from(count).unwrap();
        if bytes.len() != end + 120 {
            return Err(ReplyInvalid);
        }
        let tail = bytes.get(end..).unwrap();
        let kind = status_kind(tail)?;
        let (length, _) = extent(tail).ok_or(ReplyInvalid)?;
        // Form the range the server actually had available starting at our offset.
        let available = length.saturating_sub(self.offset);
        if count != available.min(self.wanted()) {
            return Err(FetchLengthMismatch);
        }
        if kind != self.kind {
            return Err(FetchObjectMismatch);
        }
        if kind == ObjectKind::Link && length == 0 {
            return Err(ReplyInvalid);
        }
        if (kind != ObjectKind::File || self.length <= CHUNK)
            && (count != self.length || count != length)
        {
            return Err(FetchLengthMismatch);
        }
        if kind == ObjectKind::File && valid_length(kind, length).is_err() {
            return Err(FetchLengthMismatch);
        }
        Ok((bytes.get(8..end).unwrap(), tail))
    }
}

#[track_caller]
pub(crate) fn check_fetch(bytes: &[u8], case: FetchCase) -> Result<(), ErrorKind> {
    let actual = FetchPlan::new(
        FID,
        case.kind,
        u64::from(case.length),
        u64::from(case.offset),
    )
    .map_err(|error| error.kind);
    let cap = case.cap();
    assert_eq!(actual.map(FetchPlan::data_cap), cap.map(u64::from));
    let plan = actual?;
    let cap = cap.unwrap();
    assert_eq!(plan.reply_cap(), u64::from(cap) + 2048);
    let encoded = plan.encode().unwrap();
    assert_eq!(encoded.len(), 32);
    assert!((0..8).map(|at| word(&encoded, at)).eq([
        65537,
        FID.volume.0,
        FID.vnode.0,
        FID.uniquifier.0,
        0,
        case.offset,
        0,
        case.wanted()
    ]));
    let expected = case.reference(bytes, cap);
    let actual = plan.decode(bytes).map_err(|error| error.kind);
    assert_eq!(
        actual.map(|reply| reply.data()),
        expected.map(|(data, _)| data)
    );
    if let (Ok(reply), Ok((data, tail))) = (actual, expected) {
        assert_eq!(reply.data().as_ptr(), data.as_ptr());
        check_status_fields(reply.status_reply(), tail, case.kind);
        assert_eq!(reply.data_version(), DataVersion(u64::from(word(tail, 4))));
        assert_eq!(
            encode_fetch(reply.data(), &encode_status(reply.status_reply())),
            bytes
        );
    }
    expected.map(|_| ())
}

#[track_caller]
fn check_assembly(bytes: &[u8], length: u32) {
    // Synthesize one bounded whole-file plan, regardless of the incoming kind.
    let mut planning = [0; 120];
    put_word(&mut planning, 1, 1);
    put_word(&mut planning, 3, length);
    let reply = FetchStatus::new(FID).unwrap().decode(&planning).unwrap();
    let length_usize = usize::try_from(length).unwrap();
    assert_eq!(FileAssembly::buffer_len(reply), Ok(length_usize));
    let mut buffer = vec![0; length_usize];
    let mut assembly = FileAssembly::new(reply, &mut buffer).unwrap();
    assert_eq!(
        assembly.next_fetch().unwrap().unwrap().data_cap(),
        u64::from(length)
    );
    let expected = FetchCase {
        kind: ObjectKind::File,
        length,
        offset: 0,
    }
    .reference(bytes, length);
    assert_eq!(
        assembly.push(bytes).map(|_| ()).map_err(|err| err.kind),
        expected.map(|_| ())
    );
    match expected {
        Ok((data, tail)) => {
            assert_eq!(assembly.next_fetch(), Ok(None));
            assert_eq!(
                assembly.finish(),
                Ok((data, DataVersion(u64::from(word(tail, 4)))))
            );
        }
        Err(_) => {
            assert_eq!(
                assembly.next_fetch().map_err(|err| err.kind),
                Err(FetchLengthMismatch)
            );
            assert_eq!(
                assembly.finish().map_err(|err| err.kind),
                Err(FetchLengthMismatch)
            );
        }
    }
}

#[track_caller]
pub(crate) fn check(bytes: &[u8]) {
    let _ = check_status(bytes);
    let count = if bytes.len() >= 8 { word(bytes, 1) } else { 0 };
    for (kind, length, offset) in [
        (ObjectKind::File, count, 0),
        (ObjectKind::Link, count.clamp(1, 4096), 0),
        (ObjectKind::Directory, 2048, 0),
        (ObjectKind::File, 4_194_304, CHUNK),
    ] {
        let _ = check_fetch(
            bytes,
            FetchCase {
                kind,
                length,
                offset,
            },
        );
    }
    if count <= CHUNK && usize::try_from(count).unwrap() <= bytes.len() {
        check_assembly(bytes, count);
    }
}
