// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! File status and bounded data fetches for anonymous reads.

use alloc::vec::Vec;

use ironafs_time::WallTime;

use crate::grants::{Afs3Rights, EXECUTE_BITS, grants_from_afs3, rights_report};
use crate::wire_time::client_mtime;
use crate::{
    DataVersion, Error, ErrorKind, FileId, ObjectKind, OperationGrants, Procedure, ProtectionId,
    RightsReport, TimeOutOfRange,
};

use super::{encode_words, fixed_reply, vl::valid_volume_name};

mod bulk;
mod fetch;
#[cfg(test)]
mod tests;

pub use bulk::{InlineBulkStatus, ListingKinds};
pub use fetch::{FetchPlan, FetchReply, FileAssembly, REPLY_MAX};

/// The file service's Rx service identifier.
pub const SERVICE_ID: u16 = 1;
/// The file service's UDP port.
pub const PORT: u16 = 7000;

const REQUEST_CAP: u32 = 64;
const STATUS_REPLY_CAP: u32 = 1024;
const STATUS_SIZE: usize = 84;
const PROMISE_SIZE: usize = 12;
const SYNC_SIZE: usize = 24;
const TAIL_SIZE: usize = STATUS_SIZE + PROMISE_SIZE + SYNC_SIZE;

const _: () = assert!(STATUS_SIZE <= 256 && PROMISE_SIZE <= 64);

/// An owner or group word with its agreed-range interpretation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayId(u32);

impl DisplayId {
    /// The unmodified owner or group word.
    #[must_use]
    pub const fn raw(self) -> u32 {
        self.0
    }

    /// The input to the platform's display mapping. A missing or prohibited
    /// mapping uses the platform's reserved unmapped identifier.
    #[must_use]
    pub fn resolved(self) -> Option<ProtectionId> {
        i32::try_from(self.0).ok().map(ProtectionId)
    }
}

/// Classification of an object with the wire link kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkKind {
    /// An entry with at least one execute bit in its mode.
    SymbolicLink,
    /// An entry without execute bits whose contents identify a mount point.
    MountPoint,
    /// An entry without execute bits whose contents do not identify a mount point.
    Unrecognized,
}

/// Status from one anonymous file-service reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    kind: ObjectKind,
    links: u32,
    extent: Option<(u64, DataVersion)>,
    owner: DisplayId,
    group: DisplayId,
    masks: [u32; 2],
    mode: u32,
    mode_high_bits: u32,
    mtime: Result<WallTime, TimeOutOfRange>,
}

impl Status {
    /// The kind reported by the file service.
    #[must_use]
    pub const fn kind(self) -> ObjectKind {
        self.kind
    }

    /// Classifies the wire link kind. Returns none for other wire kinds or
    /// when the mode requires text and none was supplied.
    #[must_use]
    pub fn link_kind(self, text: Option<&[u8]>) -> Option<LinkKind> {
        if self.kind != ObjectKind::Link {
            return None;
        }
        if self.permissions() & EXECUTE_BITS != 0 {
            return Some(LinkKind::SymbolicLink);
        }
        text.map(|bytes| {
            if mount_target(bytes).is_some() {
                LinkKind::MountPoint
            } else {
                LinkKind::Unrecognized
            }
        })
    }

    /// The number of links reported by the file service.
    #[must_use]
    pub const fn link_count(self) -> u32 {
        self.links
    }

    /// The complete length and data version, if the narrowed layout qualifies them.
    #[must_use]
    pub const fn extent(self) -> Option<(u64, DataVersion)> {
        self.extent
    }

    /// The owner for display.
    #[must_use]
    pub const fn owner(self) -> DisplayId {
        self.owner
    }

    /// The group for display.
    #[must_use]
    pub const fn group(self) -> DisplayId {
        self.group
    }

    /// Ordinary display permissions.
    #[must_use]
    pub const fn permissions(self) -> u32 {
        self.mode & 0o777
    }

    /// The number of set bits above the twelve mode bits.
    #[must_use]
    pub const fn mode_high_bits(self) -> u32 {
        self.mode_high_bits
    }

    /// Client modification time for the anonymous listing.
    ///
    /// # Errors
    ///
    /// Returns a field refusal when the word is outside the agreed range.
    pub const fn client_mtime(self) -> Result<WallTime, TimeOutOfRange> {
        self.mtime
    }

