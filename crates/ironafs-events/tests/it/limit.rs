// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rate limiting with the instant read through the `Clock` seam
//! (`docs/specs/events.md` §5.6 and §10.5, point 2).

use core::time::Duration;

use ironafs_events::{
    Admission, EventDef, LIMIT_MAX, LimitConfig, RateLimiter, Role, Stream, Subsystem, catalogue,
};
use ironafs_test_support::{Exhaustive, Property, SeededClock, Source};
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

    /// The state of the bucket an event of `def` meets at `now`, before
    /// it is decided (section 5.6, point 3).
    fn state(&self, def: &EventDef, now: u64) -> State {
        if def.stream() == Stream::Audit {
            return State::NoBucket;
        }
        let tat = self.tat[def.subsystem().index()];
        let now = u128::from(now);
        if tat <= now {
            State::Full
        } else if tat <= now + self.tolerance {
            State::Draining
        } else {
            State::Exhausted
        }
    }
}

/// The states of the sweep's abstraction: what an event meets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// An audit event: it has no bucket (section 5.6, point 4).
    NoBucket,
    /// `tat <= now`: the bucket holds its whole burst; admitted.
    Full,
    /// `now < tat <= now + tau`: part of the burst is spent, still
    /// admitted.
    Draining,
    /// `tat > now + tau`: the burst is spent; refused and counted.
    Exhausted,
}

impl State {
    const ALL: [Self; 4] = [Self::NoBucket, Self::Full, Self::Draining, Self::Exhausted];

    fn index(self) -> usize {
        match self {
            Self::NoBucket => 0,
            Self::Full => 1,
            Self::Draining => 2,
            Self::Exhausted => 3,
        }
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
                assert_counts(&limiter, &refused);
            }
        },
    );
}

/// Every subsystem's suppressed count equals the refusals the model saw
/// (testing.md 5.2.2, M1 and M4: compared after every operation).
#[track_caller]
fn assert_counts(limiter: &RateLimiter, refused: &[u64; Subsystem::COUNT]) {
    for subsystem in Subsystem::ALL {
        assert_eq!(
            limiter.suppressed(subsystem),
            refused[subsystem.index()],
            "{subsystem:?}"
        );
    }
}

/// The finite abstraction of section 5.6 that the sweep enumerates: rates
/// 1 and 2 per second and bursts 1 to 3; events of two subsystems and of
/// audit; and steps of time that stay, advance or go back by half a
/// second, the interval at rate 2 and half the interval at rate 1. Every
/// sequence of up to 5 steps is run (testing.md 5.2.2, M3). A transition
/// is a (state, event) pair: the state is what the event meets ([`State`]),
/// the event is its kind (diagnostic or audit) with the time step before
/// it (stay, advance, back).
const SWEEP_STEPS: [i64; 3] = [0, 500_000_000, -500_000_000];
const SWEEP_DEFINITIONS: [&EventDef; 3] = [
    &catalogue::SERVER_UNREACHABLE,
    &catalogue::VOLUME_OFFLINE,
    &catalogue::AUDIT_GAP,
];

#[test]
fn every_short_sequence_follows_the_specified_rule() {
    // The abstraction is two diagnostic subsystems and audit (5.2.2):
    // checked here, so the outcome checks below cannot pass on a sweep
    // that has lost one of them.
    let diagnostic: Vec<Subsystem> = SWEEP_DEFINITIONS
        .iter()
        .filter(|def| def.stream() == Stream::Diagnostic)
        .map(|def| def.subsystem())
        .collect();
    assert_eq!(
        diagnostic.len(),
        2,
        "diagnostic definitions: {diagnostic:?}"
    );
    assert_ne!(
        diagnostic[0], diagnostic[1],
        "one diagnostic subsystem twice"
    );
    let audit = SWEEP_DEFINITIONS
        .iter()
        .filter(|def| def.stream() == Stream::Audit)
        .count();
    assert_eq!(audit, 1, "audit definitions");
    // Counts per (state, event kind, time step).
    let pairs = std::cell::RefCell::new([[[0_u64; 3]; 2]; 4]);
    // Counts per definition: (refused, admitted).
    let outcomes = std::cell::RefCell::new([[0_u64; 2]; SWEEP_DEFINITIONS.len()]);
    Exhaustive::new("every sequence of up to 5 limiter steps", 1_000_000).check(
        |source: &mut Source| {
            let config = (source.u64_in(1..=2), source.u64_in(1..=3));
            let steps = source.vec_of(0..=5, |source| {
                (source.usize_in(0..=2), source.usize_in(0..=2))
            });
            (config, steps)
        },
        |((rate, burst), steps)| {
            let config = LimitConfig::new(
                u32::try_from(*rate).unwrap(),
                u32::try_from(*burst).unwrap(),
            )
            .unwrap();
            let mut limiter = RateLimiter::new(config);
            let mut model = Model::new(*rate, *burst);
            // Start one second in, so a step back stays on the clock.
            let mut now = 1_000_000_000_u64;
            let mut refused = [0_u64; Subsystem::COUNT];
            for (which, step) in steps {
                now = now.saturating_add_signed(SWEEP_STEPS[*step]);
                let def = SWEEP_DEFINITIONS[*which];
                let state = model.state(def, now);
                let audit = def.stream() == Stream::Audit;
                pairs.borrow_mut()[state.index()][usize::from(audit)][*step] += 1;
                let admitted = model.admit(def, now);
                outcomes.borrow_mut()[*which][usize::from(admitted)] += 1;
                // The rule of section 5.6, point 3, read off the state.
                assert_eq!(admitted, state != State::Exhausted, "{state:?}");
                if !admitted {
                    refused[def.subsystem().index()] += 1;
                }
                let expected = if admitted {
                    Admission::Admitted
                } else {
                    Admission::Suppressed
                };
                assert_eq!(limiter.admit(def, now), expected, "{} at {now}", def.name());
                assert_counts(&limiter, &refused);
            }
        },
    );
    // Each definition is admitted at least once, and refused at least once
    // unless it is the audit one, which is never refused.
    let outcomes = outcomes.into_inner();
    eprintln!("(definition, refused, admitted) counts: {outcomes:?}");
    for (which, [refused, admitted]) in outcomes.iter().enumerate() {
        let name = SWEEP_DEFINITIONS[which].name();
        assert!(*admitted > 0, "{name}: never admitted");
        assert_eq!(
            *refused == 0,
            SWEEP_DEFINITIONS[which].stream() == Stream::Audit,
            "{name}: refusals {refused}"
        );
    }
    // Every reachable (state, event) pair is reached: an audit event meets
    // no bucket, and a diagnostic event meets each bucket state, after
    // each kind of time step. No other pair exists.
    let pairs = pairs.into_inner();
    let steps = ["stay", "advance", "back"];
    for state in State::ALL {
        for (audit, kind) in [(false, "diagnostic"), (true, "audit")] {
            for (step, name) in steps.iter().enumerate() {
                let count = pairs[state.index()][usize::from(audit)][step];
                eprintln!("({state:?}, {kind} after {name}): {count}");
                let reachable = audit == (state == State::NoBucket);
                assert_eq!(
                    count > 0,
                    reachable,
                    "({state:?}, {kind} after {name}): {count}"
                );
            }
        }
    }
}
