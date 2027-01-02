// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stop boundaries observed at a real loopback peer and the device write.

use std::{
    net::{SocketAddr, SocketAddrV4, UdpSocket},
    os::{fd::AsFd as _, unix::net::UnixStream},
    thread,
    time::Instant,
};

use ironafs_client::{CheckedSend, SendCutoff, WaitRead};
use ironafs_rx::{
    ServiceId,
    packet::{PACKET_MAX, SendHeader},
};
use ironafs_time::{
    AwakeInstant, BootInstant, ClockError, Deadline, Stamp, Waited, WallTime, Watch,
};

use super::{
    trial::{Trial, limit, warm_requests},
    *,
};
use crate::{IDENTITY_QUESTION, Link, MountLink, model::packet, mount::stop};

const LOOPBACK: Ipv4Addr = Ipv4Addr::LOCALHOST;
const CALLBACK: SendHeader = SendHeader {
    epoch: 0x8000_061a,
    connection: 4,
    call: 1,
    serial: 1,
    service: ServiceId(1),
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ending {
    IdleSignal,
    ReadSignal,
    Destroy,
    Refresh,
}

struct StopClock {
    inner: SeededClock,
    stop: Arc<Flag>,
    samples_to_stop: Mutex<Option<u8>>,
    sends: AtomicUsize,
    sends_at_stop: Mutex<Option<usize>>,
}

impl Clock for StopClock {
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
        let mut samples_to_stop = lock(&self.samples_to_stop);
        match *samples_to_stop {
            Some(1) => {
                *samples_to_stop = None;
                *lock(&self.sends_at_stop) = Some(self.sends.load(Ordering::Relaxed));
                self.stop.fire();
            }
            Some(left) => *samples_to_stop = Some(left - 1),
            None => {}
        }
        self.inner.sample()
    }

    fn wait(&self, signal: &dyn Watch, deadline: &Deadline, cancel: &dyn Watch) -> Waited {
        self.inner.wait(signal, deadline, cancel)
    }
}

struct SocketScript<'a> {
    client: MountLink<'a>,
    client_address: SocketAddrV4,
    peers: &'a [UdpSocket; 2],
    endpoints: [Peer; 2],
    model: Models,
    clock: &'a StopClock,
    ending: Ending,
    device_requested_read: Arc<AtomicBool>,
    waits: usize,
    warm_count: usize,
    queued_inputs: usize,
    callback_reads: usize,
    callback_answers: usize,
    completion_reads: usize,
}

impl SocketScript<'_> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the socket fixture bounds wall time while the owner uses its scripted clock"
    )]
    fn receive_queued(&mut self, bytes: &mut [u8]) -> Io<Received> {
        let received = self.client.receive(bytes);
        if self.queued_inputs == 0 || !matches!(received, Io::WouldBlock) {
            return received;
        }
        let started = Instant::now();
        loop {
            assert!(
                started.elapsed() < Duration::from_secs(1),
                "{} queued loopback datagrams did not arrive within one second ({:?})",
                self.queued_inputs,
                self.ending,
            );
            match self
                .client
                .wait_read()
                .expect("wait for queued loopback input")
            {
                WaitRead::Unsupported => thread::sleep(Duration::from_millis(1)),
                WaitRead::Ready | WaitRead::Interrupted | WaitRead::TimedOut => (),
            }
            let received = self.client.receive(bytes);
            if !matches!(received, Io::WouldBlock) {
                return received;
            }
        }
    }

    fn callback(&mut self) {
        let [_, file] = &self.peers;
        let bytes = packet(CALLBACK, 1, 1, 5, &IDENTITY_QUESTION);
        assert_eq!(
            file.send_to(&bytes, self.client_address).unwrap(),
            bytes.len()
        );
        self.queued_inputs += 1;
    }

    fn peer_exchange(&mut self, peer: Peer, bytes: &[u8]) {
        let index = self
            .endpoints
            .iter()
            .position(|endpoint| *endpoint == peer)
            .unwrap();
        let mut observed = [0; PACKET_MAX];
        let (len, source) = self.peers[index].recv_from(&mut observed).unwrap();
        assert_eq!(source, SocketAddr::V4(self.client_address));
        assert_eq!(&observed[..len], bytes);
        self.clock.sends.fetch_add(1, Ordering::Relaxed);
        let header = Header::decode(observed[..HEADER_SIZE].try_into().unwrap()).unwrap();
        if header.epoch == CALLBACK.epoch && !header.from_initiator() {
            assert_eq!(self.ending, Ending::Refresh);
            assert_eq!(
                self.waits,
                self.warm_count + 3,
                "callback answered without the refresh wait"
            );
            assert_eq!(header.connection, CALLBACK.connection);
            assert_eq!(header.call, CALLBACK.call);
            assert_eq!(header.packet_type, 1);
            assert_eq!(len, HEADER_SIZE + 440);
            self.callback_answers += 1;
            *lock(&self.clock.sends_at_stop) = Some(self.clock.sends.load(Ordering::Relaxed));
            self.clock.stop.fire();
            return;
        }
        let Some(replies) = self.model.exchange(ENDPOINTS[index], &observed[..len]) else {
            return;
        };
        let reading = self.ending == Ending::ReadSignal
            && self.device_requested_read.load(Ordering::Relaxed)
            && observed[HEADER_SIZE..len].starts_with(&65_537_u32.to_be_bytes());
        if reading {
            // Cross the empty-evidence age during the handed call. This leaves
            // the callback ready but prevents its send in the receive batch.
            self.clock
                .inner
                .advance(Duration::from_millis(1_100))
                .unwrap();
            self.callback();
        }
        for mut reply in replies {
            if reading {
                reply[21] |= 2;
            }
            assert_eq!(
                self.peers[index].send_to(&reply, source).unwrap(),
                reply.len()
            );
            self.queued_inputs += 1;
        }
    }
}

