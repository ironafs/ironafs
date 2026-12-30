// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The clock's counts and waits over scripted reads.

use std::{
    collections::VecDeque,
    sync::{Mutex, MutexGuard},
    time::Duration,
};

use ironafs_test_support::Flag;
use ironafs_time::{Clock, ClockError, ClockKind, Deadline, Stamp, Waited, WallTime};

use super::{Driver, Source, State};

const SECOND: u64 = 1_000_000_000;

/// The three clocks in nanoseconds, moved by the test and by `sleep`.
#[derive(Clone, Copy)]
struct Now {
    boot: u64,
    awake: u64,
    wall: u64,
    failing: Option<ClockKind>,
}

struct Script {
    now: Mutex<Now>,
    /// Values of the next boot reads, before the clock's own.
    boots: Mutex<VecDeque<u64>>,
    slept: Mutex<Vec<Duration>>,
}

struct Handle(&'static Script);

impl Script {
    fn start() -> (&'static Self, Driver<Handle>) {
        let script: &'static Self = Box::leak(Box::new(Self {
            now: Mutex::new(Now {
                boot: 500 * SECOND,
                awake: 300 * SECOND,
                wall: 1_000 * SECOND,
                failing: None,
            }),
            boots: Mutex::default(),
            slept: Mutex::default(),
        }));
        (script, Driver::new(Handle(script)))
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap()
    }

    fn pass(&self, nanos: u64) {
        let mut now = self.now();
        now.boot += nanos;
        now.awake += nanos;
        now.wall += nanos;
    }
}

impl Source for Handle {
    fn monotonic(&self, clock: ClockKind) -> Option<u64> {
        let now = *self.0.now();
        if now.failing == Some(clock) {
            return None;
        }
        match clock {
            ClockKind::Boot => Some(self.0.boots.lock().unwrap().pop_front().unwrap_or(now.boot)),
            ClockKind::Awake => Some(now.awake),
            ClockKind::Wall => None,
        }
    }

    fn wall(&self) -> Option<WallTime> {
        let now = *self.0.now();
        if now.failing == Some(ClockKind::Wall) {
            return None;
        }
        WallTime::UNIX_EPOCH.checked_add(Duration::from_nanos(now.wall))
    }

    fn sleep(&self, time: Duration) {
        self.0.slept.lock().unwrap().push(time);
        self.0.pass(u64::try_from(time.as_nanos()).unwrap());
    }
}

/// Boot doubt, awake doubt, episodes.
fn counts(stamp: Stamp) -> (u64, u64, u64) {
    (stamp.doubt.boot, stamp.doubt.awake, stamp.episodes)
}

#[expect(
    clippy::disallowed_methods,
    reason = "a test builds its deadline from the sample it has just taken"
)]
fn after(stamp: &Stamp, kind: ClockKind, time: Duration) -> Deadline {
    match kind {
        ClockKind::Boot => Deadline::boot_after(stamp, stamp, time).unwrap(),
        _ => Deadline::awake_after(stamp, stamp, time).unwrap(),
    }
}

/// Snapshot of counts and history fields that must stay unchanged on overflow.
#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
    doubt_boot: u64,
    doubt_awake: u64,
    episodes: u64,
    failing: bool,
    boot: Option<ironafs_time::BootInstant>,
    awake: Option<ironafs_time::AwakeInstant>,
    last: Option<(
        ironafs_time::BootInstant,
        ironafs_time::AwakeInstant,
        WallTime,
        i128,
    )>,
    broken: bool,
}

fn snapshot(state: &State) -> Snapshot {
    Snapshot {
        doubt_boot: state.doubt.boot,
        doubt_awake: state.doubt.awake,
        episodes: state.episodes,
        failing: state.failing,
        boot: state.boot,
        awake: state.awake,
        last: state
            .last
            .map(|sample| (sample.boot, sample.awake, sample.wall, sample.skew)),
        broken: state.broken,
    }
}

