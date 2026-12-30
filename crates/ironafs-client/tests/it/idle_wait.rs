// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Descriptor wait and short pauses through the real mount owner.

use std::{io::ErrorKind, sync::Arc, time::Duration};

use ironafs_client::{IdleStep, IdleWaitFailure, MountEvents, OwnerStop, WaitMount};
use ironafs_test_support::Flag;
use ironafs_time::Clock;

use super::script::{Draw, PanicCutoff, Script, Time, cell, owner};

const MS: Duration = Duration::from_millis(1);
const READY: MountEvents = MountEvents {
    readable: true,
    error: false,
    hangup: false,
    invalid: false,
};
const QUIET: MountEvents = MountEvents {
    readable: false,
    ..READY
};

fn ready(device: MountEvents, udp: MountEvents, stop_byte: bool) -> WaitMount {
    WaitMount::Ready {
        device,
        udp,
        stop_byte,
    }
}

#[test]
fn f94_unsupported_refuses_before_device_receive() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut mount = owner(&time, &draw, &cell, script)
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    assert_eq!(
        mount.idle_step(false),
        IdleStep::Failed(IdleWaitFailure::Unsupported)
    );
    assert_eq!(mount.stopped(), Some(OwnerStop::WaitFailure));
}

#[test]
fn f94_quiet_minute_requests_at_most_250_ms_and_checks_udp() {
    let (time, draw, cell, script) = (
        Arc::new(Time::new()),
        Draw::new(),
        cell(),
        Script::default(),
    );
    script.enable_mount_wait();
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    for _ in 0..240 {
        let clock = time.clone();
        script.during_next_mount_wait(move |ms| clock.advance(MS * u32::try_from(ms).unwrap()));
        assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
    }
    assert_eq!(time.sample().unwrap().awake.as_nanos(), 60_000_000_000);
    assert_eq!(script.mount_wait_timeouts(), vec![250; 240]);
    assert_eq!(script.reads(), 240);
    assert_eq!(mount.suspect_count(), 0);
}

#[test]
fn f94_device_wake_preserves_the_scheduled_receive() {
    let (time, draw, cell, script) = (
        Arc::new(Time::new()),
        Draw::new(),
        cell(),
        Script::default(),
    );
    script.push_mount_wait(Ok(ready(READY, QUIET, false)));
    let clock = time.clone();
    script.during_next_mount_wait(move |_| clock.advance(120 * MS));
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    assert_eq!(mount.idle_step(false), IdleStep::ReadDevice);
    assert_eq!(script.reads(), 1);
    assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
    assert_eq!(script.mount_wait_timeouts(), [250, 130]);
    time.advance(129 * MS);
    assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
    assert_eq!(script.reads(), 3);
    assert_eq!(script.mount_wait_timeouts(), [250, 130, 250]);
}

#[test]
fn f96a_fresh_before_wait_sees_new_doubt() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    script.enable_mount_wait();
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
    let mut changed = time.sample().unwrap();
    changed.doubt.awake += 1;
    time.samples([Some(Duration::ZERO); 4]);
    time.scripted([super::script::Sample::Exact(changed)]);
    assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
    assert_eq!(script.mount_wait_timeouts(), [250]);
}

#[test]
fn f96a_fault_on_return_outranks_ready_work_and_stop() {
    let (time, draw, cell, script) = (
        Arc::new(Time::new()),
        Draw::new(),
        cell(),
        Script::default(),
    );
    let clock = time.clone();
    script.push_mount_wait(Ok(ready(READY, READY, true)));
    script.during_next_mount_wait(move |_| clock.samples([None]));
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    assert_eq!(
        mount.idle_step(false),
        IdleStep::Stopped(OwnerStop::ClockFailed)
    );
    assert_eq!(
        mount.idle_step(false),
        IdleStep::Stopped(OwnerStop::ClockFailed)
    );
    assert_eq!(script.mount_wait_timeouts(), [250]);
    assert_eq!(script.reads(), 1);
}

