// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deterministic owner read-wait scheduling, admission and pacing checks.

use core::time::Duration;
use std::{
    collections::VecDeque,
    io::ErrorKind,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use ironafs_proto::{FileId, Uniquifier, Vnode, VolumeId};
use ironafs_rx::{
    NotSentCause, Peer,
    machine::{Local, remaining},
};
use ironafs_test_support::{Flag, SeededClock};
use ironafs_time::{
    AwakeInstant, BootInstant, Clock, ClockError, Deadline, Doubt, Stamp, Waited, WallTime, Watch,
};

use crate::{
    CheckedSend, Datagram, Io, Owner, Received, SendCutoff, SendLimit, Server, Ticket, WaitRead,
    owner::{
        tests::{LOCAL, Site, Socket, Stop, reply_to, select_resend},
        transport::tests::send_limit::{FILE, LOCATION, checked_send, stopped},
    },
};

enum SampleStep {
    Advance(Duration),
    FireCancel(Arc<Flag>),
    Override(Result<Stamp, ClockError>),
}

pub(in crate::owner) struct ScriptClock<'a> {
    inner: &'a SeededClock,
    samples: AtomicUsize,
    waits: AtomicUsize,
    last_deadline: Mutex<Option<Deadline>>,
    steps: Mutex<VecDeque<SampleStep>>,
    wait_results: Mutex<VecDeque<Waited>>,
}

impl<'a> ScriptClock<'a> {
    pub(in crate::owner) fn new(inner: &'a SeededClock) -> Self {
        Self {
            inner,
            samples: AtomicUsize::new(0),
            waits: AtomicUsize::new(0),
            last_deadline: Mutex::new(None),
            steps: Mutex::new(VecDeque::new()),
            wait_results: Mutex::new(VecDeque::new()),
        }
    }

    fn push_sample(&self, step: SampleStep) {
        self.steps.lock().unwrap().push_back(step);
    }

    fn push_wait(&self, waited: Waited) {
        self.wait_results.lock().unwrap().push_back(waited);
    }

    pub(in crate::owner) fn samples(&self) -> usize {
        self.samples.load(Ordering::SeqCst)
    }

    fn waits(&self) -> usize {
        self.waits.load(Ordering::SeqCst)
    }

    pub(in crate::owner) fn reset_counts(&self) {
        self.samples.store(0, Ordering::SeqCst);
        self.waits.store(0, Ordering::SeqCst);
        *self.last_deadline.lock().unwrap() = None;
    }

    fn last_deadline(&self) -> Option<Deadline> {
        *self.last_deadline.lock().unwrap()
    }
}

impl Clock for ScriptClock<'_> {
    fn boot(&self) -> Result<BootInstant, ClockError> {
        self.inner.boot()
    }

    fn awake(&self) -> Result<AwakeInstant, ClockError> {
        self.inner.awake()
    }

    fn wall(&self) -> Result<WallTime, ClockError> {
        self.inner.wall()
    }

    fn sample(&self) -> Result<Stamp, ClockError> {
        self.samples.fetch_add(1, Ordering::SeqCst);
        match self.steps.lock().unwrap().pop_front() {
            Some(SampleStep::Advance(duration)) => {
                self.inner.advance(duration).unwrap();
                self.inner.sample()
            }
            Some(SampleStep::FireCancel(cancel)) => {
                let now = self.inner.sample()?;
                cancel.fire();
                Ok(now)
            }
            Some(SampleStep::Override(result)) => result,
            None => self.inner.sample(),
        }
    }

    fn wait(&self, signal: &dyn Watch, deadline: &Deadline, cancel: &dyn Watch) -> Waited {
        self.waits.fetch_add(1, Ordering::SeqCst);
        *self.last_deadline.lock().unwrap() = Some(*deadline);
        if let Some(waited) = self.wait_results.lock().unwrap().pop_front() {
            return waited;
        }
        self.inner.wait(signal, deadline, cancel)
    }
}

struct WaitSocket<'a> {
    opted_in: bool,
    wait_calls: usize,
    wait_results: VecDeque<Result<WaitRead, ErrorKind>>,
    reads: VecDeque<Io<(Received, Vec<u8>)>>,
    block_next_send: bool,
    wait_clock: Option<&'a SeededClock>,
    wait_starts: Vec<BootInstant>,
    socket: Socket,
}

impl WaitSocket<'_> {
    fn new(opted_in: bool) -> Self {
        Self {
            opted_in,
            wait_calls: 0,
            wait_results: VecDeque::new(),
            reads: VecDeque::new(),
            block_next_send: false,
            wait_clock: None,
            wait_starts: Vec::new(),
            socket: Socket::default(),
        }
    }
}

impl Datagram for WaitSocket<'_> {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        match self.reads.pop_front() {
            Some(Io::Accepted((read, data))) => {
                bytes[..data.len()].copy_from_slice(&data);
                Io::Accepted(read)
            }
            Some(Io::WouldBlock) | None => Io::WouldBlock,
            Some(Io::Error(kind)) => Io::Error(kind),
        }
    }

    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()> {
        if core::mem::take(&mut self.block_next_send) {
            return Io::WouldBlock;
        }
        self.socket.send(local, peer, bytes)
    }

    fn send_checked(
        &mut self,
        local: Local,
        peer: Peer,
        bytes: &[u8],
        endpoints: [Peer; 2],
        time: &mut dyn FnMut() -> Result<(), SendCutoff>,
    ) -> CheckedSend<Io<()>> {
        checked_send(
            peer,
            endpoints,
            false,
            || {},
            time,
            || self.socket.send(local, peer, bytes),
        )
    }

    fn can_wait_read(&self) -> bool {
        self.opted_in
    }

    fn wait_read(&mut self) -> Result<WaitRead, ErrorKind> {
        self.wait_calls += 1;
        let result = self
            .wait_results
            .pop_front()
            .unwrap_or(Ok(WaitRead::TimedOut));
        if let Some(clock) = self.wait_clock {
            self.wait_starts.push(clock.boot().unwrap());
            if result == Ok(WaitRead::TimedOut) {
                clock.advance(Duration::from_millis(1)).unwrap();
            }
        }
        result
    }
}

fn live_handed<'a>(
    site: &'a Site,
    clock: &'a ScriptClock<'a>,
    opted_in: bool,
    duration: Duration,
    limit: Option<Duration>,
) -> (Owner<'a, WaitSocket<'a>>, Arc<Flag>) {
    let (mut owner, cancel) = queued_call(site, clock, opted_in, duration, limit);
    assert!(owner.turn());
    assert!(owner.is_live_handed_call());
    clock.reset_counts();
    (owner, cancel)
}

