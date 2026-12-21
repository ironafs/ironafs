// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Private storage and streaming operations for opaque references.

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
    pub(crate) fn start(key: &KeyStorage) -> Self {
        Self::for_key(key.bytes.as_ref(), key.erase)
    }

    fn for_key(key: &[u8], erase: fn(&mut [u8])) -> Self {
        let mut core = Self::allocate(erase);
        core.initialize(key);
        core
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

    #[expect(
        clippy::unused_self,
        reason = "the placeholder initializes no keyed state"
    )]
    fn initialize(&mut self, _key: &[u8]) {}

    #[expect(
        clippy::unused_self,
        reason = "the placeholder holds no streaming state"
    )]
    pub(crate) fn update(&mut self, _bytes: &[u8]) {}

    pub(crate) fn finish(self) -> [u8; 32] {
        drop(self);
        [0; 32]
    }
}
