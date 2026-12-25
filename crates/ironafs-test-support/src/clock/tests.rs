// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the seeded clock: reads take no time, advance and suspend
//! move the right clocks, overflow moves nothing, and reads fail on demand.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ironafs_time::{
    AwakeInstant, BootInstant, Clock, ClockError, ClockKind, Deadline, DeadlineError, Doubt,
    Registration, Stamp, Waited, Waker, WallTime, Watch, WatchFull,
};

use super::{SeededClock, TimeOverflow};
use crate::Flag;

fn at(boot: u64, awake: u64, wall_seconds: i64) -> SeededClock {
    SeededClock::starting_at(
        BootInstant::from_nanos(boot),
        AwakeInstant::from_nanos(awake),
        WallTime::from_unix(wall_seconds, 0).unwrap(),
    )
}

#[track_caller]
fn assert_reads(clock: &SeededClock, boot: u64, awake: u64, wall: WallTime) {
    assert_eq!(clock.boot(), Ok(BootInstant::from_nanos(boot)));
    assert_eq!(clock.awake(), Ok(AwakeInstant::from_nanos(awake)));
    assert_eq!(clock.wall(), Ok(wall));
}

fn wall(seconds: i64, nanos: u32) -> WallTime {
    WallTime::from_unix(seconds, nanos).unwrap()
}

#[test]
fn reads_take_no_time() {
    let clock = at(10, 5, 100);
    assert_reads(&clock, 10, 5, wall(100, 0));
    assert_reads(&clock, 10, 5, wall(100, 0));
}

#[test]
fn advance_moves_all_three_clocks() {
    let clock = at(10, 5, 100);
    clock.advance(Duration::new(1, 7)).unwrap();
    assert_reads(&clock, 1_000_000_017, 1_000_000_012, wall(101, 7));
}

#[test]
fn suspend_moves_boot_and_wall_but_not_awake() {
    let clock = at(10, 5, 100);
    clock.suspend(Duration::from_hours(8)).unwrap();
    assert_reads(&clock, 28_800_000_000_010, 5, wall(28_900, 0));
}

#[test]
fn advance_past_the_last_nanosecond_moves_nothing() {
    let clock = at(u64::MAX - 1, 5, 100);
    assert_eq!(clock.advance(Duration::from_nanos(2)), Err(TimeOverflow));
    assert_reads(&clock, u64::MAX - 1, 5, wall(100, 0));
}

#[test]
fn suspend_past_the_last_wall_second_moves_nothing() {
    let clock = SeededClock::starting_at(
        BootInstant::from_nanos(0),
        AwakeInstant::from_nanos(0),
        wall(i64::MAX, 999_999_999),
    );
    assert_eq!(clock.suspend(Duration::from_nanos(1)), Err(TimeOverflow));
    assert_reads(&clock, 0, 0, wall(i64::MAX, 999_999_999));
}

#[test]
fn set_wall_jumps_wall_time_only() {
    let clock = at(10, 5, 100);
    clock.set_wall(wall(-50, 3));
    assert_reads(&clock, 10, 5, wall(-50, 3));
}

#[test]
fn failing_clock_reads_return_its_error_until_cleared() {
    let clock = at(10, 5, 100);
    clock.set_failing(ClockKind::Awake, true);
    assert_eq!(clock.awake(), Err(ClockError::new(ClockKind::Awake)));
    assert_eq!(clock.boot(), Ok(BootInstant::from_nanos(10)));
    clock.set_failing(ClockKind::Boot, true);
    clock.set_failing(ClockKind::Wall, true);
    assert_eq!(clock.boot(), Err(ClockError::new(ClockKind::Boot)));
    assert_eq!(clock.wall(), Err(ClockError::new(ClockKind::Wall)));
    clock.set_failing(ClockKind::Awake, false);
    assert_eq!(clock.awake(), Ok(AwakeInstant::from_nanos(5)));
}

#[test]
fn from_seed_gives_the_same_start_for_the_same_seed() {
    let first = SeededClock::from_seed(11);
    let second = SeededClock::from_seed(11);
    assert_eq!(first.boot(), second.boot());
    assert_eq!(first.awake(), second.awake());
    assert_eq!(first.wall(), second.wall());
}

