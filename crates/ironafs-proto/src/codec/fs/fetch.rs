// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checked data-fetch plans and regular-file assembly.

use alloc::vec::Vec;
use core::ops::Range;

use crate::directory::layout::valid_object_length;

use super::{
    DataVersion, Error, ErrorKind, FileId, LinkKind, ObjectKind, Procedure, REQUEST_CAP,
    StatusRecord, StatusReply, TAIL_SIZE, check_fid, encode_words, fixed_reply, status_reply,
};

const PROCEDURE: Procedure = Procedure::FetchData64;
const PREFIX_SIZE: usize = 8;
const FIXED_SIZE: u64 = 128;
const CHUNK: u32 = 262_144;
const DIRECTORY_REQUEST: u32 = 999_999_999;
const OFFSET_END_EXCLUSIVE: u64 = 1 << 31;
const RANGE_FILE_MAX: u64 = OFFSET_END_EXCLUSIVE - CHUNK as u64;
const LINK_MAX: u64 = 4_096;
const CHUNK_MAX: u64 = 1_048_576;
const REPLY_OVERHEAD: u64 = 2_048;

/// The largest transport reply cap of any data-fetch call.
pub const REPLY_MAX: u64 = 1_050_624;

const _: () = assert!(CHUNK_MAX + REPLY_OVERHEAD == REPLY_MAX);
const _: () = assert!(PREFIX_SIZE + TAIL_SIZE == 128);

/// A checked request and the bounds its anonymous reply must meet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FetchPlan {
    fid: FileId,
    kind: ObjectKind,
    length: u64,
    offset: u32,
    wanted: u32,
    data_cap: u64,
    reply_cap: u64,
    shape: FetchShape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FetchShape {
    Object,
    WholeFile,
    Exact,
    Proof,
    Symbolic,
    MountText(DataVersion),
}

impl FetchPlan {
    /// Cap to pass to the transport for the request.
    pub const REQUEST_CAP: u32 = REQUEST_CAP;

    /// Checks a fetch against the kind and complete length from planning status.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid identifier, length or offset.
    pub fn new(fid: FileId, kind: ObjectKind, length: u64, offset: u64) -> Result<Self, Error> {
        check_fid(fid, PROCEDURE)?;
        let wanted = if kind == ObjectKind::Directory {
            DIRECTORY_REQUEST
        } else {
            CHUNK
        };
        let end = offset
            .checked_add(u64::from(wanted))
            .ok_or_else(|| PROCEDURE.error(ErrorKind::RequestInvalid, "offset + length"))?;
        if kind == ObjectKind::File && end >= OFFSET_END_EXCLUSIVE {
            return Err(PROCEDURE.error(ErrorKind::RangeNotSupported, "offset + length"));
        }
        check_length(kind, length, ErrorKind::RangeNotSupported)?;
        let remaining = length
            .checked_sub(offset)
            .ok_or_else(|| PROCEDURE.error(ErrorKind::RangeNotSupported, "offset"))?;
        if (offset != 0 && (kind != ObjectKind::File || remaining == 0))
            || !offset.is_multiple_of(u64::from(CHUNK))
        {
            return Err(PROCEDURE.error(ErrorKind::RangeNotSupported, "offset"));
        }
        let offset = u32::try_from(offset)
            .map_err(|_| PROCEDURE.error(ErrorKind::RangeNotSupported, "offset"))?;
        let data_cap = if kind == ObjectKind::File {
            remaining.min(u64::from(CHUNK))
        } else {
            length
        };
        Self::checked(
            fid,
            kind,
            length,
            (offset, wanted),
            data_cap,
            FetchShape::Object,
        )
    }

    fn checked(
        fid: FileId,
        kind: ObjectKind,
        length: u64,
        (offset, wanted): (u32, u32),
        data_cap: u64,
        shape: FetchShape,
    ) -> Result<Self, Error> {
        let reply_cap = data_cap
            .checked_add(REPLY_OVERHEAD)
            .filter(|cap| *cap <= REPLY_MAX)
            .ok_or_else(|| PROCEDURE.error(ErrorKind::RequestInvalid, "reply cap"))?;
        Ok(Self {
            fid,
            kind,
            length,
            offset,
            wanted,
            data_cap,
            reply_cap,
            shape,
        })
    }