#[track_caller]
fn assert_stayed_failed_after_overflow(
    script: &Script,
    clock: &Driver<Handle>,
    deadline: &Deadline,
    expected_snapshot: &Snapshot,
) {
    assert_eq!(&snapshot(&clock.state()), expected_snapshot);
    script.now().failing = None;
    script.pass(SECOND);
    assert_eq!(clock.boot(), Err(ClockError::new(ClockKind::Boot)));
    assert_eq!(clock.awake(), Err(ClockError::new(ClockKind::Awake)));
    assert_eq!(clock.wall(), Err(ClockError::new(ClockKind::Wall)));
    assert_eq!(clock.sample(), Err(ClockError::new(ClockKind::Boot)));
    assert_eq!(
        clock.wait(&Flag::set(), deadline, &Flag::default()),
        Waited::ClockFailed
    );
    assert_eq!(
        clock.wait(&Flag::set(), deadline, &Flag::set()),
        Waited::Cancelled
    );
    assert_eq!(&snapshot(&clock.state()), expected_snapshot);
}

#[test]
fn a_sample_holds_the_three_clocks_and_no_doubt() {
    let (script, clock) = Script::start();
    let stamp = clock.sample().unwrap();
    assert_eq!(stamp.boot.as_nanos(), 500 * SECOND);
    assert_eq!(stamp.awake.as_nanos(), 300 * SECOND);
    assert_eq!((stamp.wall.seconds(), counts(stamp)), (1_000, (0, 0, 0)));
    script.pass(3_600 * SECOND);
    assert_eq!(counts(clock.sample().unwrap()), (0, 0, 0));
}

#[test]
fn each_failed_read_adds_doubt_and_a_run_of_them_is_one_episode() {
    for kind in [ClockKind::Boot, ClockKind::Awake, ClockKind::Wall] {
        let (script, clock) = Script::start();
        clock.sample().unwrap();
        script.now().failing = Some(kind);
        for _ in 0..3 {
            assert_eq!(clock.sample(), Err(ClockError::new(kind)));
        }
        script.now().failing = None;
        assert_eq!(counts(clock.sample().unwrap()), (3, 3, 1), "{kind:?}");
        script.now().failing = Some(kind);
        assert!(clock.sample().is_err());
        script.now().failing = None;
        assert_eq!(counts(clock.sample().unwrap()), (4, 4, 2), "{kind:?}");
    }
}

#[test]
fn the_first_sample_can_start_a_failure_episode() {
    let (script, clock) = Script::start();
    script.now().failing = Some(ClockKind::Boot);
    assert_eq!(clock.sample(), Err(ClockError::new(ClockKind::Boot)));
    script.now().failing = None;
    assert_eq!(counts(clock.sample().unwrap()), (1, 1, 1));
}

#[test]
fn a_clock_that_goes_back_moves_only_the_boot_doubt_and_counts_once() {
    for kind in [ClockKind::Boot, ClockKind::Awake] {
        let (script, clock) = Script::start();
        clock.sample().unwrap();
        match kind {
            ClockKind::Boot => script.now().boot -= 5 * SECOND,
            _ => script.now().awake -= 5 * SECOND,
        }
        assert_eq!(counts(clock.sample().unwrap()), (1, 0, 1), "{kind:?}");
        assert_eq!(counts(clock.sample().unwrap()), (1, 0, 1), "{kind:?}");
    }
}

#[test]
fn a_single_read_that_goes_back_is_seen_by_the_next_sample() {
    let (script, clock) = Script::start();
    clock.sample().unwrap();
    script.now().boot -= 1;
    clock.boot().unwrap();
    script.now().boot += 1;
    assert_eq!(counts(clock.sample().unwrap()), (1, 0, 1));
}

#[test]
fn the_second_boot_read_of_a_sample_may_not_fall_below_the_first() {
    let (script, clock) = Script::start();
    let start = clock.sample().unwrap().boot.as_nanos();
    script.boots.lock().unwrap().extend([start + 9, start + 8]);
    assert_eq!(counts(clock.sample().unwrap()), (1, 0, 1));
}

#[test]
fn a_suspend_and_a_wall_jump_count_past_one_second_only() {
    for (boot, wall, episodes) in [
        (SECOND, SECOND, 0),
        (SECOND + 1, SECOND + 1, 1),
        (0, SECOND, 0),
        (0, SECOND + 1, 1),
        (5 * SECOND, 0, 2),
    ] {
        let (script, clock) = Script::start();
        clock.sample().unwrap();
        script.now().boot += boot;
        script.now().wall += wall;
        let stamp = clock.sample().unwrap();
        assert_eq!(counts(stamp), (0, 0, episodes), "{boot} {wall}");
    }
    let (script, clock) = Script::start();
    clock.sample().unwrap();
    script.now().wall -= SECOND + 1;
    assert_eq!(counts(clock.sample().unwrap()), (0, 0, 1), "wall went back");
}

