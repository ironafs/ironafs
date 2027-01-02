// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Safety operations of the real serving loop at the byte-account ceiling.

use ironafs_budget::{PROCESS_BYTES, Reservation};

use super::*;
use crate::mount::{
    ServeError, WatchdogStorage, helper::Serving, serve_idle, serve_prepared,
    tests::test_case_output,
};

const OBSERVED: u64 = 11;
const DONE: u64 = 12;

struct Ceiling<'a> {
    account: &'a Account,
    ordinary: std::cell::RefCell<Option<Reservation<'a>>>,
}

impl<'a> Ceiling<'a> {
    fn new(account: &'a Account) -> Self {
        Self {
            account,
            ordinary: std::cell::RefCell::new(None),
        }
    }

    fn fill(&self) {
        let mut ordinary = self.ordinary.borrow_mut();
        assert!(ordinary.is_none());
        *ordinary = Some(
            self.account
                .reserve(self.account.ceiling() - self.account.reserved())
                .unwrap(),
        );
        assert_eq!(self.account.reserved(), self.account.ceiling());
    }

    fn ordinary_bytes(&self) -> usize {
        self.ordinary
            .borrow()
            .as_ref()
            .map_or(0, Reservation::bytes)
    }
}

struct SafetyDevice {
    script: Script,
    armed: Arc<AtomicBool>,
    replies: Mutex<Vec<(u64, i32)>>,
    pressure: Option<Arc<AtomicBool>>,
}

impl SafetyDevice {
    fn new(frames: impl IntoIterator<Item = Vec<u8>>, armed: Arc<AtomicBool>) -> Self {
        Self {
            script: Script::new(frames),
            armed,
            replies: Mutex::new(Vec::with_capacity(8)),
            pressure: None,
        }
    }
}

impl Device for SafetyDevice {
    fn receive(&self, bytes: &mut [u8]) -> io::Result<usize> {
        let len = self.script.receive(bytes)?;
        if len != 0 && word64(bytes, 8) == OBSERVED {
            if let Some(pressure) = &self.pressure {
                assert!(
                    pressure.load(Ordering::Relaxed),
                    "pressure must precede the safety operation"
                );
            }
            self.armed.store(true, Ordering::Relaxed);
        }
        Ok(len)
    }

    fn send(&self, bytes: &[u8]) -> io::Result<usize> {
        let status = i32::from_le_bytes(bytes[4..8].try_into().unwrap());
        let id = word64(bytes, 8);
        if let Some((target, observe)) = &self.script.on_write
            && id == *target
        {
            observe();
        }
        lock(&self.replies).push((id, status));
        Ok(bytes.len())
    }
}

