// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! World observations from the direct driver, owner and scripted peers.

use std::collections::BTreeMap;

use ironafs_time::{
    AwakeInstant, BootInstant, ClockError, ClockKind, Deadline, Stamp, Waited, WallTime, Watch,
};

use ironafs_proto::VolumeId;

use super::*;

use ironafs_test_support::mount_journal::{
    Datagram as JournalPacket, Observation, Receive, ResultCode, check,
};

const READ: u64 = 4;
const FILE: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scenario {
    Clean,
    Results,
    ArrivalOverflow,
    Arrival { handle: bool, action: ArrivalAction },
    Deadline,
    Gap,
    LegacyRefusal { expires: bool },
    Doubt,
    ClockFailure,
    Break,
    Signal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArrivalAction {
    Stop {
        sample: u8,
        expired: bool,
    },
    Overflow {
        stop_sample: Option<u8>,
        fault_on_close: bool,
    },
    Fault {
        sample: u8,
    },
}

impl Scenario {
    fn arrival_target(self) -> Option<u64> {
        match self {
            Self::Arrival { handle, .. } => Some(if handle { READ } else { 2 }),
            _ => None,
        }
    }
}

#[derive(Default)]
struct Journal {
    trace: Vec<Observation>,
    active: Option<u64>,
    calls: BTreeMap<u64, Vec<(u32, u32, u32, u32)>>,
    checks: BTreeMap<u64, usize>,
    opcodes: BTreeMap<u64, u32>,
    entered: bool,
    arrival_samples: Option<u8>,
    after_empty: Option<u8>,
    clock_action: bool,
    legacy_deadline: Option<BootInstant>,
    break_queued: bool,
    stopped: Option<StopCause>,
    handles: usize,
    nodes: usize,
    runner_dropped: Option<(usize, usize, usize)>,
}

impl Journal {
    fn boundary(&mut self, observed: Submission) {
        match observed {
            Submission::CoreEntered => {
                self.entered = true;
                self.trace.push(Observation::CoreEntered);
            }
            Submission::Checking => {
                self.trace.push(Observation::Checking);
                if let Some(id) = self.active {
                    let checks = self.checks.entry(id).or_default();
                    *checks += 1;
                    assert_eq!(*checks, 1, "request {id}");
                }
            }
            Submission::Stopped(cause) => {
                if self
                    .stopped
                    .is_none_or(|prior| cause.terminal() && !prior.terminal())
                {
                    self.stopped = Some(cause);
                    self.trace.push(if cause.terminal() {
                        Observation::TerminalStop
                    } else {
                        Observation::Stop
                    });
                }
            }
            Submission::Claim => self.trace.push(Observation::Claimed),
            Submission::ErrorClaim => self.trace.push(Observation::ErrorClaimed),
            Submission::TimeoutClaim => self.trace.push(Observation::TimeoutClaimed),
            Submission::Forgot(..) | Submission::Settled(_) => {}
            Submission::RunnerDropped => {
                assert!(self.stopped.is_some());
                let counts = (self.trace.len(), self.handles, self.nodes);
                assert!(self.runner_dropped.replace(counts).is_none());
            }
        }
    }
}

struct JournalClock<'a> {
    clock: SeededClock,
    journal: &'a Mutex<Journal>,
    scenario: Scenario,
    stop: &'a Flag,
}