#[test]
fn f97f_stop_wins_over_every_wait_result() {
    for wake in [
        Ok(ready(READY, READY, false)),
        Ok(ready(
            MountEvents {
                invalid: true,
                ..READY
            },
            READY,
            false,
        )),
        Err(ErrorKind::UnexpectedEof),
        Ok(WaitMount::Interrupted),
        Ok(WaitMount::TimedOut),
        Ok(WaitMount::Unsupported),
    ] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let stop = Arc::new(Flag::default());
        let fire = stop.clone();
        script.push_mount_wait(wake);
        script.during_next_mount_wait(move |_| fire.fire());
        let mut mount = owner(&time, &draw, &cell, script.clone())
            .with_idle_service(stop)
            .unwrap();
        assert_eq!(
            mount.idle_step(false),
            IdleStep::Stopped(OwnerStop::Signal),
            "{wake:?}"
        );
        assert_eq!(script.reads(), 1);
    }
}

#[test]
fn f97f_device_error_and_hangup_are_hints_and_invalidity_fails() {
    for (device, expected) in [
        (
            MountEvents {
                error: true,
                ..QUIET
            },
            IdleStep::ReadDevice,
        ),
        (
            MountEvents {
                hangup: true,
                ..QUIET
            },
            IdleStep::ReadDevice,
        ),
        (
            MountEvents {
                invalid: true,
                ..READY
            },
            IdleStep::Failed(IdleWaitFailure::DeviceInvalid),
        ),
    ] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        script.push_mount_wait(Ok(ready(device, QUIET, false)));
        let mut mount = owner(&time, &draw, &cell, script)
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        assert_eq!(mount.idle_step(false), expected);
    }
}

#[test]
fn f97f_udp_error_without_readability_takes_one_receive() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    script.would_block();
    script.receive_error(ErrorKind::ConnectionRefused);
    script.would_block();
    script.push_mount_wait(Ok(ready(
        QUIET,
        MountEvents {
            error: true,
            ..QUIET
        },
        false,
    )));
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
    assert_eq!(script.reads(), 2);
    assert_eq!(script.unread(), 1);
    assert_eq!(mount.suspect_count(), 1);
    assert_eq!(time.sample().unwrap().awake.as_nanos(), 0);
}

#[test]
fn f94_bad_datagram_readiness_and_repeated_interruptions_pause() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    script.would_block();
    script.read(vec![0]);
    script.push_mount_wait(Ok(ready(QUIET, READY, false)));
    script.push_mount_wait(Ok(WaitMount::Interrupted));
    script.push_mount_wait(Err(ErrorKind::Interrupted));
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    for elapsed in [1_000_000, 2_000_000, 3_000_000] {
        assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
        assert_eq!(time.sample().unwrap().awake.as_nanos(), elapsed);
    }
    assert_eq!(script.unread(), 0);
    assert_eq!(script.mount_wait_timeouts(), [250, 249, 248]);
}

#[test]
fn f96b_pause_clock_failure_ends_without_another_descriptor_wait() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    script.push_mount_wait(Ok(WaitMount::Interrupted));
    time.fail_next_wait();
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    assert_eq!(
        mount.idle_step(false),
        IdleStep::Stopped(OwnerStop::ClockFailed)
    );
    assert_eq!(
        mount.idle_step(false),
        IdleStep::Stopped(OwnerStop::ClockFailed)
    );
    assert_eq!(script.mount_wait_timeouts(), [250]);
}

#[test]
fn f94_boot_schedule_uses_boot_time_across_suspend() {
    let (time, draw, cell, script) = (
        Arc::new(Time::new()),
        Draw::new(),
        cell(),
        Script::default(),
    );
    script.push_mount_wait(Ok(ready(READY, QUIET, false)));
    let clock = time.clone();
    script.during_next_mount_wait(move |_| clock.suspend(120 * MS));
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    assert_eq!(mount.idle_step(false), IdleStep::ReadDevice);
    assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
    assert_eq!(script.mount_wait_timeouts(), [250, 130]);
    assert_eq!(time.sample().unwrap().awake.as_nanos(), 0);

    time.advance(30 * MS);
    time.regress(50 * MS);
    let reads = script.reads();
    assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
    assert_eq!(script.reads(), reads + 1);
    assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
    assert_eq!(script.mount_wait_timeouts(), [250, 130, 250]);
}