fn safety_frame(opcode: u32, node: u64, body: &[u8], expected: Option<i32>, cause: StopCause) {
    let account = Account::new(PROCESS_BYTES);
    let ceiling = Ceiling::new(&account);
    let clock = Arc::new(SeededClock::from_seed(4));
    let closed = AtomicUsize::new(0);
    let stop = Arc::new(Flag::default());
    let random = SeededRng::new(9);
    let cell = CellName::new(b"model.invalid").unwrap();
    let link = IdleLink {
        waits: (0..8)
            .map(|_| (Duration::ZERO, device_hint(DEVICE_HINT)))
            .collect(),
        ..IdleLink::new(&clock, &closed)
    };
    let mut device = SafetyDevice::new(
        [
            frame(1, 8, 1, b"one\0"),
            frame(14, 9, 2, &[0; 8]),
            frame(27, 10, 1, &[0; 8]),
            frame(opcode, OBSERVED, node, body),
            frame(38, DONE, 1, &[]),
        ],
        Arc::new(AtomicBool::new(true)),
    );
    let pressure = Arc::new(AtomicBool::new(false));
    device.pressure = Some(pressure.clone());
    if cause == StopCause::Signal {
        let clock = clock.clone();
        device.script.on_receive = Some((
            OBSERVED,
            Box::new(move || {
                let near_end = BootInstant::from_nanos(u64::MAX - 10_000_000_000);
                let now = clock.boot().unwrap();
                clock
                    .suspend(near_end.checked_duration_since(now).unwrap())
                    .unwrap();
            }),
        ));
        let stop = stop.clone();
        device.script.on_write = Some((OBSERVED, Box::new(move || stop.fire())));
    }
    with_owner(link, &cell, clock.as_ref(), &random, |owner| {
        let owner = owner
            .with_allowed_endpoints(&ENDPOINTS)
            .with_idle_service(stop)
            .unwrap();
        let (mut owner, storage) = prepare(owner, &account).unwrap();
        let filled = std::cell::Cell::new(false);
        let fill_before_safety = |event| {
            if matches!(event, Submission::Settled(_))
                && lock(&device.replies).last() == Some(&(10, 0))
                && !filled.replace(true)
            {
                ceiling.fill();
                pressure.store(true, Ordering::Relaxed);
            }
        };
        let mut runner = start(&mut owner, model_config(UID), None, &random).unwrap();
        runner.observe.0 = Some(&fill_before_safety);

        let ended = run_idle_prepared(&device, runner, IdleLink::close, storage).unwrap();
        assert!(pressure.load(Ordering::Relaxed));
        assert_eq!(ended.stopped.cause, cause);
        assert!(ended.stopped.closing_clean && ended.writes_accepted);
        assert_eq!(closed.load(Ordering::Relaxed), 1);
        let replies = lock(&device.replies);
        assert!(
            replies.starts_with(&[(1, 0), (8, 0), (9, 0), (10, 0)]),
            "{replies:?}"
        );
        assert_eq!(
            replies
                .iter()
                .find_map(|&(id, status)| (id == OBSERVED).then_some(status)),
            expected,
        );
        if cause == StopCause::Signal {
            assert_eq!(
                replies.as_slice(),
                [(1, 0), (8, 0), (9, 0), (10, 0), (OBSERVED, -110)]
            );
            assert_eq!(ended.stopped.error, None);
            assert_eq!(lock(&device.script.frames).len(), 1);
        }
        drop(owner);
        assert_eq!(account.reserved(), ceiling.ordinary_bytes());
        Ok(())
    })
    .unwrap();
    drop(ceiling);
    assert_eq!(account.reserved(), 0);
    assert_eq!(account.faults(), 0);
}

#[test]
fn forget_at_ceiling() {
    safety_frame(2, 2, &1_u64.to_le_bytes(), None, StopCause::Destroy);
}

#[test]
fn batch_forget_at_ceiling() {
    let batch = [1_u64, 2, 1].map(u64::to_le_bytes).concat();
    safety_frame(42, 0, &batch, None, StopCause::Destroy);
}

#[test]
fn release_at_ceiling() {
    safety_frame(18, 2, &release_body(1), Some(0), StopCause::Destroy);
}

#[test]
fn releasedir_at_ceiling() {
    safety_frame(29, 1, &release_body(2), Some(0), StopCause::Destroy);
}

#[test]
fn flush_at_ceiling() {
    safety_frame(25, 2, &release_body(1), Some(0), StopCause::Destroy);
}

#[test]
fn interrupt_at_ceiling() {
    safety_frame(36, 2, &9_u64.to_le_bytes(), None, StopCause::Destroy);
}

#[test]
fn refused_frame_at_ceiling() {
    safety_frame(1, 1, b"bad/name\0", Some(-22), StopCause::Destroy);
}

#[test]
fn unknown_frame_at_ceiling() {
    safety_frame(4095, 1, &[], Some(-95), StopCause::Destroy);
}

#[test]
fn destroy_at_ceiling() {
    safety_frame(38, 1, &[], Some(0), StopCause::Destroy);
}