#[test]
fn the_time_a_sample_took_is_allowed_for() {
    let (script, clock) = Script::start();
    clock.sample().unwrap();
    let start = script.now().boot;
    script.now().boot += SECOND + 7;
    script.now().wall += SECOND + 7;
    script.boots.lock().unwrap().push_back(start + SECOND);
    assert_eq!(counts(clock.sample().unwrap()), (0, 0, 0));
}

#[test]
fn a_suspend_inside_a_sample_is_counted_and_hides_no_later_one() {
    let (script, clock) = Script::start();
    clock.sample().unwrap();
    // The first boot read comes before a suspend, all later reads after it.
    let before = script.now().boot;
    script.now().boot += 5 * SECOND;
    script.now().wall += 5 * SECOND;
    script.boots.lock().unwrap().push_back(before);
    assert_eq!(counts(clock.sample().unwrap()), (0, 0, 1));
    script.now().boot += 2 * SECOND;
    script.now().wall += 2 * SECOND;
    assert_eq!(counts(clock.sample().unwrap()), (0, 0, 2));
}

#[test]
fn a_sample_that_stays_slow_is_an_episode() {
    const LIMIT: u64 = 10_000_000;
    const SLOW: u64 = LIMIT + 1;
    for (tries, episodes) in [
        (&[LIMIT][..], 0),
        (&[SLOW, SLOW, LIMIT], 0),
        (&[SLOW, SLOW, SLOW], 1),
        (&[5 * SECOND; 3], 1),
    ] {
        let (script, clock) = Script::start();
        let mut at = clock.sample().unwrap().boot.as_nanos();
        for took in tries {
            script.boots.lock().unwrap().extend([at, at + took]);
            at += took;
            script.pass(*took);
        }
        let case = format!("{tries:?}");
        assert_eq!(counts(clock.sample().unwrap()), (0, 0, episodes), "{case}");
        assert!(script.boots.lock().unwrap().is_empty(), "{case}");
        // However slow it was, a later suspend is still seen.
        script.now().boot += 2 * SECOND;
        script.now().wall += 2 * SECOND;
        let later = counts(clock.sample().unwrap());
        assert_eq!(later, (0, 0, episodes + 1), "{case}");
    }
}

#[test]
fn a_wait_sleeps_in_short_slices_up_to_its_deadline() {
    for kind in [ClockKind::Boot, ClockKind::Awake] {
        let (script, clock) = Script::start();
        let (signal, cancel) = (Flag::default(), Flag::default());
        let stamp = clock.sample().unwrap();
        let deadline = after(&stamp, kind, Duration::from_micros(2_500));
        assert_eq!(
            clock.wait(&signal, &deadline, &cancel),
            Waited::DeadlinePassed
        );
        assert_eq!(
            *script.slept.lock().unwrap(),
            [1_000, 1_000, 500].map(Duration::from_micros)
        );
    }
}

#[test]
fn a_wait_ends_in_the_order_cancel_clock_deadline_signal() {
    let (script, clock) = Script::start();
    let (signal, cancel) = (Flag::set(), Flag::default());
    let deadline = after(
        &clock.sample().unwrap(),
        ClockKind::Boot,
        Duration::from_secs(1),
    );
    assert_eq!(clock.wait(&signal, &deadline, &cancel), Waited::Signalled);
    script.pass(SECOND);
    assert_eq!(
        clock.wait(&signal, &deadline, &cancel),
        Waited::DeadlinePassed
    );
    script.now().failing = Some(ClockKind::Boot);
    assert_eq!(clock.wait(&signal, &deadline, &cancel), Waited::ClockFailed);
    script.now().failing = None;
    assert_eq!(
        clock.wait(&signal, &deadline, &cancel),
        Waited::ClockFailed,
        "the doubt stays above the latch"
    );
    assert_eq!(clock.wait(&signal, &deadline, &signal), Waited::Cancelled);
    assert!(script.slept.lock().unwrap().is_empty());
}

