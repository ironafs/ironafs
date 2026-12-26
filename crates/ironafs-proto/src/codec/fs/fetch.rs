// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checked data-fetch plans and whole-file assembly.

use alloc::vec::Vec;

use super::{
    DataVersion, Error, ErrorKind, FileId, ObjectKind, Procedure, REQUEST_CAP, StatusReply,
    TAIL_SIZE, check_fid, encode_words, fixed_reply, status_reply,
};

const PROCEDURE: Procedure = Procedure::FetchData64;
const PREFIX_SIZE: usize = 8;
const FIXED_SIZE: u64 = 128;
const CHUNK: u32 = 262_144;
const DIRECTORY_REQUEST: u32 = 999_999_999;
const FILE_MAX: u64 = 4_194_304;
const LINK_MAX: u64 = 4_096;
const DIRECTORY_PAGE: u64 = 2_048;
const DIRECTORY_MAX: u64 = 25 * DIRECTORY_PAGE;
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
        offset
            .checked_add(u64::from(wanted))
            .ok_or_else(|| PROCEDURE.error(ErrorKind::RequestInvalid, "offset + length"))?;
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
        })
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

    /// Encodes the request with the observed offset and length forms.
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
        if count > self.data_cap {
            return Err(PROCEDURE.error(ErrorKind::FetchLengthMismatch, "data cap"));
        }
        if FIXED_SIZE.checked_add(count) != Some(size) || size > self.reply_cap {
            return Err(invalid);
        }

        let (data, tail) = rest
            .split_at_checked(usize::try_from(count).map_err(|_| invalid)?)
            .ok_or(invalid)?;
        let tail = fixed_reply::<TAIL_SIZE, 128>(tail, PROCEDURE)?;
        let reply = status_reply(tail, self.fid, PROCEDURE)?;
        let (length, version) = reply
            .status
            .extent()
            .ok_or_else(|| PROCEDURE.error(ErrorKind::ReplyInvalid, "status extent"))?;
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
        if reply.status.kind() != self.kind {
            return Err(PROCEDURE.error(ErrorKind::FetchObjectMismatch, "kind"));
        }
        let whole = self.kind == ObjectKind::Directory
            || (self.kind == ObjectKind::File && self.length <= u64::from(CHUNK));
        if whole && (count != self.length || count != length) {
            return Err(mismatch);
        }
        check_length(self.kind, length, ErrorKind::FetchLengthMismatch)?;
        if self.kind == ObjectKind::Link && (count != self.length || count != length) {
            return Err(mismatch);
        }
        Ok(FetchReply {
            data,
            reply,
            version,
            length,
        })
    }
}

fn check_length(kind: ObjectKind, length: u64, file_error: ErrorKind) -> Result<(), Error> {
    let error = match kind {
        ObjectKind::Directory
            if !(DIRECTORY_PAGE..=DIRECTORY_MAX).contains(&length)
                || !length.is_multiple_of(DIRECTORY_PAGE) =>
        {
            ErrorKind::BadLength
        }
        ObjectKind::Link if length > LINK_MAX => ErrorKind::SymlinkTooLong,
        ObjectKind::Link if length == 0 => ErrorKind::ReplyInvalid,
        ObjectKind::File if length > FILE_MAX => file_error,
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

/// A whole regular file assembled into a buffer the caller supplies.
#[derive(Debug)]
pub struct FileAssembly<'a> {
    fid: FileId,
    length: u64,
    buffer: &'a mut [u8],
    progress: Option<Progress>,
}

#[derive(Clone, Copy, Debug)]
struct Progress {
    written: u64,
    version: Option<DataVersion>,
    agreed_length: u64,
}

impl<'a> FileAssembly<'a> {
    /// Returns the checked destination size before the caller allocates it.
    ///
    /// # Errors
    ///
    /// Returns an error if the planning status cannot describe a whole file
    /// within the fetch profile.
    pub fn buffer_len(reply: StatusReply) -> Result<usize, Error> {
        let plan = FetchPlan::from_status(reply, 0)?;
        if plan.kind != ObjectKind::File {
            return Err(PROCEDURE.error(ErrorKind::RangeNotSupported, "kind"));
        }
        usize::try_from(plan.length)
            .map_err(|_| PROCEDURE.error(ErrorKind::RangeNotSupported, "object length"))
    }

    /// Checks the planning status and an exactly sized destination.
    ///
    /// # Errors
    ///
    /// Returns an error for unusable planning status, a non-file kind or
    /// a destination with the wrong length.
    pub fn new(reply: StatusReply, buffer: &'a mut [u8]) -> Result<Self, Error> {
        let length = Self::buffer_len(reply)?;
        if buffer.len() != length {
            return Err(PROCEDURE.error(ErrorKind::RequestInvalid, "assembly buffer"));
        }
        Ok(Self {
            fid: reply.fid,
            length: u64::try_from(length)
                .map_err(|_| PROCEDURE.error(ErrorKind::RangeNotSupported, "object length"))?,
            buffer,
            progress: Some(Progress {
                written: 0,
                version: None,
                agreed_length: 0,
            }),
        })
    }

    /// The next contiguous fetch, including one fetch for an empty file.
    ///
    /// # Errors
    ///
    /// Returns an error if an earlier reply invalidated this assembly.
    pub fn next_fetch(&self) -> Result<Option<FetchPlan>, Error> {
        let progress = self.progress.ok_or_else(Self::incomplete)?;
        if progress.version.is_some() && progress.written == self.length {
            return Ok(None);
        }
        FetchPlan::new(self.fid, ObjectKind::File, self.length, progress.written).map(Some)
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
        if progress.version.is_some_and(|version| {
            version != reply.version || progress.agreed_length != reply.length
        }) {
            return Err(PROCEDURE.error(ErrorKind::FetchObjectMismatch, "assembly extent"));
        }
        let count = u64::try_from(reply.data.len()).map_err(|_| Self::incomplete())?;
        if count != plan.data_cap {
            return Err(Self::incomplete());
        }
        let written = progress
            .written
            .checked_add(count)
            .ok_or_else(Self::incomplete)?;
        let start = usize::try_from(progress.written).map_err(|_| Self::incomplete())?;
        let end = usize::try_from(written).map_err(|_| Self::incomplete())?;
        let destination = self
            .buffer
            .get_mut(start..end)
            .ok_or_else(|| PROCEDURE.error(ErrorKind::FetchLengthMismatch, "assembly extent"))?;
        destination.copy_from_slice(reply.data);
        self.progress = Some(Progress {
            written,
            version: Some(reply.version),
            agreed_length: reply.length,
        });
        Ok(reply.reply)
    }

    /// Returns the whole file and its version after all planned replies agree.
    ///
    /// # Errors
    ///
    /// Returns a length mismatch for an incomplete or invalidated assembly.
    pub fn finish(self) -> Result<(&'a [u8], DataVersion), Error> {
        if let Some(Progress {
            written,
            version: Some(version),
            agreed_length,
        }) = self.progress
            && written == self.length
            && written == agreed_length
        {
            return Ok((self.buffer, version));
        }
        Err(Self::incomplete())
    }

    fn incomplete() -> Error {
        PROCEDURE.error(ErrorKind::FetchLengthMismatch, "assembly extent")
    }
}
