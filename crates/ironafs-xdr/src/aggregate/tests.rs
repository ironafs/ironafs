// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::AggregateCounters;
use crate::limits::AGGREGATE_CAPS_MAX;
use crate::{AggregateCap, ErrorKind};

const COUNT: AggregateCap = AggregateCap {
    name: "test.agg.count",
    limit: 64,
};

const BYTES: AggregateCap = AggregateCap {
    name: "test.agg.bytes",
    limit: 16_384,
};

#[test]
fn charge_accepts_up_to_limit_and_rejects_next_without_mutating() {
    let counters = AggregateCounters::new();
    for _ in 0..4 {
        assert_eq!(counters.charge(&COUNT, 13), Ok(()));
    }
    assert_eq!(
        counters.check(&COUNT, 13).unwrap_err().kind(),
        ErrorKind::CapExceeded
    );
    let error = counters.charge(&COUNT, 13).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::CapExceeded);
    assert_eq!(error.name(), Some("test.agg.count"));
    assert_eq!(error.limit_value(), Some(64));
    assert_eq!(error.offset(), None);
    // The refused charge left the running total at 52, so 12 still fits.
    assert_eq!(counters.charge(&COUNT, 12), Ok(()));
    assert_eq!(counters.charge(&COUNT, 0), Ok(()));
    let over = counters.charge(&COUNT, 1).unwrap_err();
    assert_eq!(over.kind(), ErrorKind::CapExceeded);
    assert_eq!(over.name(), Some("test.agg.count"));
    assert_eq!(over.limit_value(), Some(64));
}

#[test]
fn check_does_not_mutate_running_totals() {
    let counters = AggregateCounters::new();
    assert_eq!(counters.check(&COUNT, 64), Ok(()));
    assert_eq!(counters.check(&COUNT, 64), Ok(()));
    assert_eq!(counters.charge(&COUNT, 64), Ok(()));
    assert_eq!(
        counters.check(&COUNT, 1).unwrap_err().kind(),
        ErrorKind::CapExceeded
    );
}

#[test]
fn distinct_caps_track_independently() {
    let counters = AggregateCounters::new();
    assert_eq!(counters.charge(&COUNT, 64), Ok(()));
    assert_eq!(counters.charge(&BYTES, 16_384), Ok(()));
    let count_err = counters.charge(&COUNT, 1).unwrap_err();
    assert_eq!(count_err.kind(), ErrorKind::CapExceeded);
    assert_eq!(count_err.name(), Some("test.agg.count"));
    let bytes_err = counters.charge(&BYTES, 1).unwrap_err();
    assert_eq!(bytes_err.kind(), ErrorKind::CapExceeded);
    assert_eq!(bytes_err.name(), Some("test.agg.bytes"));
}

#[test]
fn checked_addition_rejects_overflow_as_cap_exceeded() {
    const HUGE: AggregateCap = AggregateCap {
        name: "test.agg.huge",
        limit: u64::MAX,
    };
    let counters = AggregateCounters::new();
    assert_eq!(counters.charge(&HUGE, u64::MAX), Ok(()));
    let error = counters.charge(&HUGE, 1).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::CapExceeded);
    assert_eq!(error.name(), Some("test.agg.huge"));
    assert_eq!(error.limit_value(), Some(u64::MAX));
}

#[test]
fn conflicting_limit_for_same_cap_name_is_refused() {
    const RAISED: AggregateCap = AggregateCap {
        name: "test.agg.count",
        limit: 128,
    };
    let counters = AggregateCounters::new();
    assert_eq!(counters.charge(&COUNT, 1), Ok(()));
    let error = counters.charge(&RAISED, 0).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::MessageTooLarge);

    let lowered = AggregateCounters::new();
    assert_eq!(lowered.charge(&RAISED, 1), Ok(()));
    let error = lowered.charge(&COUNT, 0).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::MessageTooLarge);
}

#[test]
fn full_table_refuses_additional_distinct_caps() {
    const NAMES: [&str; 17] = [
        "test.agg.00",
        "test.agg.01",
        "test.agg.02",
        "test.agg.03",
        "test.agg.04",
        "test.agg.05",
        "test.agg.06",
        "test.agg.07",
        "test.agg.08",
        "test.agg.09",
        "test.agg.10",
        "test.agg.11",
        "test.agg.12",
        "test.agg.13",
        "test.agg.14",
        "test.agg.15",
        "test.agg.16",
    ];
    assert_eq!(AGGREGATE_CAPS_MAX, 16);
    let counters = AggregateCounters::new();
    for name in &NAMES[..AGGREGATE_CAPS_MAX] {
        let cap = AggregateCap { name, limit: 10 };
        assert_eq!(counters.charge(&cap, 1), Ok(()));
    }
    // Charging an already-tracked cap still succeeds when the table is full.
    let existing = AggregateCap {
        name: NAMES[AGGREGATE_CAPS_MAX - 1],
        limit: 10,
    };
    assert_eq!(counters.charge(&existing, 2), Ok(()));
    // A seventeenth distinct cap is refused without allocating.
    let overflow = AggregateCap {
        name: NAMES[AGGREGATE_CAPS_MAX],
        limit: 10,
    };
    assert_eq!(
        counters.charge(&overflow, 1).unwrap_err().kind(),
        ErrorKind::MessageTooLarge
    );
}