fn queued_call<'a>(
    site: &'a Site,
    clock: &'a ScriptClock<'a>,
    opted_in: bool,
    duration: Duration,
    limit: Option<Duration>,
) -> (Owner<'a, WaitSocket<'a>>, Arc<Flag>) {
    let mut owner = site.owner_with(WaitSocket::new(opted_in));
    owner.clock = clock;
    if let Some(mark_after) = limit {
        let now = site.clock.sample().unwrap();
        let mark = now.boot.checked_add(mark_after).unwrap();
        let end = mark.checked_add(Duration::from_secs(5)).unwrap();
        let send_limit = SendLimit::new(LOCATION, FILE, mark, end, now, &Stop).unwrap();
        owner = owner.with_send_limit(send_limit);
    }
    let conn = owner
        .open(
            Server::File,
            Peer(FILE.into()),
            ironafs_rx::ServiceId(1),
            &ironafs_rx::NullClass,
        )
        .unwrap();
    let mut call = site.read(conn, Server::File, duration);
    let cancel = Arc::new(Flag::default());
    call.cancel = cancel.clone();
    owner.begin(call).unwrap();
    (owner, cancel)
}

#[track_caller]
fn finish_page_read(owner: &mut Owner<'_, WaitSocket<'_>>) -> Ticket {
    let packet = reply_to(owner.io.socket.0.last().unwrap(), b"page");
    owner.io.reads.push_back(Io::Accepted((
        Received {
            len: packet.len(),
            cut: false,
            local: LOCAL,
            peer: Peer(FILE.into()),
        },
        packet,
    )));
    assert!(!owner.turn());
    owner.take().unwrap().unwrap().ticket.unwrap()
}

#[test]
fn page_kinds_waits_only_for_handed_work_with_ten_ms_remaining() {
    for blocked in [false, true] {
        let site = Site::new();
        let clock = ScriptClock::new(&site.clock);
        let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(5), None);
        let cancel: ironafs_time::WatchRef = cancel;
        let ticket = finish_page_read(&mut owner);
        let connection = ticket.connection();
        let fid = FileId {
            volume: VolumeId(19),
            vnode: Vnode(4),
            uniquifier: Uniquifier(12),
        };
        let request = site.read(connection, Server::File, Duration::from_millis(1_500));
        let writes = owner.io.socket.0.len();
        owner.io.wait_clock = Some(&site.clock);
        owner.io.wait_results.push_back(Ok(WaitRead::Ready));
        owner.io.block_next_send = blocked;

        assert_eq!(
            owner.page_kinds(&[fid], &[ticket], request.deadline, &cancel),
            (vec![None], None)
        );
        assert_eq!(clock.boot().unwrap(), BootInstant::from_nanos(500_000_000));
        assert!(owner.machine.is_open(connection));
        let starts = &owner.io.wait_starts;
        if blocked {
            assert!(!owner.io.block_next_send);
            assert_eq!(owner.io.socket.0.len(), writes);
            assert!(starts.is_empty(), "unhanded kind call used the socket");
            assert_eq!(clock.waits(), 500);
            assert_eq!(owner.deferred_file_retirement, None);
        } else {
            assert_eq!(owner.io.socket.0.len(), writes + 1);
            assert_eq!(
                starts.first(),
                Some(&BootInstant::from_nanos(0)),
                "handed kind wait"
            );
            assert_eq!(
                starts.get(1),
                Some(&BootInstant::from_nanos(1_000_000)),
                "kind wait pacing"
            );
            assert_eq!(
                starts.last(),
                Some(&BootInstant::from_nanos(490_000_000)),
                "kind deadline margin"
            );
            assert_eq!(
                clock.waits(),
                10,
                "one pacing wait and nine near-deadline waits"
            );
            assert_eq!(owner.deferred_file_retirement, Some(connection));
            owner.settle_crossing();
            assert!(!owner.machine.is_open(connection));
        }
    }
}

#[test]
fn step1_entry_cancel_returns_before_sampling_or_ticking() {
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(5), None);
    cancel.fire();

    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(clock.samples(), 0);
    assert_eq!(clock.waits(), 0);
    assert_eq!(owner.io.wait_calls, 0);
    assert!(owner.active.as_ref().unwrap().outcome.is_none());
}

#[test]
fn step1_saved_pre_tick_due_reached_returns_without_waiting() {
    for paced in [false, true] {
        let site = Site::new();
        let clock = ScriptClock::new(&site.clock);
        let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(60), None);
        schedule_delayed_ack(&mut owner);
        clock.reset_counts();

        let now = site.clock.sample().unwrap();
        let (_, saved_awake) = owner.due();
        let advance = saved_awake
            .unwrap()
            .checked_duration_since(now.awake)
            .unwrap();
        assert_eq!(advance, Duration::from_millis(100));
        owner.read_wait.pace_next = paced;
        clock.push_sample(SampleStep::Advance(advance));

        assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
        assert_eq!(clock.samples(), 1);
        assert_eq!(clock.waits(), 0);
        assert_eq!(owner.io.wait_calls, 0);
        assert!(owner.active.as_ref().unwrap().outcome.is_none());
        assert_eq!(
            owner.read_wait.pace_next, paced,
            "due-now exit must not clear pacing"
        );
    }
}

#[test]
fn step1_saved_boot_due_reached_returns_without_waiting() {
    for paced in [false, true] {
        let site = Site::new();
        let clock = ScriptClock::new(&site.clock);
        let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(60), None);
        let base = site.clock.sample().unwrap();
        // Put the acceptor into its 1 s boot wait so saved_boot is 1 s while
        // the call's boot deadline (60 s) and awake due (12 s) stay far away.
        let _ = owner.acceptor.tick(None);
        let _ = owner.acceptor.tick(Some(base));
        clock.reset_counts();

        let (saved_boot, _) = owner.due();
        let advance = saved_boot
            .unwrap()
            .checked_duration_since(base.boot)
            .unwrap();
        assert_eq!(advance, Duration::from_secs(1));
        owner.read_wait.pace_next = paced;
        clock.push_sample(SampleStep::Advance(advance));

        assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
        assert_eq!(clock.samples(), 1);
        assert_eq!(clock.waits(), 0);
        assert_eq!(owner.io.wait_calls, 0);
        assert!(owner.active.as_ref().unwrap().outcome.is_none());
        assert_eq!(
            owner.read_wait.pace_next, paced,
            "due-now exit must not clear pacing"
        );
    }
}

#[test]
fn step2_non_candidates_use_unchanged_clock_wait_without_step3_sample() {
    // (a) Saved/current due under 10 ms away.
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(60), None);
    let now = site.clock.sample().unwrap();
    let (due_boot, due_awake) = owner.due();
    let earliest = due_boot
        .and_then(|at| at.checked_duration_since(now.boot))
        .into_iter()
        .chain(due_awake.and_then(|at| at.checked_duration_since(now.awake)))
        .min()
        .unwrap();
    site.advance(earliest.checked_sub(Duration::from_millis(9)).unwrap());
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 0);
    assert_eq!(clock.waits(), 1);
    assert_eq!(clock.samples(), 2);

    // (b) No live handed call (queued call before turn hands it off).
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let mut owner = site.owner_with(WaitSocket::new(true));
    owner.clock = &clock;
    let conn = owner
        .open(
            Server::File,
            Peer(FILE.into()),
            ironafs_rx::ServiceId(1),
            &ironafs_rx::NullClass,
        )
        .unwrap();
    let call = site.read(conn, Server::File, Duration::from_secs(5));
    let cancel = call.cancel.clone();
    owner.begin(call).unwrap();
    assert!(!owner.is_live_handed_call());
    clock.reset_counts();
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 0);
    assert_eq!(clock.waits(), 1);
    assert_eq!(clock.samples(), 2);

    // (c) Pacing set goes directly to clock wait and clears pacing on clean return.
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(5), None);
    owner.read_wait.pace_next = true;
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 0);
    assert_eq!(clock.waits(), 1);
    assert_eq!(clock.samples(), 2);
    assert!(!owner.read_wait.pace_next);
}