    /// Evaluates this object's anonymous status in the request that produced it.
    #[must_use]
    pub fn grants(self) -> OperationGrants {
        let [first, second] = self.masks;
        grants_from_afs3(self.kind, Afs3Rights(first, second), self.mode)
    }

    /// The anonymous rights report, when the two unordered words agree.
    #[must_use]
    pub fn rights_report(self) -> Option<RightsReport> {
        let [first, second] = self.masks;
        rights_report(Afs3Rights(first, second))
    }
}

/// Returns the unqualified read/write target of lab mount text.
#[must_use]
pub fn read_write_mount_target(text: &[u8]) -> Option<&[u8]> {
    let target = mount_target(text)?;
    (target.marker == b'%' && !target.has_cell).then_some(target.volume)
}

struct MountTarget<'a> {
    marker: u8,
    has_cell: bool,
    volume: &'a [u8],
}

/// Recognises a mount point's marker, optional cell, volume and final dot.
fn mount_target(text: &[u8]) -> Option<MountTarget<'_>> {
    let (&marker @ (b'#' | b'%'), body) = text.split_first()? else {
        return None;
    };
    let body = body.strip_suffix(b".")?;
    let mut fields = body.splitn(2, |&byte| byte == b':');
    let first = fields.next()?;
    let (has_cell, volume) = match fields.next() {
        Some(volume) if valid_mount_cell(first) => (true, volume),
        Some(_) => return None,
        None => (false, first),
    };
    valid_mount_volume_name(volume).then_some(MountTarget {
        marker,
        has_cell,
        volume,
    })
}

/// Tests whether a volume name can appear in mount-point text.
#[must_use]
pub fn valid_mount_volume_name(volume: &[u8]) -> bool {
    valid_volume_name(volume)
        && volume
            .iter()
            .all(|byte| byte.is_ascii_graphic() && *byte != b':')
}

/// Checks the cell-name grammar without constructing a canonical name.
fn valid_mount_cell(cell: &[u8]) -> bool {
    let cell = cell.strip_suffix(b".").unwrap_or(cell);
    cell.len() <= 253
        && cell.split(|&byte| byte == b'.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with(b"-")
                && !label.ends_with(b"-")
                && label
                    .iter()
                    .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
        })
}

/// Status and the uninterpreted records that accompany it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusReply {
    /// The file identified by the matched request.
    pub fid: FileId,
    /// The object's status.
    pub status: Status,
    /// The unmodified callback record for the callback service.
    pub callback: [u8; PROMISE_SIZE],
    /// The unmodified record for volume incarnation checks.
    pub volume_sync: [u8; SYNC_SIZE],
}

/// A framed status reply, possibly for an object whose kind cannot be served.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusRecord {
    /// The status and associated records for a known kind.
    Known(StatusReply),
    /// An unsupported kind.
    UnknownKind {
        /// The wire kind value.
        raw_kind: u32,
        /// The independently qualified extent, if any.
        extent: Option<(u64, DataVersion)>,
        /// The refusal for a caller that needs known status.
        refusal: Error,
    },
}

impl StatusRecord {
    /// The qualified extent, even when the object kind is unknown.
    #[must_use]
    pub const fn extent(self) -> Option<(u64, DataVersion)> {
        match self {
            Self::Known(reply) => reply.status.extent(),
            Self::UnknownKind { extent, .. } => extent,
        }
    }
}

/// A checked status request for the anonymous file service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FetchStatus(FileId);

impl FetchStatus {
    /// Cap to pass to the transport for the request.
    pub const REQUEST_CAP: u32 = REQUEST_CAP;
    /// Cap to pass to the transport for the reply.
    pub const REPLY_CAP: u32 = STATUS_REPLY_CAP;

    /// Creates a request for one file.
    ///
    /// # Errors
    ///
    /// Returns an error for a zero volume or a volume outside the agreed range.
    pub fn new(fid: FileId) -> Result<Self, Error> {
        check_fid(fid, Procedure::FetchStatus)?;
        Ok(Self(fid))
    }