#[test]
fn refused_arrival_ends_before_stop_at_ceiling() {
    safety_frame(15, 2, &read_body(1, 0, 1), Some(-110), StopCause::Signal);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NetworkCase {
    Ack,
    Break,
    Reset,
    Cancel,
    Shutdown,
}

#[derive(Default)]
struct WireEvidence {
    injected: std::cell::Cell<bool>,
    answered: std::cell::Cell<bool>,
    queued_at_close: std::cell::Cell<usize>,
}

impl WireEvidence {
    fn mark_injected(&self) {
        assert!(!self.injected.replace(true));
    }
}

struct SafetyLink<'a, 'account> {
    model: ModelLink,
    case: NetworkCase,
    armed: Arc<AtomicBool>,
    cancel: Arc<Flag>,
    stop: Arc<Flag>,
    evidence: &'a WireEvidence,
    ceiling: &'a Ceiling<'account>,
    fetch: Option<SendHeader>,
    after_data: bool,
}

impl SafetyLink<'_, '_> {
    fn close(&mut self) {
        self.evidence
            .queued_at_close
            .set(self.model.queued_packets().len());
    }

    fn packet(&self, fetch: SendHeader, bytes: &mut [u8]) -> Io<Received> {
        let packet = match self.case {
            NetworkCase::Ack | NetworkCase::Shutdown => {
                use ironafs_rx::packet::{OutgoingAck, encode_ack};
                let len =
                    encode_ack(fetch, OutgoingAck::PingResponse { serial: 2 }, bytes).unwrap();
                bytes[21] = 2; // Request an ACK from the initiator.
                bytes[44] = 6; // PING.
                return Io::Accepted(Received {
                    len,
                    cut: false,
                    local: LINK_ENDPOINT,
                    peer: ENDPOINTS[1],
                });
            }
            NetworkCase::Break => {
                let body = [204_u32, 1, 1, 2, 1, 0].map(u32::to_be_bytes).concat();
                super::claim_packet(1, 5, &body)
            }
            NetworkCase::Reset => super::claim_break_packet(),
            NetworkCase::Cancel => panic!("cancel uses the queued model reply"),
        };
        bytes[..packet.len()].copy_from_slice(&packet);
        Io::Accepted(Received {
            len: packet.len(),
            cut: false,
            local: LINK_ENDPOINT,
            peer: ENDPOINTS[1],
        })
    }
}

impl Datagram for SafetyLink<'_, '_> {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        if self.case == NetworkCase::Ack && self.evidence.answered.get() {
            // The ACK ran at the ceiling. Let the subsequent DATA be funded.
            self.ceiling.ordinary.borrow_mut().take();
        }
        if self.case == NetworkCase::Shutdown && self.after_data {
            // The preceding PING queued an ACK. Signal before
            // the owner can drain it or consume the ordinary fileserver reply.
            self.after_data = false;
            self.stop.fire();
            return Io::WouldBlock;
        }
        if self.case == NetworkCase::Ack && self.after_data {
            // End the read batch after PING. The next batch may retain ordinary DATA.
            self.after_data = false;
            return Io::WouldBlock;
        }
        if let Some(fetch) = self.fetch {
            match self.case {
                NetworkCase::Break | NetworkCase::Reset if !self.after_data => {
                    let result = self.model.receive(bytes);
                    self.after_data = matches!(result, Io::Accepted(_));
                    return result;
                }
                NetworkCase::Ack | NetworkCase::Break | NetworkCase::Reset => {
                    self.fetch = None;
                    let packet = self.packet(fetch, bytes);
                    self.after_data |= self.case == NetworkCase::Ack;
                    self.ceiling.fill();
                    self.evidence.mark_injected();
                    return packet;
                }
                NetworkCase::Cancel => {
                    self.fetch = None;
                    self.ceiling.fill();
                    self.evidence.mark_injected();
                    self.cancel.fire();
                }
                NetworkCase::Shutdown => {
                    self.fetch = None;
                    assert!(self.model.queued_packets().len() > 0);
                    let packet = self.packet(fetch, bytes);
                    self.ceiling.fill();
                    self.evidence.mark_injected();
                    self.after_data = true;
                    return packet;
                }
            }
        }
        self.model.receive(bytes)
    }

    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()> {
        let head = Header::decode(bytes.first_chunk::<HEADER_SIZE>().unwrap()).unwrap();
        if self.armed.load(Ordering::Relaxed) && !self.evidence.injected.get() && is_fetch(bytes) {
            self.fetch = Some(SendHeader {
                epoch: head.epoch,
                connection: head.connection,
                call: head.call,
                serial: head.serial,
                service: head.service,
            });
        }
        if (head.epoch == CALLBACK.epoch && head.connection == CALLBACK.connection)
            || (head.packet_type == 2 && bytes.get(44) == Some(&7))
        {
            assert!(!self.evidence.answered.replace(true));
        }
        self.model.send(local, peer, bytes)
    }

    fn wait_mount(&mut self, _: i64) -> Result<WaitMount, io::ErrorKind> {
        Ok(device_hint(DEVICE_HINT))
    }
}