#[test]
fn from_seed_starts_with_boot_at_or_past_awake() {
    for seed in 0..64 {
        let clock = SeededClock::from_seed(seed);
        assert!(clock.boot().unwrap().as_nanos() >= clock.awake().unwrap().as_nanos());
    }
}

#[test]
fn from_seed_starts_differ_between_seeds() {
    let first = SeededClock::from_seed(1);
    let second = SeededClock::from_seed(2);
    assert_ne!(first.awake(), second.awake());
    assert_ne!(first.wall(), second.wall());
}

#[test]
fn from_seed_leaves_room_to_run() {
    // Starts stay low enough that a test can advance by a century.
    for seed in 0..64 {
        let clock = SeededClock::from_seed(seed);
        clock.advance(Duration::from_hours(100 * 366 * 24)).unwrap();
    }
}

/// Advances the clock and raises the flag the first time it is observed.
struct AdvanceOnFirstRead<'a> {
    clock: &'a SeededClock,
    observed: AtomicBool,
}

impl Watch for AdvanceOnFirstRead<'_> {
    fn is_set(&self) -> bool {
        if !self.observed.swap(true, Ordering::SeqCst) {
            self.clock.advance(Duration::from_secs(2)).unwrap();
        }
        true
    }

    fn register(&self, _waker: Arc<dyn Waker>) -> Result<Registration, WatchFull> {
        Ok(Registration::new(0))
    }

    fn deregister(&self, _registration: Registration) {}
}

#[track_caller]
fn sample(clock: &SeededClock) -> Stamp {
    clock.sample().unwrap()
}

#[track_caller]
fn counts(clock: &SeededClock) -> (Doubt, u64) {
    let stamp = sample(clock);
    (stamp.doubt, stamp.episodes)
}

const NO_DOUBT: Doubt = Doubt { boot: 0, awake: 0 };

#[test]
fn sample_reads_all_three_clocks_with_no_doubt() {
    let clock = at(10, 5, 100);
    assert_eq!(
        sample(&clock),
        Stamp {
            boot: BootInstant::from_nanos(10),
            awake: AwakeInstant::from_nanos(5),
            wall: wall(100, 0),
            doubt: NO_DOUBT,
            episodes: 0,
        }
    );
}

#[test]
fn failed_read_moves_both_counts_and_opens_one_episode() {
    let clock = at(10, 5, 100);
    clock.set_failing(ClockKind::Wall, true);
    assert_eq!(clock.sample(), Err(ClockError::new(ClockKind::Wall)));
    // A second failure in the same episode moves the counts again but
    // opens no episode.
    assert_eq!(clock.awake(), Ok(AwakeInstant::from_nanos(5)));
    assert_eq!(clock.wall(), Err(ClockError::new(ClockKind::Wall)));
    clock.set_failing(ClockKind::Wall, false);
    assert_eq!(counts(&clock), (Doubt { boot: 2, awake: 2 }, 1));
    // A valid sample closed the episode: the next failure opens another.
    clock.set_failing(ClockKind::Boot, true);
    assert_eq!(clock.boot(), Err(ClockError::new(ClockKind::Boot)));
    clock.set_failing(ClockKind::Boot, false);
    assert_eq!(counts(&clock), (Doubt { boot: 3, awake: 3 }, 2));
}

#[test]
fn boot_regression_moves_the_boot_count_only() {
    let clock = at(5_000_000_000, 5_000_000_000, 100);
    let _ = sample(&clock);
    clock
        .regress(ClockKind::Boot, Duration::from_secs(2))
        .unwrap();
    assert_eq!(counts(&clock), (Doubt { boot: 1, awake: 0 }, 1));
    // Counted once: the next sample finds no new regression.
    assert_eq!(counts(&clock), (Doubt { boot: 1, awake: 0 }, 1));
}

