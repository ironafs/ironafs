// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Opaque references under an installation key (ADR 0004, C5 and O6).

use core::error::Error;
use core::fmt;

/// The installation key length in bytes.
pub const KEY_LEN: usize = 32;

/// The reference length in bytes.
pub const LEN: usize = 32;

/// Exact literal marker for secret-bearing types (ADR 0004, O5, point 1;
/// `docs/specs/events.md` §5.2, point 5). Written locally because this crate
/// may not depend on `ironafs-events`.
const REDACTION_MARKER: &str = "[redacted]";

/// A synchronous eraser for an exclusive slice of bytes.
#[derive(Clone, Copy)]
pub struct Wipe {
    erase: fn(&mut [u8]),
}

impl Wipe {
    /// The function must clear the whole slice and return normally without retaining it.
    #[must_use]
    pub const fn new(erase: fn(&mut [u8])) -> Self {
        Self { erase }
    }
}

/// An installation key accepted through a mutable slice.
pub struct Key {
    storage: crate::hmac256::KeyStorage,
}

impl Key {
    /// Accepts a key of the required width and erases the supplied slice.
    ///
    /// # Errors
    /// Returns [`WrongKeyLength`] for any other width, after erasing the slice.
    pub fn new(bytes: &mut [u8], wipe: Wipe) -> Result<Self, WrongKeyLength> {
        let Ok(input) = <&[u8; KEY_LEN]>::try_from(&*bytes) else {
            (wipe.erase)(bytes);
            return Err(WrongKeyLength);
        };
        let mut storage = crate::hmac256::KeyStorage::allocate(wipe.erase);
        storage.load(input);
        (wipe.erase)(bytes);
        Ok(Self { storage })
    }
}

/// A reference computation over input given in parts.
pub struct Computation {
    core: crate::hmac256::Core,
}

impl Computation {
    /// Starts a computation for the installation key.
    ///
    /// # Errors
    /// Returns [`TooLong`] if the hash rejects an initialization input.
    pub fn new(key: &Key) -> Result<Self, TooLong> {
        Ok(Self {
            core: crate::hmac256::Core::start(&key.storage).map_err(|_| TooLong)?,
        })
    }

    /// Adds the supplied bytes to the computation.
    ///
    /// # Errors
    /// Returns [`TooLong`] if the message would exceed the byte limit.
    pub fn update<B: AsRef<[u8]> + ?Sized>(&mut self, bytes: &B) -> Result<(), TooLong> {
        self.core.update(bytes.as_ref()).map_err(|_| TooLong)
    }

    /// Consumes the computation and returns the opaque reference.
    ///
    /// # Errors
    /// Returns [`TooLong`] if the hash rejects the final input.
    pub fn finish(self) -> Result<Reference, TooLong> {
        Ok(Reference {
            bytes: self.core.finish().map_err(|_| TooLong)?,
        })
    }
}

/// The opaque reference bytes.
pub struct Reference {
    bytes: [u8; LEN],
}

impl Reference {
    /// Borrows the reference bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8; LEN] {
        &self.bytes
    }
}

/// Computes a reference in one call.
///
/// # Errors
/// Returns [`TooLong`] if the hash rejects its input.
pub fn compute(key: &Key, message: &[u8]) -> Result<Reference, TooLong> {
    let mut computation = Computation::new(key)?;
    computation.update(message)?;
    computation.finish()
}

/// Installation key input with the wrong width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WrongKeyLength;

impl fmt::Display for WrongKeyLength {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("installation key must be 32 bytes")
    }
}

impl Error for WrongKeyLength {}

/// Input longer than the reference computation accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooLong;

impl fmt::Display for TooLong {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("input longer than HMAC-SHA-256 allows")
    }
}

impl Error for TooLong {}

impl fmt::Debug for Wipe {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Wipe").finish_non_exhaustive()
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(REDACTION_MARKER)
    }
}

impl fmt::Debug for Computation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(REDACTION_MARKER)
    }
}

impl fmt::Debug for Reference {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Reference").finish_non_exhaustive()
    }
}
