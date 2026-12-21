// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Private storage and streaming operations for opaque references.

use crate::sha256::LengthError;
use alloc::boxed::Box;

#[cfg(test)]
mod rfc4231;
#[cfg(test)]
mod tests;

pub(crate) struct KeyStorage {
    bytes: Box<[u8; 32]>,
    erase: fn(&mut [u8]),
}

impl KeyStorage {
    pub(crate) fn allocate(erase: fn(&mut [u8])) -> Self {
        Self {
            bytes: Box::new([0; 32]),
            erase,
        }
    }

    pub(crate) fn load(&mut self, bytes: &[u8; 32]) {
        self.bytes.copy_from_slice(bytes);
    }
}

impl Drop for KeyStorage {
    fn drop(&mut self) {
        (self.erase)(self.bytes.as_mut_slice());
    }
}

pub(crate) struct Core {
    padded: Box<[u8; 64]>,
    inner_pad: Box<[u8; 64]>,
    outer_pad: Box<[u8; 64]>,
    inner: Box<crate::sha256::State>,
    outer: Box<crate::sha256::State>,
    erase: fn(&mut [u8]),
}

impl Drop for Core {
    fn drop(&mut self) {
        (self.erase)(self.padded.as_mut_slice());
        (self.erase)(self.inner_pad.as_mut_slice());
        (self.erase)(self.outer_pad.as_mut_slice());
        self.inner.wipe(self.erase);
        self.outer.wipe(self.erase);
    }
}

impl Core {
    pub(crate) fn start(key: &KeyStorage) -> Result<Self, LengthError> {
        Self::for_key(key.bytes.as_ref(), key.erase)
    }

    fn for_key(key: &[u8], erase: fn(&mut [u8])) -> Result<Self, LengthError> {
        let mut core = Self::allocate(erase);
        core.initialize(key)?;
        Ok(core)
    }

    fn allocate(erase: fn(&mut [u8])) -> Self {
        Self {
            padded: Box::new([0; 64]),
            inner_pad: Box::new([0; 64]),
            outer_pad: Box::new([0; 64]),
            inner: Box::new(crate::sha256::State::new()),
            outer: Box::new(crate::sha256::State::new()),
            erase,
        }
    }

    /// Derives the padded key K0 (RFC 2104, §2, and FIPS 198-1, §4).
    fn initialize(&mut self, key: &[u8]) -> Result<(), LengthError> {
        if key.len() <= self.padded.len() {
            let (prefix, _) = self.padded.split_at_mut(key.len());
            prefix.copy_from_slice(key);
        } else {
            self.inner.update(key)?;
            self.padded
                .split_at_mut(32)
                .0
                .copy_from_slice(self.inner.finalize());
            self.inner.wipe(self.erase);
            *self.inner = crate::sha256::State::new();
        }

        // The inner and outer pads use 0x36 and 0x5c (RFC 2104, §2, and FIPS 198-1, §4).
        for ((inner, outer), byte) in self
            .inner_pad
            .iter_mut()
            .zip(self.outer_pad.iter_mut())
            .zip(self.padded.iter())
        {
            *inner = *byte ^ 0x36;
            *outer = *byte ^ 0x5c;
        }
        self.inner.update(self.inner_pad.as_slice())?;
        self.outer.update(self.outer_pad.as_slice())?;
        Ok(())
    }

    pub(crate) fn update(&mut self, bytes: &[u8]) -> Result<(), LengthError> {
        self.inner.update(bytes)
    }

    /// Feeds the inner digest to the outer hash (RFC 2104, §2, and FIPS 198-1, §4).
    pub(crate) fn finish(mut self) -> Result<[u8; 32], LengthError> {
        self.outer.update(self.inner.finalize())?;
        Ok(*self.outer.finalize())
    }
}
