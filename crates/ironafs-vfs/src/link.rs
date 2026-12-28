// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The target of a symbolic link (the contract specification, 5.2,
//! point 6).
//!
//! A target is bytes the cell's users chose, so it is untrusted wherever
//! it comes from. The contract carries it and never reads it: it is not a
//! path the core walks, and no layer may resolve it to a place outside
//! `/afs` on the core's behalf.

use alloc::vec::Vec;
use core::fmt;

use crate::name::write_escaped;

#[cfg(test)]
mod tests;

/// The most bytes a link target holds: one less than a 4,096-byte path
/// buffer, which leaves room for its terminating NUL.
pub const MAX_LINK_TARGET_BYTES: usize = 4095;

/// The bytes a symbolic link points to: 1 to [`MAX_LINK_TARGET_BYTES`]
/// bytes with no NUL. They need not be UTF-8.
///
/// [`LinkTarget::new`] is its one constructor. A target a server returns
/// that it refuses fails the operation with
/// [`VfsError::Protocol`](crate::VfsError::Protocol), and one a caller
/// supplies with [`VfsError::OutOfRange`](crate::VfsError::OutOfRange)
/// (5.2; 5.12, point 5); a target is never cut to fit.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct LinkTarget(Vec<u8>);

impl LinkTarget {
    /// The target with these bytes, unchanged.
    ///
    /// # Errors
    ///
    /// Returns the error from [`Self::check`] if the target is invalid.
    pub fn new(bytes: &[u8]) -> Result<Self, LinkTargetError> {
        Self::check(bytes)?;
        Ok(Self(bytes.to_vec()))
    }

    /// Checks a target without allocating.
    ///
    /// # Errors
    ///
    /// The first of these that applies: [`LinkTargetError::Empty`],
    /// [`LinkTargetError::TooLong`], [`LinkTargetError::Nul`].
    pub fn check(bytes: &[u8]) -> Result<(), LinkTargetError> {
        if bytes.is_empty() {
            return Err(LinkTargetError::Empty);
        }
        if bytes.len() > MAX_LINK_TARGET_BYTES {
            return Err(LinkTargetError::TooLong);
        }
        if bytes.contains(&0) {
            return Err(LinkTargetError::Nul);
        }
        Ok(())
    }

    /// The target's bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for LinkTarget {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_escaped(formatter, "LinkTarget", &self.0)
    }
}

/// Why bytes are not a [`LinkTarget`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LinkTargetError {
    /// No bytes.
    Empty,
    /// A NUL byte, which ends a path in the systems' interfaces.
    Nul,
    /// More than [`MAX_LINK_TARGET_BYTES`] bytes.
    TooLong,
}

impl fmt::Display for LinkTargetError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Empty => "the link target is empty",
            Self::Nul => "the link target holds a nul byte",
            Self::TooLong => "the link target is longer than 4095 bytes",
        })
    }
}

impl core::error::Error for LinkTargetError {}