impl JournalClock<'_> {
    fn approach_legacy_deadline(&self, journal: &Journal, event: Submission) {
        if matches!(self.scenario, Scenario::LegacyRefusal { .. }) && journal.active == Some(READ) {
            let remaining = match event {
                Submission::CoreEntered => Duration::from_millis(500),
                Submission::Checking => Duration::from_nanos(2),
                _ => return,
            };
            let boot = self.clock.boot().unwrap();
            let deadline = journal.legacy_deadline.unwrap();
            let near = deadline
                .checked_duration_since(boot)
                .unwrap()
                .checked_sub(remaining)
                .unwrap();
            self.clock.advance(near).unwrap();
        }
    }

    fn world(&self, journal: &mut Journal) {
        journal.trace.push(
            self.clock
                .sample()
                .map_or(Observation::WorldSampleFailed, Observation::WorldSample),
        );
    }

    fn after_sample(&self, journal: &mut Journal) {
        let Some(left) = journal.after_empty.as_mut() else {
            return;
        };
        *left -= 1;
        if *left != 0 {
            return;
        }
        journal.after_empty = None;
        journal.clock_action = true;
        match self.scenario {
            Scenario::Deadline => self.clock.advance(Duration::from_secs(20)).unwrap(),
            Scenario::LegacyRefusal { expires } => self
                .clock
                .advance(Duration::from_nanos(if expires { 2 } else { 1 }))
                .unwrap(),
            Scenario::Gap => self.clock.advance(Duration::from_secs(1)).unwrap(),
            Scenario::Doubt => self
                .clock
                .regress(ClockKind::Boot, Duration::from_millis(1))
                .unwrap(),
            Scenario::ClockFailure => self.clock.set_failing(ClockKind::Boot, true),
            Scenario::Clean
            | Scenario::Results
            | Scenario::ArrivalOverflow
            | Scenario::Arrival { .. }
            | Scenario::Break
            | Scenario::Signal => (),
        }
    }
}

impl Clock for JournalClock<'_> {
    fn boot(&self) -> Result<BootInstant, ClockError> {
        self.clock.boot()
    }

    fn awake(&self) -> Result<AwakeInstant, ClockError> {
        self.clock.awake()
    }

    fn wall(&self) -> Result<WallTime, ClockError> {
        self.clock.wall()
    }

    fn sample(&self) -> Result<Stamp, ClockError> {
        let mut journal = lock(self.journal);
        let mut sample = self.clock.sample();
        match journal.arrival_samples.take() {
            Some(0) => match self.scenario {
                Scenario::Arrival {
                    action: ArrivalAction::Fault { .. },
                    ..
                } => {
                    sample = Err(ClockError::new(ClockKind::Boot));
                }
                Scenario::Arrival { action, .. } => {
                    if matches!(action, ArrivalAction::Stop { expired: true, .. }) {
                        self.clock.suspend(Duration::from_secs(21)).unwrap();
                    }
                    self.stop.fire();
                    journal.trace.push(Observation::WorldStop);
                }
                _ => {}
            },
            Some(left) => journal.arrival_samples = Some(left - 1),
            None => {}
        }
        if sample.is_err() && self.scenario == Scenario::ClockFailure {
            self.clock.set_failing(ClockKind::Boot, false);
        }
        journal
            .trace
            .push(sample.map_or(Observation::OwnerSampleFailed, Observation::Sample));
        self.after_sample(&mut journal);
        sample
    }

    fn wait(&self, signal: &dyn Watch, deadline: &Deadline, cancel: &dyn Watch) -> Waited {
        let result = self.clock.wait(signal, deadline, cancel);
        lock(self.journal).trace.push(Observation::Wait(result));
        result
    }
}

struct JournalLink<'a> {
    models: Option<ModelLink>,
    clock: &'a JournalClock<'a>,
}

fn packet(peer: Peer, bytes: &[u8], cut: bool) -> Receive {
    let mut packet = JournalPacket::new(peer.0, bytes.to_vec());
    packet.cut = cut;
    Receive::Packet(packet)
}