#[test]
fn awake_regression_moves_the_boot_count_only() {
    let clock = at(5_000_000_000, 5_000_000_000, 100);
    let _ = sample(&clock);
    clock
        .regress(ClockKind::Awake, Duration::from_secs(2))
        .unwrap();
    assert_eq!(counts(&clock), (Doubt { boot: 1, awake: 0 }, 1));
}

#[test]
fn a_regression_the_clocks_have_passed_again_is_one_episode() {
    // The awake read counts the regression; by the next sample both clocks
    // are past the last sample again, with the boot clock ahead by the
    // regression. That is not a suspend as well.
    let clock = at(100_000_000_000, 100_000_000_000, 100);
    let _ = sample(&clock);
    clock
        .regress(ClockKind::Awake, Duration::from_secs(50))
        .unwrap();
    assert_eq!(clock.awake(), Ok(AwakeInstant::from_nanos(50_000_000_000)));
    clock.advance(Duration::from_secs(100)).unwrap();
    assert_eq!(counts(&clock), (Doubt { boot: 1, awake: 0 }, 1));
    // The sample after it compares again.
    clock.suspend(Duration::from_secs(2)).unwrap();
    assert_eq!(counts(&clock), (Doubt { boot: 1, awake: 0 }, 2));
}

#[test]
fn regression_seen_by_a_single_read_is_counted_once() {
    let clock = at(5_000_000_000, 5_000_000_000, 100);
    let _ = sample(&clock);
    clock
        .regress(ClockKind::Boot, Duration::from_nanos(1))
        .unwrap();
    assert_eq!(clock.boot(), Ok(BootInstant::from_nanos(4_999_999_999)));
    assert_eq!(counts(&clock), (Doubt { boot: 1, awake: 0 }, 1));
}

#[test]
fn suspend_past_the_threshold_is_one_episode_and_moves_no_count() {
    let clock = at(10, 5, 100);
    let _ = sample(&clock);
    clock.suspend(Duration::from_secs(1)).unwrap();
    assert_eq!(counts(&clock), (NO_DOUBT, 0));
    clock.suspend(Duration::from_millis(1_001)).unwrap();
    assert_eq!(counts(&clock), (NO_DOUBT, 1));
}

#[test]
fn wall_jump_past_the_threshold_is_one_episode_and_moves_no_count() {
    let clock = at(10, 5, 100);
    let _ = sample(&clock);
    clock.set_wall(wall(101, 0));
    assert_eq!(counts(&clock), (NO_DOUBT, 0));
    clock.set_wall(wall(99, 999_999_999));
    assert_eq!(counts(&clock), (NO_DOUBT, 1));
    clock.set_wall(wall(101, 0));
    assert_eq!(counts(&clock), (NO_DOUBT, 2));
}

#[test]
fn regress_below_the_origin_moves_nothing() {
    let clock = at(10, 5, 100);
    assert_eq!(
        clock.regress(ClockKind::Awake, Duration::from_nanos(6)),
        Err(TimeOverflow)
    );
    assert_reads(&clock, 10, 5, wall(100, 0));
}

/// A boot deadline `after` from a fresh sample: these tests stand in for a
/// sampling function, so the constructor's ban is expected here.
#[expect(
    clippy::disallowed_methods,
    reason = "the seeded clock's tests build deadlines from a fresh sample, as a sampling function does"
)]
fn boot_deadline(clock: &SeededClock, after: Duration) -> Deadline {
    let now = sample(clock);
    Deadline::boot_after(&now, &now, after).unwrap()
}

/// An awake deadline `after` from a fresh sample, as `boot_deadline`.
#[expect(
    clippy::disallowed_methods,
    reason = "the seeded clock's tests build deadlines from a fresh sample, as a sampling function does"
)]
fn awake_deadline(clock: &SeededClock, after: Duration) -> Deadline {
    let now = sample(clock);
    Deadline::awake_after(&now, &now, after).unwrap()
}

/// An awake deadline counted from an earlier arrival `from`.
#[expect(
    clippy::disallowed_methods,
    reason = "the seeded clock's tests build an arrival-counted awake deadline"
)]
fn awake_deadline_from(now: &Stamp, from: &Stamp, after: Duration) -> Deadline {
    Deadline::awake_after(now, from, after).unwrap()
}