#[test]
fn f96a_resume_and_late_return_service_overdue_boot_work() {
    for (elapsed, suspend, count) in [(300, true, 0), (1_200, true, 2), (1_100, false, 1)] {
        let (time, draw, cell, script) = (
            Arc::new(Time::new()),
            Draw::new(),
            cell(),
            Script::default(),
        );
        let clock = time.clone();
        script.push_mount_wait(Ok(ready(READY, QUIET, false)));
        script.during_next_mount_wait(move |_| {
            if suspend {
                clock.suspend(elapsed * MS);
            } else {
                clock.advance(elapsed * MS);
            }
        });
        let mut mount = owner(&time, &draw, &cell, script.clone())
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        assert_eq!(mount.idle_step(false), IdleStep::ReadDevice);
        assert_eq!(script.reads(), 2);
        assert_eq!(mount.suspect_count(), count);
        assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
        assert_eq!(script.mount_wait_timeouts(), [250, 250]);
    }
}

#[test]
fn f96a_suspend_on_interruption_reenters_the_turn_before_pausing() {
    let (time, draw, cell, script) = (
        Arc::new(Time::new()),
        Draw::new(),
        cell(),
        Script::default(),
    );
    let clock = time.clone();
    script.push_mount_wait(Ok(WaitMount::Interrupted));
    script.during_next_mount_wait(move |_| clock.suspend(Duration::from_secs(2)));
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
    assert_eq!(time.last_wait_kind(), None);
    assert_eq!(mount.suspect_count(), 2);
    assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
    assert_eq!(script.mount_wait_timeouts(), [250, 250]);
}

#[test]
fn f96a_each_clock_fault_stops_at_startup_and_before_the_descriptor_wait() {
    use ironafs_time::ClockKind;

    for kind in [ClockKind::Boot, ClockKind::Awake, ClockKind::Wall] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        script.enable_mount_wait();
        time.set_failing(kind, true);
        assert!(matches!(
            owner(&time, &draw, &cell, script.clone()).with_idle_service(Arc::new(Flag::default())),
            Err(ironafs_rx::NotSentCause::ClockFailed)
        ));
        time.set_failing(kind, false);
        let mut mount = owner(&time, &draw, &cell, script.clone())
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        time.set_failing(kind, true);
        assert_eq!(
            mount.idle_step(false),
            IdleStep::Stopped(OwnerStop::ClockFailed)
        );
        assert_eq!(script.mount_wait_timeouts(), [] as [i64; 0]);
        assert_eq!(script.reads(), 0);
    }

    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    script.enable_mount_wait();
    let mut at_limit = time.sample().unwrap();
    at_limit.boot = ironafs_time::BootInstant::from_nanos(u64::MAX);
    time.scripted((0..3).map(|_| super::script::Sample::Exact(at_limit)));
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    assert_eq!(
        mount.idle_step(false),
        IdleStep::Stopped(OwnerStop::ClockFailed)
    );
    assert_eq!(script.mount_wait_timeouts(), [] as [i64; 0]);
    assert_eq!(script.reads(), 0);
}

#[test]
fn f96a_each_clock_fault_during_descriptor_wait_or_pause_is_terminal() {
    use ironafs_time::ClockKind;

    for kind in [ClockKind::Boot, ClockKind::Awake, ClockKind::Wall] {
        for pause in [false, true] {
            let (time, draw, cell, script) = (
                Arc::new(Time::new()),
                Draw::new(),
                cell(),
                Script::default(),
            );
            let clock = time.clone();
            if pause {
                script.push_mount_wait(Ok(WaitMount::Interrupted));
                time.during_next_clock_wait(move || clock.set_failing(kind, true));
            } else {
                script.push_mount_wait(Ok(ready(READY, READY, false)));
                script.during_next_mount_wait(move |_| clock.set_failing(kind, true));
            }
            let stop = Arc::new(Flag::default());
            let mut mount = owner(&time, &draw, &cell, script.clone())
                .with_idle_service(stop.clone())
                .unwrap();
            assert_eq!(
                mount.idle_step(false),
                IdleStep::Stopped(OwnerStop::ClockFailed)
            );
            stop.fire();
            time.set_failing(kind, false);
            assert_eq!(
                mount.idle_step(false),
                IdleStep::Stopped(OwnerStop::ClockFailed)
            );
            assert_eq!(script.mount_wait_timeouts(), [250]);
            assert_eq!(script.reads(), 1);
        }
    }
}

