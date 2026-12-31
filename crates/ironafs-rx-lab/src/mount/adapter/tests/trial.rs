// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The adapter's fresh and kept-route modes use the same driver fixtures.

use ironafs_budget::PROCESS_BYTES;
use ironafs_client::{Cutoff, SendCutoff, SendLimit};
use std::net::{SocketAddr, SocketAddrV4};

use super::*;
use crate::model::SECOND_VOLUME;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Trial {
    Fresh,
    One,
    Two,
}

pub(super) const TRIALS: [Trial; 3] = [Trial::Fresh, Trial::One, Trial::Two];

impl Trial {
    pub(super) fn start<'a, 'owner, D: Datagram>(
        self,
        owner: &'a mut Owner<'owner, D>,
        config: MountConfig<'a>,
        random: &'a dyn Rng,
    ) -> Runner<'a, 'owner, D> {
        let routes = match self {
            Self::Fresh => MountRoutes::Fresh(None),
            Self::One => MountRoutes::Kept(&[VOLUME]),
            Self::Two => MountRoutes::Kept(&[VOLUME, SECOND_VOLUME]),
        };
        start_with_cancel(owner, config, routes, random, Arc::new(Never)).unwrap()
    }

    pub(super) fn models(self, address: Ipv4Addr) -> Models {
        if self == Self::Two {
            Models::with_two_volumes(address).unwrap()
        } else {
            Models::with_file_address(address).unwrap()
        }
    }
}

pub(super) struct UnexpectedCutoff;

impl Cutoff for UnexpectedCutoff {
    fn stop(&self, reason: SendCutoff) -> ! {
        panic!("unexpected cutoff: {reason:?}");
    }
}

pub(super) fn limit(clock: &dyn Clock, [location, file]: [SocketAddrV4; 2]) -> SendLimit<'static> {
    let now = clock.sample().unwrap();
    SendLimit::new(
        location,
        file,
        now.boot.checked_add(Duration::from_secs(50)).unwrap(),
        now.boot.checked_add(Duration::from_secs(80)).unwrap(),
        now,
        &UnexpectedCutoff,
    )
    .unwrap()
}

pub(super) fn with_trial_model<T>(
    trial: Trial,
    mut link: IdleLink<'_>,
    stop: Arc<Flag>,
    observe: Option<&dyn Fn(Submission)>,
    run: impl FnOnce(Runner<'_, '_, IdleLink<'_>>, DirectStorage<'_>) -> T,
) -> T {
    let [Peer(SocketAddr::V4(location)), Peer(SocketAddr::V4(file))] = ENDPOINTS else {
        panic!("the scripted peers require IPv4");
    };
    let account = Account::new(PROCESS_BYTES);
    let clock = link.clock;
    let random = SeededRng::new(9);
    let cell = CellName::new(b"model.invalid").unwrap();
    link.models = Some(ModelLink::new(trial.models(FILE)));
    let result = with_owner(link, &cell, clock, &random, |owner| {
        let owner = owner
            .with_allowed_endpoints(&ENDPOINTS)
            .with_send_limit(limit(clock, [location, file]))
            .with_idle_service(stop)
            .unwrap();
        let (mut owner, storage) = prepare(owner, &account).unwrap();
        let fixed = account.reserved();
        let mut runner = trial.start(&mut owner, model_config(UID), &random);
        runner.observe.0 = observe;
        assert_eq!(
            account.reserved(),
            fixed,
            "{trial:?} startup keeps zero pairs"
        );
        Ok(run(runner, storage))
    })
    .unwrap();
    assert_eq!(account.reserved(), 0);
    result
}

// Each mode first qualifies the binding. Two-name runs also qualify and use
// the target before returning to the binding for the dependent request.
pub(super) fn warm_requests(trial: Trial) -> Vec<Vec<u8>> {
    if trial == Trial::Two {
        vec![
            frame(1, 20, 1, b"left\0"),
            frame(1, 21, 2, b"enter\0"),
            frame(1, 22, 3, b"one\0"),
        ]
    } else {
        vec![frame(1, 20, 1, b"one\0")]
    }
}