    /// Plans one exact regular-file span.
    ///
    /// # Errors
    ///
    /// Refuses invalid file status, a zero wanted count or a span outside
    /// the checked file, piece size or wire offset bounds.
    pub fn exact(reply: StatusReply, offset: u64, wanted: u32) -> Result<Self, Error> {
        let length = FileAssembly::file_length(reply)?;
        if wanted == 0 {
            return Err(PROCEDURE.error(ErrorKind::RequestInvalid, "wanted count"));
        }
        let end = offset
            .checked_add(u64::from(wanted))
            .ok_or_else(|| PROCEDURE.error(ErrorKind::RequestInvalid, "offset + length"))?;
        if wanted > CHUNK || end > length || end >= OFFSET_END_EXCLUSIVE {
            return Err(PROCEDURE.error(ErrorKind::RangeNotSupported, "exact range"));
        }
        let offset = u32::try_from(offset)
            .map_err(|_| PROCEDURE.error(ErrorKind::RangeNotSupported, "offset"))?;
        Self::checked(
            reply.fid,
            ObjectKind::File,
            length,
            (offset, wanted),
            u64::from(wanted),
            FetchShape::Exact,
        )
    }

    /// Plans the discarded one-octet read proof, including for an empty file.
    ///
    /// # Errors
    ///
    /// Refuses invalid file status or a file outside the range fetch profile.
    pub fn read_proof(reply: StatusReply) -> Result<Self, Error> {
        Self::checked(
            reply.fid,
            ObjectKind::File,
            FileAssembly::file_length(reply)?,
            (0, 1),
            1,
            FetchShape::Proof,
        )
    }

    /// Constructs a plan using this object's decoded status in the caller's context.
    ///
    /// # Errors
    ///
    /// Returns an error if the planning status has no agreed extent or the
    /// length or offset is outside the fetch profile.
    pub fn from_status(reply: StatusReply, offset: u64) -> Result<Self, Error> {
        let (length, _) = reply
            .status
            .extent()
            .ok_or_else(|| PROCEDURE.error(ErrorKind::ReplyInvalid, "planning extent"))?;
        Self::new(reply.fid, reply.status.kind(), length, offset)
    }

    /// Plans a whole symbolic link and requires execute bits in its data status.
    ///
    /// # Errors
    ///
    /// Refuses a non-symbolic-link status or an invalid planning extent.
    pub fn for_symbolic_link(reply: StatusReply) -> Result<Self, Error> {
        if reply.status.link_kind(None) != Some(LinkKind::SymbolicLink) {
            return Err(PROCEDURE.error(ErrorKind::FetchObjectMismatch, "link kind"));
        }
        let mut plan = Self::from_status(reply, 0)?;
        plan.shape = FetchShape::Symbolic;
        Ok(plan)
    }

    /// Plans one whole fetch of a no-execute link.
    ///
    /// # Errors
    ///
    /// Refuses the wrong kind or a length outside the mount profile.
    pub fn for_mount_text(reply: StatusReply) -> Result<Self, Error> {
        if reply.status.kind() != ObjectKind::Link || reply.status.link_kind(None).is_some() {
            return Err(PROCEDURE.error(ErrorKind::FetchObjectMismatch, "mount text kind"));
        }
        let Some((_, version)) = reply
            .status
            .extent()
            .filter(|(length, _)| (1..LINK_MAX).contains(length))
        else {
            return Err(PROCEDURE.error(ErrorKind::ReplyInvalid, "mount text length"));
        };
        let mut plan = Self::from_status(reply, 0)?;
        plan.wanted = DIRECTORY_REQUEST;
        plan.shape = FetchShape::MountText(version);
        Ok(plan)
    }

    /// Checks that this request uses the indicated planning status.
    #[must_use]
    pub fn matches_status(self, status: StatusReply) -> bool {
        match self.shape {
            FetchShape::MountText(_) => Self::for_mount_text(status) == Ok(self),
            FetchShape::Symbolic => Self::for_symbolic_link(status) == Ok(self),
            FetchShape::Exact => {
                Self::exact(status, u64::from(self.offset), self.wanted) == Ok(self)
            }
            FetchShape::Proof => Self::read_proof(status) == Ok(self),
            FetchShape::Object | FetchShape::WholeFile => {
                Self::from_status(status, u64::from(self.offset)).is_ok_and(|mut plan| {
                    plan.shape = self.shape;
                    plan == self
                })
            }
        }
    }