#[test]
fn step2_clock_only_transport_keeps_main_sample_and_wait_sequence_under_boot_doubt() {
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, cancel) = live_handed(&site, &clock, false, Duration::from_secs(5), None);
    let base = site.clock.sample().unwrap();
    // Sample #1 is Step 1 observe (unchanged). Sample #2 is the constructor
    // sample inside clock_wait's Deadline::awake_after: inject boot-only doubt.
    let mut boot_doubt = base;
    boot_doubt.doubt = Doubt {
        boot: base.doubt.boot + 1,
        awake: base.doubt.awake,
    };
    boot_doubt.episodes += 1;
    clock.push_sample(SampleStep::Override(Ok(base)));
    clock.push_sample(SampleStep::Override(Ok(boot_doubt)));

    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 0);
    assert_eq!(clock.samples(), 2);
    assert_eq!(clock.waits(), 1);
}

#[test]
fn step3_fresh_sample_guards_return_to_turn_without_waiting() {
    for case in [
        "cancel",
        "boot_doubt",
        "awake_doubt",
        "boot_regress",
        "awake_regress",
        "due_under_10ms",
        "mark_under_10ms",
    ] {
        let site = Site::new();
        site.advance(Duration::from_millis(50));
        let clock = ScriptClock::new(&site.clock);
        let limit = (case == "mark_under_10ms").then_some(Duration::from_millis(50));
        let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(60), limit);
        let base = site.clock.sample().unwrap();
        // Sample #1: Step 1 observe.
        clock.push_sample(SampleStep::Override(Ok(base)));
        // Sample #2: Step 3 fresh sample.
        let step2 = match case {
            "cancel" => SampleStep::FireCancel(cancel.clone()),
            "boot_doubt" => {
                let mut s = base;
                s.doubt.boot += 1;
                SampleStep::Override(Ok(s))
            }
            "awake_doubt" => {
                let mut s = base;
                s.doubt.awake += 1;
                SampleStep::Override(Ok(s))
            }
            "boot_regress" => {
                let mut s = base;
                s.boot = BootInstant::from_nanos(base.boot.as_nanos() - 1);
                SampleStep::Override(Ok(s))
            }
            "awake_regress" => {
                let mut s = base;
                s.awake = AwakeInstant::from_nanos(base.awake.as_nanos() - 1);
                SampleStep::Override(Ok(s))
            }
            "due_under_10ms" => {
                let (due_boot, due_awake) = owner.due();
                let earliest = due_boot
                    .and_then(|at| at.checked_duration_since(base.boot))
                    .into_iter()
                    .chain(due_awake.and_then(|at| at.checked_duration_since(base.awake)))
                    .min()
                    .unwrap();
                SampleStep::Advance(earliest.checked_sub(Duration::from_millis(9)).unwrap())
            }
            "mark_under_10ms" => SampleStep::Advance(Duration::from_millis(41)),
            other => panic!("unexpected case: {other}"),
        };
        clock.push_sample(step2);

        assert_eq!(owner.poll(cancel.as_ref()), Ok(()), "{case}");
        assert_eq!(owner.io.wait_calls, 0, "{case}");
        assert_eq!(clock.waits(), 0, "{case}");
        assert_eq!(clock.samples(), 2, "{case}");
        assert!(!owner.read_wait.pace_next, "{case}");
    }
}

#[test]
fn step4_opted_in_unsupported_falls_back_from_tick_stamp_and_remembers_clock_only() {
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(5), None);
    let arrival = site.clock.sample().unwrap();
    owner.io.wait_results.push_back(Ok(WaitRead::Unsupported));
    // Sample #1: arrival. Sample #2 (Step 3): +2 ms, so arrival != fresh.
    clock.push_sample(SampleStep::Override(Ok(arrival)));
    clock.push_sample(SampleStep::Advance(Duration::from_millis(2)));

    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 1);
    assert_eq!(clock.waits(), 1);
    assert!(owner.read_wait.unsupported);
    assert!(!owner.read_wait.pace_next);
    // clock_wait used the tick stamp (arrival + 1 ms), not the fresh stamp (+3 ms).
    let deadline = clock.last_deadline().unwrap();
    assert_eq!(remaining(deadline, arrival), Duration::from_millis(1));

    // Next poll remembers clock-only: skips Step 3 and wait_read completely.
    clock.reset_counts();
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 1);
    assert_eq!(clock.waits(), 1);
    assert_eq!(clock.samples(), 2);
}

#[test]
fn step5_lab_cutoff_runs_before_pacing_and_hint_and_interrupted_does_not_hint() {
    // Lab cutoff runs before pacing or hint, even on a non-Interrupted wait error.
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, cancel) = live_handed(
        &site,
        &clock,
        true,
        Duration::from_secs(5),
        Some(Duration::from_millis(50)),
    );
    owner.io.wait_results.push_back(Err(ErrorKind::Other));
    // Sample #1 (Step 1), Sample #2 (Step 3): at t=0. Sample #3 (Step 5): at mark.
    let base = site.clock.sample().unwrap();
    clock.push_sample(SampleStep::Override(Ok(base)));
    clock.push_sample(SampleStep::Override(Ok(base)));
    clock.push_sample(SampleStep::Advance(Duration::from_millis(50)));

    stopped(
        || {
            let _ = owner.poll(cancel.as_ref());
        },
        SendCutoff::Mark,
    );
    assert!(
        !owner.read_wait.pace_next,
        "cutoff must precede setting pacing"
    );
    assert_eq!(owner.socket_hints(), 0, "cutoff must precede counting hint");

    // Non-lab outcomes: TimedOut leaves pacing clear; all others set pacing;
    // Interrupted does not hint; hard errors hint once each.
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(5), None);
    for (outcome, expected_paced, expected_hints) in [
        (Ok(WaitRead::Ready), true, 0),
        (Ok(WaitRead::TimedOut), false, 0),
        (Ok(WaitRead::Interrupted), true, 0),
        (Err(ErrorKind::Interrupted), true, 0),
        (Err(ErrorKind::Other), true, 1),
        (Err(ErrorKind::ConnectionReset), true, 2),
    ] {
        owner.read_wait.pace_next = false;
        owner.io.wait_results.push_back(outcome);
        assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
        assert_eq!(owner.read_wait.pace_next, expected_paced);
        assert_eq!(owner.socket_hints(), expected_hints);
    }
}