#[test]
fn trial_finishes_a_claimed_device_write_before_honouring_stop() {
    for trial in TRIALS {
        let clock = SeededClock::from_seed(4);
        let closed = AtomicUsize::new(0);
        let stop = Arc::new(Flag::default());
        let mut frames = warm_requests(trial);
        let claims_before = frames.len();
        frames.extend([frame(3, 2, 1, &[0; 16]), frame(3, 3, 1, &[0; 16])]);
        let link = IdleLink {
            waits: VecDeque::from([(Duration::ZERO, device_hint(DEVICE_HINT)); 8]),
            ..IdleLink::new(&clock, &closed)
        };
        let device = Script::new(frames);
        let claims = AtomicUsize::new(0);
        let on_claim = |event| {
            if matches!(event, Submission::Claim)
                && claims.fetch_add(1, Ordering::Relaxed) == claims_before
            {
                stop.fire();
            }
        };
        with_trial_model(
            trial,
            link,
            stop.clone(),
            Some(&on_claim),
            |runner, storage| {
                let ended = run_idle_prepared(&device, runner, IdleLink::close, storage).unwrap();
                assert_eq!(ended.stopped.cause, StopCause::Signal);
                assert!(ended.writes_accepted);
            },
        );
        assert_eq!(closed.load(Ordering::Relaxed), 1);
        assert_eq!(lock(&device.frames).len(), 1);
        let writes = lock(&device.writes);
        assert_eq!(writes.len(), claims_before + 2);
        assert_attrs(&writes, 2, false, 1, 2048, 0o040_755);
    }
}

#[test]
fn trial_does_not_retry_a_short_final_device_reply() {
    for trial in TRIALS {
        let clock = SeededClock::from_seed(4);
        let closed = AtomicUsize::new(0);
        let mut frames = warm_requests(trial);
        let before = frames.len();
        frames.push(frame(38, 2, 0, &[]));
        let mut device = Script::new(frames);
        device.short = Some(2);
        let link = IdleLink {
            waits: VecDeque::from([(Duration::ZERO, device_hint(DEVICE_HINT)); 8]),
            ..IdleLink::new(&clock, &closed)
        };
        with_trial_model(
            trial,
            link,
            Arc::new(Flag::default()),
            None,
            |runner, storage| {
                let ended = run_idle_prepared(&device, runner, IdleLink::close, storage).unwrap();
                assert_eq!(ended.stopped.cause, StopCause::Destroy);
                assert!(ended.stopped.closing_clean);
                assert!(!ended.writes_accepted);
                assert!(crate::mount::idle_exit(ended).is_err());
            },
        );
        let writes = lock(&device.writes);
        assert_eq!(writes.len(), before + 2);
        assert_reply(&writes, 2, 0, &[]);
        assert_eq!(closed.load(Ordering::Relaxed), 1);
    }
}

#[test]
fn trial_device_hints_require_one_receive_and_signal_wins() {
    for trial in TRIALS {
        for (error, cause) in [
            (None, StopCause::DeviceEnd),
            (Some(19), StopCause::DeviceEnd),
            (Some(13), StopCause::ReceiveError),
        ] {
            for stopped in [false, true] {
                let clock = SeededClock::from_seed(4);
                let closed = AtomicUsize::new(0);
                let stop = Arc::new(Flag::default());
                let mut frames = warm_requests(trial);
                let mut waits = VecDeque::from(vec![
                    (Duration::ZERO, device_hint(DEVICE_HINT));
                    1 + frames.len()
                ]);
                waits.push_back((
                    Duration::ZERO,
                    device_hint(MountEvents {
                        error: error.is_some(),
                        hangup: error.is_none(),
                        ..MountEvents::default()
                    }),
                ));
                frames.push(frame(3, 2, 1, &[0; 16]));
                frames.push(frame(3, 3, 1, &[0; 16]));
                let mut device = Script::new(frames);
                device.receive_end = Some((2, error));
                let latch = stop.clone();
                device.on_receive = Some((
                    2,
                    Box::new(move || {
                        if stopped {
                            latch.fire();
                        }
                    }),
                ));
                let link = IdleLink {
                    waits,
                    ..IdleLink::new(&clock, &closed)
                };
                with_trial_model(trial, link, stop, None, |runner, storage| {
                    let ended =
                        run_idle_prepared(&device, runner, IdleLink::close, storage).unwrap();
                    assert_eq!(
                        ended.stopped.cause,
                        if stopped { StopCause::Signal } else { cause }
                    );
                    assert_eq!(
                        crate::mount::idle_exit(ended).is_ok(),
                        !stopped && cause == StopCause::DeviceEnd
                    );
                });
                assert_eq!(lock(&device.frames).len(), 1);
                assert_eq!(closed.load(Ordering::Relaxed), 1);
            }
        }
    }
}

