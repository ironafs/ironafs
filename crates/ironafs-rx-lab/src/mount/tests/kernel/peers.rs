// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Timestamped loopback peers for the socket-backed mount.

use std::{
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    ops::Range,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
};

use ironafs_client::Server;
use ironafs_rx::packet::{HEADER_SIZE, Header, OutgoingAck, PACKET_MAX, SendHeader, encode_ack};
use ironafs_test_support::{lock, wire::fixture};
use ironafs_time::BootInstant;

use super::super::callback_trace::{
    FIRST_CONTACT, IDENTITY_BYTES, IDLE_QUESTION, RESET_QUESTION, UNANSWERED_QUESTION,
    identity_allowance_ready, is_answer, matches_callbacks, reset_question, same_call,
};
use super::{acceptance::launch, cutoff::process_ended, *};
use crate::{
    CALLBACK_PORT, IDENTITY_QUESTION,
    model::{ENDPOINTS, Models, SECOND_VOLUME, packet},
};

pub(super) const SOCKET_BYTES: &[u8] = b"served by the loopback socket fixture\n";

const CLIENT: (Ipv4Addr, u16) = (Ipv4Addr::LOCALHOST, CALLBACK_PORT);
const MARK_FENCE: &[u8] = b"before mark";
const EXIT_FENCE: &[u8] = b"after exit";
const QUIET_FENCE: &[u8] = b"after quiet window";
const IDLE_RESET: SendHeader = SendHeader {
    call: 2,
    serial: 3,
    ..IDLE_QUESTION
};
const EMPTY_RESET_REPLY: [u8; 28] = [
    0x80, 0, 2, 0xbc, 0, 0, 0, 8, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 2, 1, 4, 0, 0, 0, 0, 0, 1,
];

fn opening_ping(request: &[u8]) -> Vec<u8> {
    let sr3 = include_str!("../../../../../ironafs-rx/tests/fixtures/packet/rx-sr03.txt");
    let hex = sr3
        .lines()
        .find_map(|line| line.split_once(" | ACK reason 6 first 1 w36 1 echo 0 N 1 | "))
        .unwrap()
        .1;
    let mut ping = fixture(hex);
    // Rebind the recorded PING to the opening request's identity.
    ping[..12].copy_from_slice(&request[..12]);
    ping[26..HEADER_SIZE].copy_from_slice(&request[26..HEADER_SIZE]);
    ping
}

enum FirstContact {
    Opening,
    Awaiting { call: u32, root_reply: Vec<Vec<u8>> },
    Complete,
}

impl FirstContact {
    fn answer_call(header: Header, len: usize) -> Option<u32> {
        let payload = match header.call {
            1 => IDENTITY_BYTES,
            2 => 0,
            _ => return None,
        };
        let question = SendHeader {
            call: header.call,
            ..FIRST_CONTACT
        };
        is_answer(header, len, question, payload).then_some(header.call)
    }

    fn exchange(
        &mut self,
        models: &Models,
        endpoint: ironafs_rx::Peer,
        header: Header,
        request: &[u8],
    ) -> Option<Vec<Vec<u8>>> {
        match self {
            Self::Opening => {
                let root_reply = models.exchange(endpoint, request)?;
                assert_eq!(
                    &request[HEADER_SIZE..HEADER_SIZE + 4],
                    &132_u32.to_be_bytes()
                );
                *self = Self::Awaiting {
                    call: 1,
                    root_reply,
                };
                Some(vec![
                    opening_ping(request),
                    packet(FIRST_CONTACT, 1, 1, 5, &IDENTITY_QUESTION),
                ])
            }
            Self::Awaiting { call, root_reply } => {
                if Self::answer_call(header, request.len()) != Some(*call) {
                    return None;
                }
                let ack = SendHeader {
                    // The encoder takes a client epoch. Restore the server epoch below.
                    epoch: FIRST_CONTACT.epoch & 0x7fff_ffff,
                    call: *call,
                    serial: *call * 2,
                    ..FIRST_CONTACT
                };
                let mut bytes = [0; PACKET_MAX];
                let len =
                    encode_ack(ack, OutgoingAck::Delay { first_packet: 2 }, &mut bytes).unwrap();
                bytes[..4].copy_from_slice(&FIRST_CONTACT.epoch.to_be_bytes());
                let mut replies = vec![bytes[..len].to_vec()];
                if *call == 1 {
                    replies.push(reset_question(RESET_QUESTION));
                    *call = 2;
                } else {
                    replies.append(root_reply);
                    *self = Self::Complete;
                }
                Some(replies)
            }
            Self::Complete => models.exchange(endpoint, request),
        }
    }
}