#[test]
fn step5_junk_datagram_consumed_refusal_clears_pacing_while_drain_does_not() {
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(5), None);
    let peer = Peer(FILE.into());

    // First socket wait arms pacing.
    owner.io.wait_results.push_back(Ok(WaitRead::Ready));
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 1);
    assert!(owner.read_wait.pace_next);

    // Drain (receive(Some(..))) does NOT clear pacing.
    let mut drained = 0;
    owner.io.reads.push_back(Io::Accepted((
        Received {
            len: 3,
            cut: false,
            local: LOCAL,
            peer,
        },
        b"bad".to_vec(),
    )));
    assert_eq!(owner.receive(Some(&mut drained)), Ok(Io::Accepted(())));
    assert_eq!(drained, 1);
    assert!(owner.read_wait.pace_next, "drain must not clear pacing");

    // Plain live turn receive(None) clears pacing before frame checking, even
    // for zero-length, malformed/refused, and truncated datagrams.
    for (cut, payload) in [
        (false, Vec::new()),
        (false, b"junk".to_vec()),
        (true, vec![0xaa; 32]),
    ] {
        owner.read_wait.pace_next = true;
        owner.io.reads.push_back(Io::Accepted((
            Received {
                len: payload.len(),
                cut,
                local: LOCAL,
                peer,
            },
            payload,
        )));
        assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
        assert!(!owner.read_wait.pace_next);

        // One early wake per consumed datagram.
        let before = owner.io.wait_calls;
        owner.io.wait_results.push_back(Ok(WaitRead::Ready));
        assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
        assert_eq!(owner.io.wait_calls, before + 1);
        assert!(owner.read_wait.pace_next);
    }

    // Even after a consumed refused datagram clears pacing, cancel still wins.
    owner.io.reads.push_back(Io::Accepted((
        Received {
            len: 4,
            cut: false,
            local: LOCAL,
            peer,
        },
        b"junk".to_vec(),
    )));
    assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
    assert!(!owner.read_wait.pace_next);
    let before = owner.io.wait_calls;
    cancel.fire();
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, before);
}

#[test]
fn step5_readable_without_consumption_paces_through_clock_wait_before_repolling() {
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(5), None);

    // Socket reports Ready -> pacing armed.
    owner.io.wait_results.push_back(Ok(WaitRead::Ready));
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 1);
    assert!(owner.read_wait.pace_next);

    // Follow-up plain receives see WouldBlock and OS error: neither clears pacing.
    owner.io.reads.push_back(Io::WouldBlock);
    assert_eq!(owner.receive(None), Ok(Io::WouldBlock));
    assert!(owner.read_wait.pace_next);
    owner.io.reads.push_back(Io::Error(ErrorKind::Other));
    assert_eq!(owner.receive(None), Ok(Io::Error(ErrorKind::Other)));
    assert!(owner.read_wait.pace_next);

    // A failed clock wait does not clear pacing.
    clock.push_wait(Waited::ClockFailed);
    assert_eq!(owner.poll(cancel.as_ref()), Err(NotSentCause::ClockFailed));
    assert_eq!(owner.io.wait_calls, 1);
    assert!(owner.read_wait.pace_next);

    // Next eligible poll goes through a clean clock wait before a second poll.
    let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(5), None);
    owner.io.wait_results.push_back(Ok(WaitRead::Ready));
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 1);
    assert_eq!(clock.waits(), 0);
    assert!(owner.read_wait.pace_next);

    assert_eq!(owner.receive(None), Ok(Io::WouldBlock));
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 1);
    assert_eq!(clock.waits(), 1);
    assert!(!owner.read_wait.pace_next);

    // Clean clock wait cleared pacing: a second socket wait is now permitted.
    owner.io.wait_results.push_back(Ok(WaitRead::Ready));
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 2);
    assert!(owner.read_wait.pace_next);

    // While paced, cancel still wins without waiting.
    let waits = clock.waits();
    cancel.fire();
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 2);
    assert_eq!(clock.waits(), waits);
}

/// Feeds one non-final reply DATA packet so Rx schedules its 100 ms
/// delayed-ACK awake due; ticking at 100 ms consumes that due without ending
/// the call, moving current due seconds into the future.
fn schedule_delayed_ack(owner: &mut Owner<'_, WaitSocket<'_>>) {
    let mut partial = owner.io.socket.0.last().unwrap()[..28].to_vec();
    partial[21] = 0;
    partial.push(b'a');
    owner.io.reads.push_back(Io::Accepted((
        Received {
            len: partial.len(),
            cut: false,
            local: LOCAL,
            peer: Peer(FILE.into()),
        },
        partial,
    )));
    assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
}

#[test]
fn step5_no_active_turn_consumption_does_not_clear_pacing() {
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(60), None);

    // Empty readiness wake arms pacing, then cancel settles the call.
    owner.io.wait_results.push_back(Ok(WaitRead::Ready));
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert!(owner.read_wait.pace_next);
    cancel.fire();
    assert!(!owner.turn());
    assert!(owner.take().is_some());
    assert!(owner.active.is_none());
    assert!(owner.read_wait.pace_next);

    // A public turn with no active call consumes a datagram through
    // receive(None), which must NOT clear pacing.
    owner.io.reads.push_back(Io::Accepted((
        Received {
            len: 4,
            cut: false,
            local: LOCAL,
            peer: Peer(FILE.into()),
        },
        b"junk".to_vec(),
    )));
    let _ = owner.turn();
    assert!(
        owner.read_wait.pace_next,
        "no-active turn consumption must not clear pacing"
    );

    // Next handed call's first eligible pause must use the clock path.
    let conn2 = owner
        .open(
            Server::File,
            Peer(FILE.into()),
            ironafs_rx::ServiceId(1),
            &ironafs_rx::NullClass,
        )
        .unwrap();
    let mut call2 = site.read(conn2, Server::File, Duration::from_secs(60));
    let cancel2 = Arc::new(Flag::default());
    call2.cancel = cancel2.clone();
    owner.begin(call2).unwrap();
    assert!(owner.turn());
    assert!(owner.is_live_handed_call());
    clock.reset_counts();
    let waits_before = owner.io.wait_calls;
    assert_eq!(owner.poll(cancel2.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, waits_before);
    assert_eq!(clock.waits(), 1);
    assert!(!owner.read_wait.pace_next);
}