#[test]
fn trial_finishes_received_release_and_forget_during_stop() {
    for trial in TRIALS {
        for opcode in [2, 18] {
            let clock = SeededClock::from_seed(4);
            let closed = AtomicUsize::new(0);
            let stop = Arc::new(Flag::default());
            let mut frames = warm_requests(trial);
            let node = if trial == Trial::Two { 4 } else { 2 };
            frames.push(frame(14, 3, node, &[0; 8]));
            let body = if opcode == 2 {
                1_u64.to_le_bytes().to_vec()
            } else {
                release_body(1).to_vec()
            };
            frames.push(frame(opcode, 4, node, &body));
            frames.push(frame(3, 5, 1, &[0; 16]));
            let mut device = Script::new(frames);
            let latch = stop.clone();
            device.on_receive = Some((4, Box::new(move || latch.fire())));
            let link = IdleLink {
                waits: VecDeque::from([(Duration::ZERO, device_hint(DEVICE_HINT)); 8]),
                ..IdleLink::new(&clock, &closed)
            };
            let forgot = AtomicUsize::new(0);
            let observe = |event| {
                if matches!(event, Submission::Forgot(id, 1) if id == NodeId(node)) {
                    forgot.fetch_add(1, Ordering::Relaxed);
                }
            };
            with_trial_model(trial, link, stop, Some(&observe), |runner, storage| {
                let ended = run_idle_prepared(&device, runner, IdleLink::close, storage).unwrap();
                assert_eq!(ended.stopped.cause, StopCause::Signal);
                assert!(ended.stopped.closing_clean && ended.writes_accepted);
            });
            let writes = lock(&device.writes);
            assert_reply(&writes, 3, 0, &expected_open(1, 1));
            if opcode == 18 {
                assert_reply(&writes, 4, 0, &[]);
            } else {
                assert!(!writes.iter().any(|reply| word64(reply, 8) == 4));
            }
            assert_eq!(forgot.load(Ordering::Relaxed), usize::from(opcode == 2));
            assert_eq!(lock(&device.frames).len(), 1);
            assert_eq!(closed.load(Ordering::Relaxed), 1);
        }
    }
}

pub(in crate::mount) fn hold_idle_closing(mode: &str) {
    let trial = match mode {
        "fresh" => Trial::Fresh,
        "one" => Trial::One,
        "two" => Trial::Two,
        _ => panic!("unknown route trial {mode}"),
    };
    let clock = SeededClock::from_seed(4);
    let closed = AtomicUsize::new(0);
    let frames = warm_requests(trial);
    let waits = VecDeque::from(vec![
        (Duration::ZERO, device_hint(DEVICE_HINT));
        frames.len() + 1
    ]);
    let last_wait = || {
        // The real helper must rest through an empty idle wait longer than
        // its armed interval. After the stop, Closing never returns.
        std::thread::sleep(Duration::from_millis(500));
        Ok(WaitMount::Ready {
            device: MountEvents::default(),
            udp: MountEvents::default(),
            stop_byte: true,
        })
    };
    let link = IdleLink {
        waits,
        final_wait: Some(&last_wait),
        ..IdleLink::new(&clock, &closed)
    };
    let account = Account::new(PROCESS_BYTES);
    let watchdog = crate::mount::WatchdogStorage::new(&account).unwrap();
    // Start the core before arming the short watchdog interval.
    with_trial_model(
        trial,
        link,
        Arc::new(Flag::default()),
        None,
        |runner, storage| {
            crate::mount::serve_idle(
                Script::new(frames),
                Duration::from_millis(250),
                &watchdog,
                |device| {
                    Ok(run_idle_prepared(
                        device,
                        runner,
                        |link| {
                            assert!(
                                link.waits.is_empty() && link.final_wait.is_none(),
                                "stop must be consumed while idle"
                            );
                            crate::mount::tests::closing_witness();
                            loop {
                                std::thread::park();
                            }
                        },
                        storage,
                    )?)
                },
            )
        },
    );
}

#[test]
fn trial_routes_cold_and_repeat_requests_by_name() {
    for (trial, pairs) in [(Trial::Fresh, 4), (Trial::One, 2), (Trial::Two, 4)] {
        let clock = SeededClock::from_seed(4);
        let closed = AtomicUsize::new(0);
        let calls = Mutex::new(Vec::new());
        let mut frames = warm_requests(trial);
        frames.extend([frame(3, 2, 1, &[0; 16]), frame(3, 3, 1, &[0; 16])]);
        let link = IdleLink {
            waits: VecDeque::from([(Duration::ZERO, device_hint(DEVICE_HINT)); 8]),
            route_calls: Some(&calls),
            ..IdleLink::new(&clock, &closed)
        };
        let device = Script::new(frames);
        with_trial_model(
            trial,
            link,
            Arc::new(Flag::default()),
            None,
            |runner, storage| {
                let ended = run_idle_prepared(&device, runner, IdleLink::close, storage).unwrap();
                assert!(crate::mount::idle_exit(ended).is_ok());
            },
        );
        assert_eq!(*lock(&calls), [527, 533].repeat(pairs), "{trial:?}");
        let writes = lock(&device.writes);
        assert_attrs(&writes, 2, false, 1, 2048, 0o040_755);
        assert_attrs(&writes, 3, false, 1, 2048, 0o040_755);
    }
}
