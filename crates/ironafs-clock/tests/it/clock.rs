// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Public-surface tests for the clock driver and helper pause.

use std::time::Duration;

#[cfg(target_os = "linux")]
#[expect(
    clippy::disallowed_methods,
    reason = "a test builds its deadline from the sample it has just taken"
)]
fn awake_after(stamp: &ironafs_time::Stamp, time: Duration) -> ironafs_time::Deadline {
    ironafs_time::Deadline::awake_after(stamp, stamp, time).unwrap()
}

#[test]
fn pause_returns_for_zero_duration() {
    ironafs_clock::pause(Duration::ZERO);
}

#[cfg(target_os = "linux")]
#[test]
fn the_real_clocks_can_be_sampled_and_waited_on() {
    use ironafs_clock::SystemClock;
    use ironafs_test_support::Flag;
    use ironafs_time::{Clock as _, Waited};

    let clock = SystemClock::polling();
    let flag = Flag::default();
    let first = clock.sample().unwrap();
    let deadline = awake_after(&first, Duration::from_millis(5));
    assert_eq!(clock.wait(&flag, &deadline, &flag), Waited::DeadlinePassed);
    let second = clock.sample().unwrap();
    assert!(second.awake.checked_duration_since(first.awake).unwrap() >= Duration::from_millis(5));
    assert_eq!(second.doubt, first.doubt);
}
