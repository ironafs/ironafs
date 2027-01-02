// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keep the promise constructors here so the checked module is the only scope that can mint them.

use core::time::Duration;

#[cfg(test)]
pub(super) mod tests;

/// Authority to interpret a promise's form, object and lifetime.
/// The qualified decoder must supply the converted lifetime. There is no
/// public mint.
///
/// ```compile_fail,E0423
/// use core::time::Duration;
/// use ironafs_cache::proof::PromiseQualification;
///
/// let qualification = PromiseQualification(Duration::from_secs(1));
/// ```
#[derive(Debug)]
pub struct PromiseQualification(Duration);

/// A qualified promise with a positive lifetime from first send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QualifiedPromise(Duration);

impl QualifiedPromise {
    /// Takes a qualified conversion to a duration. Zero keeps no proof.
    #[must_use]
    pub fn new(qualification: &PromiseQualification) -> Option<Self> {
        (!qualification.0.is_zero()).then_some(Self(qualification.0))
    }

    pub(super) const fn span(self) -> Duration {
        self.0
    }
}
