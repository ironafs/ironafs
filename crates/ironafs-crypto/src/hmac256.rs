// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Private storage and streaming operations for opaque references.

#[cfg(test)]
mod rfc4231;
#[cfg(test)]
mod tests;

pub(crate) struct KeyStorage;

pub(crate) struct Core;

impl Core {
    pub(crate) fn start(_key: &KeyStorage) -> Self {
        Self::initialize(&[])
    }

    fn initialize(_key: &[u8]) -> Self {
        Self
    }

    #[expect(
        clippy::unused_self,
        reason = "the placeholder holds no streaming state"
    )]
    pub(crate) fn update(&mut self, _bytes: &[u8]) {}

    #[expect(clippy::unused_self, reason = "finishing consumes the computation")]
    pub(crate) fn finish(self) -> [u8; 32] {
        [0; 32]
    }
}
