// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Extension arms (ADR 0004, N41): a bounded, tagged, length-delimited
//! list of extensions, each marked critical or not.
//!
//! The adapter contract uses the same shapes as control IPC, under its
//! exact-version rule: it needs room to grow, not compatibility (N41,
//! point 7). The list is bounded in count and in bytes, and
//! [`Extensions::push`], the only way to make an extension, checks every
//! bound before it copies the bytes, so a list received from a layer cannot
//! be a memory attack (N41, "Why"; the contract specification, 5.2,
//! point 5). A receiver refuses a request whole if it holds an unknown
//! critical extension ([`Extensions::first_unknown_critical`], N41, point 4),
//! and names the unknown non-critical ones it ignored
//! ([`Extensions::ignored_tags`], N41, point 9).

use alloc::vec::Vec;

#[cfg(test)]
mod tests;

/// The most extensions one list holds.
pub const MAX_EXTENSIONS: usize = 16;

/// The most payload bytes one list holds, over all its extensions; so
/// also the most one extension holds.
pub const MAX_EXTENSION_BYTES: usize = 4096;

/// One extension: a tag, whether it is critical, and its bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Extension {
    tag: u32,
    critical: bool,
    bytes: Vec<u8>,
}

impl Extension {
    /// The extension's tag.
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

/// A bounded list of extensions, each tag at most once.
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
    /// The first of these that applies: [`ExtensionError::TooMany`] if the list already holds
    /// [`MAX_EXTENSIONS`]; [`ExtensionError::TooLarge`] if the payloads
    /// would pass [`MAX_EXTENSION_BYTES`] together;
    /// [`ExtensionError::Duplicate`] if the tag is already in the list.
    /// The list is unchanged on an error.
    pub fn push(&mut self, tag: u32, critical: bool, bytes: &[u8]) -> Result<(), ExtensionError> {
        if self.items.len() >= MAX_EXTENSIONS {
            return Err(ExtensionError::TooMany);
        }
        let total = self
            .bytes
            .checked_add(bytes.len())
            .filter(|total| *total <= MAX_EXTENSION_BYTES)
            .ok_or(ExtensionError::TooLarge)?;
        if self.iter().any(|held| held.tag == tag) {
            return Err(ExtensionError::Duplicate);
        }
        self.items.push(Extension {
            tag,
            critical,
            bytes: bytes.to_vec(),
        });
        self.bytes = total;
        Ok(())
    }

    /// The extensions, in the order they were added.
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

/// The tags of a request's extensions that the core ignored, which its
/// reply names (N41, point 9): at most [`MAX_EXTENSIONS`], each once, as
/// in the request's own list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IgnoredExtensions(Vec<u32>);

impl IgnoredExtensions {
    /// These tags, in this order. [`Extensions::ignored_tags`] gives the
    /// tags of a list.
    ///
    /// # Errors
    ///
    /// The first of these that applies, at the first tag it applies to:
    /// [`ExtensionError::TooMany`] if [`MAX_EXTENSIONS`] tags come before
    /// it; [`ExtensionError::Duplicate`] if it is one of them.
    pub fn new(tags: impl IntoIterator<Item = u32>) -> Result<Self, ExtensionError> {
        let mut held = Vec::new();
        for tag in tags {
            if held.len() >= MAX_EXTENSIONS {
                return Err(ExtensionError::TooMany);
            }
            if held.contains(&tag) {
                return Err(ExtensionError::Duplicate);
            }
            held.push(tag);
        }
        Ok(Self(held))
    }

    /// The tags.
    #[must_use]
    pub fn tags(&self) -> &[u32] {
        &self.0
    }
}

/// Why an extension or a list was refused. A request whose list breaks a
/// bound is refused whole as
/// [`VfsError::NotSupported`](crate::VfsError::NotSupported) (the contract
/// specification, 5.12, point 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExtensionError {
    /// The list already holds its most extensions.
    TooMany,
    /// The payload passes the list's byte cap.
    TooLarge,
    /// The list already holds an extension with this tag.
    Duplicate,
}

impl core::fmt::Display for ExtensionError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::TooMany => "too many extensions",
            Self::TooLarge => "the extensions' payload is too large",
            Self::Duplicate => "an extension's tag appears twice",
        })
    }
}

impl core::error::Error for ExtensionError {}
