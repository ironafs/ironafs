// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Extension arms (ADR 0004, N41): a bounded, tagged, length-delimited
//! list of extensions, each marked critical or not.
//!
//! The adapter contract uses the same shapes as control IPC, under its
//! exact-version rule: it needs room to grow, not compatibility (N41,
//! point 7). Both ends enforce the common per-list profile: at most
//! [`MAX_EXTENSIONS`] entries, at most [`MAX_EXTENSION_ITEM_BYTES`]
//! payload bytes per extension, at most [`MAX_EXTENSION_BYTES`] payload
//! bytes across the list, and nonzero strictly increasing tags.
//! [`Extensions::push`], the only way to add an extension, checks every
//! bound and tag rule in precedence order before it copies the bytes and
//! never reorders an invalid sequence into validity, so a list received
//! from a layer cannot be a memory attack (N41, "Why"; the contract
//! specification, 5.2, point 5). A malformed list ([`ExtensionError`]) is
//! distinct from a well-formed list carrying an unknown critical
//! extension: a receiver refuses the latter whole as not supported
//! ([`Extensions::first_unknown_critical`], N41, point 4), and names the
//! unknown non-critical ones it ignored ([`Extensions::ignored_tags`],
//! N41, point 9).

use alloc::vec::Vec;

#[cfg(test)]
mod tests;

/// The most extensions one list holds.
pub const MAX_EXTENSIONS: usize = 16;

/// The most payload bytes one extension holds.
pub const MAX_EXTENSION_ITEM_BYTES: usize = 1024;

/// The most payload bytes one list holds, over all its extensions.
pub const MAX_EXTENSION_BYTES: usize = 4096;

/// One extension: a nonzero tag, whether it is critical, and its bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Extension {
    tag: u32,
    critical: bool,
    bytes: Vec<u8>,
}

impl Extension {
    /// The extension's nonzero tag.
    #[must_use]
    pub const fn tag(&self) -> u32 {
        self.tag
    }

    /// Whether a receiver that does not know the tag must refuse the
    /// whole request (N41, points 2 and 4).
    #[must_use]
    pub const fn critical(&self) -> bool {
        self.critical
    }

    /// The extension's payload.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// A bounded list of extensions with nonzero, strictly increasing tags.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Extensions {
    items: Vec<Extension>,
    bytes: usize,
}

impl Extensions {
    /// An empty list.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            items: Vec::new(),
            bytes: 0,
        }
    }

    /// Adds an extension with `tag`, critical or not, holding a copy of
    /// `bytes`, made only once every check has passed.
    ///
    /// # Errors
    ///
    /// The first of these that applies:
    /// [`ExtensionError::TooMany`] if the list already holds
    /// [`MAX_EXTENSIONS`];
    /// [`ExtensionError::ItemTooLarge`] if `bytes` passes
    /// [`MAX_EXTENSION_ITEM_BYTES`];
    /// [`ExtensionError::TooLarge`] if the payloads would pass
    /// [`MAX_EXTENSION_BYTES`] together;
    /// [`ExtensionError::ZeroTag`] if `tag` is zero (below the first legal
    /// tag);
    /// [`ExtensionError::Duplicate`] if the tag is already in the list;
    /// [`ExtensionError::DescendingTag`] if `tag` is below the last tag in
    /// the list.
    /// The list is unchanged on an error.
    pub fn push(&mut self, tag: u32, critical: bool, bytes: &[u8]) -> Result<(), ExtensionError> {
        if self.items.len() >= MAX_EXTENSIONS {
            return Err(ExtensionError::TooMany);
        }
        if bytes.len() > MAX_EXTENSION_ITEM_BYTES {
            return Err(ExtensionError::ItemTooLarge);
        }
        let total = self
            .bytes
            .checked_add(bytes.len())
            .filter(|total| *total <= MAX_EXTENSION_BYTES)
            .ok_or(ExtensionError::TooLarge)?;
        if tag == 0 {
            return Err(ExtensionError::ZeroTag);
        }
        if self.iter().any(|held| held.tag == tag) {
            return Err(ExtensionError::Duplicate);
        }
        if self.items.last().is_some_and(|last| tag < last.tag) {
            return Err(ExtensionError::DescendingTag);
        }
        self.items.push(Extension {
            tag,
            critical,
            bytes: bytes.to_vec(),
        });
        self.bytes = total;
        Ok(())
    }

    /// The extensions, in the strictly increasing tag order they were
    /// added.
    pub fn iter(&self) -> impl Iterator<Item = &Extension> {
        self.items.iter()
    }

    /// The tag of the first critical extension not in `known`, if any: a
    /// request holding one is refused whole, as not supported, and never
    /// applied in part (N41, point 4).
    #[must_use]
    pub fn first_unknown_critical(&self, known: &[u32]) -> Option<u32> {
        self.iter()
            .find(|extension| extension.critical && !known.contains(&extension.tag))
            .map(Extension::tag)
    }

    /// The tags of the non-critical extensions not in `known`, in list
    /// order: what a receiver ignores and its reply names as ignored (N41,
    /// point 9). An unknown critical extension is never among them, since it
    /// refuses the request instead.
    pub fn ignored_tags<'a>(&'a self, known: &'a [u32]) -> impl Iterator<Item = u32> + 'a {
        self.iter()
            .filter(move |extension| !extension.critical && !known.contains(&extension.tag))
            .map(Extension::tag)
    }
}

/// Why an extension or a list was refused.
///
/// A malformed extension list is kept distinct from an unsupported
/// well-formed critical extension ([`Extensions::first_unknown_critical`]).
/// Over the adapter IPC wire a malformed list is a fatal protocol error,
/// never [`VfsError::NotSupported`](crate::VfsError::NotSupported); in
/// process, a list that breaks these rules refuses the request whole as
/// [`VfsError::NotSupported`](crate::VfsError::NotSupported) (the contract
/// specification, 5.2, point 5, and 5.12, point 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExtensionError {
    /// The list already holds its most extensions.
    TooMany,
    /// One extension's payload passes the per-extension byte cap.
    ItemTooLarge,
    /// The payloads together pass the list's byte cap.
    TooLarge,
    /// The tag is zero, below the first legal tag.
    ZeroTag,
    /// The list already holds an extension with this tag.
    Duplicate,
    /// The tag is below the last tag in the list.
    DescendingTag,
}

impl core::fmt::Display for ExtensionError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::TooMany => "too many extensions",
            Self::ItemTooLarge => "an extension's payload is too large",
            Self::TooLarge => "the extensions' payload is too large",
            Self::ZeroTag => "an extension's tag is zero",
            Self::Duplicate => "an extension's tag appears twice",
            Self::DescendingTag => "an extension's tag is out of order",
        })
    }
}

impl core::error::Error for ExtensionError {}
