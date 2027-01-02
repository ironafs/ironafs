// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Minting fixtures for tests that supply qualified evidence.

use super::*;

pub(crate) fn test_promise(span: Duration) -> Option<QualifiedPromise> {
    QualifiedPromise::new(&PromiseQualification(span))
}

pub(crate) const CAP: Duration = Duration::from_secs(30);
pub(crate) fn model_promise(span: Duration) -> Option<QualifiedPromise> {
    if span > CAP {
        return None;
    }
    test_promise(span)
}
