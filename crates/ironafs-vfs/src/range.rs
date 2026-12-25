// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The byte range of a read (the contract specification, 5.2, points 3
//! and 4; section 6, point 1).
//!
//! A layer's offset and length are untrusted input. [`ByteRange::new`] is
//! the range's one constructor and checks both, so operation code never
//! sees a length that sizes a buffer over the cap, or an offset that
//! changes sign on its way to the wire codecs.

use crate::VfsError;

#[cfg(test)]
mod tests;

/// The most bytes one read asks for and one read reply holds: 1 MiB, so a
/// worker's reply buffer is bounded per request. A layer whose kernel asks
/// for more splits the request (the contract specification, 5.2, point 3).
pub const MAX_DATA_BYTES: u32 = 1_048_576;

/// The last offset a file may have, and the most a range may reach:
/// `i64::MAX` (5.2, point 4).
pub(crate) const MAX_OFFSET: u64 = i64::MAX.unsigned_abs();

/// The bytes a read asks for: `length` bytes from `offset`.
///
/// The length is at most [`MAX_DATA_BYTES`], and the offset and the end
/// of the range are each at most `i64::MAX`. A length of 0 is a range, and
/// reads nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ByteRange {
    offset: u64,
    length: u32,
}

impl ByteRange {
    /// The range of `length` bytes from `offset`.
    ///
    /// # Errors
    ///
    /// [`VfsError::OutOfRange`] if `length` is over [`MAX_DATA_BYTES`], or
    /// if `offset`, or `offset` plus `length` by checked addition, is over
    /// `i64::MAX`.
    pub fn new(offset: u64, length: u64) -> Result<Self, VfsError> {
        let end = offset.checked_add(length).ok_or(VfsError::OutOfRange)?;
        if end > MAX_OFFSET {
            return Err(VfsError::OutOfRange);
        }
        match u32::try_from(length) {
            Ok(length) if length <= MAX_DATA_BYTES => Ok(Self { offset, length }),
            _ => Err(VfsError::OutOfRange),
        }
    }

    /// Where the range starts.
    #[must_use]
    pub const fn offset(self) -> u64 {
        self.offset
    }

    /// How many bytes it holds.
    #[must_use]
    pub const fn length(self) -> u32 {
        self.length
    }
}