#[test]
fn boot_wait_detects_awake_failure_before_accepting_a_signal() {
    let (script, clock) = Script::start();
    let deadline = after(
        &clock.sample().unwrap(),
        ClockKind::Boot,
        Duration::from_secs(1),
    );
    script.now().failing = Some(ClockKind::Awake);

    assert_eq!(
        clock.wait(&Flag::set(), &deadline, &Flag::default()),
        Waited::ClockFailed
    );
}

#[test]
fn an_awake_regression_fails_the_boot_wait_and_extends_the_awake_wait() {
    let (script, clock) = Script::start();
    let start = clock.sample().unwrap();
    let delay = Duration::from_millis(1);
    let boot = after(&start, ClockKind::Boot, delay);
    let awake = after(&start, ClockKind::Awake, delay);
    script.now().awake -= 1_000_000;

    let unset = Flag::default();
    assert_eq!(clock.wait(&Flag::set(), &boot, &unset), Waited::ClockFailed);
    assert_eq!(clock.wait(&unset, &awake, &unset), Waited::DeadlinePassed);
    assert_eq!(*script.slept.lock().unwrap(), [delay, delay]);
}

#[test]
fn an_awake_deadline_outlives_a_step_back_but_not_a_failed_read() {
    let (script, clock) = Script::start();
    let (signal, cancel) = (Flag::set(), Flag::default());
    let stamp = clock.sample().unwrap();
    let deadline = after(&stamp, ClockKind::Awake, Duration::from_secs(1));
    script.now().boot -= 1;
    clock.boot().unwrap();
    assert_eq!(clock.wait(&signal, &deadline, &cancel), Waited::Signalled);
    script.now().failing = Some(ClockKind::Awake);
    assert_eq!(clock.wait(&signal, &deadline, &cancel), Waited::ClockFailed);
    script.now().failing = None;
    assert_eq!(clock.wait(&signal, &deadline, &cancel), Waited::ClockFailed);
}

#[test]
fn a_cancelled_wait_reads_no_clock() {
    let (script, clock) = Script::start();
    let deadline = after(
        &clock.sample().unwrap(),
        ClockKind::Boot,
        Duration::from_secs(1),
    );
    script.now().failing = Some(ClockKind::Boot);
    let set = Flag::set();
    assert_eq!(clock.wait(&set, &deadline, &set), Waited::Cancelled);
    script.now().failing = None;
    assert_eq!(counts(clock.sample().unwrap()), (0, 0, 0));
}

#[test]
fn single_reads_after_a_step_back_do_not_count_it_again() {
    for kind in [ClockKind::Boot, ClockKind::Awake] {
        let (script, clock) = Script::start();
        clock.sample().unwrap();
        match kind {
            ClockKind::Boot => script.now().boot -= SECOND / 2,
            _ => script.now().awake -= SECOND / 2,
        }
        for _ in 0..3 {
            clock.boot().unwrap();
            clock.awake().unwrap();
        }
        assert_eq!(counts(clock.sample().unwrap()), (1, 0, 1), "{kind:?}");
    }
}

#[test]
fn a_suspend_after_a_step_back_is_still_counted() {
    let (script, clock) = Script::start();
    clock.sample().unwrap();
    script.now().boot -= SECOND / 2;
    assert_eq!(counts(clock.sample().unwrap()), (1, 0, 1));
    script.pass(SECOND);
    assert_eq!(counts(clock.sample().unwrap()), (1, 0, 1));
    script.now().boot += 5 * SECOND;
    script.now().wall += 5 * SECOND;
    assert_eq!(counts(clock.sample().unwrap()), (1, 0, 2));
}

#[test]
fn overflow_on_failed_read_fails_permanently_without_changing_counts_or_history() {
    for (label, set_max) in [
        ("doubt.boot", (u64::MAX, 0, 0)),
        ("doubt.awake", (0, u64::MAX, 0)),
        ("episodes", (0, 0, u64::MAX)),
    ] {
        for kind in [ClockKind::Boot, ClockKind::Awake, ClockKind::Wall] {
            let (script, clock) = Script::start();
            let start = clock.sample().unwrap();
            let deadline = after(&start, ClockKind::Awake, Duration::from_secs(60));
            let before = {
                let mut state = clock.state();
                state.doubt.boot = set_max.0;
                state.doubt.awake = set_max.1;
                state.episodes = set_max.2;
                snapshot(&state)
            };
            script.pass(SECOND);
            script.now().failing = Some(kind);
            assert_eq!(
                clock.sample(),
                Err(ClockError::new(kind)),
                "{label} {kind:?}"
            );
            assert_stayed_failed_after_overflow(script, &clock, &deadline, &before);
        }
    }
}