/// A verdict deadline `budget` after a fresh post-wake sample, as an
/// authorised verdict sampling helper builds it.
#[expect(
    clippy::disallowed_methods,
    reason = "the seeded clock's tests build verdict deadlines from a fresh post-wake sample"
)]
fn verdict_deadline(clock: &SeededClock, budget: Duration) -> Result<Deadline, DeadlineError> {
    let now = clock.sample().map_err(DeadlineError::Clock)?;
    Deadline::verdict_after(&now, budget)
}

#[test]
fn wait_advances_to_the_deadline_and_reports_it_passed() {
    let clock = at(10, 5, 100);
    let deadline = boot_deadline(&clock, Duration::from_secs(3));
    let outcome = clock.wait(&Flag::default(), &deadline, &Flag::default());
    assert_eq!(outcome, Waited::DeadlinePassed);
    assert_reads(&clock, 3_000_000_010, 3_000_000_005, wall(103, 0));
}

#[test]
fn wait_on_an_awake_deadline_advances_by_the_awake_time_left() {
    let clock = at(10, 5, 100);
    let deadline = awake_deadline(&clock, Duration::from_nanos(7));
    let outcome = clock.wait(&Flag::default(), &deadline, &Flag::default());
    assert_eq!(outcome, Waited::DeadlinePassed);
    assert_reads(&clock, 17, 12, wall(100, 7));
}

#[test]
fn wait_on_a_raised_signal_takes_no_time() {
    let clock = at(10, 5, 100);
    let deadline = boot_deadline(&clock, Duration::from_secs(3));
    assert_eq!(
        clock.wait(&Flag::set(), &deadline, &Flag::default()),
        Waited::Signalled
    );
    assert_reads(&clock, 10, 5, wall(100, 0));
}

#[test]
fn wait_checks_the_deadline_after_observing_the_signal() {
    let clock = at(10, 5, 100);
    let deadline = boot_deadline(&clock, Duration::from_secs(1));
    let signal = AdvanceOnFirstRead {
        clock: &clock,
        observed: AtomicBool::new(false),
    };

    assert_eq!(
        clock.wait(&signal, &deadline, &Flag::default()),
        Waited::DeadlinePassed
    );
    assert!(signal.observed.load(Ordering::SeqCst));
}

#[test]
fn cancelled_wait_observes_neither_signal_nor_clock() {
    let clock = at(10, 5, 100);
    let deadline = boot_deadline(&clock, Duration::from_secs(1));
    let signal = AdvanceOnFirstRead {
        clock: &clock,
        observed: AtomicBool::new(false),
    };
    clock.set_failing(ClockKind::Boot, true);

    assert_eq!(
        clock.wait(&signal, &deadline, &Flag::set()),
        Waited::Cancelled
    );
    assert!(!signal.observed.load(Ordering::SeqCst));
    clock.set_failing(ClockKind::Boot, false);
    assert_eq!(counts(&clock), (NO_DOUBT, 0));
}

#[test]
fn wait_outcomes_keep_their_order() {
    let clock = at(10, 5, 100);
    let passed = boot_deadline(&clock, Duration::ZERO);
    // Cancelled before everything, passed before signalled.
    assert_eq!(
        clock.wait(&Flag::set(), &passed, &Flag::set()),
        Waited::Cancelled
    );
    assert_eq!(
        clock.wait(&Flag::set(), &passed, &Flag::default()),
        Waited::DeadlinePassed
    );
    // A failing clock before a passed deadline.
    clock.set_failing(ClockKind::Boot, true);
    assert_eq!(
        clock.wait(&Flag::set(), &passed, &Flag::default()),
        Waited::ClockFailed
    );
}

#[test]
fn wait_on_a_latched_deadline_fails_after_the_fault_clears() {
    let clock = at(10, 5, 100);
    let deadline = boot_deadline(&clock, Duration::from_secs(3));
    clock.set_failing(ClockKind::Awake, true);
    assert_eq!(clock.awake(), Err(ClockError::new(ClockKind::Awake)));
    clock.set_failing(ClockKind::Awake, false);
    assert_eq!(
        clock.wait(&Flag::set(), &deadline, &Flag::default()),
        Waited::ClockFailed
    );
}