#[derive(Debug)]
struct Packet {
    received_by: BootInstant,
    awake_received_by: AwakeInstant,
    header: Header,
    len: usize,
    identity_payload: Box<[u8]>,
    port: u16,
    second_entry: bool,
    procedure: Option<u32>,
}

impl Packet {
    fn call_key(&self) -> (u16, u32, u32, u32) {
        (
            self.port,
            self.header.epoch,
            self.header.connection,
            self.header.call,
        )
    }

    fn idle_reset(&self) -> bool {
        same_call(self.header, IDLE_RESET)
    }
}

#[derive(Default)]
struct Trace {
    packets: Vec<Packet>,
    refuse_start: Option<u16>,
    startup_abort: Option<Header>,
    refused_file_opcodes: Vec<Option<[u8; 4]>>,
    file_silent_since: Option<usize>,
    held_file_call: Option<Vec<u8>>,
    mark_fences: Vec<(u16, usize)>,
    exit_fences: Vec<(u16, usize)>,
    quiet_fences: usize,
}

impl Trace {
    fn identity_allowance_ready(&self, file_port: u16) -> BootDeadline {
        identity_allowance_ready(
            self.packets
                .iter()
                .map(|p| (p.port, p.header, p.len, p.received_by)),
            file_port,
        )
    }
}