#[test]
fn step2_and_step3_separate_awake_boot_and_current_dues() {
    // 1. Only awake due under 10 ms (100 ms delayed ACK; boot deadline is 60 s).
    for step3 in [false, true] {
        let site = Site::new();
        let clock = ScriptClock::new(&site.clock);
        let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(60), None);
        schedule_delayed_ack(&mut owner);
        clock.reset_counts();
        let base = site.clock.sample().unwrap();
        let (due_boot, due_awake) = owner.due();
        assert_eq!(
            due_awake.unwrap().checked_duration_since(base.awake),
            Some(Duration::from_millis(100))
        );
        assert!(
            due_boot.unwrap().checked_duration_since(base.boot).unwrap() >= Duration::from_secs(50)
        );
        let just_under = Duration::from_millis(90) + Duration::from_nanos(1);
        if step3 {
            clock.push_sample(SampleStep::Override(Ok(base)));
            clock.push_sample(SampleStep::Advance(just_under));
        } else {
            site.advance(just_under);
        }
        assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
        assert_eq!(owner.io.wait_calls, 0);
        assert_eq!(clock.waits(), usize::from(!step3));
        assert_eq!(clock.samples(), 2);
    }

    // 2. Only boot due under 10 ms (5 s boot deadline; awake heard is >= 12 s).
    for step3 in [false, true] {
        let site = Site::new();
        let clock = ScriptClock::new(&site.clock);
        let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(5), None);
        let base = site.clock.sample().unwrap();
        let (due_boot, due_awake) = owner.due();
        let boot_rem = due_boot.unwrap().checked_duration_since(base.boot).unwrap();
        let awake_rem = due_awake
            .unwrap()
            .checked_duration_since(base.awake)
            .unwrap();
        assert_eq!(boot_rem, Duration::from_secs(5));
        assert!(awake_rem >= Duration::from_secs(10));
        let advance =
            boot_rem.checked_sub(Duration::from_millis(10)).unwrap() + Duration::from_nanos(1);
        if step3 {
            clock.push_sample(SampleStep::Override(Ok(base)));
            clock.push_sample(SampleStep::Advance(advance));
        } else {
            site.advance(advance);
        }
        assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
        assert_eq!(owner.io.wait_calls, 0);
        assert_eq!(clock.waits(), usize::from(!step3));
        assert_eq!(clock.samples(), 2);
    }

    // 3. Only current set is near in Step 3: saved dues stay > 10 s away while
    // Acceptor::tick adds a 1 s boot wait due during Step 1.
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(60), None);
    let _ = owner.acceptor.tick(None);
    let base = site.clock.sample().unwrap();
    let (saved_boot, saved_awake) = owner.due();
    assert!(
        saved_boot
            .unwrap()
            .checked_duration_since(base.boot)
            .unwrap()
            >= Duration::from_secs(50)
    );
    assert!(
        saved_awake
            .unwrap()
            .checked_duration_since(base.awake)
            .unwrap()
            >= Duration::from_secs(10)
    );
    clock.push_sample(SampleStep::Override(Ok(base)));
    clock.push_sample(SampleStep::Advance(Duration::from_millis(991)));
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 0);
    assert_eq!(clock.waits(), 0);
    assert_eq!(clock.samples(), 2);
}

#[test]
fn step2_and_step3_exact_10ms_boundary_admits_socket_wait() {
    // Exact 10 ms boundary admits the socket wait (both awake-only and boot-only).
    for (boot_only, step3) in [(false, false), (false, true), (true, false), (true, true)] {
        let site = Site::new();
        let clock = ScriptClock::new(&site.clock);
        let dur = if boot_only {
            Duration::from_secs(5)
        } else {
            Duration::from_secs(60)
        };
        let (mut owner, cancel) = live_handed(&site, &clock, true, dur, None);
        if !boot_only {
            schedule_delayed_ack(&mut owner);
            clock.reset_counts();
        }
        let base = site.clock.sample().unwrap();
        let advance = if boot_only {
            Duration::from_secs(5)
                .checked_sub(Duration::from_millis(10))
                .unwrap()
        } else {
            Duration::from_millis(90)
        };
        if step3 {
            clock.push_sample(SampleStep::Override(Ok(base)));
            clock.push_sample(SampleStep::Advance(advance));
        } else {
            site.advance(advance);
        }
        owner.io.wait_results.push_back(Ok(WaitRead::TimedOut));
        assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
        assert_eq!(owner.io.wait_calls, 1);
        assert_eq!(clock.waits(), 0);
    }
}

#[test]
fn step3_lab_cutoff_and_failed_fresh_sample_skip_waiting() {
    // Lab cutoff on the fresh sample (Sample #2) stops before wait_read.
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, cancel) = live_handed(
        &site,
        &clock,
        true,
        Duration::from_secs(60),
        Some(Duration::from_millis(50)),
    );
    let base = site.clock.sample().unwrap();
    clock.push_sample(SampleStep::Override(Ok(base)));
    clock.push_sample(SampleStep::Advance(Duration::from_millis(50)));
    stopped(
        || {
            let _ = owner.poll(cancel.as_ref());
        },
        SendCutoff::Mark,
    );
    assert_eq!(owner.io.wait_calls, 0);
    assert_eq!(clock.waits(), 0);

    // Failed fresh sample (Sample #2) returns ClockFailed, stages fault, no wait.
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(60), None);
    let base = site.clock.sample().unwrap();
    clock.push_sample(SampleStep::Override(Ok(base)));
    clock.push_sample(SampleStep::Override(Err(ClockError::new(
        ironafs_time::ClockKind::Boot,
    ))));
    assert_eq!(owner.poll(cancel.as_ref()), Err(NotSentCause::ClockFailed));
    assert_eq!(owner.io.wait_calls, 0);
    assert_eq!(clock.waits(), 0);
    assert!(owner.active.as_ref().unwrap().outcome.is_some());
}

#[test]
fn step5_consecutive_timeouts_ask_socket_twice_with_checks_and_cancel_between_them() {
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(60), None);

    owner.io.wait_results.push_back(Ok(WaitRead::TimedOut));
    owner.io.wait_results.push_back(Ok(WaitRead::TimedOut));

    // First timeout leaves pacing clear.
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 1);
    assert_eq!(clock.waits(), 0);
    assert_eq!(clock.samples(), 2);
    assert!(!owner.read_wait.pace_next);

    // Second consecutive timeout asks the socket again, taking fresh Step 1
    // and Step 3 samples (and running cancel + due checks) in between.
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 2);
    assert_eq!(clock.waits(), 0);
    assert_eq!(clock.samples(), 4);
    assert!(!owner.read_wait.pace_next);

    // A cancel set after TimedOut wins immediately before another poll.
    cancel.fire();
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 2);
    assert_eq!(clock.waits(), 0);
    assert_eq!(clock.samples(), 4);

    // A due moving under 10 ms after TimedOut takes the clock wait instead.
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(60), None);
    schedule_delayed_ack(&mut owner);
    clock.reset_counts();
    owner.io.wait_results.push_back(Ok(WaitRead::TimedOut));
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 1);
    assert!(!owner.read_wait.pace_next);
    site.advance(Duration::from_millis(91));
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 1);
    assert_eq!(clock.waits(), 1);
}