impl Datagram for JournalLink<'_> {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        let mut journal = lock(self.clock.journal);
        self.clock.world(&mut journal);
        let result = self.models.as_mut().unwrap().receive(bytes);
        let observation = match result {
            Io::Accepted(input) => {
                Observation::Input(packet(input.peer, &bytes[..input.len], input.cut))
            }
            Io::WouldBlock => Observation::Empty,
            Io::Error(kind) => panic!("fixture socket error: {kind:?}"),
        };
        if matches!(result, Io::WouldBlock)
            && journal.active == Some(READ)
            && journal.checks.contains_key(&READ)
            && !journal.clock_action
            && matches!(
                self.clock.scenario,
                Scenario::Deadline
                    | Scenario::Gap
                    | Scenario::Doubt
                    | Scenario::ClockFailure
                    | Scenario::LegacyRefusal { .. }
            )
        {
            // Let the receive bracket and the drain's last sample complete.
            // The next sample is the fresh sample for publication.
            journal.after_empty = Some(2);
        }
        journal.trace.push(observation);
        result
    }

    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()> {
        let models = self.models.as_mut().unwrap();
        let mut journal = lock(self.clock.journal);
        if self.clock.scenario == Scenario::Break
            && journal.active == Some(READ)
            && !journal.break_queued
            && is_fetch(bytes)
        {
            // The planning status is complete. Queue the break while DATA is
            // waiting for a retry, before the request reaches the server.
            journal.break_queued = true;
            let bytes = claim_break_packet();
            journal
                .trace
                .push(Observation::Queued(packet(peer, &bytes, false)));
            models.queue_input(peer, bytes);
            return Io::WouldBlock;
        }
        let previous = models.queued_packets().len();
        let result = models.send(local, peer, bytes);
        if result == Io::Accepted(()) {
            journal.trace.push(Observation::Sent);
        }
        if result == Io::Accepted(())
            && let Some(id) = journal.active
            && let Some((prefix, body)) = bytes.split_first_chunk::<HEADER_SIZE>()
            && let Ok(head) = Header::decode(prefix)
            && head.starts_incoming()
        {
            let opcode = u32::from_be_bytes(*body.first_chunk().unwrap());
            journal.calls.get_mut(&id).unwrap().push((
                head.epoch,
                head.connection,
                head.call,
                opcode,
            ));
            if peer == ENDPOINTS[1] {
                let version = if matches!(opcode, FETCH_STATUS | FETCH_DATA) {
                    let volume = VolumeId(u32::from_be_bytes(body[4..8].try_into().unwrap()));
                    let node = u32::from_be_bytes(body[8..12].try_into().unwrap());
                    models
                        .models()
                        .borrow()
                        .data_version(volume, node)
                        .unwrap_or(0)
                } else {
                    0
                };
                self.clock.world(&mut journal);
                journal
                    .trace
                    .push(Observation::Handed(id, u8::try_from(version).unwrap()));
            }
        }
        journal.trace.extend(
            models
                .queued_packets()
                .skip(previous)
                .map(|(peer, bytes)| Observation::Queued(packet(*peer, bytes, false))),
        );
        result
    }

    fn wait_mount(&mut self, _: i64) -> Result<WaitMount, io::ErrorKind> {
        Ok(device_hint(DEVICE_HINT))
    }
}

struct JournalDevice<'a> {
    script: Script,
    clock: &'a JournalClock<'a>,
}

impl Device for JournalDevice<'_> {
    fn receive(&self, bytes: &mut [u8]) -> io::Result<usize> {
        let size = self.script.receive(bytes)?;
        let mut journal = lock(self.clock.journal);
        if size == 0 {
            journal.boundary(Submission::Stopped(StopCause::DeviceEnd));
            return Ok(0);
        }
        let bytes = &bytes[..size];
        let id = word64(bytes, 8);
        if matches!(self.clock.scenario, Scenario::LegacyRefusal { .. }) && id == READ {
            let arrived = self.clock.clock.boot().unwrap();
            journal.legacy_deadline = arrived.checked_add(Duration::from_secs(20));
        }
        if let Scenario::Arrival { action, .. } = self.clock.scenario
            && self.clock.scenario.arrival_target() == Some(id)
        {
            journal.arrival_samples = match action {
                ArrivalAction::Stop { sample, .. } | ArrivalAction::Fault { sample } => {
                    Some(sample)
                }
                ArrivalAction::Overflow { stop_sample, .. } => {
                    let boot = self.clock.clock.boot().unwrap();
                    let near_end = BootInstant::from_nanos(u64::MAX - 10_000_000_000);
                    self.clock
                        .clock
                        .suspend(near_end.checked_duration_since(boot).unwrap())
                        .unwrap();
                    stop_sample
                }
            };
        }
        if self.clock.scenario == Scenario::ArrivalOverflow && id == 2 {
            let boot = self.clock.clock.boot().unwrap();
            self.clock
                .clock
                .suspend(Duration::from_nanos(u64::MAX - boot.as_nanos()))
                .unwrap();
        }
        self.clock.world(&mut journal);
        let opcode = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        let needs_reply = Opcode::from_u32(opcode).is_none_or(Opcode::needs_reply);
        journal.active = needs_reply.then_some(id);
        journal.entered = false;
        journal.opcodes.insert(id, opcode);
        journal.calls.insert(id, Vec::new());
        journal.checks.remove(&id);
        journal.trace.push(if needs_reply {
            Observation::Request(id)
        } else {
            Observation::NoReply(id)
        });
        Ok(size)
    }

    fn send(&self, reply: &[u8]) -> io::Result<usize> {
        self.clock.world(&mut lock(self.clock.journal));
        let result = self.script.send(reply);
        let mut journal = lock(self.clock.journal);
        let id = word64(reply, 8);
        let status = i32::from_le_bytes(reply[4..8].try_into().unwrap());
        let opcode = journal.opcodes.get(&id).copied();
        let opcode = opcode.and_then(Opcode::from_u32);
        let code = journal.result(opcode, status, reply.get(16).copied());
        let accepted = result.as_ref().is_ok_and(|n| *n == reply.len());
        if journal.active == Some(id) {
            journal.active = None;
            match (accepted, status, opcode) {
                (true, 0, Some(Opcode::Lookup)) => journal.nodes += 1,
                (true, 0, Some(Opcode::Open)) => journal.handles += 1,
                _ => {}
            }
        }
        journal.trace.push(Observation::Write(id, code, accepted));
        result
    }
}