fn wire_safety(case: NetworkCase, stop_cause: StopCause, error: i32, answered: bool) {
    let account = Account::new(PROCESS_BYTES);
    let clock = SeededClock::from_seed(4);
    let random = SeededRng::new(9);
    let cell = CellName::new(b"model.invalid").unwrap();
    let stop = Arc::new(Flag::default());
    let cancel = Arc::new(Flag::default());
    let evidence = WireEvidence::default();
    let ceiling = Ceiling::new(&account);
    let armed = Arc::new(AtomicBool::new(false));
    let device = SafetyDevice::new(
        [
            frame(1, 8, 1, b"one\0"),
            frame(14, 9, 2, &[0; 8]),
            frame(15, OBSERVED, 2, &read_body(1, 0, 1)),
            frame(38, DONE, 1, &[]),
        ],
        armed.clone(),
    );
    let link = SafetyLink {
        model: ModelLink::new(Models::new().unwrap()),
        case,
        armed,
        cancel: cancel.clone(),
        stop: stop.clone(),
        evidence: &evidence,
        ceiling: &ceiling,
        fetch: None,
        after_data: false,
    };
    with_owner(link, &cell, &clock, &random, |owner| {
        let owner = owner
            .with_allowed_endpoints(&ENDPOINTS)
            .with_idle_service(stop)
            .unwrap();
        let (mut owner, storage) = prepare(owner, &account).unwrap();
        let runner = start_with_cancel::<Ordinary, _>(
            &mut owner,
            model_config(UID),
            (None, &[]),
            &random,
            cancel,
        )
        .unwrap();

        let ended = run_idle_prepared(&device, runner, SafetyLink::close, storage).unwrap();
        assert!(evidence.injected.get(), "{case:?}");
        assert_eq!(evidence.answered.get(), answered, "{case:?}");
        assert_eq!(ended.stopped.cause, stop_cause, "{case:?}");
        assert!(
            lock(&device.replies).contains(&(OBSERVED, error)),
            "{case:?}"
        );
        if case == NetworkCase::Shutdown {
            assert!(evidence.queued_at_close.get() > 0);
        }
        drop(owner);
        assert_eq!(account.reserved(), ceiling.ordinary_bytes());
        Ok(())
    })
    .unwrap();
    drop(ceiling);
    assert_eq!(account.reserved(), 0);
}

#[test]
fn ping_ack_at_ceiling() {
    wire_safety(NetworkCase::Ack, StopCause::Destroy, 0, true);
}

#[test]
fn callback_break_at_ceiling() {
    wire_safety(NetworkCase::Break, StopCause::Destroy, -116, false);
}

#[test]
fn callback_reset_at_ceiling() {
    wire_safety(NetworkCase::Reset, StopCause::Destroy, -116, true);
}

#[test]
fn running_call_cancel_at_ceiling() {
    wire_safety(NetworkCase::Cancel, StopCause::Destroy, -4, false);
}

#[test]
fn shutdown_with_queued_reply_at_ceiling() {
    wire_safety(NetworkCase::Shutdown, StopCause::Signal, -4, false);
}

struct ExitDevice<'a> {
    closed: &'a AtomicUsize,
    frames: Mutex<VecDeque<io::Result<Vec<u8>>>>,
    fail_write: bool,
    fail_closing: Option<&'a SeededClock>,
}

impl Device for ExitDevice<'_> {
    fn receive(&self, out: &mut [u8]) -> io::Result<usize> {
        let Some(bytes) = lock(&self.frames).pop_front().transpose()? else {
            if let Some(clock) = self.fail_closing {
                clock.set_failing(ironafs_time::ClockKind::Awake, true);
            }
            return Ok(0);
        };
        out[..bytes.len()].copy_from_slice(&bytes);
        Ok(bytes.len())
    }

    fn send(&self, reply: &[u8]) -> io::Result<usize> {
        if self.fail_write && reply[8..16] == 2_u64.to_le_bytes() {
            return Err(io::Error::from_raw_os_error(13));
        }
        Ok(reply.len())
    }
}

impl Drop for ExitDevice<'_> {
    fn drop(&mut self) {
        use std::io::Write as _;

        assert_eq!(self.closed.load(Ordering::Relaxed), 1);
        writeln!(io::stdout().lock(), "device dropped").unwrap();
    }
}

const EXIT_CASE: &str = "IRONAFS_MOUNT_EXIT_CASE";
const EXIT_TEST: &str = "mount::adapter::tests::safety::guarded_exit_child";