#[test]
fn wait_after_a_regression_fails_boot_deadlines_and_not_awake_ones() {
    let clock = at(5_000_000_000, 5_000_000_000, 100);
    let boot = boot_deadline(&clock, Duration::from_secs(3));
    let awake = awake_deadline(&clock, Duration::from_secs(3));
    clock
        .regress(ClockKind::Boot, Duration::from_secs(1))
        .unwrap();
    assert_eq!(
        clock.wait(&Flag::default(), &boot, &Flag::default()),
        Waited::ClockFailed
    );
    assert_eq!(
        clock.wait(&Flag::default(), &awake, &Flag::default()),
        Waited::DeadlinePassed
    );
}

#[test]
fn wait_whose_advance_overflows_fails_and_moves_nothing() {
    // The awake deadline is 5 ns away, but the boot clock has room for 2.
    let clock = at(u64::MAX - 2, 0, 100);
    let deadline = awake_deadline(&clock, Duration::from_nanos(5));
    assert_eq!(
        clock.wait(&Flag::default(), &deadline, &Flag::default()),
        Waited::ClockFailed
    );
    assert_reads(&clock, u64::MAX - 2, 0, wall(100, 0));
}

#[test]
fn regression_is_judged_against_the_last_valid_sample_not_a_later_read() {
    // A read after the sample moves no reference: going back to a value
    // still past the last valid sample is no regression (5.3, point 2).
    let clock = at(5_000_000_000, 5_000_000_000, 100);
    let _ = sample(&clock);
    clock.advance(Duration::from_secs(2)).unwrap();
    assert_eq!(clock.boot(), Ok(BootInstant::from_nanos(7_000_000_000)));
    assert_eq!(clock.awake(), Ok(AwakeInstant::from_nanos(7_000_000_000)));
    clock
        .regress(ClockKind::Boot, Duration::from_secs(1))
        .unwrap();
    clock
        .regress(ClockKind::Awake, Duration::from_secs(1))
        .unwrap();
    assert_eq!(clock.boot(), Ok(BootInstant::from_nanos(6_000_000_000)));
    assert_eq!(counts(&clock), (NO_DOUBT, 0));
}

#[test]
fn a_regression_below_the_last_valid_sample_counts_once_until_the_next_sample() {
    let clock = at(5_000_000_000, 5_000_000_000, 100);
    let _ = sample(&clock);
    clock
        .regress(ClockKind::Boot, Duration::from_secs(2))
        .unwrap();
    assert_eq!(clock.boot(), Ok(BootInstant::from_nanos(3_000_000_000)));
    assert_eq!(clock.boot(), Ok(BootInstant::from_nanos(3_000_000_000)));
    assert_eq!(counts(&clock), (Doubt { boot: 1, awake: 0 }, 1));
    // A further regression below the regressed value counts again.
    clock
        .regress(ClockKind::Boot, Duration::from_secs(1))
        .unwrap();
    assert_eq!(counts(&clock), (Doubt { boot: 2, awake: 0 }, 2));
}

/// Proposed wake bound W (10 ms) plus hand-off margin M (50 ms) (5.4, point 9).
const VERDICT_BUDGET: Duration = Duration::from_millis(60);

#[test]
fn verdict_wait_origin_construction_immediately_expires_after_recovery() {
    let clock = at(1_000, 1_000, 100);
    let arrival = sample(&clock);
    assert_eq!(arrival.doubt.awake, 0);
    clock.advance(Duration::from_millis(5)).unwrap();
    // A transient clock failure moves doubt from 0 to 1, then recovers.
    clock.set_failing(ClockKind::Boot, true);
    assert_eq!(clock.boot(), Err(ClockError::new(ClockKind::Boot)));
    clock.set_failing(ClockKind::Boot, false);

    let post_wake = sample(&clock);
    assert_eq!(post_wake.doubt.awake, 1);
    let elapsed = post_wake
        .awake
        .checked_duration_since(arrival.awake)
        .unwrap();
    let from_arrival = awake_deadline_from(&post_wake, &arrival, elapsed + VERDICT_BUDGET);
    assert_eq!(from_arrival.latched_doubt(), 0);
    // Even with a recovered clock, latching arrival's doubt expires immediately.
    assert_eq!(
        clock.wait(&Flag::default(), &from_arrival, &Flag::default()),
        Waited::ClockFailed
    );
    assert_eq!(clock.awake(), Ok(post_wake.awake));
}

