// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Trial location equality and retirement.

use super::*;

#[test]
fn each_location_word_can_retire_the_run() {
    let words = [3; LOCATION_WORDS];
    for index in 0..LOCATION_WORDS {
        let mut record = TrialLocation::default();
        assert_eq!(record.observe(Some(&words), true, false), LocationUse::Kept);
        assert_eq!(
            record.observe(Some(&words), false, false),
            LocationUse::Kept
        );
        let mut changed = words;
        changed[index] = 4;
        assert_eq!(
            record.observe(Some(&changed), false, false),
            LocationUse::Retire
        );
        assert!(!record.is_kept());
    }
}

#[test]
fn location_needs_qualification_to_start_and_checked_input_to_compare() {
    let words = [3; LOCATION_WORDS];
    let mut record = TrialLocation::default();
    assert_eq!(
        record.observe(Some(&words), false, false),
        LocationUse::Fresh
    );
    assert_eq!(record.observe(None, true, false), LocationUse::Fresh);
    assert_eq!(record.observe(Some(&words), true, false), LocationUse::Kept);
    assert_eq!(record.observe(None, true, false), LocationUse::Fresh);
    assert!(record.is_kept());
    record.clear();
    assert_eq!(
        record.observe(Some(&[4; LOCATION_WORDS]), true, false),
        LocationUse::Kept
    );
}

#[test]
fn known_location_difference_retires_even_without_a_record() {
    let words = [3; LOCATION_WORDS];
    let mut record = TrialLocation::default();
    assert_eq!(
        record.observe(Some(&words), true, true),
        LocationUse::Retire
    );
    assert!(!record.is_kept());
    assert_eq!(record.observe(Some(&words), true, false), LocationUse::Kept);
    assert_eq!(
        record.observe(Some(&words), false, true),
        LocationUse::Retire
    );
    assert!(!record.is_kept());
}
