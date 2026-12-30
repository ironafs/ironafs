// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Incoming role's attempt-time arbitration.

use super::Incoming;
use crate::idle::{
    cases::case,
    wire::{DatagramFrame as _, Wire, question},
};

#[test]
fn quotas_are_rechecked_at_the_attempt() {
    case();
    let now = Wire::new(66).sample().unwrap();
    let mut incoming = Incoming::default();
    assert!(incoming.read(question(4, 1, 213).frame().unwrap(), now, true));
    // The role guard must refuse even if another venue could spend the
    // remaining quota after admission and before the attempt.
    incoming.attempts.extend([(now.boot, false); 4]);
    assert_eq!(incoming.attempt(now, true, true), None);
    assert!(!incoming.ready());
}
