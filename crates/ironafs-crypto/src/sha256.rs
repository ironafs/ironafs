// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Zero-output SHA-256 stub.

pub(crate) struct State {
    chaining: [u8; 32],
    _block: [u8; 64],
    _byte_count: [u8; 8],
}

pub(crate) struct LengthError;

impl State {
    pub(crate) const fn new() -> Self {
        Self {
            chaining: [0; 32],
            _block: [0; 64],
            _byte_count: [0; 8],
        }
    }

    #[expect(
        clippy::unused_self,
        clippy::unnecessary_wraps,
        reason = "the stub keeps the mutable and fallible state interface"
    )]
    pub(crate) fn update(&mut self, _bytes: &[u8]) -> Result<(), LengthError> {
        Ok(())
    }

    pub(crate) fn finalize(&mut self) -> [u8; 32] {
        self.chaining
    }
}
