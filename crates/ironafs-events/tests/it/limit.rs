// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rate limiting with the instant read through the `Clock` seam
//! (`docs/specs/events.md` §5.6 and §10.5, point 2).

use core::time::Duration;

use ironafs_events::{
    Admission, EventDef, LIMIT_MAX, LimitConfig, RateLimiter, Role, Stream, Subsystem, catalogue,
};
use ironafs_test_support::{Property, SeededClock, Source};
use ironafs_time::Clock;

#[test]
fn a_flood_admits_the_burst_and_counts_the_rest() {
    let clock = SeededClock::from_seed(7);
    let mut limiter = RateLimiter::new(LimitConfig::default());
    let now = clock.boot().unwrap().as_nanos();
    let admitted = (0..10_000)
        .filter(|_| limiter.admit(&catalogue::VOLUME_OFFLINE, now) == Admission::Admitted)
        .count();
    assert_eq!(admitted, 50);
    assert_eq!(limiter.suppressed(Subsystem::Volume), 9_950);

    clock.advance(Duration::from_secs(1)).unwrap();
    let later = clock.boot().unwrap().as_nanos();
    let admitted = (0..100)
        .filter(|_| limiter.admit(&catalogue::VOLUME_OFFLINE, later) == Admission::Admitted)
        .count();
    assert_eq!(admitted, 10);

    let summary = limiter.take_suppressed(Role::Daemon).unwrap();
    assert_eq!(summary.len(), 1);
    assert_eq!(limiter.suppressed(Subsystem::Volume), 0);
}

const DEFINITIONS: [&EventDef; 4] = [
    &catalogue::SERVER_UNREACHABLE,
    &catalogue::VOLUME_OFFLINE,
    &catalogue::EVENTS_LOST,
    &catalogue::AUDIT_GAP,
];

/// The rate check of `docs/specs/events.md` §5.6, points 3 and 4, written
/// again from the specification's words and not from the crate: in 128-bit
/// arithmetic, so a sum past 64 bits is seen rather than wrapped or
/// clamped. Each bucket's `tat` starts at 0.
struct Model {
    interval: u128,
    tolerance: u128,
    tat: [u128; Subsystem::COUNT],
}

impl Model {
    fn new(rate: u64, burst: u64) -> Self {
        // `T = 1e9 / rate`, rounded up; `tau = T * (burst - 1)`.
        let interval = 1_000_000_000_u128.div_ceil(u128::from(rate));
        Self {
            interval,
            tolerance: interval * (u128::from(burst) - 1),
            tat: [0; Subsystem::COUNT],
        }
    }

    /// Whether an event of `def` at `now` is admitted.
    fn admit(&mut self, def: &EventDef, now: u64) -> bool {
        if def.stream() == Stream::Audit {
            return true;
        }
        let limit = u128::from(u64::MAX);
        let tat = &mut self.tat[def.subsystem().index()];
        let now = u128::from(now);
        // "A sum that would overflow 64 bits refuses the event."
        if now + self.tolerance > limit || now + self.tolerance < *tat {
            return false;
        }
        let next = (*tat).max(now) + self.interval;
        if next > limit {
            return false;
        }
        *tat = next;
        true
    }
}

#[test]
fn admissions_follow_the_specified_rule_and_every_refusal_is_counted() {
    Property::new("the limiter admits as section 5.6 says and counts each refusal").check(
        |source: &mut Source| {
            let config = if source.bool() {
                (source.u64_in(1..=20), source.u64_in(1..=20))
            } else {
                (
                    source.u64_in(1..=u64::from(LIMIT_MAX)),
                    source.u64_in(1..=u64::from(LIMIT_MAX)),
                )
            };
            let start = if source.bool() {
                0
            } else {
                u64::MAX - source.u64_in(0..=10_000_000_000_000)
            };
            let steps = source.vec_of(0..=200, |source| {
                (
                    source.usize_in(0..=3),
                    source.bool(),
                    source.u64_in(0..=300_000_000),
                )
            });
            (config, start, steps)
        },
        |((rate, burst), start, steps)| {
            let config = LimitConfig::new(
                u32::try_from(*rate).unwrap(),
                u32::try_from(*burst).unwrap(),
            )
            .unwrap();
            let mut limiter = RateLimiter::new(config);
            let mut model = Model::new(*rate, *burst);
            let mut now = *start;
            let mut refused = [0_u64; Subsystem::COUNT];
            // Time mostly moves forward, and sometimes back: a refusal is
            // counted whatever the instant.
            for (which, back, step) in steps {
                now = if *back {
                    now.saturating_sub(*step)
                } else {
                    now.saturating_add(*step)
                };
                let def = DEFINITIONS[*which];
                let expected = if model.admit(def, now) {
                    Admission::Admitted
                } else {
                    refused[def.subsystem().index()] += 1;
                    Admission::Suppressed
                };
                assert_eq!(limiter.admit(def, now), expected, "{} at {now}", def.name());
            }
            for subsystem in Subsystem::ALL {
                assert_eq!(
                    limiter.suppressed(subsystem),
                    refused[subsystem.index()],
                    "{subsystem:?}"
                );
            }
        },
    );
}