#[test]
fn f96b_pause_ends_on_the_boot_mark_under_one_millisecond() {
    use std::net::SocketAddrV4;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use ironafs_client::{SendCutoff, SendLimit};
    use ironafs_time::{BootInstant, ClockKind};

    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    script.enable_mount_wait();
    let endpoint = SocketAddrV4::new(super::script::FILE, 7000);
    let limit = SendLimit::new(
        endpoint,
        endpoint,
        BootInstant::from_nanos(750_000),
        BootInstant::from_nanos(1_000_000_000),
        time.sample().unwrap(),
        &PanicCutoff,
    )
    .unwrap();
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_send_limit(limit)
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let end = catch_unwind(AssertUnwindSafe(|| mount.idle_step(false))).unwrap_err();
    assert_eq!(end.downcast_ref::<SendCutoff>(), Some(&SendCutoff::Mark));
    assert_eq!(time.last_wait_kind(), Some(ClockKind::Boot));
    assert_eq!(time.sample().unwrap().awake.as_nanos(), 750_000);
    assert_eq!(script.mount_wait_timeouts(), [] as [i64; 0]);
}

#[test]
fn f97f_stop_before_step_in_pause_at_udp_receive_and_from_the_byte() {
    #[derive(Clone, Copy, Debug)]
    enum State {
        Entry,
        Pause,
        Receive,
        Byte,
    }

    for state in [State::Entry, State::Pause, State::Receive, State::Byte] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let stop = Arc::new(Flag::default());
        let fire = stop.clone();
        match state {
            State::Entry => fire.fire(),
            State::Pause => {
                script.push_mount_wait(Ok(WaitMount::Interrupted));
                time.during_next_clock_wait(move || fire.fire());
            }
            State::Receive => {
                script.push_mount_wait(Ok(ready(READY, READY, false)));
                script.before_read(2, move || fire.fire());
            }
            State::Byte => script.push_mount_wait(Ok(ready(READY, READY, true))),
        }
        let mut mount = owner(&time, &draw, &cell, script.clone())
            .with_idle_service(stop)
            .unwrap();
        assert_eq!(
            mount.idle_step(false),
            IdleStep::Stopped(OwnerStop::Signal),
            "{state:?}"
        );
        assert_eq!(
            script.reads(),
            match state {
                State::Entry => 0,
                State::Receive => 2,
                State::Pause | State::Byte => 1,
            }
        );
        assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
    }
}

#[test]
fn f97f_wait_failure_is_named_and_never_retried() {
    for (wake, failure) in [
        (
            Err(ErrorKind::UnexpectedEof),
            IdleWaitFailure::Io(ErrorKind::UnexpectedEof),
        ),
        (Err(ErrorKind::Other), IdleWaitFailure::Io(ErrorKind::Other)),
        (
            Ok(ready(
                READY,
                MountEvents {
                    hangup: true,
                    ..READY
                },
                false,
            )),
            IdleWaitFailure::UdpClosed,
        ),
        (
            Ok(ready(
                READY,
                MountEvents {
                    invalid: true,
                    ..READY
                },
                false,
            )),
            IdleWaitFailure::UdpClosed,
        ),
    ] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        script.push_mount_wait(wake);
        let mut mount = owner(&time, &draw, &cell, script.clone())
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        assert_eq!(mount.idle_step(false), IdleStep::Failed(failure));
        assert_eq!(
            mount.idle_step(false),
            IdleStep::Stopped(OwnerStop::WaitFailure)
        );
        assert_eq!(script.mount_wait_timeouts(), [250]);
        assert_eq!(script.reads(), 1);
    }
}

#[test]
fn f93_withdrawn_device_hint_paces_before_polling_again() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    script.push_mount_wait(Ok(ready(READY, QUIET, false)));
    script.push_mount_wait(Ok(ready(READY, QUIET, false)));
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    assert_eq!(mount.idle_step(false), IdleStep::ReadDevice);
    assert_eq!(mount.idle_step(true), IdleStep::TurnAgain);
    assert_eq!(script.mount_wait_timeouts(), [250]);
    assert_eq!(time.sample().unwrap().awake.as_nanos(), 1_000_000);
    assert_eq!(mount.idle_step(false), IdleStep::ReadDevice);
}