    /// The cap on counted octets for this call.
    #[must_use]
    pub const fn data_cap(self) -> u64 {
        self.data_cap
    }

    /// The reply cap to pass to Rx for this call.
    #[must_use]
    pub const fn reply_cap(self) -> u64 {
        self.reply_cap
    }

    /// Encodes the request with the checked wire offset and wanted count.
    ///
    /// # Errors
    ///
    /// Returns a request error if encoding fails.
    pub fn encode(self) -> Result<Vec<u8>, Error> {
        let FileId {
            volume,
            vnode,
            uniquifier,
        } = self.fid;
        encode_words::<8, REQUEST_CAP>(
            [
                65537,
                volume.0,
                vnode.0,
                uniquifier.0,
                0,
                self.offset,
                0,
                self.wanted,
            ],
            PROCEDURE,
        )
    }

    /// Decodes the anonymous reply matched to this plan. Data borrows the frame.
    ///
    /// # Errors
    ///
    /// Returns the first framing or consistency refusal.
    pub fn decode(self, bytes: &[u8]) -> Result<FetchReply<'_>, Error> {
        let (data, record) = self.decode_frame(bytes, true)?;
        let count = u64::try_from(data.len())
            .map_err(|_| PROCEDURE.error(ErrorKind::ReplyInvalid, "count"))?;
        let reply = self.check_record(record, count)?;
        let (length, version) = reply
            .status
            .extent()
            .ok_or_else(|| PROCEDURE.error(ErrorKind::ReplyInvalid, "status extent"))?;
        Ok(FetchReply {
            data,
            reply,
            version,
            length,
        })
    }

    /// Rechecks the consistency of a framed reply using only its count and status.
    ///
    /// # Errors
    ///
    /// Returns the first consistency refusal for this fetch plan.
    pub fn check_record(self, record: StatusRecord, count: u64) -> Result<StatusReply, Error> {
        if count > self.data_cap {
            return Err(PROCEDURE.error(ErrorKind::FetchLengthMismatch, "data cap"));
        }
        let (length, version) = record
            .extent()
            .ok_or_else(|| PROCEDURE.error(ErrorKind::ReplyInvalid, "status extent"))?;
        let invalid = PROCEDURE.error(ErrorKind::ReplyInvalid, "reply");
        let offset = u64::from(self.offset);
        let remaining = if offset < length {
            length.checked_sub(offset).ok_or(invalid)?
        } else {
            0
        };
        let mismatch = PROCEDURE.error(ErrorKind::FetchLengthMismatch, "length");
        if count != remaining.min(u64::from(self.wanted)) {
            return Err(mismatch);
        }
        let reply = match record {
            StatusRecord::Known(reply) if reply.status.kind() == self.kind => reply,
            _ => return Err(PROCEDURE.error(ErrorKind::FetchObjectMismatch, "kind")),
        };
        if matches!(self.shape, FetchShape::Symbolic | FetchShape::MountText(_))
            && (self.shape == FetchShape::Symbolic)
                != (reply.status.link_kind(None) == Some(LinkKind::SymbolicLink))
        {
            return Err(PROCEDURE.error(ErrorKind::FetchObjectMismatch, "link kind"));
        }
        let whole = self.kind == ObjectKind::Directory
            || (self.kind == ObjectKind::File
                && matches!(self.shape, FetchShape::Object | FetchShape::WholeFile)
                && self.length <= u64::from(CHUNK));
        if whole && (count != self.length || count != length) {
            return Err(mismatch);
        }
        check_length(self.kind, length, ErrorKind::FetchLengthMismatch)?;
        if self.shape == FetchShape::WholeFile && length > FileAssembly::WHOLE_FILE_MAX {
            return Err(PROCEDURE.error(ErrorKind::FetchLengthMismatch, "object length"));
        }
        if self.kind == ObjectKind::Link && (count != self.length || count != length) {
            return Err(mismatch);
        }
        if let FetchShape::MountText(planned) = self.shape
            && version != planned
        {
            return Err(PROCEDURE.error(ErrorKind::FetchObjectMismatch, "mount text version"));
        }
        Ok(reply)
    }

    /// Reads framing and the status independently of the fetch consistency checks.
    ///
    /// # Errors
    ///
    /// Refuses an invalid count encoding, reply size or undecodable status.
    pub fn frame(self, bytes: &[u8]) -> Result<(&[u8], StatusRecord), Error> {
        self.decode_frame(bytes, false)
    }

    fn decode_frame(self, bytes: &[u8], check_cap: bool) -> Result<(&[u8], StatusRecord), Error> {
        let invalid = PROCEDURE.error(ErrorKind::ReplyInvalid, "reply");
        let size = u64::try_from(bytes.len()).map_err(|_| invalid)?;
        if size < FIXED_SIZE {
            return Err(invalid);
        }
        let (first, rest) = bytes.split_first_chunk::<4>().ok_or(invalid)?;
        if *first != [0; 4] {
            return Err(PROCEDURE.error(ErrorKind::ReplyInvalid, "count prefix"));
        }
        let (count, rest) = rest.split_first_chunk::<4>().ok_or(invalid)?;
        let count = u64::from(u32::from_be_bytes(*count));
        if check_cap && count > self.data_cap {
            return Err(PROCEDURE.error(ErrorKind::FetchLengthMismatch, "data cap"));
        }
        if FIXED_SIZE.checked_add(count) != Some(size) || size > self.reply_cap {
            return Err(invalid);
        }

        let (data, tail) = rest
            .split_at_checked(usize::try_from(count).map_err(|_| invalid)?)
            .ok_or(invalid)?;
        let tail = fixed_reply::<TAIL_SIZE, 128>(tail, PROCEDURE)?;
        let record = status_reply(tail, self.fid, PROCEDURE)?;
        Ok((data, record))
    }
}