#[test]
fn step2_and_step3_saved_only_near_due_blocks_socket_wait() {
    // Tick replaces an unexpired near saved boot due (Acceptor's 1 s wait
    // window) with a new 1 s wait far away when awake steps back without
    // changing boot doubt, isolating the saved margin from the current pair.
    for step3 in [false, true] {
        let site = Site::new();
        let clock = ScriptClock::new(&site.clock);
        let (mut owner, cancel) = live_handed(&site, &clock, true, Duration::from_secs(60), None);
        let t0 = site.clock.sample().unwrap();
        let _ = owner.acceptor.tick(None);
        let _ = owner.acceptor.tick(Some(t0));

        // Step 2 case: saved_boot = 1_000 ms is 9 ms away at arrival (991 ms).
        // Step 3 case: saved_boot = 1_000 ms is 20 ms away at arrival (980 ms),
        // then 9 ms away at fresh (991 ms).
        let start_ms = if step3 { 980 } else { 991 };
        site.advance(Duration::from_millis(start_ms));
        let last = site.clock.sample().unwrap();
        let _ = owner.acceptor.tick(Some(last));
        clock.reset_counts();

        let (saved_boot, _) = owner.due();
        assert_eq!(
            saved_boot.unwrap().checked_duration_since(t0.boot),
            Some(Duration::from_secs(1))
        );

        let mut arrival = last;
        arrival.awake = AwakeInstant::from_nanos(last.awake.as_nanos() - 1);
        clock.push_sample(SampleStep::Override(Ok(arrival)));
        if step3 {
            let mut fresh = arrival;
            fresh.boot = BootInstant::from_nanos(t0.boot.as_nanos() + 991_000_000);
            fresh.awake = AwakeInstant::from_nanos(t0.awake.as_nanos() + 991_000_000);
            clock.push_sample(SampleStep::Override(Ok(fresh)));
        }

        assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
        // Current due was pushed to arrival.boot + 1 s (far away), while saved
        // boot due stayed at t0 + 1 s (< 10 ms at the tested sample).
        let (current_boot, _) = owner.due();
        assert!(
            current_boot
                .unwrap()
                .checked_duration_since(arrival.boot)
                .unwrap()
                >= Duration::from_millis(900)
        );
        assert_eq!(owner.io.wait_calls, 0);
        assert_eq!(clock.waits(), usize::from(!step3));
        assert_eq!(clock.samples(), 2);
    }
}

fn resend_call<'a>(
    site: &'a Site,
    clock: &'a ScriptClock<'a>,
) -> (Owner<'a, WaitSocket<'a>>, Arc<Flag>) {
    let (mut owner, cancel) = queued_call(site, clock, true, Duration::from_secs(20), None);
    select_resend(&mut owner, b"read", Duration::from_secs(10));
    assert!(owner.turn());
    clock.reset_counts();
    (owner, cancel)
}

#[test]
fn scheduled_resend_stops_sponsored_receive_before_a_queued_reply() {
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, _) = resend_call(&site, &clock);
    let reply = reply_to(&owner.io.socket.0[0], b"ok");
    owner.io.reads.push_back(Io::Accepted((
        Received {
            len: reply.len(),
            cut: false,
            local: LOCAL,
            peer: Peer(FILE.into()),
        },
        reply,
    )));
    clock.push_sample(SampleStep::Advance(Duration::from_millis(999)));
    clock.push_sample(SampleStep::Advance(Duration::from_millis(1)));
    assert!(!owner.turn());
    assert_eq!(owner.io.reads.len(), 1);
    assert_eq!(owner.outgoing_counts().request_retransmits, 0);
    owner.turn();
    assert!(owner.io.reads.is_empty());
    assert_eq!(owner.outgoing_counts().request_retransmits, 1);
    assert_eq!(&*owner.take().unwrap().unwrap().reply.bytes, b"ok");
}

#[test]
fn resend_due_uses_both_socket_wait_samples_and_ready_work_never_waits() {
    for delayed_sample in [false, true] {
        let site = Site::new();
        let clock = ScriptClock::new(&site.clock);
        let (mut owner, cancel) = resend_call(&site, &clock);
        let near = Duration::from_millis(991);
        if delayed_sample {
            clock.push_sample(SampleStep::Advance(Duration::ZERO));
            clock.push_sample(SampleStep::Advance(near));
        } else {
            site.advance(near);
        }
        assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
        assert_eq!(owner.io.wait_calls, 0);
        assert_eq!(clock.waits(), usize::from(!delayed_sample));
        assert_eq!(owner.outgoing_counts().request_retransmits, 0);
    }

    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, cancel) = resend_call(&site, &clock);
    site.advance(Duration::from_secs(1));
    let now = site.clock.sample().unwrap();
    owner.step(ironafs_rx::machine::Input::Tick, Some(now));
    assert_eq!(
        owner.machine.due().1,
        now.awake.checked_add(Duration::from_secs(9))
    );
    assert_eq!(owner.poll(cancel.as_ref()), Ok(()));
    assert_eq!(owner.io.wait_calls, 0);
    assert_eq!(clock.waits(), 0);
    owner.turn();
    assert_eq!(owner.outgoing_counts().request_retransmits, 1);
}

#[test]
fn owner_resend_cadence_survives_suspend_but_boot_deadline_wins() {
    use ironafs_rx::{NoReplyCause, RpcError};

    for suspended in [5, 25] {
        let site = Site::new();
        let clock = ScriptClock::new(&site.clock);
        let (mut owner, _) = resend_call(&site, &clock);
        site.advance(Duration::from_millis(500));
        site.clock.suspend(Duration::from_secs(suspended)).unwrap();
        owner.turn();
        assert_eq!(owner.outgoing_counts().request_retransmits, 0);
        if suspended == 5 {
            site.advance(Duration::from_millis(500));
            owner.turn();
            assert_eq!(owner.outgoing_counts().request_retransmits, 1);
            assert_eq!(site.clock.boot().unwrap().as_nanos(), 6_000_000_000);
        } else {
            assert_eq!(
                owner.take().unwrap().unwrap_err(),
                crate::CallError::Rpc(RpcError::NoReply(NoReplyCause::Deadline)),
            );
        }
    }
}

#[test]
fn bc8_seeded_receipt_before_rto_avoids_resends() {
    for seed in 0..8 {
        let mut site = Site::new();
        site.clock = SeededClock::from_seed(seed);
        let clock = ScriptClock::new(&site.clock);
        let (mut owner, _) = resend_call(&site, &clock);
        site.advance(Duration::from_millis(17 + seed * 123));
        schedule_delayed_ack(&mut owner);
        site.advance(Duration::from_secs(1));
        owner.turn();
        let mut reply = reply_to(&owner.io.socket.0[0], b"b");
        reply[15] = 2;
        owner.io.reads.push_back(Io::Accepted((
            Received {
                len: reply.len(),
                cut: false,
                local: LOCAL,
                peer: Peer(FILE.into()),
            },
            reply,
        )));
        owner.turn();
        assert_eq!(
            owner.outgoing_counts().request_retransmits,
            0,
            "seed {seed}"
        );
        assert_eq!(&*owner.take().unwrap().unwrap().reply.bytes, b"ab");
    }
}

