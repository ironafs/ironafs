// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Allocation observations around safety operations of the real serving loop.
//! Allocation evidence uses the observed run in `ironafs_test_support::allocations`.

use ironafs_budget::PROCESS_BYTES;
use ironafs_test_support::allocations::AllocationProbe;

use super::*;
use crate::mount::{
    ServeError, close_owner, serve, serve_idle,
    tests::{bounded_output, test_command},
};

const OBSERVED: u64 = 11;
const DONE: u64 = 12;

struct SafetyDevice {
    script: Script,
    measuring: Arc<AtomicBool>,
    before: Mutex<Option<usize>>,
    replies: Mutex<Vec<(u64, i32)>>,
}

impl SafetyDevice {
    fn new(frames: impl IntoIterator<Item = Vec<u8>>, measuring: Arc<AtomicBool>) -> Self {
        Self {
            script: Script::new(frames),
            measuring,
            before: Mutex::new(None),
            replies: Mutex::new(Vec::with_capacity(8)),
        }
    }

    fn finish_window(&self) {
        if let Some(before) = lock(&self.before).take() {
            AllocationProbe::unchanged(before);
        }
    }
}

impl Device for SafetyDevice {
    fn receive(&self, bytes: &mut [u8]) -> io::Result<usize> {
        self.finish_window();
        let len = self.script.receive(bytes)?;
        if len != 0 && word64(bytes, 8) == OBSERVED {
            if self.measuring.load(Ordering::Relaxed) {
                *lock(&self.before) = Some(AllocationProbe::count());
            }
            self.measuring.store(true, Ordering::Relaxed);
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
    AllocationProbe::verify();
    let account = Account::new(PROCESS_BYTES);
    let clock = Arc::new(SeededClock::from_seed(4));
    let closed = AtomicUsize::new(0);
    let stop = Arc::new(Flag::default());
    let random = SeededRng::new(9);
    let cell = CellName::new(b"model.invalid").unwrap();
    let link = IdleLink {
        models: Some(ModelLink::new(Models::new().unwrap())),
        clock: &clock,
        waits: (0..8)
            .map(|_| (Duration::ZERO, device_hint(DEVICE_HINT)))
            .collect(),
        closed: &closed,
        advance_on_close: Duration::ZERO,
        late_read: None,
        claim_input: None,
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
        let runner = start(&mut owner, model_config(UID), None, &random).unwrap();
        let ordinary = account
            .reserve(account.ceiling() - account.reserved())
            .unwrap();
        let ended = run_idle_prepared(&device, runner, IdleLink::close, storage).unwrap();
        device.finish_window();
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
        assert_eq!(account.reserved(), ordinary.bytes());
        Ok(())
    })
    .unwrap();
    assert_eq!(account.reserved(), 0);
    assert_eq!(account.faults(), 0);
}

#[test]
fn forget_at_ceiling_allocates_nothing() {
    safety_frame(2, 2, &1_u64.to_le_bytes(), None, StopCause::Destroy);
}

#[test]
fn batch_forget_at_ceiling_allocates_nothing() {
    let batch = [1_u64, 2, 1].map(u64::to_le_bytes).concat();
    safety_frame(42, 0, &batch, None, StopCause::Destroy);
}

#[test]
fn release_at_ceiling_allocates_nothing() {
    safety_frame(18, 2, &release_body(1), Some(0), StopCause::Destroy);
}

#[test]
fn releasedir_at_ceiling_allocates_nothing() {
    safety_frame(29, 1, &release_body(2), Some(0), StopCause::Destroy);
}

#[test]
fn flush_at_ceiling_allocates_nothing() {
    safety_frame(25, 2, &release_body(1), Some(0), StopCause::Destroy);
}

#[test]
fn interrupt_at_ceiling_allocates_nothing() {
    safety_frame(36, 2, &9_u64.to_le_bytes(), None, StopCause::Destroy);
}

#[test]
fn refused_frame_at_ceiling_allocates_nothing() {
    safety_frame(1, 1, b"bad/name\0", Some(-22), StopCause::Destroy);
}

#[test]
fn unknown_frame_at_ceiling_allocates_nothing() {
    safety_frame(4095, 1, &[], Some(-95), StopCause::Destroy);
}

#[test]
fn destroy_at_ceiling_allocates_nothing() {
    safety_frame(38, 1, &[], Some(0), StopCause::Destroy);
}

#[test]
fn refused_arrival_ends_before_stop_at_ceiling_without_allocating() {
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
    before: std::cell::Cell<Option<usize>>,
    measured: std::cell::Cell<bool>,
    answered: std::cell::Cell<bool>,
    queued_at_close: std::cell::Cell<usize>,
}

impl WireEvidence {
    fn begin(&self) {
        assert!(!self.measured.replace(true));
        self.before.set(Some(AllocationProbe::count()));
    }