fn check_length(kind: ObjectKind, length: u64, file_error: ErrorKind) -> Result<(), Error> {
    let error = match kind {
        ObjectKind::Directory if !valid_object_length(length) => ErrorKind::BadLength,
        ObjectKind::Link if length > LINK_MAX => ErrorKind::SymlinkTooLong,
        ObjectKind::Link if length == 0 => ErrorKind::ReplyInvalid,
        ObjectKind::File if length > RANGE_FILE_MAX => file_error,
        _ => return Ok(()),
    };
    Err(PROCEDURE.error(error, "object length"))
}

/// Accepted data tied to the status and version in the same reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FetchReply<'a> {
    data: &'a [u8],
    reply: StatusReply,
    version: DataVersion,
    length: u64,
}

impl<'a> FetchReply<'a> {
    /// The counted octets of this call.
    #[must_use]
    pub const fn data(self) -> &'a [u8] {
        self.data
    }

    /// The status and opaque records received with these octets.
    #[must_use]
    pub const fn status_reply(self) -> StatusReply {
        self.reply
    }

    /// The version to which these octets belong.
    #[must_use]
    pub const fn data_version(self) -> DataVersion {
        self.version
    }
}

/// A whole regular file or a range assembled into a caller-supplied buffer.
#[derive(Debug)]
pub struct FileAssembly<'a> {
    planning: StatusReply,
    length: u64,
    range: Range<u64>,
    planning_version: Option<DataVersion>,
    buffer: &'a mut [u8],
    progress: Option<Progress>,
}

#[derive(Clone, Copy, Debug)]
struct Progress {
    next: Option<u64>,
    written: u64,
    version: Option<DataVersion>,
    agreed_length: u64,
}

impl<'a> FileAssembly<'a> {
    /// The maximum regular-file length for assembly into a whole-file buffer.
    pub const WHOLE_FILE_MAX: u64 = 4_194_304;

    /// Returns the checked destination size before the caller allocates it.
    ///
    /// # Errors
    ///
    /// Returns an error if the planning status cannot describe a whole file
    /// within the fetch profile.
    pub fn buffer_len(reply: StatusReply) -> Result<usize, Error> {
        Self::buffer_size(Self::whole_file_length(reply)?)
    }

    fn whole_file_length(reply: StatusReply) -> Result<u64, Error> {
        let length = Self::file_length(reply)?;
        if length > Self::WHOLE_FILE_MAX {
            return Err(PROCEDURE.error(ErrorKind::RangeNotSupported, "object length"));
        }
        Ok(length)
    }

