// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! SHA-256 over public data for the control IPC schema digest (ADR 0004,
//! C5, point 1, and `local-ipc.md` 5.6.1, point 7).

use core::error::Error;
use core::fmt;

/// The digest's length in bytes.
pub const LEN: usize = 32;

/// Input longer than the SHA-256 maximum of 2^61 - 1 bytes (FIPS 180-4, §1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooLong;

impl fmt::Display for TooLong {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("input longer than SHA-256 allows")
    }
}

impl Error for TooLong {}

/// SHA-256 of `bytes`.
///
/// # Errors
/// [`TooLong`] if `bytes` is longer than 2^61 - 1 bytes.
pub fn digest(bytes: &[u8]) -> Result<[u8; LEN], TooLong> {
    let mut hasher = Hasher::new();
    hasher.update(bytes)?;
    Ok(hasher.finish())
}

/// SHA-256 over input given in parts.
pub struct Hasher {
    state: crate::sha256::State,
}

impl Hasher {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: crate::sha256::State::new(),
        }
    }

    /// Adds `bytes`. On error nothing was added.
    ///
    /// # Errors
    /// [`TooLong`] if the total would pass 2^61 - 1 bytes.
    pub fn update(&mut self, bytes: &[u8]) -> Result<(), TooLong> {
        self.state.update(bytes).map_err(|_| TooLong)
    }

    /// The digest of everything added.
    #[must_use]
    pub fn finish(mut self) -> [u8; LEN] {
        *self.state.finalize()
    }
}

impl Default for Hasher {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Hasher {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Hasher").finish_non_exhaustive()
    }
}