impl Datagram for SocketScript<'_> {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        let received = self.receive_queued(bytes);
        if let Io::Accepted(read) = received {
            self.queued_inputs -= 1;
            let header = Header::decode(bytes[..read.len].first_chunk().unwrap()).unwrap();
            if header.epoch == CALLBACK.epoch && header.from_initiator() {
                self.callback_reads += 1;
                if self.ending == Ending::IdleSignal {
                    // The first sample belongs to the read. The next guards
                    // any send of the reply that read just queued.
                    *lock(&self.clock.samples_to_stop) = Some(2);
                }
            } else if self.ending == Ending::ReadSignal && header.requests_ack() {
                self.completion_reads += 1;
                // Let Rx consume the DATA and queue its ACK before firing.
                *lock(&self.clock.samples_to_stop) = Some(2);
            }
        }
        if (self.ending == Ending::Destroy
            || self.ending == Ending::Refresh && self.waits == self.warm_count + 2)
            && self.callback_reads != 0
            && matches!(received, Io::WouldBlock)
        {
            // This wake provides no fresh empty evidence for the callback.
            // The owner's receive budget returns to the ready device.
            Io::Error(io::ErrorKind::Interrupted)
        } else {
            received
        }
    }

    fn send(&mut self, _: Local, _: Peer, _: &[u8]) -> Io<()> {
        panic!("lab owner must use checked sends");
    }

    fn send_checked(
        &mut self,
        local: Local,
        peer: Peer,
        bytes: &[u8],
        endpoints: [Peer; 2],
        time: &mut dyn FnMut() -> Result<(), SendCutoff>,
    ) -> CheckedSend<Io<()>> {
        let result = self
            .client
            .send_checked(local, peer, bytes, endpoints, time);
        if matches!(
            result,
            CheckedSend::Attempted {
                result: Io::Accepted(()),
                ..
            }
        ) {
            self.peer_exchange(peer, bytes);
        }
        result
    }

    fn wait_mount(&mut self, _: i64) -> Result<WaitMount, io::ErrorKind> {
        assert!(!self.clock.stop.is_set(), "unexpected wait after stop");
        self.waits += 1;
        let warmup_end = self.warm_count + 1; // INIT, then each warmup request.
        if self.waits <= warmup_end {
            return Ok(device_hint(DEVICE_HINT));
        }
        let mut device = DEVICE_HINT;
        let mut udp = MountEvents::default();
        match (self.ending, self.waits - warmup_end) {
            (Ending::IdleSignal, 1) => {
                self.callback();
                device = MountEvents::default();
                udp = DEVICE_HINT;
            }
            (Ending::Destroy | Ending::Refresh, 1) => {
                self.clock
                    .inner
                    .advance(Duration::from_millis(1_100))
                    .unwrap();
                self.callback();
                udp = DEVICE_HINT;
                if self.ending == Ending::Refresh {
                    device = MountEvents::default();
                } else {
                    *lock(&self.clock.sends_at_stop) =
                        Some(self.clock.sends.load(Ordering::Relaxed));
                }
            }
            (Ending::Refresh, 2) => {
                self.clock
                    .inner
                    .advance(Duration::from_millis(250))
                    .unwrap();
                return Ok(WaitMount::TimedOut);
            }
            (Ending::Refresh, 3..) => {
                panic!("callback answer after fresh evidence was not observed")
            }
            (Ending::ReadSignal, 1 | 2) => {} // OPEN and READ.
            _ => panic!(
                "unexpected wait after stop: {:?}, wait {} after INIT and warmup",
                self.ending,
                self.waits - warmup_end
            ),
        }
        Ok(WaitMount::Ready {
            device,
            udp,
            stop_byte: false,
        })
    }
}

fn local_peer() -> UdpSocket {
    let socket = UdpSocket::bind((LOOPBACK, 0)).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(1)))
        .unwrap();
    socket
}

fn closed_port(port: u16) {
    let _rebound = UdpSocket::bind((LOOPBACK, port)).expect("owner socket is still bound");
}