fn scenario_frames(scenario: Scenario) -> Vec<Vec<u8>> {
    let mut frames = vec![frame(1, 2, 1, b"one\0"), frame(14, 3, 2, &[0; 8])];
    if scenario == Scenario::Results {
        frames.extend([
            frame(15, READ, 2, &read_body(1, 64, 1)),
            frame(3, 5, 2, &[0; 16]),
            frame(1, 6, 1, b"absent\0"),
            frame(34, 7, 1, &[2, 0, 0, 0, 0, 0, 0, 0]),
            frame(17, 8, 1, &[]),
            frame(18, 9, 2, &release_body(1)),
            frame(15, 10, 2, &read_body(99, 0, 1)),
            frame(25, 11, 2, &[0; 24]),
            frame_for(1, 12, 1, UID + 1, b"one\0"),
        ]);
    } else if matches!(
        scenario,
        Scenario::ArrivalOverflow | Scenario::Arrival { handle: false, .. }
    ) {
        frames.truncate(1);
    } else if matches!(scenario, Scenario::Arrival { handle: true, .. }) {
        frames.push(frame(15, READ, 2, &read_body(1, 0, 1)));
    } else if matches!(scenario, Scenario::LegacyRefusal { .. }) {
        frames.push(frame(1, READ, 1, b"absent\0"));
    } else {
        frames.extend([
            frame(15, READ, 2, &read_body(1, 0, 1)),
            frame(15, 5, 2, &read_body(1, 0, 1)),
        ]);
    }
    frames
}