pub(super) struct Peers {
    sockets: [UdpSocket; 2],
    trace: Arc<Mutex<Trace>>,
    models: Arc<Mutex<Models>>,
    timely_fences: Vec<u16>,
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl Peers {
    pub(super) fn start() -> Self {
        Self::with_models(Models::with_file_address(Ipv4Addr::LOCALHOST).unwrap())
    }

    pub(super) fn start_crossing() -> Self {
        Self::with_models(Models::with_two_volumes(Ipv4Addr::LOCALHOST).unwrap())
    }

    fn with_models(mut models: Models) -> Self {
        let sockets = [(); 2].map(|()| {
            let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_millis(100)))
                .unwrap();
            socket
        });
        let stop = Arc::new(AtomicBool::new(false));
        let trace = Arc::new(Mutex::new(Trace::default()));
        models.replace_file(4, SOCKET_BYTES.to_vec()).unwrap();
        let models = Arc::new(Mutex::new(models));
        let threads = sockets
            .iter()
            .zip(ENDPOINTS)
            .map(|(socket, endpoint)| {
                let socket = socket.try_clone().unwrap();
                let (stop, trace, models) = (stop.clone(), trace.clone(), models.clone());
                thread::spawn(move || {
                    record(&socket, endpoint, &trace, &models, &stop);
                })
            })
            .collect();
        Self {
            sockets,
            trace,
            models,
            timely_fences: Vec::new(),
            stop,
            threads,
        }
    }

    pub(super) fn endpoints(&self) -> [String; 2] {
        self.sockets
            .each_ref()
            .map(|socket| socket.local_addr().unwrap().to_string())
    }

    #[track_caller]
    pub(super) fn packet_count(&self) -> usize {
        self.fence();
        lock(&self.trace).packets.len()
    }

    pub(super) fn wait_for_root_start(&self) -> usize {
        let mut end = None;
        assert!(
            poll_awake(WITNESS_WAIT, || {
                let trace = lock(&self.trace);
                let mut roots = trace
                    .packets
                    .iter()
                    .enumerate()
                    .filter(|(_, packet)| packet.procedure == Some(132));
                if let Some((_, first)) = roots.next() {
                    end = roots
                        .find(|(_, packet)| packet.call_key() != first.call_key())
                        .map(|(index, _)| index + 1);
                }
                end.is_some()
            }),
            "the child did not retry the startup root after the callback reset"
        );
        // The file worker consumes the fence only after sending the root reply.
        self.fence();
        end.unwrap()
    }

    pub(super) fn calls_since(
        &self,
        start: usize,
    ) -> (std::collections::BTreeMap<u32, usize>, usize) {
        self.fence();
        let trace = lock(&self.trace);
        // Deduplicate by peer and connection/call, including a copy of a
        // request that first arrived before this listing's boundary.
        let mut seen = std::collections::BTreeSet::new();
        let mut calls = std::collections::BTreeMap::new();
        for (index, packet) in trace.packets.iter().enumerate() {
            if let Some(procedure) = packet.procedure
                && seen.insert(packet.call_key())
                && index >= start
            {
                *calls.entry(procedure).or_default() += 1;
            }
        }
        (calls, trace.packets.len())
    }

    /// Answers the newest held call and lets later file calls proceed.
    pub(super) fn resume_file(&self) {
        let mut trace = lock(&self.trace);
        let call = trace.held_file_call.take().expect("missing held file call");
        let [_, file] = ENDPOINTS;
        let replies = lock(&self.models).exchange(file, &call).unwrap();
        assert!(!replies.is_empty(), "held file call produced no reply");
        for reply in replies {
            assert_eq!(
                self.sockets[1].send_to(&reply, CLIENT).unwrap(),
                reply.len()
            );
        }
        trace.file_silent_since = None;
    }

    pub(super) fn silence_second_entry(&self) -> usize {
        let trace = lock(&self.trace);
        lock(&self.models).set_crossing_condition("second-silent".into());
        trace.packets.len()
    }

    #[track_caller]
    pub(super) fn hold_file_read(&self, fixture: &Fixture, pid: u32) -> CapturedChild {
        let after = {
            let mut trace = lock(&self.trace);
            let after = trace.packets.len();
            trace.held_file_call = None;
            trace.file_silent_since = Some(after);
            after
        };
        let request = launch(
            fixture,
            UID,
            GID,
            "/usr/bin/cat",
            &[fixture.mount.join("one").as_os_str()],
        );
        let port = self.sockets[1].local_addr().unwrap().port();
        self.wait_for_call(fixture, after, pid, request, |p| {
            p.port == port && p.header.starts_incoming()
        })
    }

    #[track_caller]
    pub(super) fn wait_for_second_entry(
        &self,
        fixture: &Fixture,
        after: usize,
        pid: u32,
        request: CapturedChild,
    ) -> CapturedChild {
        self.wait_for_call(fixture, after, pid, request, |p| p.second_entry)
    }

    #[track_caller]
    fn wait_for_call(
        &self,
        fixture: &Fixture,
        after: usize,
        pid: u32,
        mut request: CapturedChild,
        matches: impl Fn(&Packet) -> bool,
    ) -> CapturedChild {
        if poll_awake(WITNESS_WAIT, || {
            lock(&self.trace).packets.iter().skip(after).any(&matches)
        }) {
            return request;
        }
        let serving = !process_ended(pid);
        let status = request.child.try_wait();
        eprintln!(
            "expected request did not reach the silent peer, serving child {pid} running: {serving}, client status: {status:?}, {:?} left to mark",
            fixture.mark_left(),
        );
        {
            let trace = lock(&self.trace);
            eprintln!(
                "{} packets recorded since silence",
                trace.packets.len() - after
            );
            for Packet { port, header, .. } in trace.packets.iter().skip(after) {
                eprintln!(
                    "port {port}, type {}, flags {:#04x}, sequence {}, call {}",
                    header.packet_type, header.flags, header.sequence, header.call
                );
            }
        }
        if matches!(status, Ok(None)) {
            let _ = request.child.kill();
        }
        let output = request_output(request);
        panic!("expected request did not reach the silent peer, client output: {output:?}");
    }

    pub(super) fn send_silent_idle_probe(&self) {
        // callbacks.md §5.1.1 discards procedure 205 silently.
        let bytes = packet(UNANSWERED_QUESTION, 1, 1, 5, &205_u32.to_be_bytes());
        assert_eq!(
            self.sockets[1].send_to(&bytes, CLIENT).unwrap(),
            bytes.len()
        );
    }

    /// Sends the idle probes and returns the trace range witnessed before the read.
    pub(super) fn witness_idle_callback_answer(&self, mark: Option<BootDeadline>) -> Range<usize> {
        let file = &self.sockets[1];
        let file_port = file.local_addr().unwrap().port();
        let ready = lock(&self.trace).identity_allowance_ready(file_port);
        let clock = SystemClock::polling();
        let before_mark = || {
            let now = clock.boot().unwrap();
            assert!(
                mark.is_none_or(|mark| !mark.has_passed(now)),
                "idle callback was not witnessed before the mark"
            );
            now
        };
        loop {
            let left = ready.remaining(before_mark());
            if left.is_zero() {
                break;
            }
            thread::sleep(left.min(Duration::from_millis(100)));
        }

        let start = lock(&self.trace).packets.len();
        before_mark();
        self.send_silent_idle_probe();
        let bytes = packet(IDLE_QUESTION, 1, 1, 5, &IDENTITY_QUESTION);
        before_mark();
        assert_eq!(file.send_to(&bytes, CLIENT).unwrap(), bytes.len());
        assert!(
            poll_awake(WITNESS_WAIT, || {
                before_mark();
                lock(&self.trace).packets.iter().skip(start).any(|p| {
                    p.port == file_port && is_answer(p.header, p.len, IDLE_QUESTION, IDENTITY_BYTES)
                })
            }),
            "missing fileserver identity answer while the mount was idle: {:?}",
            lock(&self.trace).packets,
        );
        start..lock(&self.trace).packets.len()
    }

    #[track_caller]
    pub(super) fn witness_idle_reset_answer(&self) {
        let file = &self.sockets[1];
        let file_port = file.local_addr().unwrap().port();
        let start = lock(&self.trace).packets.len();
        let request = reset_question(IDLE_RESET);
        assert_eq!(file.send_to(&request, CLIENT).unwrap(), request.len());
        assert!(
            poll_awake(WITNESS_WAIT, || lock(&self.trace).packets[start..]
                .iter()
                .any(Packet::idle_reset)),
            "missing fileserver reset answer while the mount was idle: {:?}",
            lock(&self.trace).packets,
        );
        let trace = lock(&self.trace);
        let replies: Vec<_> = trace.packets[start..]
            .iter()
            .filter(|p| p.idle_reset())
            .map(|p| (p.port, p.len, p.header))
            .collect();
        assert_eq!(
            replies,
            [(file_port, 28, Header::decode(&EMPTY_RESET_REPLY).unwrap())]
        );
    }

    pub(super) fn refuse_start(&self, server: Server) {
        let socket = match server {
            Server::Location => &self.sockets[0],
            Server::File => &self.sockets[1],
        };
        lock(&self.trace).refuse_start = Some(socket.local_addr().unwrap().port());
    }

    #[track_caller]
    pub(super) fn assert_root_refusal_exchange(&self) {
        let trace = lock(&self.trace);
        let [location, file] = self
            .sockets
            .each_ref()
            .map(|socket| socket.local_addr().unwrap().port());
        let root = trace
            .packets
            .iter()
            .position(|p| p.port == file && p.header.starts_incoming())
            .expect("missing fileserver root call");
        assert!(
            trace.packets[..root]
                .iter()
                .any(|p| p.port == location && p.header.starts_incoming())
                && trace
                    .packets
                    .iter()
                    .any(|p| p.port == location && p.header.packet_type == 2),
            "root call preceded the location exchange: {:?}",
            trace.packets
        );
        let first = trace.packets[root].header;
        assert_eq!(trace.startup_abort, Some(first));
        for opcode in &trace.refused_file_opcodes {
            assert_eq!(
                *opcode,
                Some(132_u32.to_be_bytes()),
                "wrong opcode in refused fileserver call"
            );
        }
        assert!(
            trace.packets[root..]
                .iter()
                .filter(|p| p.port == file && p.header.starts_incoming())
                .all(|p| {
                    same_call(
                        p.header,
                        SendHeader {
                            epoch: first.epoch,
                            connection: first.connection,
                            call: first.call,
                            serial: first.serial,
                            service: first.service,
                        },
                    )
                }),
            "fileserver requests after the refused root: {:?}",
            trace.packets
        );
    }

    #[track_caller]
    pub(super) fn assert_startup_refusal_exchange(&self, server: Server) {
        self.assert_quiet_after_exit(None);
        let _rebound = UdpSocket::bind(CLIENT).unwrap();
        if server == Server::File {
            self.assert_root_refusal_exchange();
            return;
        }
        let trace = lock(&self.trace);
        let location_port = self.sockets[0].local_addr().unwrap().port();
        let packets = &trace.packets;
        assert!(!packets.is_empty(), "missing location call");
        let first = packets[0].header;
        assert!(first.starts_incoming(), "{packets:?}");
        assert!(
            packets.iter().all(|p| p.port == location_port
                && (p.header.epoch, p.header.connection, p.header.call)
                    == (first.epoch, first.connection, first.call)),
            "{packets:?}"
        );
    }

    pub(super) fn assert_callback_exchange(&self, idle: Range<usize>, reset_probed: bool) {
        let file_port = self.sockets[1].local_addr().unwrap().port();
        let trace = lock(&self.trace);
        assert_eq!(
            trace.packets.iter().filter(|p| p.idle_reset()).count(),
            usize::from(reset_probed),
            "wrong number of idle reset replies"
        );
        assert!(
            matches_callbacks(
                trace.packets.iter().filter(|p| !p.idle_reset()).map(|p| (
                    p.port,
                    p.header,
                    p.len,
                    p.identity_payload.as_ref()
                )),
                file_port,
                idle.clone()
            ),
            "wrong callback exchange in idle packet range {idle:?}: {:?}",
            trace.packets,
        );
    }

    pub(super) fn fence_before_mark(&mut self, mark: BootInstant) {
        let clock = SystemClock::polling();
        for socket in &self.sockets {
            let address = socket.local_addr().unwrap();
            assert_eq!(
                socket.send_to(MARK_FENCE, address).unwrap(),
                MARK_FENCE.len()
            );
            if clock.boot().unwrap() < mark {
                self.timely_fences.push(address.port());
            }
        }
    }

    pub(super) fn assert_quiet(&self, mark: Option<BootInstant>) -> AwakeInstant {
        let last = self.assert_quiet_after_exit(mark);
        let trace = lock(&self.trace);
        for socket in &self.sockets {
            let port = socket.local_addr().unwrap().port();
            assert!(trace.packets.iter().any(|packet| packet.port == port));
        }
        let _rebound = UdpSocket::bind(CLIENT).unwrap();
        last.expect("the mount did not send")
    }

    #[track_caller]
    fn assert_quiet_after_exit(&self, mark: Option<BootInstant>) -> Option<AwakeInstant> {
        // Each loopback socket consumes queued traffic before its own fence.
        // This makes the quiet window independent of when the readers ran.
        for socket in &self.sockets {
            assert_eq!(
                socket
                    .send_to(EXIT_FENCE, socket.local_addr().unwrap())
                    .unwrap(),
                EXIT_FENCE.len()
            );
        }
        thread::sleep(Duration::from_millis(100));
        self.fence();
        let trace = lock(&self.trace);
        for socket in &self.sockets {
            let port = socket.local_addr().unwrap().port();
            let (_, exit) = trace.exit_fences.iter().find(|&&(p, _)| p == port).unwrap();
            assert!(
                trace.packets[*exit..]
                    .iter()
                    .all(|packet| packet.port != port),
                "packets arrived after the exit fence on port {port}"
            );
            if let Some(mark) = mark {
                let before = trace
                    .mark_fences
                    .iter()
                    .find(|&&(p, _)| p == port && self.timely_fences.contains(&p))
                    .map_or(0, |&(_, index)| index);
                for packet in trace.packets[before..]
                    .iter()
                    .filter(|packet| packet.port == port)
                {
                    assert!(
                        packet.received_by < mark,
                        "pre-mark arrival unproved at {mark:?}: {packet:?}"
                    );
                }
            }
        }
        trace
            .packets
            .iter()
            .map(|packet| packet.awake_received_by)
            .max()
    }

    #[track_caller]
    fn fence(&self) {
        let before = lock(&self.trace).quiet_fences;
        for socket in &self.sockets {
            assert_eq!(
                socket
                    .send_to(QUIET_FENCE, socket.local_addr().unwrap())
                    .unwrap(),
                QUIET_FENCE.len()
            );
        }
        assert!(poll_awake(WITNESS_WAIT, || lock(&self.trace).quiet_fences
            == before + self.sockets.len()));
    }
}