#[test]
fn verdict_wait_after_recovery_lasts_w_plus_m_including_for_a_background_call() {
    // Background call: no request arrival exists; doubt moves from 0 to 1 and recovers.
    let clock = at(10_000, 5_000, 100);
    let initial = sample(&clock);
    assert_eq!(initial.doubt.awake, 0);
    clock.set_failing(ClockKind::Awake, true);
    assert_eq!(clock.sample(), Err(ClockError::new(ClockKind::Awake)));
    clock.set_failing(ClockKind::Awake, false);

    let post_wake = sample(&clock);
    assert_eq!(post_wake.doubt.awake, 1);
    let verdict = verdict_deadline(&clock, VERDICT_BUDGET).unwrap();
    assert_eq!(verdict.clock(), ClockKind::Awake);
    assert_eq!(verdict.latched_doubt(), 1);
    // Without another fault, the wait lasts the full W + M and ends DeadlinePassed.
    assert_eq!(
        clock.wait(&Flag::default(), &verdict, &Flag::default()),
        Waited::DeadlinePassed
    );
    assert_eq!(
        clock
            .awake()
            .unwrap()
            .checked_duration_since(post_wake.awake),
        Some(VERDICT_BUDGET)
    );

    // Suspend does not consume the awake verdict budget, and a verdict before W + M wins.
    let before_suspend = sample(&clock);
    let second = verdict_deadline(&clock, VERDICT_BUDGET).unwrap();
    clock.suspend(Duration::from_secs(30)).unwrap();
    clock.advance(Duration::from_millis(10)).unwrap();
    assert_eq!(
        clock.wait(&Flag::set(), &second, &Flag::default()),
        Waited::Signalled
    );
    assert_eq!(
        clock
            .awake()
            .unwrap()
            .checked_duration_since(before_suspend.awake),
        Some(Duration::from_millis(10))
    );
}

#[test]
fn verdict_wait_fails_on_a_second_clock_failure_and_refuses_overflow() {
    let clock = at(10_000, 5_000, 100);
    clock.set_failing(ClockKind::Wall, true);
    assert_eq!(clock.wall(), Err(ClockError::new(ClockKind::Wall)));
    clock.set_failing(ClockKind::Wall, false);

    let verdict = verdict_deadline(&clock, VERDICT_BUDGET).unwrap();
    assert_eq!(verdict.latched_doubt(), 1);
    let before_second_fault = clock.awake().unwrap();
    // A second failure moves doubt from 1 to 2 and clears before the wait evaluates.
    clock.set_failing(ClockKind::Wall, true);
    assert_eq!(clock.wall(), Err(ClockError::new(ClockKind::Wall)));
    clock.set_failing(ClockKind::Wall, false);
    assert_eq!(
        clock.wait(&Flag::set(), &verdict, &Flag::default()),
        Waited::ClockFailed
    );
    assert_eq!(clock.awake(), Ok(before_second_fault));

    // A failing post-wake sample builds no verdict deadline.
    clock.set_failing(ClockKind::Boot, true);
    assert_eq!(
        verdict_deadline(&clock, VERDICT_BUDGET),
        Err(DeadlineError::Clock(ClockError::new(ClockKind::Boot)))
    );

    // Overflow of W + M on the awake clock is refused.
    let at_end = at(u64::MAX - 10, u64::MAX - 10, 100);
    assert_eq!(
        verdict_deadline(&at_end, VERDICT_BUDGET),
        Err(DeadlineError::Overflow)
    );
}