    /// Encodes the canonical status request.
    ///
    /// # Errors
    ///
    /// Returns a request error if encoding fails.
    pub fn encode(self) -> Result<Vec<u8>, Error> {
        let FileId {
            volume,
            vnode,
            uniquifier,
        } = self.0;
        encode_words::<4, REQUEST_CAP>(
            [132, volume.0, vnode.0, uniquifier.0],
            Procedure::FetchStatus,
        )
    }

    /// Decodes the completed anonymous reply matched to this request.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid frame or an unknown object kind.
    pub fn decode(self, bytes: &[u8]) -> Result<StatusReply, Error> {
        match self.decode_record(bytes)? {
            StatusRecord::Known(reply) => Ok(reply),
            StatusRecord::UnknownKind { refusal, .. } => Err(refusal),
        }
    }

    /// Decodes the framed reply without treating an unsupported kind as a framing failure.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid frame.
    pub fn decode_record(self, bytes: &[u8]) -> Result<StatusRecord, Error> {
        let procedure = Procedure::FetchStatus;
        let tail = fixed_reply::<TAIL_SIZE, STATUS_REPLY_CAP>(bytes, procedure)?;
        status_reply(tail, self.0, procedure)
    }
}

fn check_fid(fid: FileId, procedure: Procedure) -> Result<(), Error> {
    match fid.volume.0 {
        0 => Err(procedure.error(ErrorKind::RequestInvalid, "fid.volume")),
        n if n >= 1 << 31 => Err(procedure.error(ErrorKind::RangeNotSupported, "fid.volume")),
        _ => Ok(()),
    }
}

fn status_reply(
    tail: &[u8; TAIL_SIZE],
    fid: FileId,
    procedure: Procedure,
) -> Result<StatusRecord, Error> {
    let (status, rest) = tail
        .split_first_chunk::<STATUS_SIZE>()
        .ok_or_else(|| procedure.error(ErrorKind::ReplyInvalid, "status"))?;
    let (callback, volume_sync) = rest
        .split_first_chunk::<PROMISE_SIZE>()
        .ok_or_else(|| procedure.error(ErrorKind::ReplyInvalid, "callback"))?;
    let volume_sync = volume_sync
        .try_into()
        .map_err(|_| procedure.error(ErrorKind::ReplyInvalid, "volume_sync"))?;
    status_record(status, callback, volume_sync, fid, procedure)
}

fn status_record(
    status: &[u8; STATUS_SIZE],
    callback: &[u8; PROMISE_SIZE],
    volume_sync: [u8; SYNC_SIZE],
    fid: FileId,
    procedure: Procedure,
) -> Result<StatusRecord, Error> {
    let (words, _) = status.as_chunks::<4>();
    let [
        _,
        kind,
        links,
        length,
        version,
        _,
        owner,
        first,
        second,
        mode,
        _,
        _,
        _,
        mtime,
        _,
        group,
        w16,
        w17,
        w18,
        w19,
        w20,
    ] = words
    else {
        return Err(procedure.error(ErrorKind::ReplyInvalid, "status"));
    };
    let extent = if length < &[0x80, 0, 0, 0]
        && [w16, w17, w18, w19, w20].into_iter().all(|w| *w == [0; 4])
    {
        Some((
            u64::from(u32::from_be_bytes(*length)),
            DataVersion(u64::from(u32::from_be_bytes(*version))),
        ))
    } else {
        None
    };
    let kind = match u32::from_be_bytes(*kind) {
        1 => ObjectKind::File,
        2 => ObjectKind::Directory,
        3 => ObjectKind::Link,
        raw_kind => {
            return Ok(StatusRecord::UnknownKind {
                raw_kind,
                extent,
                refusal: procedure.error(ErrorKind::UnknownFileType, "status.kind"),
            });
        }
    };
    let mode = u32::from_be_bytes(*mode);
    let decoded = Status {
        kind,
        extent,
        links: u32::from_be_bytes(*links),
        owner: DisplayId(u32::from_be_bytes(*owner)),
        group: DisplayId(u32::from_be_bytes(*group)),
        masks: [u32::from_be_bytes(*first), u32::from_be_bytes(*second)],
        mode: mode & 0o7777,
        mode_high_bits: (mode & !0o7777).count_ones(),
        mtime: client_mtime(u32::from_be_bytes(*mtime)),
    };
    Ok(StatusRecord::Known(StatusReply {
        fid,
        status: decoded,
        callback: *callback,
        volume_sync,
    }))
}