#[test]
fn f94_owner_turn_precedes_device_check_and_udp_only_serves_callbacks() {
    use super::script::{answer, callback, open, ticket};
    use ironafs_client::Server;

    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut mount, Server::File);
    mount.turn();
    ticket(&mut mount, &script, fs, 1, time.deadline(), None);

    script.read(callback(1));
    script.push_mount_wait(Ok(ready(READY, QUIET, false)));
    let wire = script.clone();
    script.during_next_mount_wait(move |_| assert_eq!(wire.writes().last(), Some(&answer(1))));
    assert_eq!(mount.idle_step(false), IdleStep::ReadDevice);

    script.push_mount_wait(Ok(ready(QUIET, READY, false)));
    let wire = script.clone();
    script.during_next_mount_wait(move |_| wire.read(callback(2)));
    assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
    assert_eq!(script.writes().last(), Some(&answer(2)));
    assert_eq!(time.last_wait_kind(), None);

    script.push_mount_wait(Ok(ready(READY, READY, false)));
    let wire = script.clone();
    script.during_next_mount_wait(move |_| wire.read(callback(3)));
    assert_eq!(mount.idle_step(false), IdleStep::ReadDevice);
    assert_eq!(script.writes().last(), Some(&answer(3)));
}

#[test]
fn f96b_pause_doubt_rise_alone_is_terminal_even_with_a_good_return_sample() {
    use ironafs_time::ClockKind;

    let (time, draw, cell, script) = (
        Arc::new(Time::new()),
        Draw::new(),
        cell(),
        Script::default(),
    );
    let clock = time.clone();
    script.push_mount_wait(Ok(WaitMount::Interrupted));
    time.during_next_clock_wait(move || {
        clock.set_failing(ClockKind::Awake, true);
        assert!(clock.sample().is_err());
        clock.set_failing(ClockKind::Awake, false);
    });
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    assert_eq!(
        mount.idle_step(false),
        IdleStep::Stopped(OwnerStop::ClockFailed)
    );
    assert!(time.sample().is_ok());
    assert_eq!(
        mount.idle_step(false),
        IdleStep::Stopped(OwnerStop::ClockFailed)
    );
    assert_eq!(script.mount_wait_timeouts(), [250]);
}

#[test]
fn f94_pre_wait_callback_progress_cannot_spare_post_wait_pause() {
    use super::script::{answer, callback, open, ticket};
    use ironafs_client::Server;

    let elapsed = [WaitMount::Interrupted, ready(QUIET, READY, false)].map(|wake| {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut mount = owner(&time, &draw, &cell, script.clone())
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        let fs = open(&mut mount, Server::File);
        mount.turn();
        ticket(&mut mount, &script, fs, 1, time.deadline(), None);
        script.read(callback(1));
        script.push_mount_wait(Ok(wake));
        let wire = script.clone();
        script.during_next_mount_wait(move |_| {
            assert_eq!(wire.writes().last(), Some(&answer(1)));
            if matches!(wake, WaitMount::Ready { .. }) {
                wire.read(vec![0]);
            }
        });

        assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
        assert_eq!(script.unread(), 0);
        time.sample().unwrap().awake.as_nanos()
    });
    assert_eq!(elapsed, [1_000_000, 1_000_000]);
}

#[test]
fn f97f_udp_error_gets_one_receive_when_a_timer_matures_before_it() {
    use super::script::{answer, callback, open, ticket};
    use ironafs_client::Server;

    let received = [false, true].map(|would_block| {
        let (time, draw, cell, script) = (
            Arc::new(Time::new()),
            Draw::new(),
            cell(),
            Script::default(),
        );
        let mut mount = owner(&time, &draw, &cell, script.clone())
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        let fs = open(&mut mount, Server::File);
        mount.turn();
        ticket(&mut mount, &script, fs, 1, time.deadline(), None);
        script.read(callback(1));
        mount.turn();
        assert_eq!(script.writes().last(), Some(&answer(1)));
        time.advance(Duration::from_millis(59_900));
        let wire = script.clone();
        let clock = time.clone();
        let device = if would_block { QUIET } else { READY };
        script.push_mount_wait(Ok(ready(
            device,
            MountEvents {
                error: true,
                ..QUIET
            },
            false,
        )));
        script.during_next_mount_wait(move |_| {
            // The return and batch samples precede the reply timer's expiry.
            clock.samples([Some(Duration::ZERO), Some(Duration::ZERO), Some(100 * MS)]);
            if would_block {
                wire.would_block();
            } else {
                wire.receive_error(ErrorKind::ConnectionRefused);
            }
        });
        let before = script.reads();

        (
            mount.idle_step(false),
            script.reads() - before,
            script.unread(),
            time.sample().unwrap().awake.as_nanos(),
        )
    });
    assert_eq!(
        received,
        [
            (IdleStep::ReadDevice, 2, 0, 60_000_000_000),
            (IdleStep::TurnAgain, 2, 0, 60_001_000_000),
        ]
    );
}