#[test]
fn guarded_exit_child() {
    let Ok(case) = std::env::var(EXIT_CASE) else {
        return;
    };
    let (mode, ending) = case.split_once('/').unwrap();
    let mut frames = VecDeque::from([Ok(init(7, 23))]);
    match ending {
        "eof" | "closing-failed" => {}
        "read" => frames.push_back(Err(io::Error::from_raw_os_error(13))),
        "write" => frames.push_back(Ok(frame(25, 2, 1, &[0; 24]))),
        "init" => frames[0] = Ok(init(7, 22)),
        _ => panic!("unknown exit case"),
    }
    let closed = AtomicUsize::new(0);
    let clock = SeededClock::from_seed(4);
    let device = ExitDevice {
        closed: &closed,
        frames: Mutex::new(frames),
        fail_write: ending == "write",
        fail_closing: (ending == "closing-failed").then_some(&clock),
    };
    let account = Account::new(PROCESS_BYTES);
    let random = SeededRng::new(9);
    let cell = CellName::new(b"model.invalid").unwrap();
    let link = IdleLink {
        waits: VecDeque::from([(Duration::ZERO, device_hint(DEVICE_HINT)); 4]),
        ..IdleLink::new(&clock, &closed)
    };
    let interval = Duration::from_secs(5);
    let watchdog = WatchdogStorage::new(&account).unwrap();
    with_owner(link, &cell, &clock, &random, |owner| -> io::Result<()> {
        let owner = owner.with_allowed_endpoints(&ENDPOINTS);
        if mode == "idle" {
            let owner = owner.with_idle_service(Arc::new(Flag::default())).unwrap();
            let (mut owner, storage) = prepare(owner, &account).unwrap();
            serve_idle(device, interval, &watchdog, |device| {
                let runner = start(&mut owner, model_config(UID), None, &random)
                    .map_err(ServeError::Setup)?;
                let _ordinary = account
                    .reserve(account.ceiling() - account.reserved())
                    .unwrap();
                Ok(run_idle_prepared(device, runner, IdleLink::close, storage)?)
            });
        }
        let (mut owner, storage) = prepare(owner, &account).unwrap();
        serve_prepared(device, interval, &watchdog, Serving::Blocking, |device| {
            let runner =
                start(&mut owner, model_config(UID), None, &random).map_err(ServeError::Setup)?;
            let _ordinary = account
                .reserve(account.ceiling() - account.reserved())
                .unwrap();
            let ended = run_blocking_prepared(device, runner, IdleLink::close, storage)?;
            assert_eq!(closed.load(Ordering::Relaxed), 1);
            assert_eq!(owner.closing_clean(), ending != "closing-failed");
            assert_eq!(ended.stopped.closing_clean, owner.closing_clean());
            if ending == "closing-failed" {
                clock.set_failing(ironafs_time::ClockKind::Awake, false);
                assert_eq!(
                    owner.open(
                        ironafs_client::Server::Location,
                        ENDPOINTS[0],
                        ServiceId(52),
                        &ironafs_rx::NullClass,
                    ),
                    Err(ironafs_rx::RpcError::NotSent(
                        ironafs_rx::NotSentCause::Closed
                    )),
                );
            }
            Ok(ended)
        });
    })
    .unwrap();
}

#[test]
fn blocking_process_cannot_succeed_after_failed_final_closing() {
    let output = test_case_output(EXIT_TEST, EXIT_CASE, "blocking/closing-failed");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.ends_with(b"device dropped\n"), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("closing clean: false"));
}

#[test]
fn guarded_wrappers_close_before_dropping_the_device() {
    for mode in ["blocking", "idle"] {
        for ending in ["eof", "read", "write", "init"] {
            let case = format!("{mode}/{ending}");
            let output = test_case_output(EXIT_TEST, EXIT_CASE, &case);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(
                output.status.code(),
                Some(i32::from(ending != "eof")),
                "{case}: {stderr}"
            );
            assert!(output.stdout.ends_with(b"device dropped\n"), "{case}");
            let detail = match (mode, ending) {
                (_, "eof") => "",
                ("blocking", "read") => "fuse device receive failed: ",
                ("blocking", "write") => "fuse device send failed: ",
                ("blocking", "init") => "fuse init refused: ",
                (_, "read") => "ReceiveError, closing clean: true, writes accepted: true",
                (_, "write") => "UnacceptedWrite, closing clean: true, writes accepted: false",
                (_, "init") => "RefusedInit, closing clean: true, writes accepted: true",
                _ => panic!("unknown exit case"),
            };
            if detail.is_empty() {
                assert!(stderr.is_empty(), "{case}: {stderr}");
            } else {
                assert!(
                    stderr.starts_with("mount service failed: "),
                    "{case}: {stderr}"
                );
                assert!(stderr.contains(detail), "{case}: {stderr}");
            }
        }
    }
}