fn socket_device(ending: Ending, trial: Trial, read: Arc<AtomicBool>, port: u16) -> Script {
    let mut frames = warm_requests(trial);
    let node = if trial == Trial::Two { 4 } else { 2 };
    match ending {
        Ending::IdleSignal | Ending::Refresh => {}
        Ending::Destroy => frames.push(frame(38, 2, 0, &[])),
        Ending::ReadSignal => frames.extend([
            frame(14, 3, node, &[0; 8]),
            frame(15, 4, node, &read_body(1, 0, 1)),
        ]),
    }
    let mut device = Script::new(frames);
    if ending == Ending::ReadSignal {
        device.on_receive = Some((4, Box::new(move || read.store(true, Ordering::Relaxed))));
    }
    let owed_id = match ending {
        Ending::IdleSignal | Ending::Refresh => None,
        Ending::Destroy => Some(2),
        Ending::ReadSignal => Some(4),
    };
    device.on_write = owed_id.map(|id| {
        let check: Box<dyn Fn() + Send + Sync> = Box::new(move || closed_port(port));
        (id, check)
    });
    device
}

fn run_socket_stop(ending: Ending, trial: Trial) {
    let warm_count = warm_requests(trial).len();
    let peers = [local_peer(), local_peer()];
    let [location, file] = peers.each_ref().map(|socket| {
        let SocketAddr::V4(at) = socket.local_addr().unwrap() else {
            panic!("expected IPv4")
        };
        at
    });
    let link = Link::bind(LOOPBACK, 0).unwrap();
    let port = link.port().unwrap();
    let (dummy, _other) = UnixStream::pair().unwrap();
    dummy.set_nonblocking(true).unwrap();
    let (reader, _writer) = stop::channel().unwrap();
    let clock = StopClock {
        inner: SeededClock::from_seed(4),
        stop: Arc::new(Flag::default()),
        samples_to_stop: Mutex::new(None),
        sends: AtomicUsize::new(0),
        sends_at_stop: Mutex::new(None),
    };
    let read = Arc::new(AtomicBool::new(false));
    let script = SocketScript {
        client: MountLink::new(link, dummy.as_fd(), &reader).unwrap(),
        client_address: SocketAddrV4::new(LOOPBACK, port),
        peers: &peers,
        endpoints: [Peer(SocketAddr::V4(location)), Peer(SocketAddr::V4(file))],
        model: trial.models(LOOPBACK),
        clock: &clock,
        ending,
        device_requested_read: read.clone(),
        waits: 0,
        warm_count,
        queued_inputs: 0,
        callback_reads: 0,
        callback_answers: 0,
        completion_reads: 0,
    };
    let device = socket_device(ending, trial, read, port);
    let account = Account::new(ironafs_budget::PROCESS_BYTES);
    let cell = CellName::new(b"model.invalid").unwrap();
    let random = SeededRng::new(9);
    with_owner(script, &cell, &clock, &random, |owner| {
        let owner = owner
            .with_send_limit(limit(&clock, [location, file]))
            .with_idle_service(clock.stop.clone())
            .unwrap();
        let config = config(UID, VOLUME.as_bytes(), LOOPBACK, &[LOOPBACK], true);
        let (mut owner, storage) = prepare(owner, &account).unwrap();
        let runner = trial.start(&mut owner, config, &random);
        let sends_before = clock.sends.load(Ordering::Relaxed);
        let ended = run_idle_prepared(
            &device,
            runner,
            |script| {
                assert_eq!(script.callback_reads, 1);
                assert_eq!(
                    script.callback_answers,
                    usize::from(script.ending == Ending::Refresh),
                    "callback answer after fresh evidence was not observed"
                );
                assert_eq!(
                    script.completion_reads,
                    usize::from(script.ending == Ending::ReadSignal)
                );
                script.client.close();
            },
            storage,
        )
        .unwrap();
        assert!(ended.stopped.closing_clean);
        assert!(ended.writes_accepted);
        assert_eq!(
            ended.stopped.cause,
            if ending == Ending::Destroy {
                StopCause::Destroy
            } else {
                StopCause::Signal
            }
        );
        assert_eq!(
            clock.sends.load(Ordering::Relaxed),
            lock(&clock.sends_at_stop).unwrap_or(sends_before)
        );
        closed_port(port);
        assert!(owner.closing_clean());
        Ok(())
    })
    .unwrap();
    let writes = lock(&device.writes);
    match ending {
        Ending::IdleSignal | Ending::Refresh => assert_eq!(writes.len(), warm_count + 1),
        Ending::Destroy => assert_reply(&writes, 2, 0, &[]),
        Ending::ReadSignal => assert_reply(&writes, 4, -4, &[]),
    }
}

#[test]
fn f97a_idle_stop_purges_the_callback_and_closes_the_socket() {
    for trial in TRIALS {
        run_socket_stop(Ending::IdleSignal, trial);
    }
}

#[test]
fn f97a_read_stop_purges_a_callback_and_completion_ack() {
    for trial in TRIALS {
        run_socket_stop(Ending::ReadSignal, trial);
    }
}

#[test]
fn f97h_destroy_closes_the_socket_before_the_device_reply() {
    for trial in TRIALS {
        run_socket_stop(Ending::Destroy, trial);
    }
}

#[test]
fn f97h_fresh_evidence_sends_the_callback_held_before_destroy() {
    for trial in TRIALS {
        run_socket_stop(Ending::Refresh, trial);
    }
}