impl Drop for Peers {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        for reader in self.threads.drain(..) {
            if let Err(error) = reader.join()
                && !thread::panicking()
            {
                std::panic::resume_unwind(error);
            }
        }
    }
}

fn request_procedure(header: Header, body: Option<&[u8]>) -> Option<u32> {
    body.filter(|_| header.starts_incoming())
        .and_then(|body| body.first_chunk().copied())
        .map(u32::from_be_bytes)
}

fn record(
    socket: &UdpSocket,
    endpoint: ironafs_rx::Peer,
    trace: &Mutex<Trace>,
    models: &Mutex<Models>,
    stop: &AtomicBool,
) {
    let clock = SystemClock::polling();
    let mut bytes = [0; PACKET_MAX + 1];
    let [_, file] = ENDPOINTS;
    let address = socket.local_addr().unwrap();
    let port = address.port();
    let mut first_contact = FirstContact::Opening;
    while !stop.load(Ordering::Acquire) {
        let (len, source) = match socket.recv_from(&mut bytes) {
            Ok(read) => read,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(error) => panic!("peer receive failed: {error}"),
        };
        let received_by = clock.boot().unwrap();
        let awake_received_by = clock.awake().unwrap();
        if source == address {
            let mut trace = lock(trace);
            let fence = (port, trace.packets.len());
            match &bytes[..len] {
                MARK_FENCE => trace.mark_fences.push(fence),
                EXIT_FENCE => trace.exit_fences.push(fence),
                QUIET_FENCE => trace.quiet_fences += 1,
                _ => panic!("unexpected peer fence"),
            }
            continue;
        }
        assert_eq!(source, SocketAddr::from(CLIENT));
        let header = Header::decode(bytes[..HEADER_SIZE].try_into().unwrap()).unwrap();
        let body = bytes.get(HEADER_SIZE..len);
        let procedure = request_procedure(header, body);
        let second_entry = procedure == Some(527)
            && body.and_then(|body| body.get(8..17)) == Some(SECOND_VOLUME.as_bytes());
        let identity_payload = if !header.from_initiator() && len == HEADER_SIZE + IDENTITY_BYTES {
            Box::from(&bytes[HEADER_SIZE..len])
        } else {
            Box::default()
        };
        let mut observed = lock(trace);
        let silent_since = observed.file_silent_since.filter(|_| endpoint == file);
        // First observation of a distinct call wins over any retransmission,
        // including one for an older call that arrives after the newest call.
        if let Some(start) = silent_since
            && header.starts_incoming()
            && !observed.packets[start..].iter().any(|p| {
                p.port == port
                    && p.header.starts_incoming()
                    && (p.header.epoch, p.header.connection, p.header.call)
                        == (header.epoch, header.connection, header.call)
            })
        {
            observed.held_file_call = Some(bytes[..len].to_vec());
        }
        observed.packets.push(Packet {
            received_by,
            awake_received_by,
            header,
            len,
            identity_payload,
            port,
            second_entry,
            procedure,
        });
        let refuse_start = observed.refuse_start == Some(port) && header.starts_incoming();
        if refuse_start && endpoint == file {
            let opcode = body.and_then(|body| body.first_chunk());
            observed.refused_file_opcodes.push(opcode.copied());
        }
        drop(observed);
        // Every fresh lookup needs the location peer before it can call the file peer.
        let replies = if refuse_start {
            let key = SendHeader {
                epoch: header.epoch,
                connection: header.connection,
                call: header.call,
                serial: 20,
                service: header.service,
            };
            Some(vec![packet(key, 0, 4, 0, &1_u32.to_be_bytes())])
        } else if endpoint != file {
            lock(models).exchange(endpoint, &bytes[..len])
        } else if silent_since.is_some() {
            None
        } else {
            first_contact.exchange(&lock(models), endpoint, header, &bytes[..len])
        };
        if let Some(replies) = replies {
            for reply in replies {
                assert_eq!(socket.send_to(&reply, source).unwrap(), reply.len());
            }
            if refuse_start {
                lock(trace).startup_abort.get_or_insert(header);
            }
        }
    }
}