#[test]
fn sponsored_default_receive_keeps_its_sample_sequence() {
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, _) = live_handed(&site, &clock, true, Duration::from_secs(20), None);
    let reply = reply_to(&owner.io.socket.0[0], b"ok");
    owner.io.reads.push_back(Io::Accepted((
        Received {
            len: reply.len(),
            cut: false,
            local: LOCAL,
            peer: Peer(FILE.into()),
        },
        reply,
    )));
    owner.turn();
    assert_eq!(clock.samples(), 2);
    assert_eq!(&*owner.take().unwrap().unwrap().reply.bytes, b"ok");
}

#[test]
fn sponsored_receive_yields_when_rto_elapses_during_the_socket_call() {
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, _) = resend_call(&site, &clock);
    let reply = reply_to(&owner.io.socket.0[0], b"ok");
    owner.io.reads.push_back(Io::Error(ErrorKind::Interrupted));
    owner.io.reads.push_back(Io::Accepted((
        Received {
            len: reply.len(),
            cut: false,
            local: LOCAL,
            peer: Peer(FILE.into()),
        },
        reply,
    )));
    clock.push_sample(SampleStep::Advance(Duration::from_millis(998)));
    clock.push_sample(SampleStep::Advance(Duration::ZERO));
    clock.push_sample(SampleStep::Advance(Duration::from_millis(2)));
    assert!(!owner.turn());
    assert_eq!(clock.samples(), 3);
    assert_eq!(owner.io.reads.len(), 1);
    owner.turn();
    assert_eq!(owner.outgoing_counts().request_retransmits, 1);
    assert_eq!(&*owner.take().unwrap().unwrap().reply.bytes, b"ok");
}

#[test]
fn typed_call_keeps_only_its_request_until_the_first_reply() {
    use ironafs_budget::Account;
    use ironafs_proto::{Procedure, fs::FetchStatus};

    let fid = FileId {
        volume: VolumeId(19),
        vnode: Vnode(4),
        uniquifier: Uniquifier(12),
    };
    let request = FetchStatus::new(fid).unwrap().encode().unwrap();
    let mut ordinary = Vec::new();
    for typed in [false, true] {
        let site = Site::new();
        let clock = ScriptClock::new(&site.clock);
        let account = Account::new(ironafs_budget::PROCESS_BYTES);
        let mut owner = site
            .owner_with(WaitSocket::new(true))
            .with_safety(&account)
            .unwrap();
        owner.clock = &clock;
        let conn = owner
            .open(
                Server::File,
                Peer(FILE.into()),
                ironafs_rx::ServiceId(1),
                &ironafs_rx::NullClass,
            )
            .unwrap();
        let fixed = account.reserved();
        let call = crate::Call {
            bytes: &request,
            request_cap: request.len(),
            ..site.read(conn, Server::File, Duration::from_secs(20))
        };
        if typed {
            owner
                .begin_call(call, Some(Procedure::FetchStatus), None)
                .unwrap();
        } else {
            owner.begin(call).unwrap();
        }
        clock.reset_counts();
        assert!(owner.turn());
        assert_eq!(clock.samples(), if typed { 5 } else { 3 });
        assert_eq!(
            account.reserved() - fixed,
            if typed { request.len() } else { 0 }
        );
        assert_eq!(request.len(), 16);
        site.advance(Duration::from_millis(50));
        assert_eq!(account.reserved() - fixed, if typed { 16 } else { 0 });

        clock.reset_counts();
        finish_page_read(&mut owner);
        assert_eq!(clock.samples(), if typed { 5 } else { 4 });
        assert_eq!(clock.waits(), 0);
        assert_eq!(account.reserved(), fixed);
        assert_eq!(owner.outgoing_counts().request_retransmits, 0);
        if typed {
            assert_eq!(owner.io.socket.0, ordinary);
        } else {
            ordinary = owner.io.socket.0.clone();
        }
    }
}

#[test]
fn raw_begin_and_fetch_cannot_select_resends_by_opcode() {
    let site = Site::new();
    let bytes = 132_u32.to_be_bytes();
    for fetch in [false, true] {
        let mut owner = site.owner();
        let conn = crate::owner::tests::open(&mut owner, Server::File);
        let call = crate::Call {
            bytes: &bytes,
            ..site.read(conn, Server::File, Duration::from_secs(2))
        };
        if fetch {
            assert!(matches!(
                owner.fetch(call),
                Err(crate::CallError::Rpc(ironafs_rx::RpcError::NoReply(
                    ironafs_rx::NoReplyCause::Deadline
                )))
            ));
        } else {
            owner.begin(call).unwrap();
            owner.turn();
            site.advance(Duration::from_secs(1));
            owner.turn();
            site.advance(Duration::from_secs(1));
            owner.turn();
            assert!(matches!(
                owner.take().unwrap(),
                Err(crate::CallError::Rpc(ironafs_rx::RpcError::NoReply(
                    ironafs_rx::NoReplyCause::Deadline
                )))
            ));
        }
        assert_eq!(owner.io.0.len(), 1);
        assert_eq!(owner.outgoing_counts().request_retransmits, 0);
    }
}

#[test]
fn sponsored_failed_reply_stamp_counts_once_and_can_exhaust_the_fence() {
    for exhausted in [false, true] {
        let observations = [false, true].map(|resend| {
            let site = Site::new();
            let clock = ScriptClock::new(&site.clock);
            let (mut owner, _) = if resend {
                resend_call(&site, &clock)
            } else {
                live_handed(&site, &clock, true, Duration::from_secs(20), None)
            };
            let before = if exhausted { u64::MAX } else { owner.count };
            owner.count = before;
            let reply = reply_to(&owner.io.socket.0[0], b"ok");
            owner.io.reads.push_back(Io::Accepted((
                Received {
                    len: reply.len(),
                    cut: false,
                    local: LOCAL,
                    peer: Peer(FILE.into()),
                },
                reply,
            )));
            for _ in 0..=usize::from(resend) {
                clock.push_sample(SampleStep::Advance(Duration::ZERO));
            }
            clock.push_sample(SampleStep::Override(Err(ClockError::new(
                ironafs_time::ClockKind::Boot,
            ))));
            owner.turn();
            (owner.count, owner.veto, owner.take().unwrap().unwrap_err())
        });
        assert_eq!(observations[0], observations[1]);
        assert_eq!(observations[0].0, if exhausted { u64::MAX } else { 1 });
        assert_eq!(observations[0].1, exhausted);
    }
}

