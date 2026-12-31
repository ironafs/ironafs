// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inline bulk status for directory entry kinds.

use super::{
    Error, ErrorKind, FileId, ObjectKind, PROMISE_SIZE, Procedure, STATUS_SIZE, SYNC_SIZE,
    StatusRecord, Vec, check_fid, status_record,
};
use crate::codec::encode_word_slice;

const PROCEDURE: Procedure = Procedure::InlineBulkStatus;
const COUNT_SIZE: usize = 4;
const ITEM_SIZE: usize = STATUS_SIZE + PROMISE_SIZE;

/// The positional hints or a refusal of a complete, decoded batch.
pub type ListingKinds = Result<Vec<Option<ObjectKind>>, Error>;

/// A checked inline bulk request for one volume.
#[derive(Debug)]
pub struct InlineBulkStatus<'a>(&'a [FileId]);

impl<'a> InlineBulkStatus<'a> {
    /// Maximum number of names in a batch.
    pub const MAX_IDS: usize = 32;
    /// Maximum encoded request length.
    pub const REQUEST_CAP: u32 = 392;
    /// The inline bulk status procedure number.
    pub const OPCODE: u32 = 65_536;

    /// Checks the count and file ids of a listing batch.
    ///
    /// # Errors
    ///
    /// Refuses an empty or oversized batch, mixed volumes or an invalid volume.
    pub fn new(ids: &'a [FileId]) -> Result<Self, Error> {
        let Some(first) = ids.first() else {
            return Err(PROCEDURE.error(ErrorKind::RequestInvalid, "fid count"));
        };
        if ids.len() > Self::MAX_IDS {
            return Err(PROCEDURE.error(ErrorKind::RequestInvalid, "fid count"));
        }
        check_fid(*first, PROCEDURE)?;
        if ids.iter().any(|id| id.volume != first.volume) {
            return Err(PROCEDURE.error(ErrorKind::RequestInvalid, "fid.volume"));
        }
        Ok(Self(ids))
    }

    /// Encodes the file ids in their original order.
    ///
    /// # Errors
    ///
    /// Returns a request error if XDR encoding fails.
    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        let count = u32::try_from(self.0.len())
            .map_err(|_| PROCEDURE.error(ErrorKind::RequestInvalid, "fid count"))?;
        let mut words = Vec::from([Self::OPCODE, count]);
        for id in self.0 {
            words.extend([id.volume.0, id.vnode.0, id.uniquifier.0]);
        }
        encode_word_slice::<{ InlineBulkStatus::REQUEST_CAP }>(&words, PROCEDURE)
    }

    /// Exact length of the reply, set by the checked request count.
    #[must_use]
    pub fn reply_cap(&self) -> usize {
        2 * COUNT_SIZE + SYNC_SIZE + self.0.len() * ITEM_SIZE
    }

    /// Checks the exact frame and both counts before decoding status records.
    ///
    /// # Errors
    ///
    /// An outer error means the reply cannot be used to keep the link.
    /// A decoded success-check refusal is returned inside `Ok`.
    pub fn decode(&self, bytes: &[u8]) -> Result<ListingKinds, Error> {
        let mut kinds = Vec::new();
        Ok(self
            .walk(bytes, |kind| {
                if kinds.is_empty() {
                    kinds.reserve_exact(self.0.len());
                }
                kinds.push(kind);
            })?
            .map(|()| kinds))
    }

    /// Checks a discarded reply without allocating a kind vector.
    ///
    /// # Errors
    ///
    /// Returns the same outer framing or record error as [`Self::decode`].
    pub fn validate(&self, bytes: &[u8]) -> Result<(), Error> {
        self.walk(bytes, |_| {}).map(|_| ())
    }

    fn walk(
        &self,
        bytes: &[u8],
        mut accept: impl FnMut(Option<ObjectKind>),
    ) -> Result<Result<(), Error>, Error> {
        if bytes.len() != self.reply_cap() {
            return Err(invalid("reply length"));
        }
        // The extent and each split derive from the checked request count.
        let (count, rest) = bytes
            .split_first_chunk::<COUNT_SIZE>()
            .ok_or(invalid("status count"))?;
        let (statuses, rest) = rest
            .split_at_checked(self.0.len() * STATUS_SIZE)
            .ok_or(invalid("status list"))?;
        let (callbacks_count, rest) = rest
            .split_first_chunk::<COUNT_SIZE>()
            .ok_or(invalid("callback count"))?;
        let expected = u32::try_from(self.0.len()).map_err(|_| invalid("fid count"))?;
        for (word, field) in [(count, "status count"), (callbacks_count, "callback count")] {
            if u32::from_be_bytes(*word) != expected {
                return Err(PROCEDURE.error(ErrorKind::BulkCountMismatch, field));
            }
        }
        let (callbacks, sync) = rest
            .split_last_chunk::<SYNC_SIZE>()
            .ok_or(invalid("volume sync"))?;
        let (statuses, _) = statuses.as_chunks::<STATUS_SIZE>();
        let (callbacks, _) = callbacks.as_chunks::<PROMISE_SIZE>();
        let (_, sync_tail) = sync
            .split_first_chunk::<4>()
            .ok_or(invalid("volume sync"))?;
        if sync_tail.iter().any(|&octet| octet != 0) {
            return Ok(Err(invalid("volume sync success")));
        }
        for ((status, callback), &fid) in statuses.iter().zip(callbacks).zip(self.0) {
            let record = status_record(status, callback, *sync, fid, PROCEDURE)?;
            let kind = match kind_hint(status, callback, record) {
                Ok(kind) => kind,
                Err(refusal) => return Ok(Err(refusal)),
            };
            accept(kind);
        }
        Ok(Ok(()))
    }
}

fn invalid(field: &'static str) -> Error {
    PROCEDURE.error(ErrorKind::ReplyInvalid, field)
}

fn kind_hint(
    status: &[u8; STATUS_SIZE],
    callback: &[u8; PROMISE_SIZE],
    record: StatusRecord,
) -> Result<Option<ObjectKind>, Error> {
    let raw_status = status;
    let status = match record {
        StatusRecord::Known(reply) => reply.status,
        StatusRecord::UnknownKind { refusal, .. } => return Err(refusal),
    };
    if !raw_status.starts_with(&1_u32.to_be_bytes())
        || status.link_count() == 0
        || raw_status.last_chunk::<20>() != Some(&[0; 20])
    {
        return Err(invalid("status success"));
    }
    let (words, _) = callback.as_chunks::<4>();
    if !matches!(words, [[0, 0, 0, 1], _, [0, 0, 0, 2]]) {
        return Err(invalid("callback success"));
    }
    Ok((status.extent().is_some()
        && status.client_mtime().is_ok()
        && status.kind() != ObjectKind::Link)
        .then_some(status.kind()))
}
