// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The adapter's fixed modes use the same driver fixtures.

use ironafs_budget::PROCESS_BYTES;
use ironafs_client::{Cutoff, SendCutoff, SendLimit};
use std::net::{SocketAddr, SocketAddrV4};

use super::*;
use crate::{
    model::SECOND_VOLUME,
    mount::mode::{Combined, Routes},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Trial {
    Fresh,
    One,
    Two,
    Combined,
}

pub(super) const TRIALS: [Trial; 3] = [Trial::Fresh, Trial::One, Trial::Two];
const WITH_COMBINED: [Trial; 4] = [Trial::Combined, Trial::Fresh, Trial::One, Trial::Two];

impl Trial {
    pub(super) fn start<'a, 'owner, D: Datagram>(
        self,
        owner: &'a mut Owner<'owner, D>,
        config: MountConfig<'a>,
        random: &'a dyn Rng,
    ) -> Runner<'a, 'owner, D> {
        let cancel = Arc::new(Never);
        let names = (None, &[VOLUME][..]);
        match self {
            Self::Fresh => {
                start_with_cancel::<Ordinary, D>(owner, config, (None, &[]), random, cancel)
            }
            Self::One => start_with_cancel::<Routes, D>(owner, config, names, random, cancel),
            Self::Two => start_with_cancel::<Routes, D>(
                owner,
                config,
                (None, &[VOLUME, SECOND_VOLUME]),
                random,
                cancel,
            ),
            Self::Combined => {
                start_with_cancel::<Combined, D>(owner, config, names, random, cancel)
            }
        }
        .unwrap()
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
    let clock = link.clock;
    link.models = Some(ModelLink::new(trial.models(FILE)));
    with_trial_link(trial, link, clock, stop, observe, |runner, storage, _| {
        run(runner, storage)
    })
    .0
}

fn with_trial_link<D: Datagram, T>(
    trial: Trial,
    link: D,
    clock: &dyn Clock,
    stop: Arc<Flag>,
    observe: Option<&dyn Fn(Submission)>,
    run: impl FnOnce(Runner<'_, '_, D>, DirectStorage<'_>, &Account) -> T,
) -> (T, u64) {
    with_prepared_trial(link, clock, stop, |mut owner, storage, account, random| {
        let fixed = account.reserved();
        let mut runner = trial.start(&mut owner, model_config(UID), random);
        runner.observe.0 = observe;
        let kept = account.reserved() - fixed - 2 * RX_LIVE_SLOT;
        if trial == Trial::Combined {
            assert!((230_400..=254_976).contains(&kept));
        } else {
            assert_eq!(kept, 0, "{trial:?} startup keeps zero pairs");
        }
        let result = run(runner, storage, account);
        (result, owner.outgoing_counts().request_retransmits)
    })
}

fn with_prepared_trial<D: Datagram, T>(
    link: D,
    clock: &dyn Clock,
    stop: Arc<Flag>,
    run: impl FnOnce(Owner<'_, D>, DirectStorage<'_>, &Account, &SeededRng) -> T,
) -> T {
    let [Peer(SocketAddr::V4(location)), Peer(SocketAddr::V4(file))] = ENDPOINTS else {
        panic!("the scripted peers require IPv4");
    };
    let account = Account::new(PROCESS_BYTES);
    let random = SeededRng::new(9);
    let cell = CellName::new(b"model.invalid").unwrap();
    let result = with_owner(link, &cell, clock, &random, |owner| {
        let owner = owner
            .with_allowed_endpoints(&ENDPOINTS)
            .with_send_limit(limit(clock, [location, file]))
            .with_idle_service(stop)
            .unwrap();
        let (owner, storage) = prepare(owner, &account).unwrap();
        Ok(run(owner, storage, &account, &random))
    })
    .unwrap();
    assert_eq!(account.reserved(), 0);
    assert_eq!(account.faults(), 0);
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
    let cases = [(Trial::Combined, true)]
        .into_iter()
        .chain(WITH_COMBINED.map(|trial| (trial, false)));
    for (trial, during_write) in cases {
        let clock = SeededClock::from_seed(4);
        let closed = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(Flag::default());
        let mut frames = warm_requests(trial);
        let claims_before = frames.len();
        frames.extend([frame(3, 2, 1, &[0; 16]), frame(3, 3, 1, &[0; 16])]);
        let link = IdleLink {
            waits: VecDeque::from([(Duration::ZERO, device_hint(DEVICE_HINT)); 8]),
            ..IdleLink::new(&clock, &closed)
        };
        let mut device = Script::new(frames);
        let claims = AtomicUsize::new(0);
        let accepted = AtomicUsize::new(0);
        if during_write {
            let stop = stop.clone();
            let closed = closed.clone();
            device.on_write = Some((
                2,
                Box::new(move || {
                    stop.fire();
                    assert_eq!(closed.load(Ordering::Relaxed), 0);
                }),
            ));
        }
        let on_claim = |event| match event {
            Submission::Claim if !during_write => {
                if claims.fetch_add(1, Ordering::Relaxed) == claims_before {
                    stop.fire();
                }
            }
            Submission::Settled(Settled::Accepted { .. }) => {
                accepted.fetch_add(1, Ordering::Relaxed);
            }
            _ => {}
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
        assert_eq!(accepted.load(Ordering::Relaxed), claims_before + 1);
        assert_eq!(closed.load(Ordering::Relaxed), 1);
        assert_eq!(lock(&device.frames).len(), 1);
        let writes = lock(&device.writes);
        assert_eq!(writes.len(), claims_before + 2);
        assert_attrs(&writes, 2, false, 1, 2048, 0o040_755);
    }
}

#[test]
fn trial_does_not_retry_a_short_final_device_reply() {
    for trial in WITH_COMBINED {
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
                assert!(crate::mount::direct_exit(ended).is_err());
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
    for trial in WITH_COMBINED {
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
                        crate::mount::direct_exit(ended).is_ok(),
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
    for trial in WITH_COMBINED {
        for opcode in [2, 18] {
            let clock = SeededClock::from_seed(4);
            let closed = Arc::new(AtomicUsize::new(0));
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
            if opcode == 18 {
                let closed = closed.clone();
                device.on_write = Some((
                    4,
                    Box::new(move || {
                        assert_eq!(closed.load(Ordering::Relaxed), 1);
                    }),
                ));
            }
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
    for (trial, pairs) in [
        (Trial::Fresh, 4),
        (Trial::One, 2),
        (Trial::Two, 4),
        (Trial::Combined, 2),
    ] {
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
                assert!(crate::mount::direct_exit(ended).is_ok());
            },
        );
        assert_eq!(*lock(&calls), [527, 533].repeat(pairs), "{trial:?}");
        let writes = lock(&device.writes);
        assert_attrs(&writes, 2, false, 1, 2048, 0o040_755);
        assert_attrs(&writes, 3, false, 1, 2048, 0o040_755);
    }
}

#[test]
fn policy_refusal_of_a_borrowed_answer_closes_before_the_stale_write() {
    for trial in [Trial::One, Trial::Two, Trial::Combined] {
        let clock = SeededClock::from_seed(4);
        let closed = Arc::new(AtomicUsize::new(0));
        let refused = Arc::new(AtomicUsize::new(0));
        let withdraw = Arc::new(AtomicBool::new(false));
        let armed = withdraw.clone();
        let warmup = warm_requests(trial);
        let mut frames = warmup.clone();
        frames.push(frame(3, 2, 1, &[0; 16]));
        let waits = VecDeque::from(vec![
            (Duration::ZERO, device_hint(DEVICE_HINT));
            frames.len() + 1
        ]);
        let mut device = Script::new(frames);
        device.on_receive = Some((2, Box::new(move || armed.store(true, Ordering::Relaxed))));
        let (closed_at_write, refused_at_write) = (closed.clone(), refused.clone());
        device.on_write = Some((
            2,
            Box::new(move || {
                assert_eq!(
                    closed_at_write.load(Ordering::Relaxed),
                    1,
                    "policy closes before writing"
                );
                assert_eq!(
                    refused_at_write.load(Ordering::Relaxed),
                    1,
                    "the held answer was discarded"
                );
            }),
        ));
        let observe = |event| {
            if matches!(event, Submission::Settled(Settled::NotAccepted)) {
                refused.fetch_add(1, Ordering::Relaxed);
            }
        };
        let calls = Mutex::new(Vec::new());
        let link = IdleLink {
            waits,
            route_calls: Some(&calls),
            ..IdleLink::new(&clock, &closed)
        };
        with_trial_model(
            trial,
            link,
            Arc::new(Flag::default()),
            Some(&observe),
            |mut runner, storage| {
                runner.withdraw_policy = Some(withdraw.clone());
                let ended = run_idle_prepared(&device, runner, IdleLink::close, storage).unwrap();
                assert_eq!(ended.stopped.cause, StopCause::OwnerRefusal);
                assert!(ended.writes_accepted);
            },
        );
        let writes = lock(&device.writes);
        assert_eq!(writes.len(), warmup.len() + 2);
        assert_warmup_replies(&writes, &warmup);
        assert_reply(&writes, 2, -116, &[]);
        assert_borrowed_read(trial, &calls);
    }
}

#[test]
fn borrowed_identity_refusal_reaches_the_device_even_on_a_short_write() {
    for short in [false, true] {
        let trial = Trial::One;
        let clock = Arc::new(SeededClock::from_seed(4));
        let closed = Arc::new(AtomicUsize::new(0));
        let change = Arc::new(AtomicBool::new(false));
        let cookie = (1 << 16) | 1;
        let frames = [
            frame(27, 2, 1, &[0; 8]),
            frame(28, 3, 1, &read_body(1, 0, 280)),
            frame(3, 4, 1, &[0; 16]),
            frame(27, 5, 1, &[0; 8]),
            frame(28, 6, 1, &read_body(2, 0, 280)),
            frame(28, 7, 1, &read_body(1, cookie, 280)),
            frame(28, 8, 1, &read_body(1, 0, 280)),
            frame(28, 9, 1, &read_body(2, (2 << 16) | 1, 280)),
        ];
        let waits = VecDeque::from(vec![
            (Duration::ZERO, device_hint(DEVICE_HINT));
            frames.len() + 2
        ]);
        let mut device = Script::new(frames);
        let advance = clock.clone();
        let next = change.clone();
        device.on_receive = Some((
            4,
            Box::new(move || {
                advance.advance(Duration::from_secs(28)).unwrap();
                next.store(true, Ordering::Relaxed);
            }),
        ));
        device.short = short.then_some(7);
        let claimed = Arc::new(AtomicBool::new(false));
        let before_write = claimed.clone();
        device.on_write = Some((
            7,
            Box::new(move || {
                // A claim of this refusal requires the old handle to be Finished.
                assert!(
                    before_write.load(Ordering::Relaxed),
                    "old handle and cookie retired before write"
                );
            }),
        ));
        let accepted = AtomicUsize::new(0);
        let dropped = AtomicUsize::new(0);
        let observe = |event| match event {
            Submission::Checking => claimed.store(false, Ordering::Relaxed),
            Submission::Claim => claimed.store(true, Ordering::Relaxed),
            Submission::Settled(Settled::Accepted { .. }) => {
                accepted.fetch_add(1, Ordering::Relaxed);
            }
            Submission::Settled(Settled::NotAccepted) => {
                dropped.fetch_add(1, Ordering::Relaxed);
            }
            _ => (),
        };
        let calls = Mutex::new(Vec::new());
        let link = IdleLink {
            waits,
            route_calls: Some(&calls),
            change_binding: Some(&change),
            ..IdleLink::new(&clock, &closed)
        };
        with_trial_model(
            trial,
            link,
            Arc::new(Flag::default()),
            Some(&observe),
            |runner, storage| {
                let ended = run_idle_prepared(&device, runner, IdleLink::close, storage).unwrap();
                assert_eq!(ended.writes_accepted, !short);
                assert_eq!(
                    ended.stopped.cause,
                    if short {
                        StopCause::UnacceptedWrite
                    } else {
                        StopCause::DeviceEnd
                    }
                );
            },
        );
        let writes = lock(&device.writes);
        for id in [2, 3, 4, 5, 6] {
            let reply = writes.iter().find(|bytes| word64(bytes, 8) == id).unwrap();
            assert_eq!(&reply[4..8], &[0; 4], "request {id}");
        }
        assert_eq!(word64(&writes[2], 24), cookie);
        assert_reply(&writes, 7, -116, &[]);
        assert_eq!(dropped.load(Ordering::Relaxed), usize::from(short));
        assert_eq!(accepted.load(Ordering::Relaxed), if short { 5 } else { 8 });
        if !short {
            assert_reply(&writes, 8, -116, &[]);
            assert_eq!(&writes.last().unwrap()[4..8], &[0; 4], "sibling cookie");
        }
        assert_eq!(*lock(&calls), [527, 533, 527, 533, 527, 533]);
    }
}

#[test]
fn mount_recovers_a_lost_lookup_request() {
    recover_mount_request(2, FETCH_STATUS);
}

#[test]
fn mount_recovers_a_lost_stat_request() {
    recover_mount_request(3, FETCH_STATUS);
}

#[test]
fn mount_recovers_a_lost_read_request() {
    recover_mount_request(5, FETCH_DATA);
}

#[test]
fn mount_recovers_a_lost_page_request() {
    recover_mount_request(7, FETCH_DATA);
}

fn recover_mount_request(id: u64, opcode: u32) {
    use crate::model::trace::{Loss, TraceLink, assert_copy, checksum};
    use std::cell::RefCell;

    for (trial, expected) in [
        (
            Trial::Fresh,
            (54, 390_139_410_662_030_866, 13_007_057_747_372_881_805),
        ),
        (
            Trial::One,
            (34, 1_891_635_703_242_324_492, 13_007_057_747_372_881_805),
        ),
        (
            Trial::Two,
            (40, 1_763_867_394_074_188_429, 3_123_981_403_326_321_057),
        ),
    ] {
        let mut ordinary = Vec::new();
        for lose in [false, true] {
            let clock = SeededClock::from_seed(4);
            let sent = RefCell::new(Vec::new());
            let mut link = TraceLink::new(trial.models(FILE), &clock, &sent);
            let frames = [
                frame(1, 2, 1, b"one\0"),
                frame(3, 3, 2, &[0; 16]),
                frame(14, 4, 2, &[0; 8]),
                frame(15, 5, 2, &read_body(1, 0, 1)),
                frame(27, 6, 1, &[0; 8]),
                frame(28, 7, 1, &read_body(2, 0, 280)),
            ];
            let mut script = Script::new(frames);
            if lose {
                let armed = Arc::new(AtomicBool::new(false));
                link.loss = Some(Loss {
                    armed: armed.clone(),
                    opcode,
                });
                script.on_receive =
                    Some((id, Box::new(move || armed.store(true, Ordering::Relaxed))));
            }
            let stop = Arc::new(Flag::default());
            let (ended, retransmits) =
                with_trial_link(trial, link, &clock, stop, None, |runner, storage, _| {
                    run_idle_prepared(&script, runner, |_| {}, storage).unwrap()
                });
            assert_eq!(ended.stopped.cause, StopCause::DeviceEnd);
            assert_eq!(retransmits, u64::from(lose));
            assert_copy(&sent.borrow(), opcode, usize::from(lose));
            let writes = lock(&script.writes);
            let answer = writes.iter().find(|bytes| word64(bytes, 8) == id).unwrap();
            assert_eq!(
                i32::from_le_bytes(answer[4..8].try_into().unwrap()),
                0,
                "{trial:?} request {id}, drop={lose}"
            );
            assert_attrs(&writes, 2, true, 2, 1, 0o100_644);
            assert_attrs(&writes, 3, false, 2, 1, 0o100_644);
            assert_reply(&writes, 5, 0, &[1]);
            assert!(
                writes.iter().any(|bytes| word64(bytes, 8) == 7
                    && bytes[4..8] == [0; 4]
                    && bytes.len() > 16)
            );
            if lose {
                assert_eq!(*writes, ordinary);
            } else {
                let packets = sent.borrow();
                assert_eq!(
                    (
                        packets.len(),
                        checksum(packets.iter().flat_map(|(_, bytes)| bytes)),
                        checksum(writes.iter().flatten())
                    ),
                    expected
                );
                ordinary.clone_from(&writes);
            }
        }
    }
}

#[test]
fn combined_driver_uses_only_fresh_file_evidence_without_sideband() {
    use crate::model::trace::TraceLink;
    use std::cell::RefCell;

    for words in ironafs_test_support::wire::DIRECTORY_PROMISE_WORDS {
        let clock = SeededClock::from_seed(4);
        let sent = RefCell::new(Vec::new());
        let trial = Trial::Combined;
        let model = trial.models(FILE).with_promise_words(words);
        let link = TraceLink::new(model, &clock, &sent);
        let device = Script::new([
            frame(1, 2, 1, b"one\0"),
            frame(1, 3, 1, b"one\0"),
            frame(1, 4, 1, b"absent\0"),
            frame(1, 5, 1, b"absent\0"),
            frame(27, 6, 1, &[0; 8]),
            frame(28, 7, 1, &read_body(1, 0, 4096)),
            frame(28, 8, 1, &read_body(1, 0, 4096)),
            frame(14, 9, 2, &[0; 8]),
            frame(15, 10, 2, &read_body(2, 0, 1)),
        ]);
        let (ended, retransmits) = with_trial_link(
            trial,
            link,
            &clock,
            Arc::new(Flag::default()),
            None,
            |runner, storage, _| run_idle_prepared(&device, runner, |_| {}, storage).unwrap(),
        );
        assert!(crate::mount::direct_exit(ended).is_ok(), "{words:?}");
        assert_eq!(retransmits, 0);
        let calls: Vec<_> = traced_procedures(&sent.borrow());
        assert_eq!(
            calls,
            [
                527, 533, 132, // Startup.
                527, 533, 132, 65537, 132, // The first parent and its child.
                132, 65537, 132, // Same name again through a bare pair.
                132, 65537, 132, 65537, // Both absences.
                132,   // OPENDIR.
                132, 65537, 65536, // Both starts plan, fetch and fit.
                132, 65537, 65536, 132, 65537, 132, 65537, // File OPEN and READ.
            ],
            "{words:?}"
        );
        let writes = lock(&device.writes);
        assert_attrs(&writes, 2, true, 2, 1, 0o100_644);
        assert_attrs(&writes, 3, true, 2, 1, 0o100_644);
        assert_reply(&writes, 4, -2, &[]);
        assert_reply(&writes, 5, -2, &[]);
        assert_reply(&writes, 10, 0, &[1]);
    }
}

#[test]
fn combined_driver_refuses_work_at_the_ceiling_and_returns_the_receipts() {
    use crate::model::trace::TraceLink;
    use std::cell::{Cell, RefCell};

    let clock = SeededClock::from_seed(4);
    let sent = RefCell::new(Vec::new());
    let stop = Arc::new(Flag::default());
    let trial = Trial::Combined;
    let link = TraceLink::new(trial.models(FILE), &clock, &sent);
    let mut device = Script::new([
        frame(1, 2, 1, b"one\0"),
        frame(1, 3, 1, b"one\0"),
        frame(38, 4, 0, &[]),
    ]);
    device.on_write = Some((
        3,
        Box::new({
            let stop = stop.clone();
            move || stop.fire()
        }),
    ));
    let end = with_prepared_trial(link, &clock, stop, |mut owner, storage, account, random| {
        let arrivals = Cell::new(0);
        let settled = Cell::new(None);
        let pressure = RefCell::new(None);
        let observe = |event| match event {
            Submission::CoreEntered => {
                arrivals.set(arrivals.get() + 1);
                if arrivals.get() == 2 {
                    let held = settled.get().unwrap();
                    assert_eq!(held, account.reserved() + FRESH);
                    *pressure.borrow_mut() = Some(
                        account
                            .reserve(account.ceiling() - account.reserved())
                            .unwrap(),
                    );
                }
            }
            Submission::Settled(Settled::Accepted { .. }) if arrivals.get() == 1 => {
                settled.set(Some(account.reserved()));
            }
            _ => {}
        };
        let mut runner = trial.start(&mut owner, model_config(UID), random);
        runner.observe.0 = Some(&observe);
        let ended = run_idle_prepared(&device, runner, |_| {}, storage).unwrap();
        assert_eq!(arrivals.get(), 2);
        assert!(account.reserved() < account.ceiling());
        drop(owner);
        assert_eq!(
            account.reserved(),
            pressure.borrow().as_ref().unwrap().bytes()
        );
        ended
    });
    assert_eq!(end.stopped.cause, StopCause::Signal);
    assert!(end.stopped.closing_clean && end.writes_accepted);
    assert_eq!(lock(&device.frames).len(), 1);
    assert_attrs(&lock(&device.writes), 2, true, 2, 1, 0o100_644);
    assert_reply(&lock(&device.writes), 3, -11, &[]);
    let calls: Vec<_> = traced_procedures(&sent.borrow());
    assert_eq!(calls, [527, 533, 132, 527, 533, 132, 65537, 132]);
}

#[test]
fn combined_adapter_startup_needs_the_workspace_before_funding_retention() {
    use crate::model::trace::TraceLink;
    use std::cell::RefCell;

    let clock = SeededClock::from_seed(4);
    let sent = RefCell::new(Vec::new());
    let link = TraceLink::new(Trial::Combined.models(FILE), &clock, &sent);
    with_prepared_trial(
        link,
        &clock,
        Arc::new(Flag::default()),
        |mut owner, _storage, account, random| {
            let rest = account.reserved();
            let pressure = account
                .reserve(account.ceiling() - rest - 2 * RX_LIVE_SLOT - FRESH + 1)
                .unwrap();
            let result = start_with_cancel::<Combined, _>(
                &mut owner,
                model_config(UID),
                (None, &[VOLUME]),
                random,
                Arc::new(Never),
            );
            assert_eq!(result.err(), Some(VfsError::Busy));
            assert!(owner.closing_clean());
            assert_eq!(
                account.reserved(),
                rest + pressure.bytes() + 2 * RX_LIVE_SLOT
            );
        },
    );
    let calls: Vec<_> = traced_procedures(&sent.borrow());
    assert_eq!(calls, [527, 533, 132]);
}

const FRESH: usize = 2_440_344;

fn traced_procedures(sent: &[(ironafs_time::AwakeInstant, Vec<u8>)]) -> Vec<u32> {
    sent.iter()
        .filter_map(|(_, packet)| {
            crate::model::trace::request(packet).map(|(_, procedure)| procedure)
        })
        .collect()
}

fn pending_lookup_and_getattr() -> Script {
    Script::new([frame(1, 2, 1, b"one\0"), frame(3, 3, 1, &[0; 16])])
}

#[test]
fn combined_stop_before_claim_replaces_the_answer_and_honours_a_fault_at_close() {
    for fault in [false, true] {
        let clock = SeededClock::from_seed(4);
        let closed = AtomicUsize::new(0);
        let stop = Arc::new(Flag::default());
        let link = IdleLink {
            waits: VecDeque::from([(Duration::ZERO, device_hint(DEVICE_HINT)); 4]),
            ..IdleLink::new(&clock, &closed)
        };
        let device = pending_lookup_and_getattr();
        let observe = |event| {
            assert!(!matches!(event, Submission::Claim));
            if matches!(event, Submission::Checking) {
                stop.fire();
            }
        };
        with_trial_model(
            Trial::Combined,
            link,
            stop.clone(),
            Some(&observe),
            |runner, storage| {
                let close: fn(&mut IdleLink<'_>) = if fault {
                    |link| {
                        link.close();
                        link.clock.set_failing(ClockKind::Awake, true);
                    }
                } else {
                    |link| link.close()
                };
                let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    run_idle_prepared(&device, runner, close, storage).unwrap()
                }));
                if fault {
                    let cutoff = ended.unwrap_err();
                    assert_eq!(
                        cutoff.downcast_ref::<String>().map(String::as_str),
                        Some("unexpected cutoff: Clock")
                    );
                    assert_eq!(lock(&device.writes).len(), 1);
                } else {
                    let ended = ended.unwrap();
                    assert_eq!(ended.stopped.cause, StopCause::Signal);
                    assert!(ended.stopped.closing_clean);
                    assert_reply(&lock(&device.writes), 2, -4, &[]);
                }
            },
        );
        assert_eq!(closed.load(Ordering::Relaxed), 1);
        assert_eq!(lock(&device.frames).len(), 1);
    }
}

struct LateClosing<'a> {
    clock: &'a SeededClock,
    closing_sample: AtomicUsize,
}

impl Clock for LateClosing<'_> {
    fn boot(&self) -> Result<BootInstant, ironafs_time::ClockError> {
        self.clock.boot()
    }

    fn awake(&self) -> Result<ironafs_time::AwakeInstant, ironafs_time::ClockError> {
        self.clock.awake()
    }

    fn wall(&self) -> Result<ironafs_time::WallTime, ironafs_time::ClockError> {
        self.clock.wall()
    }

    fn sample(&self) -> Result<ironafs_time::Stamp, ironafs_time::ClockError> {
        let sample = self.clock.sample()?;
        if self
            .closing_sample
            .compare_exchange(1, 2, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        {
            // The time passes after the first close sample and before finish.
            self.clock.advance(Duration::from_millis(51)).unwrap();
        }
        Ok(sample)
    }

    fn wait(
        &self,
        signal: &dyn ironafs_time::Watch,
        deadline: &ironafs_time::Deadline,
        cancel: &dyn ironafs_time::Watch,
    ) -> ironafs_time::Waited {
        self.clock.wait(signal, deadline, cancel)
    }
}

#[test]
fn combined_driver_reports_a_late_close_after_the_owed_write() {
    let clock = SeededClock::from_seed(4);
    let closing = LateClosing {
        clock: &clock,
        closing_sample: AtomicUsize::new(0),
    };
    let closed = AtomicUsize::new(0);
    let stop = Arc::new(Flag::default());
    let link = IdleLink {
        waits: VecDeque::from([(Duration::ZERO, device_hint(DEVICE_HINT)); 4]),
        ..IdleLink::new(&clock, &closed)
    };
    let device = pending_lookup_and_getattr();
    let observe = |event| match event {
        Submission::Checking => stop.fire(),
        Submission::Stopped(StopCause::Signal) => {
            let _ =
                closing
                    .closing_sample
                    .compare_exchange(0, 1, Ordering::Relaxed, Ordering::Relaxed);
        }
        _ => {}
    };
    let (end, _) = with_trial_link(
        Trial::Combined,
        link,
        &closing,
        stop.clone(),
        Some(&observe),
        |runner, storage, _| run_idle_prepared(&device, runner, IdleLink::close, storage).unwrap(),
    );
    assert_eq!(closing.closing_sample.load(Ordering::Relaxed), 2);
    assert_eq!(end.stopped.cause, StopCause::Signal);
    assert!(!end.stopped.closing_clean);
    assert!(end.writes_accepted);
    assert!(crate::mount::direct_exit(end).is_err());
    assert_eq!(closed.load(Ordering::Relaxed), 1);
    assert_reply(&lock(&device.writes), 2, -4, &[]);
    assert_eq!(lock(&device.frames).len(), 1);
}
