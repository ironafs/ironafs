// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Null-class DATA protection (rx.md, 5.8 and Q1, row 1).

use crate::{SecurityObject, packet::Header};

/// Protection level reported by an Rx class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecurityLevel {
    /// No authentication, integrity or privacy.
    None,
}

/// The null Rx security class.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NullClass;

/// A sealed DATA payload and its class-specific header field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SealedData<'a> {
    /// The payload to transmit.
    pub(crate) payload: &'a [u8],
    /// The field to stamp on the transmitted header.
    pub(crate) security_specific: u16,
}

impl SecurityObject for NullClass {
    fn index(&self) -> u8 {
        0
    }

    fn level(&self) -> SecurityLevel {
        SecurityLevel::None
    }

    fn overhead(&self) -> usize {
        0
    }
}

impl NullClass {
    /// Seals DATA in place with a zero security-specific field.
    #[must_use]
    pub(crate) const fn seal<'a>(self, _header: &Header, payload: &'a [u8]) -> SealedData<'a> {
        let Self = self;
        SealedData {
            payload,
            security_specific: 0,
        }
    }

    /// Opens DATA in place, ignoring its class-specific header field.
    #[must_use]
    pub(crate) const fn open<'a>(self, _header: &Header, payload: &'a [u8]) -> &'a [u8] {
        let Self = self;
        payload
    }
}

#[cfg(test)]
mod tests;
