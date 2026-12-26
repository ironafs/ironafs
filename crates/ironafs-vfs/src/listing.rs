// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! One page of a directory listing, and what a layer asks for it with
//! (the contract specification, 5.5, point 3).
//!
//! A listing is read in pages. Each entry carries the cookie that
//! continues the listing after it, so a layer that can show only some of
//! a page's entries continues from the last one it showed. A listing that
//! fails is an error: a page is never shortened to hide a failure, and
//! only [`Listing::ended`] says that no entry follows (C46, point 4).

use alloc::vec::Vec;

use crate::{Name, NodeKind, VfsError};

#[cfg(test)]
mod tests;

/// Where a listing continues. The core issues each cookie for one handle,
/// and a layer hands back only [`Cookie::START`] or a cookie that handle's
/// listing gave it. It is looked up, never used as an index: the core
/// refuses one it did not issue for the handle with
/// [`VfsError::Stale`] (5.5, point 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cookie(pub u64);

impl Cookie {
    /// The start of a listing.
    pub const START: Self = Self(0);
}

/// The most bytes of entries, counted as [`DirectoryEntry::counted_bytes`]
/// counts them, one page of a listing may be asked to hold: 1 MiB, the cap
/// of a read (the contract specification, 5.2, point 3).
pub const MAX_LISTING_BYTES: u32 = crate::MAX_DATA_BYTES;

/// What an entry counts against a budget beside its name: 4 for its name's
/// length, 8 for its number, 4 for its kind and 8 for its cookie. It is the
/// contract's size for counting, not the size of any encoding of an entry
/// (the contract specification, 5.5, point 3).
pub const ENTRY_FIXED_BYTES: usize = 24;

/// How many bytes of entries one page may hold, at most
/// [`MAX_LISTING_BYTES`]. An entry counts
/// [`DirectoryEntry::counted_bytes`] on every system, whatever the layer's
/// own records take (the contract specification, 5.5, point 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ListingBudget(u32);

impl ListingBudget {
    /// A budget of `bytes`.
    ///
    /// # Errors
    ///
    /// [`VfsError::OutOfRange`] if `bytes` is over [`MAX_LISTING_BYTES`].
    pub fn new(bytes: u64) -> Result<Self, VfsError> {
        match u32::try_from(bytes) {
            Ok(bytes) if bytes <= MAX_LISTING_BYTES => Ok(Self(bytes)),
            _ => Err(VfsError::OutOfRange),
        }
    }

    /// The budget, in bytes.
    #[must_use]
    pub const fn bytes(self) -> u32 {
        self.0
    }
}

/// The name of one entry of a listing. A listing is the one place where
/// `.` and `..` cross the contract: a directory holds both, a [`Name`] is
/// neither, and no operation takes either as a name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum EntryName {
    /// The directory itself, `.`.
    Dot,
    /// The directory's parent, `..`.
    DotDot,
    /// Any other entry.
    Name(Name),
}

impl EntryName {
    /// The bytes a layer shows for the entry: `.`, `..`, or the name's
    /// own.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Dot => b".",
            Self::DotDot => b"..",
            Self::Name(name) => name.as_bytes(),
        }
    }
}

/// One entry of a listing (the contract specification, 5.5).
///
/// It names no node: a listing makes no node and gives the binding no
/// reference to give up, and a layer gets an entry's node by a lookup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectoryEntry {
    /// The entry's name.
    pub name: EntryName,
    /// The number a layer shows as the entry's file number. Nothing is
    /// looked up by it. Two objects may share one. It is not a
    /// [`NodeId`](crate::NodeId).
    pub display: u64,
    /// The entry's kind, or `None` where the directory does not give it.
    pub kind: Option<NodeKind>,
    /// Where the listing continues after this entry.
    pub next: Cookie,
}

impl DirectoryEntry {
    /// What the entry counts against a [`ListingBudget`]:
    /// [`ENTRY_FIXED_BYTES`] and its name's length, rounded up to a
    /// multiple of four.
    #[must_use]
    pub fn counted_bytes(&self) -> usize {
        // A name holds at most 255 bytes, so nothing here can overflow.
        ENTRY_FIXED_BYTES + self.name.as_bytes().len().next_multiple_of(4)
    }
}

/// One page of a listing: whole entries, in the directory's order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    entries: Vec<DirectoryEntry>,
    ended: bool,
}

impl Listing {
    /// A page of whole entries in the directory's order.
    ///
    /// # Errors
    ///
    /// [`VfsError::Protocol`] if the entries together count more than
    /// [`MAX_LISTING_BYTES`] (5.12, point 5).
    pub fn new(entries: Vec<DirectoryEntry>, ended: bool) -> Result<Self, VfsError> {
        let cap = usize::try_from(MAX_LISTING_BYTES).map_err(|_| VfsError::Protocol)?;
        let mut total = 0_usize;
        for entry in &entries {
            total = total
                .checked_add(entry.counted_bytes())
                .filter(|bytes| *bytes <= cap)
                .ok_or(VfsError::Protocol)?;
        }
        Ok(Self { entries, ended })
    }

    /// The page's entries. A page may hold none and not be the end, since
    /// an entry that does not fit the budget ends the page. A layer asks
    /// for at least 280 bytes, the most one entry counts, and never takes
    /// an empty page for the end (the contract specification, 5.5, point
    /// 3).
    #[must_use]
    pub fn entries(&self) -> &[DirectoryEntry] {
        &self.entries
    }

    /// Whether the listing ended with this page.
    #[must_use]
    pub const fn ended(&self) -> bool {
        self.ended
    }
}