#[test]
fn f97f_udp_error_can_receive_a_callback_and_answer_before_the_device_hint() {
    use super::script::{answer, callback, open, ticket};
    use ironafs_client::Server;

    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut mount, Server::File);
    mount.turn();
    ticket(&mut mount, &script, fs, 1, time.deadline(), None);
    script.push_mount_wait(Ok(ready(
        READY,
        MountEvents {
            error: true,
            ..QUIET
        },
        false,
    )));
    let wire = script.clone();
    script.during_next_mount_wait(move |_| wire.read(callback(1)));
    let before = script.reads();

    assert_eq!(mount.idle_step(false), IdleStep::ReadDevice);
    assert_eq!(script.reads() - before, 2);
    assert_eq!(script.writes().last(), Some(&answer(1)));
}

#[test]
fn f97f_udp_error_retry_bound_withholds_a_ready_device() {
    use super::script::Sample;

    let (time, draw, cell, script) = (
        Arc::new(Time::new()),
        Draw::new(),
        cell(),
        Script::default(),
    );
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    script.push_mount_wait(Ok(ready(
        READY,
        MountEvents {
            error: true,
            ..QUIET
        },
        false,
    )));
    let clock = time.clone();
    script.during_next_mount_wait(move |_| {
        let mut first = clock.sample().unwrap();
        first.doubt.awake += 1;
        let mut second = first;
        second.doubt.awake += 1;
        clock.scripted([
            Sample::Advance(Duration::ZERO),
            Sample::Advance(Duration::ZERO),
            Sample::Exact(first),
            Sample::Exact(first),
            Sample::Exact(second),
        ]);
    });

    assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
    assert_eq!(script.reads(), 1);
}

#[test]
fn f96b_pause_clock_fault_outranks_the_lab_mark() {
    use std::net::SocketAddrV4;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use ironafs_client::{SendCutoff, SendLimit};
    use ironafs_time::BootInstant;

    for inside_wait in [false, true] {
        let (time, draw, cell, script) = (
            Arc::new(Time::new()),
            Draw::new(),
            cell(),
            Script::default(),
        );
        let endpoint = SocketAddrV4::new(super::script::FILE, 7000);
        let limit = SendLimit::new(
            endpoint,
            endpoint,
            BootInstant::from_nanos(250_000_000),
            BootInstant::from_nanos(1_000_000_000),
            time.sample().unwrap(),
            &PanicCutoff,
        )
        .unwrap();
        let mut mount = owner(&time, &draw, &cell, script.clone())
            .with_send_limit(limit)
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        script.push_mount_wait(Ok(WaitMount::Interrupted));
        let clock = time.clone();
        if inside_wait {
            time.fail_next_wait();
            time.during_next_clock_wait(move || clock.advance(250 * MS));
        } else {
            script.during_next_mount_wait(move |_| clock.samples([Some(Duration::ZERO), None]));
        }

        let end = catch_unwind(AssertUnwindSafe(|| mount.idle_step(false))).unwrap_err();
        assert_eq!(
            end.downcast_ref::<SendCutoff>(),
            Some(&SendCutoff::Clock),
            "{inside_wait}"
        );
        assert_eq!(time.last_wait_kind().is_some(), inside_wait);
    }
}