fn observe_real_loop(scenario: Scenario) -> Journal {
    let journal = Mutex::new(Journal::default());
    let stop = Arc::new(Flag::default());
    let clock = JournalClock {
        clock: SeededClock::from_seed(4),
        journal: &journal,
        scenario,
        stop: &stop,
    };
    let device = JournalDevice {
        script: Script::new(scenario_frames(scenario)),
        clock: &clock,
    };
    let mut models = Models::new().unwrap();
    models.put_version_in_file(FILE);
    let link = JournalLink {
        models: Some(ModelLink::new(models)),
        clock: &clock,
    };
    let cell = CellName::new(b"model.invalid").unwrap();
    let random = SeededRng::new(9);
    let observe = |event| {
        let mut journal = lock(&journal);
        clock.approach_legacy_deadline(&journal, event);
        if matches!(
            event,
            Submission::Claim | Submission::ErrorClaim | Submission::TimeoutClaim
        ) {
            clock.world(&mut journal);
        }
        if matches!(event, Submission::Checking)
            && scenario == Scenario::Signal
            && journal.active == Some(READ)
        {
            stop.fire();
            journal.trace.push(Observation::WorldStop);
        }
        journal.boundary(event);
    };
    with_owner(link, &cell, &clock, &random, |owner| {
        let owner = owner.with_allowed_endpoints(&ENDPOINTS);
        let mut owner = if scenario == Scenario::ArrivalOverflow {
            owner
        } else {
            owner.with_idle_service(stop.clone()).unwrap()
        };
        let mut runner = start(&mut owner, model_config(UID), None, &random).unwrap();
        runner.observe.0 = Some(&observe);
        if scenario == Scenario::ArrivalOverflow {
            run(&device, &mut runner).unwrap();
        } else {
            run_idle(&device, runner, |link| {
                link.models = None;
                if matches!(
                    link.clock.scenario,
                    Scenario::Arrival {
                        action: ArrivalAction::Overflow {
                            fault_on_close: true,
                            ..
                        },
                        ..
                    }
                ) {
                    link.clock.clock.set_failing(ClockKind::Boot, true);
                }
            })
            .unwrap();
        }
        Ok(())
    })
    .unwrap();

    if let Scenario::LegacyRefusal { expires } = scenario {
        let journal = lock(&journal);
        assert!(
            journal.clock_action,
            "{:?}",
            &journal.trace[journal.trace.len().saturating_sub(20)..]
        );
        assert_reply(
            &lock(&device.script.writes),
            READ,
            if expires { -110 } else { -2 },
            &[],
        );
    }
    journal.into_inner().unwrap()
}

#[test]
fn f92_real_loop_runs_the_models_checker_with_separate_request_calls_and_claims() {
    let journal = check_target(Scenario::Clean);
    assert_eq!(journal.active, None);
    assert!(
        journal
            .trace
            .iter()
            .take_while(|event| !matches!(event, Observation::Request(_)))
            .any(|event| matches!(event, Observation::Sent))
    );
    assert!(
        journal
            .trace
            .iter()
            .any(|event| matches!(event, Observation::Write(1, _, true)))
    );
    assert_eq!(
        journal.checks,
        BTreeMap::from([(2, 1), (3, 1), (4, 1), (5, 1)])
    );
    let mut seen = std::collections::BTreeSet::new();
    for (id, calls) in &journal.calls {
        if *id == 1 {
            assert_eq!(calls.as_slice(), []);
            continue;
        }
        assert!(
            !calls.is_empty(),
            "request {id} borrowed another request's calls"
        );
        for &(epoch, connection, call, _) in calls {
            assert!(
                seen.insert((epoch, connection, call)),
                "call repeated in request {id}"
            );
        }
    }
    assert_eq!(
        journal.calls[&4]
            .iter()
            .map(|&(_, _, _, opcode)| opcode)
            .collect::<Vec<_>>(),
        journal.calls[&5]
            .iter()
            .map(|&(_, _, _, opcode)| opcode)
            .collect::<Vec<_>>(),
    );
    let without_last_handoff: Vec<_> = journal
        .trace
        .iter()
        .filter(|event| !matches!(event, Observation::Handed(5, _)))
        .cloned()
        .collect();
    assert_eq!(
        check::check(&without_last_handoff),
        Err(check::Violation::StaleClaim(5))
    );
}

#[test]
fn f97d_runner_drop_follows_the_final_reply_without_resetting_wire_counts() {
    let journal = check_target(Scenario::Clean);
    // This witnesses the adapter's field-drop order after the actual writes.
    // The two counts describe wire replies, not the contents of the core tables.
    assert_eq!(journal.runner_dropped, Some((journal.trace.len(), 1, 1)));
    assert_eq!((journal.handles, journal.nodes), (1, 1));
}

