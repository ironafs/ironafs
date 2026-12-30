// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Clock selection at the idle wait boundary.

use ironafs_test_support::SeededClock;
use ironafs_time::WallTime;

use super::*;

#[test]
fn f94_wait_checks_each_clock_and_floors_only_after_comparison() {
    let clock = SeededClock::starting_at(
        BootInstant::from_nanos(400_000_000),
        AwakeInstant::from_nanos(20_000_000),
        WallTime::UNIX_EPOCH,
    );
    let now = clock.sample().unwrap();
    let scheduled = BootInstant::from_nanos(650_000_000);
    let boot = Some(BootInstant::from_nanos(401_850_000));
    let awake = Some(AwakeInstant::from_nanos(21_250_000));
    assert_eq!(
        interval(now, (boot, awake), scheduled, IDLE_SLICE),
        (ClockKind::Awake, Duration::from_micros(1_250))
    );
    assert_eq!(
        interval(now, (boot, None), scheduled, IDLE_SLICE),
        (ClockKind::Boot, Duration::from_micros(1_850))
    );
    assert_eq!(
        interval(now, (Some(now.boot), awake), scheduled, IDLE_SLICE),
        (ClockKind::Boot, Duration::ZERO)
    );
}

#[test]
fn f96b_pause_fault_reaches_both_rx_roles_at_count_capacity() {
    use crate::Server;
    use crate::owner::{exhaust_suspect_count, listing::prepared::script};
    use ironafs_test_support::Flag;

    let (time, draw, cell, socket) = (
        Arc::new(script::Time::new()),
        script::Draw::new(),
        script::cell(),
        script::Script::default(),
    );
    let mut owner = script::owner(&time, &draw, &cell, socket.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = script::open(&mut owner, Server::File);
    owner
        .begin(script::call(fs, time.deadline(), None))
        .unwrap();
    owner.turn();
    assert_ne!(owner.machine.due(), (None, None));
    // Keep live outgoing Rx state as an independent probe of the fault.
    owner.active.take().unwrap();
    let before = time.sample().unwrap();
    exhaust_suspect_count(&mut owner);
    socket.push_mount_wait(Ok(WaitMount::Interrupted));
    let clock = time.clone();
    time.during_next_clock_wait(move || {
        clock.set_failing(ClockKind::Awake, true);
        assert!(clock.sample().is_err());
        clock.set_failing(ClockKind::Awake, false);
    });

    let outcome = owner.idle_step(false);
    owner.acceptor.tick(Some(before)).unwrap();
    assert_eq!(
        (owner.machine.due(), owner.acceptor.due().0, outcome),
        (
            (None, None),
            before.boot.checked_add(Duration::from_secs(1)),
            IdleStep::Stopped(OwnerStop::ClockFailed),
        )
    );
    assert_eq!(owner.suspect_count(), u64::MAX);
}