#[test]
fn overflow_on_regression_fails_permanently_without_changing_counts_or_history() {
    for (label, set_max) in [("doubt.boot", (u64::MAX, 0)), ("episodes", (0, u64::MAX))] {
        for kind in [ClockKind::Boot, ClockKind::Awake] {
            for via_sample in [false, true] {
                let (script, clock) = Script::start();
                let start = clock.sample().unwrap();
                let deadline = after(&start, ClockKind::Awake, Duration::from_secs(60));
                let before = {
                    let mut state = clock.state();
                    state.doubt.boot = set_max.0;
                    state.episodes = set_max.1;
                    snapshot(&state)
                };
                match kind {
                    ClockKind::Boot => script.now().boot -= 1,
                    _ => script.now().awake -= 1,
                }
                if via_sample {
                    assert_eq!(
                        clock.sample(),
                        Err(ClockError::new(kind)),
                        "{label} {kind:?} sample"
                    );
                } else {
                    match kind {
                        ClockKind::Boot => {
                            assert_eq!(clock.boot(), Err(ClockError::new(ClockKind::Boot)));
                        }
                        _ => {
                            assert_eq!(clock.awake(), Err(ClockError::new(ClockKind::Awake)));
                        }
                    }
                }
                assert_stayed_failed_after_overflow(script, &clock, &deadline, &before);
            }
        }
    }
}

#[test]
fn overflow_on_slow_sample_fails_permanently_without_changing_counts_or_history() {
    const SLOW: u64 = 10_000_001;
    let (script, clock) = Script::start();
    let start = clock.sample().unwrap();
    let deadline = after(&start, ClockKind::Boot, Duration::from_secs(60));
    let before = {
        let mut state = clock.state();
        state.episodes = u64::MAX;
        snapshot(&state)
    };
    let mut at = start.boot.as_nanos();
    for _ in 0..3 {
        script.boots.lock().unwrap().extend([at, at + SLOW]);
        at += SLOW;
        script.pass(SLOW);
    }
    assert_eq!(clock.sample(), Err(ClockError::new(ClockKind::Boot)));
    assert_stayed_failed_after_overflow(script, &clock, &deadline, &before);
}

#[test]
fn overflow_on_suspend_or_wall_jump_fails_permanently_without_changing_counts_or_history() {
    for (label, episodes, boot, wall, expected_kind) in [
        ("suspend", u64::MAX, 2 * SECOND, 2 * SECOND, ClockKind::Boot),
        ("wall jump", u64::MAX, 0, 2 * SECOND, ClockKind::Wall),
        (
            "suspend and wall jump",
            u64::MAX - 1,
            5 * SECOND,
            0,
            ClockKind::Wall,
        ),
    ] {
        let (script, clock) = Script::start();
        let start = clock.sample().unwrap();
        let deadline = after(&start, ClockKind::Boot, Duration::from_secs(60));
        let before = {
            let mut state = clock.state();
            state.episodes = episodes;
            snapshot(&state)
        };
        script.now().boot += boot;
        script.now().wall += wall;
        assert_eq!(
            clock.sample(),
            Err(ClockError::new(expected_kind)),
            "{label}"
        );
        assert_stayed_failed_after_overflow(script, &clock, &deadline, &before);
    }
}

#[test]
fn open_failure_episode_at_max_episodes_still_counts_doubt_without_overflowing() {
    let (script, clock) = Script::start();
    clock.sample().unwrap();
    {
        let mut state = clock.state();
        state.episodes = u64::MAX;
        state.failing = true;
    }
    script.now().failing = Some(ClockKind::Boot);
    assert_eq!(clock.sample(), Err(ClockError::new(ClockKind::Boot)));
    script.now().failing = None;
    assert_eq!(counts(clock.sample().unwrap()), (1, 1, u64::MAX));
}
