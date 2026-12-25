// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The contract's bit sets, and their one rule: a set with a bit the
//! contract does not define is refused whole. No unknown bit is ignored
//! or passed on, since an ignored bit is a request applied in part (the
//! contract specification, 5.2, point 8).
//!
//! The bit values are this crate's own. They are no system's: each layer
//! translates its system's bits one by one, and refuses a system bit it
//! has no translation for before it builds a set.

use crate::VfsError;

#[cfg(test)]
mod tests;

/// Whether every bit of `bits` is one of `all`, the bits a set defines.
pub(crate) const fn within(bits: u32, all: u32) -> bool {
    bits & !all == 0
}

/// What an `access` request asks about: any of read, write and execute
/// (the contract specification, 5.4).
///
/// An empty mask asks only whether the node exists for the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AccessMask(u32);

impl AccessMask {
    /// May the caller read the node?
    pub const READ: u32 = 1;
    /// May the caller write it?
    pub const WRITE: u32 = 1 << 1;
    /// May the caller execute it, or search it if it is a directory?
    pub const EXECUTE: u32 = 1 << 2;
    /// Every bit the contract defines for a mask.
    pub const ALL: u32 = Self::READ | Self::WRITE | Self::EXECUTE;

    /// The mask with these bits.
    ///
    /// # Errors
    ///
    /// [`VfsError::OutOfRange`] if `bits` holds a bit outside
    /// [`AccessMask::ALL`].
    pub const fn from_bits(bits: u32) -> Result<Self, VfsError> {
        if within(bits, Self::ALL) {
            Ok(Self(bits))
        } else {
            Err(VfsError::OutOfRange)
        }
    }

    /// The mask's bits.
    #[must_use]
    pub const fn bits(self) -> u32 {
        self.0
    }
}

/// What an open lets other opens of the same file do while it lasts: any
/// of read, write and delete (the contract specification, 5.4, point 1).
/// The core's lock service checks and enforces it; a layer only forwards
/// it (C7, point 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ShareAccess(u32);

impl ShareAccess {
    /// Others may open the file for reading.
    pub const READ: u32 = 1;
    /// Others may open it for writing.
    pub const WRITE: u32 = 1 << 1;
    /// Others may delete or rename it.
    pub const DELETE: u32 = 1 << 2;
    /// Every bit the contract defines for share access: what a POSIX
    /// layer, whose opens exclude nobody, forwards.
    pub const ALL: u32 = Self::READ | Self::WRITE | Self::DELETE;

    /// The share access with these bits.
    ///
    /// # Errors
    ///
    /// [`VfsError::OutOfRange`] if `bits` holds a bit outside
    /// [`ShareAccess::ALL`].
    pub const fn from_bits(bits: u32) -> Result<Self, VfsError> {
        if within(bits, Self::ALL) {
            Ok(Self(bits))
        } else {
            Err(VfsError::OutOfRange)
        }
    }

    /// The share access's bits.
    #[must_use]
    pub const fn bits(self) -> u32 {
        self.0
    }
}

/// The flags of an open (the contract specification, 5.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OpenFlags(u32);

impl OpenFlags {
    /// Cut the file to no bytes.
    pub const TRUNCATE: u32 = 1;
    /// Every write goes to the end of the file.
    pub const APPEND: u32 = 1 << 1;
    /// Every write is committed before it completes.
    pub const WRITE_THROUGH: u32 = 1 << 2;
    /// Fail unless the entry is a directory.
    pub const DIRECTORY: u32 = 1 << 3;
    /// Fail if the entry is a directory.
    pub const NON_DIRECTORY: u32 = 1 << 4;
    /// Every bit the contract defines for open flags.
    pub const ALL: u32 =
        Self::TRUNCATE | Self::APPEND | Self::WRITE_THROUGH | Self::DIRECTORY | Self::NON_DIRECTORY;

    /// The flags with these bits.
    ///
    /// # Errors
    ///
    /// [`VfsError::OutOfRange`] if `bits` holds a bit outside
    /// [`OpenFlags::ALL`].
    pub const fn from_bits(bits: u32) -> Result<Self, VfsError> {
        if within(bits, Self::ALL) {
            Ok(Self(bits))
        } else {
            Err(VfsError::OutOfRange)
        }
    }

    /// The flags' bits.
    #[must_use]
    pub const fn bits(self) -> u32 {
        self.0
    }
}
