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

use ironafs_proto::fs::{
    FetchPlan, FetchReply, FetchStatus, FileAssembly, InlineBulkStatus, StatusRecord, StatusReply,
};
use ironafs_proto::{
    DataVersion, Decision, ErrorKind, FileId, ObjectKind, Operation, ProtectionId, Uniquifier,
    Vnode, VolumeId,
};

use super::wire::{put_word, word, words};

use ErrorKind::{
    BadLength, FetchLengthMismatch, FetchObjectMismatch, RangeNotSupported, ReplyInvalid,
    RequestInvalid, SymlinkTooLong, UnknownFileType,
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
            || !matches!(
                op,
                Operation::Lookup | Operation::ReadDirectory | Operation::Search
            ) {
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

    assert_eq!(bytes.get(84..96), Some(reply.callback.as_slice()));
    assert_eq!(bytes.get(96..120), Some(reply.volume_sync.as_slice()));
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
    let actual = request.decode(bytes);
    assert_eq!(
        actual
            .map(|reply| reply.status.kind())
            .map_err(|error| error.kind),
        expected
    );
    let decoded = request.decode_record(bytes);
    assert_eq!(
        decoded.err().map(|error| error.kind),
        expected.err().filter(|kind| *kind != UnknownFileType)
    );
    if let Ok(record) = decoded {
        assert_eq!(
            record.extent(),
            extent(bytes).map(|(len, version)| (u64::from(len), DataVersion(u64::from(version))))
        );
        assert_eq!(
            match record {
                StatusRecord::Known(reply) => Ok(reply),
                StatusRecord::UnknownKind { refusal, .. } => Err(refusal),
            },
            actual
        );
    }
    if let Ok(StatusRecord::Known(reply)) = decoded {
        for at in [0, 5, 10, 11, 12, 14] {
            let mut changed = bytes.to_vec();
            put_word(&mut changed, at, !word(bytes, at));
            assert_eq!(
                request.decode(&changed).map(|reply| reply.status),
                Ok(reply.status),
                "status word {at}"
            );
        }
        check_status_fields(reply, bytes, expected.unwrap());
        let expected_file = extent(bytes).ok_or(ReplyInvalid).and_then(|(length, _)| {
            let kind = expected.unwrap();
            valid_length(kind, length)?;
            if kind == ObjectKind::File {
                Ok(length)
            } else {
                Err(RangeNotSupported)
            }
        });
        let expected_len = expected_file.and_then(|length| {
            if length <= 4_194_304 {
                Ok(usize::try_from(length).unwrap())
            } else {
                Err(RangeNotSupported)
            }
        });
        assert_eq!(
            FileAssembly::buffer_len(reply).map_err(|err| err.kind),
            expected_len
        );
        let offset = expected_file.map_or(0, |len| u64::from(len.saturating_sub(1)));
        let expected_range = expected_file.map(|len| usize::from(len != 0));
        assert_eq!(
            FileAssembly::range_buffer_len(reply, offset, u64::MAX).map_err(|err| err.kind),
            expected_range
        );
        assert_eq!(
            FileAssembly::new_range(reply, offset, u64::MAX, &mut [0; 2])
                .unwrap_err()
                .kind,
            expected_range.err().unwrap_or(RequestInvalid)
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
        ObjectKind::File if length > 2_147_221_504 => Err(RangeNotSupported),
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
        let whole = self.kind != ObjectKind::File || self.length <= CHUNK;
        self.reference_shape(bytes, cap, self.wanted(), whole)
    }

    fn reference_shape(
        self,
        bytes: &[u8],
        cap: u32,
        wanted: u32,
        whole: bool,
    ) -> Result<(&[u8], &[u8]), ErrorKind> {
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
        let (length, _) = extent(tail).ok_or(ReplyInvalid)?;
        // Form the range the server actually had available starting at our offset.
        let available = length.saturating_sub(self.offset);
        if count != available.min(wanted) {
            return Err(FetchLengthMismatch);
        }
        if status_kind(tail) != Ok(self.kind) {
            return Err(FetchObjectMismatch);
        }
        let kind = self.kind;
        if kind == ObjectKind::Link && length == 0 {
            return Err(ReplyInvalid);
        }
        if whole && (count != self.length || count != length) {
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
    assert_eq!(actual.map(FetchReply::data), expected.map(|(data, _)| data));
    if let (Ok(reply), Ok((data, tail))) = (actual, expected) {
        assert_eq!(reply.data().as_ptr(), data.as_ptr());
        check_status_fields(reply.status_reply(), tail, case.kind);
        assert_eq!(reply.data_version(), DataVersion(u64::from(word(tail, 4))));
        assert_eq!(encode_fetch(reply.data(), tail), bytes);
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
    if let Ok((data, tail)) = expected {
        assert_eq!(assembly.next_fetch(), Ok(None));
        assert_eq!(
            assembly.finish(),
            Ok((data, DataVersion(u64::from(word(tail, 4)))))
        );
    } else {
        assert_eq!(
            assembly.next_fetch().map_err(|err| err.kind),
            Err(FetchLengthMismatch)
        );
        assert_eq!(
            assembly.finish().map_err(|err| err.kind),
            Err(FetchLengthMismatch)
        );
    }
    check_range_assembly(reply, bytes, length);
}

#[track_caller]
fn check_range_assembly(planning: StatusReply, source: &[u8], length: u32) {
    let offset = u32::from(length > 1);
    let count = length - offset;
    let size = usize::try_from(count).unwrap();
    let wanted = count.max(1);
    let offset_word = u64::from(offset);
    // Remove the first data octet where present, preserving the prefix,
    // status and any frame size discrepancy relative to the count.
    let mut bytes = source.to_vec();
    if offset != 0 && bytes.len() > 8 {
        bytes.remove(8);
        put_word(&mut bytes, 1, count);
    }
    assert_eq!(
        FileAssembly::range_buffer_len(planning, offset_word, u64::MAX),
        Ok(size)
    );
    let mut buffer = vec![0; size];
    let early = FileAssembly::new_range(planning, offset_word, u64::MAX, &mut buffer).unwrap();
    assert_eq!(early.finish().unwrap_err().kind, FetchLengthMismatch);

    let expected = FetchCase {
        kind: ObjectKind::File,
        length,
        offset,
    }
    .reference_shape(&bytes, wanted, wanted, false)
    .and_then(|(data, tail)| {
        if extent(tail) == Some((length, 0)) {
            Ok(data)
        } else {
            Err(FetchObjectMismatch)
        }
    });
    let mut assembly =
        FileAssembly::new_range(planning, offset_word, u64::MAX, &mut buffer).unwrap();
    let plan = assembly.next_fetch().unwrap().unwrap();
    let wire = plan.encode().unwrap();
    assert_eq!(
        (
            word(&wire, 4),
            word(&wire, 5),
            word(&wire, 6),
            word(&wire, 7)
        ),
        (0, offset, 0, wanted)
    );
    assert_eq!(plan.data_cap(), u64::from(wanted));
    assert_eq!(
        assembly.push(&bytes).map(|_| ()).map_err(|err| err.kind),
        expected.map(|_| ())
    );
    if let Ok(data) = expected {
        assert_eq!(assembly.next_fetch(), Ok(None));
        assert_eq!(assembly.finish(), Ok((data, DataVersion(0))));
        let mut complete =
            FileAssembly::new_range(planning, offset_word, u64::MAX, &mut buffer).unwrap();
        complete.push(&bytes).unwrap();
        assert_eq!(complete.push(&bytes).unwrap_err().kind, RequestInvalid);
    } else {
        assert_eq!(assembly.next_fetch().unwrap_err().kind, FetchLengthMismatch);
        assert_eq!(assembly.push(&bytes).unwrap_err().kind, FetchLengthMismatch);
        assert_eq!(assembly.finish().unwrap_err().kind, FetchLengthMismatch);
    }
}

#[track_caller]
fn check_bulk(bytes: &[u8]) {
    let ids = [FID; InlineBulkStatus::MAX_IDS];
    for count in [1, 3, InlineBulkStatus::MAX_IDS] {
        let request = InlineBulkStatus::new(ids.get(..count).unwrap()).unwrap();
        let got = request.decode(bytes);
        assert_eq!(
            request.validate(bytes),
            got.as_ref().map(|_| ()).map_err(|error| *error)
        );
        if bytes.len() != 32 + 96 * count {
            assert_eq!(got.unwrap_err().kind, ReplyInvalid);
        } else if word(bytes, 0) as usize != count || word(bytes, 1 + 21 * count) as usize != count
        {
            assert_eq!(got.unwrap_err().kind, ErrorKind::BulkCountMismatch);
        } else if let Ok(kinds) = got.unwrap() {
            assert_eq!(kinds.len(), count);
            for (index, hint) in kinds.into_iter().enumerate() {
                let start = 1 + 21 * index;
                let expected = match word(bytes, start + 1) {
                    1 => Some(ObjectKind::File),
                    2 => Some(ObjectKind::Directory),
                    _ => None,
                };
                let qualified =
                    word(bytes, start + 3) < 1 << 31 && word(bytes, start + 13) < 1 << 31;
                assert_eq!(hint, expected.filter(|_| qualified));
            }
        }
    }
}

#[track_caller]
pub(crate) fn check(bytes: &[u8]) {
    check_bulk(bytes);
    let _ = check_status(bytes);
    let count = if bytes.len() >= 8 { word(bytes, 1) } else { 0 };
    for (kind, length, offset) in [
        (ObjectKind::File, count, 0),
        (ObjectKind::Link, count.clamp(1, 4096), 0),
        (ObjectKind::Directory, 2048, 0),
        (ObjectKind::File, 4_194_305, 4_194_304),
        (ObjectKind::File, 2_147_221_504, 2_146_959_360),
        (ObjectKind::File, 2_147_221_505, 0),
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