    fn file_length(reply: StatusReply) -> Result<u64, Error> {
        let (length, _) = reply
            .status
            .extent()
            .ok_or_else(|| PROCEDURE.error(ErrorKind::ReplyInvalid, "planning extent"))?;
        check_fid(reply.fid, PROCEDURE)?;
        let kind = reply.status.kind();
        check_length(kind, length, ErrorKind::RangeNotSupported)?;
        if kind != ObjectKind::File {
            return Err(PROCEDURE.error(ErrorKind::RangeNotSupported, "kind"));
        }
        Ok(length)
    }

    fn buffer_size(length: u64) -> Result<usize, Error> {
        usize::try_from(length)
            .map_err(|_| PROCEDURE.error(ErrorKind::RangeNotSupported, "object length"))
    }

    /// Returns the size of the range after clipping it to the file.
    ///
    /// # Errors
    ///
    /// Refuses invalid file status or a file outside the range fetch profile.
    pub fn range_buffer_len(reply: StatusReply, offset: u64, length: u64) -> Result<usize, Error> {
        let range = Self::clip(Self::file_length(reply)?, offset, length)?;
        Self::buffer_size(
            range
                .end
                .checked_sub(range.start)
                .ok_or_else(Self::incomplete)?,
        )
    }

    /// Plans the exact spans or read proof without reserving an assembly buffer.
    ///
    /// # Errors
    ///
    /// Refuses invalid file status or a file outside the range fetch profile.
    pub fn range_plans(
        reply: StatusReply,
        offset: u64,
        length: u64,
    ) -> Result<impl Iterator<Item = Result<FetchPlan, Error>>, Error> {
        let range = Self::clip(Self::file_length(reply)?, offset, length)?;
        let mut next = Some(range.start - range.start % u64::from(CHUNK));
        Ok(core::iter::from_fn(move || {
            let offset = next.take()?;
            Some(
                Self::range_fetch(reply, offset, range.end).and_then(|plan| {
                    next = Self::next_offset(plan, range.end)?;
                    Ok(plan)
                }),
            )
        }))
    }

    fn range_fetch(planning: StatusReply, offset: u64, end: u64) -> Result<FetchPlan, Error> {
        if end == 0 {
            return FetchPlan::read_proof(planning);
        }
        FetchPlan::from_status(planning, offset)
    }

    fn next_offset(plan: FetchPlan, end: u64) -> Result<Option<u64>, Error> {
        let next = u64::from(plan.offset)
            .checked_add(plan.data_cap)
            .ok_or_else(Self::incomplete)?;
        Ok((next < end).then_some(next))
    }

    /// Checks the planning status and an exactly sized destination.
    ///
    /// # Errors
    ///
    /// Returns an error for unusable planning status, a non-file kind or
    /// a destination with the wrong length.
    pub fn new(reply: StatusReply, buffer: &'a mut [u8]) -> Result<Self, Error> {
        let length = Self::whole_file_length(reply)?;
        Self::with_range(reply, length, 0..length, None, buffer)
    }

    /// Plans contiguous exact spans of a range, or a proof for an empty result.
    ///
    /// # Errors
    ///
    /// Refuses invalid file status or a buffer whose size differs from
    /// [`Self::range_buffer_len`].
    pub fn new_range(
        reply: StatusReply,
        offset: u64,
        length: u64,
        buffer: &'a mut [u8],
    ) -> Result<Self, Error> {
        let file_length = Self::file_length(reply)?;
        let (_, version) = reply.status.extent().ok_or_else(Self::incomplete)?;
        let range = Self::clip(file_length, offset, length)?;
        Self::with_range(reply, file_length, range, Some(version), buffer)
    }

    fn clip(file_length: u64, offset: u64, length: u64) -> Result<Range<u64>, Error> {
        // Clip before adding so even an offset at the top of u64 can read EOF.
        let start = offset.min(file_length);
        let remaining = file_length
            .checked_sub(start)
            .ok_or_else(Self::incomplete)?;
        let length = length.min(remaining);
        if length == 0 {
            return Ok(0..0);
        }
        let end = start.checked_add(length).ok_or_else(Self::incomplete)?;
        Ok(start..end)
    }