fn check_target(scenario: Scenario) -> Journal {
    let journal = observe_real_loop(scenario);
    assert_eq!(check::check(&journal.trace), Ok(vec![]), "{scenario:?}");
    let statuses: Vec<_> = journal
        .trace
        .iter()
        .filter_map(|event| match event {
            Observation::Write(_, ResultCode::DeviceError(status), _) => Some(*status),
            Observation::Write(..) => Some(0),
            _ => None,
        })
        .collect();
    let expected: &[i32] = match scenario {
        Scenario::Clean => &[0, 0, 0, 0, 0],
        Scenario::Results => &[0, 0, 0, 0, 0, -2, -30, -95, 0, -116, 0, -13],
        Scenario::ArrivalOverflow => &[0, -110],
        Scenario::Arrival { handle, action } => {
            let mut expected = vec![0; if handle { 3 } else { 1 }];
            match action {
                ArrivalAction::Stop { expired: false, .. } => expected.push(-4),
                ArrivalAction::Stop { expired: true, .. }
                | ArrivalAction::Overflow {
                    fault_on_close: false,
                    ..
                } => expected.push(-110),
                ArrivalAction::Fault { .. }
                | ArrivalAction::Overflow {
                    fault_on_close: true,
                    ..
                } => {}
            }
            assert_eq!(statuses, expected, "{scenario:?}");
            return journal;
        }
        Scenario::Gap | Scenario::Break => &[0, 0, 0, -116, 0],
        Scenario::LegacyRefusal { expires: false } => &[0, 0, 0, -2],
        Scenario::LegacyRefusal { expires: true } => &[0, 0, 0, -110],
        Scenario::Deadline | Scenario::Doubt => &[0, 0, 0, -110, 0],
        Scenario::ClockFailure => &[0, 0, 0],
        Scenario::Signal => &[0, 0, 0, -4],
    };
    assert_eq!(statuses, expected, "{scenario:?}");
    journal
}

#[test]
fn f97c_stop_during_arrival_sample_keeps_the_arrival_deadline() {
    for expired in [false, true] {
        check_arrival(
            ArrivalAction::Stop { sample: 0, expired },
            StopCause::Signal,
        );
    }
}

#[test]
fn f97c_stop_during_deadline_construction_keeps_the_arrival_deadline() {
    for expired in [false, true] {
        check_arrival(
            ArrivalAction::Stop { sample: 1, expired },
            StopCause::Signal,
        );
    }
}

#[test]
fn f97c_arrival_overflow_survives_an_ordinary_stop() {
    for stop_sample in [None, Some(0), Some(1), Some(2)] {
        let cause = if stop_sample.is_some() {
            StopCause::Signal
        } else {
            StopCause::DeviceEnd
        };
        check_arrival(
            ArrivalAction::Overflow {
                stop_sample,
                fault_on_close: false,
            },
            cause,
        );
    }
}

#[test]
fn f96a_failed_ingress_samples_suppress_the_owed_reply() {
    for sample in [0, 1] {
        check_arrival(ArrivalAction::Fault { sample }, StopCause::ClockFailed);
    }
}

#[test]
fn f96a_overflow_still_checks_the_clock_after_closing() {
    check_arrival(
        ArrivalAction::Overflow {
            stop_sample: Some(1),
            fault_on_close: true,
        },
        StopCause::ClockFailed,
    );
}

fn check_arrival(action: ArrivalAction, cause: StopCause) {
    for handle in [false, true] {
        let scenario = Scenario::Arrival { handle, action };
        let journal = check_target(scenario);
        let id = scenario.arrival_target().unwrap();
        assert_eq!(journal.stopped, Some(cause));
        assert_eq!(journal.calls[&id], []);
        assert!(!journal.checks.contains_key(&id));
    }
}

impl Journal {
    fn result(&self, opcode: Option<Opcode>, status: i32, byte: Option<u8>) -> ResultCode {
        // An empty READ still answers from the file. INIT payload is protocol data.
        if status != 0 {
            ResultCode::DeviceError(status)
        } else if opcode == Some(Opcode::Read) {
            byte.map_or(ResultCode::Unversioned, ResultCode::Value)
        } else if !self.entered
            && matches!(
                opcode,
                Some(
                    Opcode::Init
                        | Opcode::Destroy
                        | Opcode::Flush
                        | Opcode::Release
                        | Opcode::Releasedir
                )
            )
            && (byte.is_none() || opcode == Some(Opcode::Init))
        {
            ResultCode::DriverSuccess
        } else {
            ResultCode::Unversioned
        }
    }