#[test]
fn f97f_idle_misuse_is_distinct_from_wait_failure() {
    use super::script::{call, open};
    use ironafs_client::Server;

    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut sponsored = owner(&time, &draw, &cell, script.clone());
    let sponsored_step = sponsored.idle_step(false);
    let stop = Arc::new(Flag::default());
    let mut mount = sponsored.with_idle_service(stop).unwrap();
    let fs = open(&mut mount, Server::File);
    mount.begin(call(fs, time.deadline(), None)).unwrap();
    let active_step = mount.idle_step(false);
    assert_eq!(mount.stopped(), None);
    assert_eq!(script.reads(), 0);
    assert_eq!(script.mount_wait_timeouts(), [] as [i64; 0]);
    assert_eq!(sponsored_step, IdleStep::WrongState);
    assert_eq!(active_step, IdleStep::WrongState);
}

#[test]
fn f97f_latched_terminal_stop_outranks_an_active_call() {
    use super::script::{call, open};
    use ironafs_client::Server;

    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut mount, Server::File);
    mount.begin(call(fs, time.deadline(), None)).unwrap();
    mount.request_stop(OwnerStop::Rebind);

    assert_eq!(mount.idle_step(false), IdleStep::Stopped(OwnerStop::Rebind));
    assert_eq!(script.reads(), 0);
    assert_eq!(script.mount_wait_timeouts(), [] as [i64; 0]);
}

#[test]
fn f94_interruption_after_short_suspend_skips_the_pause_when_receive_is_due() {
    let (time, draw, cell, script) = (
        Arc::new(Time::new()),
        Draw::new(),
        cell(),
        Script::default(),
    );
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    script.push_mount_wait(Ok(WaitMount::Interrupted));
    let clock = time.clone();
    script.during_next_mount_wait(move |_| {
        clock.suspend(300 * MS);
        // A successful return sample belongs to the wait. Leave a fault
        // armed to prove the due wake takes no pause sample of its own.
        clock.samples([Some(Duration::ZERO), None]);
    });

    assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
    assert!(time.sample().is_err(), "the fault is still armed");
    assert_eq!(mount.suspect_count(), 0);
    assert_eq!(time.last_wait_kind(), None);
    assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
    assert_eq!(script.mount_wait_timeouts(), [250, 250]);
}

#[test]
fn f94_interruption_skips_the_pause_when_only_the_reply_timer_is_due() {
    use super::script::{answer, callback, open, ticket};
    use ironafs_client::Server;

    let (time, draw, cell, script) = (
        Arc::new(Time::new()),
        Draw::new(),
        cell(),
        Script::default(),
    );
    let mut mount = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut mount, Server::File);
    mount.turn();
    ticket(&mut mount, &script, fs, 1, time.deadline(), None);
    script.read(callback(1));
    mount.turn();
    assert_eq!(script.writes().last(), Some(&answer(1)));
    time.advance(Duration::from_millis(59_900));
    script.push_mount_wait(Ok(WaitMount::Interrupted));
    let clock = time.clone();
    script.during_next_mount_wait(move |ms| {
        assert_eq!(ms, 100);
        clock.suspend(100 * MS);
        clock.samples([Some(Duration::ZERO), None]);
    });

    assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
    assert!(time.sample().is_err(), "the fault is still armed");
    assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
    assert_eq!(script.mount_wait_timeouts(), [100, 150]);
}

#[test]
fn boot_doubt_at_wait_return_recovers_before_a_late_next_turn() {
    use super::script::{answer, callback, open, ticket};
    use ironafs_client::Server;

    for late in [Duration::ZERO, 100 * MS] {
        let (time, draw, cell, script) = (
            Arc::new(Time::new()),
            Draw::new(),
            cell(),
            Script::default(),
        );
        let mut mount = owner(&time, &draw, &cell, script.clone())
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        let fs = open(&mut mount, Server::File);
        mount.turn();
        ticket(&mut mount, &script, fs, 1, time.deadline(), None);
        script.push_mount_wait(Ok(WaitMount::TimedOut));
        let clock = time.clone();
        script.during_next_mount_wait(move |_| {
            clock.advance(2 * MS);
            clock.regress(MS);
        });

        assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
        assert_eq!(mount.suspect_count(), 1);
        time.advance(1000 * MS + late);
        script.read(callback(1));
        mount.turn();
        assert_eq!(script.writes().last(), Some(&answer(1)), "{late:?}");
    }
}