    fn finish(&self) {
        if let Some(before) = self.before.take() {
            AllocationProbe::unchanged(before);
        }
    }
}

struct SafetyLink<'a> {
    model: ModelLink,
    case: NetworkCase,
    armed: Arc<AtomicBool>,
    cancel: Arc<Flag>,
    stop: Arc<Flag>,
    evidence: &'a WireEvidence,
    fetch: Option<SendHeader>,
    after_data: bool,
}

const CALLBACK: SendHeader = SendHeader {
    epoch: 0x8000_0180,
    connection: 4,
    call: 1,
    serial: 1,
    service: ServiceId(1),
};

impl SafetyLink<'_> {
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
                crate::model::packet(CALLBACK, 1, 1, 5, &body)
            }
            NetworkCase::Reset => {
                let mut body = [0_u8; 48];
                body[..4].copy_from_slice(&213_u32.to_be_bytes());
                crate::model::packet(CALLBACK, 1, 1, 5, &body)
            }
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

impl Datagram for SafetyLink<'_> {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        if self.case == NetworkCase::Ack && self.evidence.answered.get() {
            // The ACK's send resolution is complete. The next DATA may grow
            // the ordinary reply buffer.
            self.evidence.finish();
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
                    self.evidence.begin();
                    return packet;
                }
                NetworkCase::Cancel => {
                    self.fetch = None;
                    self.evidence.begin();
                    self.cancel.fire();
                }
                NetworkCase::Shutdown => {
                    self.fetch = None;
                    assert!(self.model.queued_packets().len() > 0);
                    let packet = self.packet(fetch, bytes);
                    self.evidence.begin();
                    self.after_data = true;
                    return packet;
                }
            }
        }
        self.model.receive(bytes)
    }

    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()> {
        let head = Header::decode(bytes.first_chunk::<HEADER_SIZE>().unwrap()).unwrap();
        if self.armed.load(Ordering::Relaxed) && !self.evidence.measured.get() && is_fetch(bytes) {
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
    AllocationProbe::verify();
    let account = Account::new(PROCESS_BYTES);
    let clock = SeededClock::from_seed(4);
    let random = SeededRng::new(9);
    let cell = CellName::new(b"model.invalid").unwrap();
    let stop = Arc::new(Flag::default());
    let cancel = Arc::new(Flag::default());
    let evidence = WireEvidence::default();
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
        fetch: None,
        after_data: false,
    };
    with_owner(link, &cell, &clock, &random, |owner| {
        let owner = owner
            .with_allowed_endpoints(&ENDPOINTS)
            .with_idle_service(stop)
            .unwrap();
        let (mut owner, storage) = prepare(owner, &account).unwrap();
        let runner =
            start_with_cancel(&mut owner, model_config(UID), None, &random, cancel).unwrap();
        let ordinary = account
            .reserve(account.ceiling() - account.reserved())
            .unwrap();
        let ended = run_idle_prepared(&device, runner, SafetyLink::close, storage).unwrap();
        evidence.finish();
        assert!(evidence.measured.get(), "{case:?}");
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
        assert_eq!(account.reserved(), ordinary.bytes());
        Ok(())
    })
    .unwrap();
    assert_eq!(account.reserved(), 0);
}

#[test]
fn ping_ack_at_ceiling_allocates_nothing() {
    wire_safety(NetworkCase::Ack, StopCause::Destroy, 0, true);
}

#[test]
fn callback_break_at_ceiling_allocates_nothing() {
    wire_safety(NetworkCase::Break, StopCause::Destroy, -116, false);
}

#[test]
fn callback_reset_at_ceiling_allocates_nothing() {
    wire_safety(NetworkCase::Reset, StopCause::Destroy, -116, true);
}

#[test]
fn running_call_cancel_at_ceiling_allocates_nothing() {
    wire_safety(NetworkCase::Cancel, StopCause::Destroy, -4, false);
}

