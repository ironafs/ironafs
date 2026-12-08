// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! SHA-256 measurements made by intake's trusted provider.

use std::io;
use std::time::Duration;

pub(super) type Provider<'a> = dyn Fn(&[u8], Duration) -> io::Result<[u8; 32]> + 'a;

/// A SHA-256 measurement created by intake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Digest([u8; 32]);

impl Digest {
    pub(super) fn measure(
        provider: &Provider<'_>,
        bytes: &[u8],
        remaining: Duration,
    ) -> io::Result<Self> {
        provider(bytes, remaining).map(Self)
    }

    /// Borrows the measured SHA-256 bytes.
    pub(crate) const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    #[cfg(test)]
    pub(super) const fn for_test(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
}

/// A separately supplied SHA-256 pin for comparison with a measurement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PinnedDigest([u8; 32]);

impl PinnedDigest {
    /// Imports the controller's expected bytes without measuring anything.
    pub(crate) const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Checks that the measured bytes agree with this pin.
    pub(crate) fn matches(self, measured: Digest) -> bool {
        self.0 == measured.0
    }
}

impl From<Digest> for PinnedDigest {
    fn from(measured: Digest) -> Self {
        Self::from_bytes(measured.0)
    }
}