#[test]
fn crossed_reply_releases_room_before_the_replacement_start() {
    use ironafs_budget::{Account, PROCESS_BYTES};
    use ironafs_proto::Procedure;

    let site = Site::new();
    let account = Account::new(PROCESS_BYTES);
    let mut owner = site
        .owner_with(WaitSocket::new(false))
        .with_safety(&account)
        .unwrap();
    let connection = owner
        .open(
            Server::File,
            Peer(FILE.into()),
            ironafs_rx::ServiceId(1),
            &ironafs_rx::NullClass,
        )
        .unwrap();
    let _pressure = account
        .reserve(account.ceiling() - account.reserved() - 4)
        .unwrap();
    owner
        .begin_call(
            site.read(connection, Server::File, Duration::from_secs(20)),
            Some(Procedure::FetchStatus),
            None,
        )
        .unwrap();
    owner.turn();
    let bytes = reply_to(&owner.io.socket.0[0], b"page");
    owner.io.reads.push_back(Io::Accepted((
        Received {
            len: bytes.len(),
            cut: false,
            local: LOCAL,
            peer: Peer(FILE.into()),
        },
        bytes,
    )));
    owner.turn();
    assert_eq!(account.reserved(), account.ceiling());
    assert!(owner.advance_count());
    assert!(owner.take().is_none());
    assert!(owner.active.as_ref().unwrap().outcome.is_none());
    owner.turn();
    assert_eq!(
        owner.io.socket.0.len(),
        3,
        "request, completion ACK and replacement DATA"
    );
    assert_eq!(&owner.io.socket.0[2][8..12], &2_u32.to_be_bytes());
}

#[test]
fn lost_replies_and_receipt_then_silence_end_without_a_replacement_call() {
    use ironafs_rx::{
        NoReplyCause, RpcError,
        packet::{Header, OutgoingAck, PACKET_MAX, SendHeader, encode_ack},
    };

    let observations = [false, true].map(|receipt| {
        let site = Site::new();
        let clock = ScriptClock::new(&site.clock);
        let (mut owner, _) = resend_call(&site, &clock);
        let sequence = owner.sequence;
        if receipt {
            let head = Header::decode(owner.io.socket.0[0].first_chunk().unwrap()).unwrap();
            let mut ack = [0; PACKET_MAX];
            let len = encode_ack(
                SendHeader {
                    epoch: head.epoch,
                    connection: head.connection,
                    call: head.call,
                    serial: 1,
                    service: head.service,
                },
                OutgoingAck::Delay { first_packet: 2 },
                &mut ack,
            )
            .unwrap();
            ack[21] &= !1;
            owner.io.reads.push_back(Io::Accepted((
                Received {
                    len,
                    cut: false,
                    local: LOCAL,
                    peer: Peer(FILE.into()),
                },
                ack[..len].to_vec(),
            )));
            owner.turn();
        }
        for seconds in [1, 2, 4, 3] {
            site.advance(Duration::from_secs(seconds));
            owner.turn();
        }
        let verdict = owner.take().and_then(Result::err);
        let same_call = owner
            .io
            .socket
            .0
            .iter()
            .all(|bytes| bytes[8..12] == owner.io.socket.0[0][8..12]);
        (
            verdict,
            owner.sequence - sequence,
            owner.outgoing_counts().request_retransmits,
            same_call,
        )
    });
    let timeout = crate::CallError::Rpc(RpcError::NoReply(NoReplyCause::PeerLost));
    assert_eq!(
        observations,
        [
            (Some(timeout.clone()), 0, 3, true),
            (Some(timeout), 0, 0, true)
        ]
    );
}

#[test]
fn sponsored_data_crossing_rto_drains_its_ack_before_the_abort() {
    let site = Site::new();
    let clock = ScriptClock::new(&site.clock);
    let (mut owner, _) = resend_call(&site, &clock);
    let request = &owner.io.socket.0[0];
    let mut data = reply_to(request, b"a");
    data[21] = 2; // Nonfinal DATA that requests an immediate ACK.
    let mut abort = reply_to(request, &(-9_i32).to_be_bytes());
    abort[12..16].fill(0);
    abort[20] = 4;
    abort[21] = 0;
    for bytes in [data, abort] {
        owner.io.reads.push_back(Io::Accepted((
            Received {
                len: bytes.len(),
                cut: false,
                local: LOCAL,
                peer: Peer(FILE.into()),
            },
            bytes,
        )));
    }
    clock.push_sample(SampleStep::Advance(Duration::from_millis(998)));
    clock.push_sample(SampleStep::Advance(Duration::ZERO));
    clock.push_sample(SampleStep::Advance(Duration::from_millis(2)));
    assert!(!owner.turn());
    assert_eq!(owner.io.reads.len(), 1, "return before consuming the ABORT");
    assert_eq!(clock.samples(), 3);
    owner.turn();
    assert!(owner.io.reads.is_empty());
    assert_eq!(owner.io.socket.0.len(), 2);
    assert_eq!(owner.io.socket.0[1][20], 2);
    assert_eq!(owner.io.socket.0[1][44], 1);
    assert!(matches!(
        owner.take().unwrap(),
        Err(crate::CallError::Rpc(ironafs_rx::RpcError::Aborted {
            code: -9,
            ..
        }))
    ));
    assert_eq!(owner.outgoing_counts().request_retransmits, 0);
}

#[test]
fn required_storage_refusals_preserve_handoff_and_do_not_mark_the_peer() {
    use ironafs_budget::{Account, PROCESS_BYTES};
    use ironafs_proto::Procedure;
    use ironafs_rx::{NoReplyCause, RpcError};

    for sent in [false, true] {
        let site = Site::new();
        let account = Account::new(PROCESS_BYTES);
        let mut owner = site
            .owner_with(WaitSocket::new(false))
            .with_safety(&account)
            .unwrap();
        let connection = owner
            .open(
                Server::File,
                Peer(FILE.into()),
                ironafs_rx::ServiceId(1),
                &ironafs_rx::NullClass,
            )
            .unwrap();
        let call = site.read(connection, Server::File, Duration::from_secs(5));
        let room = if sent { call.bytes.len() } else { 0 };
        let before = owner.count;
        let _pressure = account
            .reserve(account.ceiling() - account.reserved() - room)
            .unwrap();
        owner
            .begin_call(
                crate::Call {
                    reply_cap: 16,
                    ..call
                },
                Some(Procedure::FetchStatus),
                None,
            )
            .unwrap();
        owner.turn();
        if sent {
            let reply = reply_to(&owner.io.socket.0[0], b"too much room");
            owner.io.reads.push_back(Io::Accepted((
                Received {
                    len: reply.len(),
                    cut: false,
                    local: LOCAL,
                    peer: Peer(FILE.into()),
                },
                reply,
            )));
            owner.turn();
        }
        let error = if sent {
            RpcError::NoReply(NoReplyCause::Resource)
        } else {
            RpcError::NotSent(NotSentCause::Resource)
        };
        assert_eq!(
            owner.take().unwrap().unwrap_err(),
            crate::CallError::Rpc(error)
        );
        assert_eq!(owner.count, before);
        assert_ne!(owner.machine.is_open(connection), sent);
        assert_eq!(owner.io.socket.0.len(), usize::from(sent));
    }
}