#[test]
fn shutdown_with_queued_reply_at_ceiling_allocates_nothing() {
    wire_safety(NetworkCase::Shutdown, StopCause::Signal, -4, false);
}

struct ExitDevice<'a> {
    closed: &'a AtomicUsize,
    frames: Mutex<VecDeque<io::Result<Vec<u8>>>>,
    receive_number: AtomicUsize,
    first_observed: usize,
    before: Mutex<Option<usize>>,
    fail_write: bool,
}

impl Device for ExitDevice<'_> {
    fn receive(&self, out: &mut [u8]) -> io::Result<usize> {
        if self.receive_number.fetch_add(1, Ordering::Relaxed) == self.first_observed {
            let mut before = lock(&self.before);
            *before = Some(AllocationProbe::count());
        }
        let Some(bytes) = lock(&self.frames).pop_front().transpose()? else {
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

        AllocationProbe::unchanged(lock(&self.before).unwrap());
        assert_eq!(self.closed.load(Ordering::Relaxed), 1);
        writeln!(io::stdout().lock(), "device dropped").unwrap();
    }
}

const EXIT_CASE: &str = "IRONAFS_MOUNT_EXIT_CASE";

#[test]
fn observed_exit_child() {
    let Ok(case) = std::env::var(EXIT_CASE) else {
        return;
    };
    let (mode, ending) = case.split_once('/').unwrap();
    let mut frames = VecDeque::from([Ok(init(7, 23))]);
    match ending {
        "eof" => {}
        "read" => frames.push_back(Err(io::Error::from_raw_os_error(13))),
        "write" => frames.push_back(Ok(frame(25, 2, 1, &[0; 24]))),
        "init" => frames[0] = Ok(init(7, 22)),
        _ => panic!("unknown exit case"),
    }
    let closed = AtomicUsize::new(0);
    let device = ExitDevice {
        closed: &closed,
        frames: Mutex::new(frames),
        receive_number: AtomicUsize::new(0),
        first_observed: usize::from(ending != "init"),
        before: Mutex::new(None),
        fail_write: ending == "write",
    };
    drop(lock(&device.frames));
    AllocationProbe::verify();
    let account = Account::new(PROCESS_BYTES);
    let clock = SeededClock::from_seed(4);
    let random = SeededRng::new(9);
    let cell = CellName::new(b"model.invalid").unwrap();
    let link = IdleLink {
        models: Some(ModelLink::new(Models::new().unwrap())),
        clock: &clock,
        waits: VecDeque::from([(Duration::ZERO, device_hint(DEVICE_HINT)); 4]),
        closed: &closed,
        advance_on_close: Duration::ZERO,
        late_read: None,
        claim_input: None,
    };
    let interval = Duration::from_secs(5);
    with_owner(link, &cell, &clock, &random, |owner| -> io::Result<()> {
        let owner = owner.with_allowed_endpoints(&ENDPOINTS);
        if mode == "idle" {
            let owner = owner.with_idle_service(Arc::new(Flag::default())).unwrap();
            let (mut owner, storage) = prepare(owner, &account).unwrap();
            let _ordinary = account
                .reserve(account.ceiling() - account.reserved())
                .unwrap();
            serve_idle(device, interval, |device| {
                let runner = start(&mut owner, model_config(UID), None, &random)
                    .map_err(ServeError::Setup)?;
                Ok(run_idle_prepared(device, runner, IdleLink::close, storage)?)
            });
        }
        let (mut owner, storage) = prepare(owner, &account).unwrap();
        let _ordinary = account
            .reserve(account.ceiling() - account.reserved())
            .unwrap();
        serve(
            device,
            interval,
            &mut owner,
            |owner, device| {
                let mut runner =
                    start(owner, model_config(UID), None, &random).map_err(ServeError::Setup)?;
                Ok(run_prepared(device, &mut runner, storage)?)
            },
            |owner| {
                close_owner(owner);
                closed.fetch_add(1, Ordering::Relaxed);
            },
        );
    })
    .unwrap();
}

#[test]
fn guarded_wrappers_exit_without_allocating() {
    use std::process::Stdio;

    for mode in ["blocking", "idle"] {
        for ending in ["eof", "read", "write", "init"] {
            let case = format!("{mode}/{ending}");
            let output = bounded_output(
                test_command("mount::adapter::tests::safety::observed_exit_child")
                    .env(EXIT_CASE, &case)
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .unwrap(),
            );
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