    fn read_results(&self) -> Vec<ResultCode> {
        self.trace
            .iter()
            .filter_map(|event| match *event {
                Observation::Write(READ, code, _) => Some(code),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn f95_claim_samples_after_the_request_deadline() {
    let journal = check_target(Scenario::Deadline);
    assert!(journal.clock_action);
    assert!(
        journal
            .trace
            .iter()
            .any(|event| matches!(event, Observation::TimeoutClaimed))
    );
    assert_eq!(journal.read_results(), [ResultCode::DeviceError(-110)]);
}

#[test]
fn one_volume_lookup_refusal_is_replaced_at_its_deadline() {
    for expires in [false, true] {
        let journal = check_target(Scenario::LegacyRefusal { expires });
        assert_eq!(journal.checks[&READ], 1);
        assert!(
            !journal.calls[&READ].is_empty(),
            "lookup must reach the peers"
        );
        let trace = &journal.trace;
        let request = trace
            .iter()
            .position(|event| matches!(event, Observation::Request(READ)))
            .unwrap();
        let at = trace[request..]
            .windows(3)
            .find_map(|events| match events {
                [
                    Observation::Sample(at),
                    Observation::WorldSample(_),
                    Observation::Claimed | Observation::TimeoutClaimed,
                ] => Some(at.boot),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            journal
                .legacy_deadline
                .unwrap()
                .checked_duration_since(at)
                .unwrap(),
            Duration::from_nanos(u64::from(!expires))
        );
    }
}

#[test]
fn f92_claim_samples_after_empty_evidence_expires() {
    let journal = check_target(Scenario::Gap);
    assert!(journal.clock_action);
    assert_eq!(journal.read_results(), [ResultCode::DeviceError(-116)]);
}

#[test]
fn f96a_claim_samples_after_boot_doubt() {
    let journal = check_target(Scenario::Doubt);
    assert!(journal.clock_action);
    assert_eq!(journal.read_results(), [ResultCode::DeviceError(-110)]);
}

#[test]
fn f96a_real_loop_checker_forbids_a_write_after_terminal_stop() {
    let journal = check_target(Scenario::ClockFailure);
    assert_eq!(journal.stopped, Some(StopCause::ClockFailed));
    assert!(
        journal
            .trace
            .iter()
            .any(|event| matches!(event, Observation::OwnerSampleFailed))
    );
    assert_eq!(journal.read_results(), []);
}

#[test]
fn f98a_real_loop_checker_allows_only_one_write_per_request() {
    let journal = check_target(Scenario::Clean);
    assert_eq!(journal.read_results().len(), 1);
}

#[test]
fn f92_real_loop_checker_compares_the_wire_versions() {
    let journal = check_target(Scenario::Clean);
    let minimum = journal
        .trace
        .iter()
        .find_map(|event| match *event {
            Observation::Handed(READ, version) => Some(version),
            _ => None,
        })
        .unwrap();
    assert_eq!(journal.read_results(), [ResultCode::Value(minimum)]);
}

#[test]
fn f92_real_loop_checker_fences_the_planning_status() {
    let journal = check_target(Scenario::Break);
    assert!(journal.break_queued);
    assert_eq!(journal.read_results(), [ResultCode::DeviceError(-116)]);
}

#[test]
fn f97c_real_loop_records_a_signal_before_shutdown() {
    let journal = check_target(Scenario::Signal);
    assert_eq!(journal.stopped, Some(StopCause::Signal));
    assert_eq!(journal.read_results(), [ResultCode::DeviceError(-4)]);
    let stop = journal
        .trace
        .iter()
        .position(|event| matches!(event, Observation::Stop))
        .unwrap();
    let request = journal.trace[..stop]
        .iter()
        .rposition(|event| matches!(event, Observation::Request(READ)))
        .unwrap();
    assert!(
        journal.trace[request..stop]
            .iter()
            .any(|event| matches!(event, Observation::Checking))
    );
    assert_eq!(journal.checks[&READ], 1);
    assert!(!journal.trace[stop..].iter().any(|event| matches!(
        event,
        Observation::Claimed | Observation::ErrorClaimed | Observation::TimeoutClaimed
    )));
}

#[test]
fn f92_real_loop_checks_unversioned_server_results_and_local_replies() {
    let journal = check_target(Scenario::Results);
    for (id, code) in [
        (1, ResultCode::DriverSuccess),
        (2, ResultCode::Unversioned),
        (3, ResultCode::Unversioned),
        (READ, ResultCode::Unversioned),
        (5, ResultCode::Unversioned),
        (6, ResultCode::DeviceError(-2)),
        (7, ResultCode::DeviceError(-30)),
        (8, ResultCode::DeviceError(-95)),
        (9, ResultCode::DriverSuccess),
        (10, ResultCode::DeviceError(-116)),
        (11, ResultCode::DriverSuccess),
    ] {
        assert!(journal.trace.iter().any(|event| matches!(
            event, Observation::Write(written, result, true) if *written == id && *result == code
        )), "request {id} expected {code:?}");
    }

    let mut trace = journal.trace;
    for id in [2, 3] {
        let mut without_handoff = trace.clone();
        without_handoff
            .retain(|event| !matches!(event, Observation::Handed(sent, _) if *sent == id));
        assert_eq!(
            check::check(&without_handoff),
            Err(check::Violation::StaleClaim(id))
        );

        let (write, _) = trace
            .iter()
            .enumerate()
            .find(|(_, event)| {
                matches!(
                    event, Observation::Write(written, _, _) if *written == id
                )
            })
            .unwrap();
        let claim = trace[..write]
            .iter()
            .rposition(|event| matches!(event, Observation::Claimed))
            .unwrap();
        let removed = trace.remove(claim);
        assert_eq!(
            check::check(&trace),
            Err(check::Violation::RequestJournal(id))
        );
        trace.insert(claim, removed);
    }
}

#[test]
fn f20_success_without_a_fileserver_handoff_is_still_an_object_answer() {
    let journal = Journal::default();
    assert_eq!(
        journal.result(Some(Opcode::Read), 0, Some(9)),
        ResultCode::Value(9)
    );
    assert_eq!(
        journal.result(Some(Opcode::Read), 0, None),
        ResultCode::Unversioned
    );
    assert_eq!(
        journal.result(Some(Opcode::Getattr), 0, Some(9)),
        ResultCode::Unversioned
    );
    for opcode in [Opcode::Access, Opcode::Readdir] {
        let code = journal.result(Some(opcode), 0, None);
        assert_eq!(
            check::check(&[Observation::Request(1), Observation::Write(1, code, true)]),
            Err(check::Violation::RequestJournal(1)),
            "{opcode:?}"
        );
        assert_eq!(code, ResultCode::Unversioned, "{opcode:?}");
    }
    for opcode in [
        Opcode::Init,
        Opcode::Destroy,
        Opcode::Flush,
        Opcode::Release,
        Opcode::Releasedir,
    ] {
        let payload = (opcode == Opcode::Init).then_some(9);
        assert_eq!(
            journal.result(Some(opcode), 0, payload),
            ResultCode::DriverSuccess,
            "{opcode:?}"
        );
    }
}

#[test]
fn f92_held_attestation_error_claims_only_an_error_without_replacement() {
    let journal = check_target(Scenario::Results);
    let first = journal
        .trace
        .iter()
        .position(|event| matches!(event, Observation::Request(12)))
        .unwrap();
    let submission: Vec<_> = journal.trace[first..]
        .iter()
        .filter(|event| {
            matches!(
                event,
                Observation::Checking
                    | Observation::Claimed
                    | Observation::ErrorClaimed
                    | Observation::TimeoutClaimed
                    | Observation::Write(..)
            )
        })
        .collect();
    assert!(
        matches!(
            submission.as_slice(),
            [
                Observation::Checking,
                Observation::ErrorClaimed,
                Observation::Write(12, ResultCode::DeviceError(-13), true),
            ]
        ),
        "{submission:?}"
    );
    assert_eq!(journal.calls[&12], []);
}

#[test]
fn f95_arrival_overflow_leaves_a_driver_local_error() {
    let journal = check_target(Scenario::ArrivalOverflow);
    assert_eq!(journal.calls[&2], []);
    assert!(journal.checks.is_empty());
    assert!(
        !journal
            .trace
            .iter()
            .any(|event| matches!(event, Observation::CoreEntered))
    );
}