    fn with_range(
        planning: StatusReply,
        length: u64,
        range: Range<u64>,
        planning_version: Option<DataVersion>,
        buffer: &'a mut [u8],
    ) -> Result<Self, Error> {
        let size = range
            .end
            .checked_sub(range.start)
            .ok_or_else(Self::incomplete)?;
        if buffer.len() != Self::buffer_size(size)? {
            return Err(PROCEDURE.error(ErrorKind::RequestInvalid, "assembly buffer"));
        }
        let first = range.start - range.start % u64::from(CHUNK);
        Ok(Self {
            planning,
            length,
            range,
            planning_version,
            buffer,
            progress: Some(Progress {
                next: Some(first),
                written: 0,
                version: None,
                agreed_length: 0,
            }),
        })
    }

    /// The next contiguous fetch, including offset zero for an empty result.
    ///
    /// # Errors
    ///
    /// Returns an error if an earlier reply invalidated this assembly.
    pub fn next_fetch(&self) -> Result<Option<FetchPlan>, Error> {
        let progress = self.progress.ok_or_else(Self::incomplete)?;
        progress
            .next
            .map(|offset| {
                if self.planning_version.is_some() {
                    return Self::range_fetch(self.planning, offset, self.range.end);
                }
                let mut plan =
                    FetchPlan::new(self.planning.fid, ObjectKind::File, self.length, offset)?;
                plan.shape = FetchShape::WholeFile;
                Ok(plan)
            })
            .transpose()
    }

    /// Checks and appends the completed reply matched to the next fetch.
    ///
    /// # Errors
    ///
    /// Returns the refusal and invalidates this assembly on any failure.
    pub fn push(&mut self, bytes: &[u8]) -> Result<StatusReply, Error> {
        let next = self.next_fetch();
        let progress = self.progress.take().ok_or_else(Self::incomplete)?;
        let plan =
            next?.ok_or_else(|| PROCEDURE.error(ErrorKind::RequestInvalid, "assembly complete"))?;
        let reply = plan.decode(bytes)?;
        if self
            .planning_version
            .is_some_and(|version| version != reply.version || self.length != reply.length)
        {
            return Err(PROCEDURE.error(ErrorKind::FetchObjectMismatch, "planning extent"));
        }
        if progress.version.is_some_and(|version| {
            version != reply.version || progress.agreed_length != reply.length
        }) {
            return Err(PROCEDURE.error(ErrorKind::FetchObjectMismatch, "assembly extent"));
        }
        let data = if plan.shape == FetchShape::Proof {
            &[][..]
        } else {
            let count = u64::try_from(reply.data.len()).map_err(|_| Self::incomplete())?;
            if count != plan.data_cap {
                return Err(Self::incomplete());
            }
            let offset = u64::from(plan.offset);
            let end = offset.checked_add(count).ok_or_else(Self::incomplete)?;
            let first = self.range.start.saturating_sub(offset);
            let last = end.min(self.range.end).checked_sub(offset).ok_or_else(Self::incomplete)?;
            reply.data.get(Self::buffer_size(first)?..Self::buffer_size(last)?).ok_or_else(Self::incomplete)?
        };
        let start = Self::buffer_size(progress.written)?;
        let end = start.checked_add(data.len()).ok_or_else(Self::incomplete)?;
        let destination = self
            .buffer
            .get_mut(start..end)
            .ok_or_else(Self::incomplete)?;
        destination.copy_from_slice(data);
        self.progress = Some(Progress {
            next: Self::next_offset(plan, self.range.end)?,
            written: u64::try_from(end).map_err(|_| Self::incomplete())?,
            version: Some(reply.version),
            agreed_length: reply.length,
        });
        Ok(reply.reply)
    }

    /// Returns the requested bytes and their version after all planned replies agree.
    ///
    /// # Errors
    ///
    /// Returns a length mismatch for an incomplete or invalidated assembly.
    pub fn finish(self) -> Result<(&'a [u8], DataVersion), Error> {
        if let Some(Progress {
            next: None,
            written,
            version: Some(version),
            agreed_length,
        }) = self.progress
            && Self::buffer_size(written) == Ok(self.buffer.len())
            && (self.planning_version.is_some() || written == agreed_length)
        {
            return Ok((self.buffer, version));
        }
        Err(Self::incomplete())
    }

    fn incomplete() -> Error {
        PROCEDURE.error(ErrorKind::FetchLengthMismatch, "assembly extent")
    }
}
