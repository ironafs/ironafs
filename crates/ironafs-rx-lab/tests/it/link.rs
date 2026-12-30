// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The transport over real sockets of this host.

use std::{
    cell::Cell,
    io::ErrorKind,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
    thread,
    time::Duration,
};

use ironafs_client::{
    Call, CheckedSend, Context, Cutoff, Datagram, Io, Owner, Policy, Received, SendCutoff,
    SendLimit, Server, time::deadline_after,
};
use ironafs_config::{CellName, Protocol};
use ironafs_rx::{
    AddrFamily, ConnId, EndpointGeneration, NotSentCause, NullClass, Peer, RpcError, ServiceId,
    acceptor::{Procedure, Request},
    machine::Local,
    packet::{PACKET_MAX, SendHeader, encode_request},
};
use ironafs_rx_lab::Link;
use ironafs_test_support::{Flag, SeededClock, SeededRng};
use ironafs_time::{AwakeInstant, BootInstant, Clock, ClockKind, Deadline, WallTime};

const LOCAL: Local = (AddrFamily::V4, EndpointGeneration(1));

fn at(link: &Link) -> Peer {
    Peer(SocketAddr::from((
        Ipv4Addr::LOCALHOST,
        link.port().unwrap(),
    )))
}

fn next(link: &mut Link, bytes: &mut [u8]) -> Received {
    for _ in 0..2_000 {
        match link.receive(bytes) {
            Io::Accepted(read) => return read,
            Io::WouldBlock => thread::sleep(Duration::from_millis(1)),
            Io::Error(kind) => panic!("{kind}"),
        }
    }
    panic!("no datagram arrived");
}

#[test]
fn a_datagram_arrives_with_the_endpoint_and_its_source() {
    let (mut a, mut b) = (
        Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap(),
        Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap(),
    );
    let (at_a, at_b) = (at(&a), at(&b));
    let mut bytes = [0; PACKET_MAX + 1];
    assert_eq!(b.receive(&mut bytes).map_len(), Io::WouldBlock);
    assert_eq!(a.send(LOCAL, at_b, b"question"), Io::Accepted(()));
    let read = next(&mut b, &mut bytes);
    assert_eq!(
        (read.len, read.cut, read.local, read.peer),
        (8, false, LOCAL, at_a)
    );
    assert_eq!(&bytes[..8], b"question");
    assert_eq!(a.send(LOCAL, at_b, &[1; PACKET_MAX + 1]), Io::Accepted(()));
    assert!(next(&mut b, &mut bytes).cut);
}

#[test]
fn another_generation_and_a_small_buffer_are_refused() {
    let mut a = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let to = at(&a);
    let other = (AddrFamily::V4, EndpointGeneration(2));
    let refused = Io::Error(ErrorKind::InvalidInput);
    assert_eq!(a.send(other, to, b"x"), refused);
    assert_eq!(
        a.receive(&mut [0; PACKET_MAX]).map_len(),
        Io::Error(ErrorKind::InvalidInput)
    );
}

trait MapLen {
    fn map_len(self) -> Io<usize>;
}

impl MapLen for Io<Received> {
    fn map_len(self) -> Io<usize> {
        match self {
            Io::Accepted(read) => Io::Accepted(read.len),
            Io::WouldBlock => Io::WouldBlock,
            Io::Error(kind) => Io::Error(kind),
        }
    }
}

struct Stop;

impl Cutoff for Stop {
    fn stop(&self, reason: SendCutoff) -> ! {
        std::panic::resume_unwind(Box::new(reason))
    }
}

fn lab_owner<'a, D: Datagram>(
    client: D,
    clock: &'a SeededClock,
    random: &'a SeededRng,
    cell: &'a CellName,
    ports: (u16, u16),
) -> Owner<'a, D> {
    const PROCEDURES: &[Procedure<'_>] = &[Procedure {
        request: Request::Exact(b"stop"),
        reply: b"done",
        identity: false,
    }];
    let context = Context {
        cell,
        protocol: Protocol::Afs3,
        configuration: 1,
        credential: (1, 1),
    };
    let mark = BootInstant::from_nanos(1_000_000_000);
    let limit = SendLimit::new(
        SocketAddrV4::new(Ipv4Addr::LOCALHOST, ports.0),
        SocketAddrV4::new(Ipv4Addr::LOCALHOST, ports.1),
        mark,
        BootInstant::from_nanos(2_000_000_000),
        clock.sample().unwrap(),
        &Stop,
    )
    .unwrap();
    Owner::new(
        client,
        clock,
        random,
        LOCAL,
        Some(Policy::new(context, None, None, false, false)),
        PROCEDURES,
        (Duration::ZERO, 1024),
    )
    .unwrap()
    .with_send_limit(limit)
}

/// Gives each required datagram time to reach the real socket before the
/// owner acts on it. Other reads retain the socket's nonblocking behaviour.
struct AwaitInput<'a> {
    link: Link,
    required: &'a Cell<Option<usize>>,
    attempted: &'a Cell<usize>,
}

impl Datagram for AwaitInput<'_> {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        let Some(len) = self.required.get() else {
            return self.link.receive(bytes);
        };
        let read = next(&mut self.link, bytes);
        if read.len == len {
            self.required.set(None);
        }
        Io::Accepted(read)
    }

    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()> {
        self.link.send(local, peer, bytes)
    }

    fn send_checked(
        &mut self,
        local: Local,
        peer: Peer,
        bytes: &[u8],
        endpoints: [Peer; 2],
        time: &mut dyn FnMut() -> Result<(), SendCutoff>,
    ) -> CheckedSend<Io<()>> {
        let result = self.link.send_checked(local, peer, bytes, endpoints, time);
        if matches!(result, CheckedSend::Attempted { .. }) {
            self.attempted.set(self.attempted.get() + 1);
        }
        result
    }
}

/// Queues a valid idle callback first. On Linux the following burst also
/// overflows the receive queue; the caller verifies the loss against sends.
fn queue_idle(file: &mut Link, client: Peer, callback: &[u8]) -> u64 {
    assert_eq!(file.send(LOCAL, client, callback), Io::Accepted(()));
    let mut sent = 1;
    if cfg!(target_os = "linux") {
        let mut large = [0; PACKET_MAX];
        large[..callback.len()].copy_from_slice(callback);
        for _ in 0..8_192 {
            match file.send(LOCAL, client, &large) {
                Io::Accepted(()) => sent += 1,
                Io::WouldBlock => (),
                Io::Error(kind) => panic!("idle flood failed: {kind}"),
            }
        }
    }
    sent
}

/// A full drain batch may refuse admission. Retry only after it accounted
/// for the whole batch so no queued input can reach the incoming role.
fn begin_after_idle(owner: &mut Owner<'_, impl Datagram>, connection: ConnId, deadline: Deadline) {
    for _ in 0..9 {
        let before = owner.suspect_count();
        let result = owner.begin(Call {
            connection,
            server: Server::File,
            bytes: b"read",
            request_cap: 4,
            reply_cap: 4,
            deadline,
            cancel: Arc::new(Flag::default()),
            planning: None,
        });
        if result.is_ok() {
            return;
        }
        assert_eq!(result, Err(RpcError::NotSent(NotSentCause::Admission)));
        assert_eq!(owner.suspect_count() - before, 1_024);
    }
    panic!("idle input was not drained");
}

#[test]
fn lab_loopback_drains_idle_input_and_stops_the_final_ack_at_the_mark() {
    let mut file = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let location = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let client = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let peer = at(&file);
    let client_address = at(&client);
    let clock = SeededClock::starting_at(
        BootInstant::from_nanos(0),
        AwakeInstant::from_nanos(0),
        WallTime::UNIX_EPOCH,
    );
    let random = SeededRng::new(7);
    let cell = CellName::new(b"test.example").unwrap();
    let arrival = clock.sample().unwrap();
    let required = Cell::new(None);
    let attempted = Cell::new(0);
    let mut owner = lab_owner(
        AwaitInput {
            link: client,
            required: &required,
            attempted: &attempted,
        },
        &clock,
        &random,
        &cell,
        (location.port().unwrap(), file.port().unwrap()),
    );
    let connection = owner
        .open(Server::File, peer, ServiceId(1), &NullClass)
        .unwrap();
    let mut callback = [0; 32];
    let len = encode_request(
        SendHeader {
            epoch: 7,
            connection: 8,
            call: 1,
            serial: 1,
            service: ServiceId(1),
        },
        b"stop",
        &mut callback,
    )
    .unwrap();
    let sent = queue_idle(&mut file, client_address, &callback[..len]);
    let deadline =
        deadline_after(&clock, ClockKind::Boot, &arrival, Duration::from_secs(5)).unwrap();
    required.set(Some(len));
    begin_after_idle(&mut owner, connection, deadline);
    assert_eq!(required.get(), None);
    let counted = owner.suspect_count();
    if cfg!(target_os = "linux") {
        assert!(
            (1..sent).contains(&counted),
            "sent {sent}, drained {counted}"
        );
    } else {
        assert_eq!(counted, 1);
    }
    owner.turn();
    let mut bytes = [0; PACKET_MAX + 1];
    let data = next(&mut file, &mut bytes);
    assert_eq!(data.peer, client_address);
    let mut reply = bytes[..data.len].to_vec();
    assert_eq!(attempted.get(), 1);

    assert_eq!(
        file.send(LOCAL, client_address, &callback[..len]),
        Io::Accepted(())
    );
    required.set(Some(len));
    owner.turn();
    assert_eq!(required.get(), None);
    owner.turn();
    let answer = next(&mut file, &mut bytes);
    assert_eq!(answer.peer, client_address);
    assert_eq!(&bytes[28..answer.len], b"done");
    assert_eq!(attempted.get(), 2);

    reply[21] = 4;
    assert_eq!(file.send(LOCAL, client_address, &reply), Io::Accepted(()));
    required.set(Some(reply.len()));
    owner.turn();
    assert_eq!(required.get(), None);
    clock.advance(Duration::from_secs(1)).unwrap();
    let reason = catch_unwind(AssertUnwindSafe(|| {
        let _ = owner.take();
    }))
    .unwrap_err();
    assert_eq!(
        reason.downcast::<SendCutoff>().ok().map(|reason| *reason),
        Some(SendCutoff::Mark)
    );
    assert_eq!(attempted.get(), 2);
    assert_eq!(file.receive(&mut bytes).map_len(), Io::WouldBlock);
}

#[cfg(target_os = "linux")]
#[test]
fn neither_guard_hands_packets_to_the_wrong_address_or_port_for_either_server() {
    use ironafs_client::{CheckedSend, SendRefusal};

    let mut location = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let mut file = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let mut wrong_port = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let ports = (location.port().unwrap(), file.port().unwrap());
    let endpoints = [at(&location), at(&file)];
    let clock = SeededClock::starting_at(
        BootInstant::from_nanos(0),
        AwakeInstant::from_nanos(0),
        WallTime::UNIX_EPOCH,
    );
    let random = SeededRng::new(7);
    let cell = CellName::new(b"test.example").unwrap();
    let deadline = deadline_after(
        &clock,
        ClockKind::Boot,
        &clock.sample().unwrap(),
        Duration::from_secs(1),
    )
    .unwrap();
    let foreign = Ipv4Addr::new(127, 0, 0, 2);
    let mut bytes = [0; PACKET_MAX + 1];
    let mut owner_refuses = |server, peer, sink: &mut Link| {
        let client = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
        let mut owner = lab_owner(client, &clock, &random, &cell, ports);
        let connection = owner.open(server, peer, ServiceId(1), &NullClass).unwrap();
        owner
            .begin(Call {
                connection,
                server,
                bytes: b"read",
                request_cap: 4,
                reply_cap: 4,
                deadline,
                cancel: Arc::new(Flag::default()),
                planning: None,
            })
            .unwrap();
        owner.turn();
        assert_eq!(sink.receive(&mut bytes).map_len(), Io::WouldBlock);
        assert_eq!(
            owner.take().map(Result::unwrap_err),
            Some(ironafs_client::CallError::Rpc(RpcError::NotSent(
                NotSentCause::Admission
            )))
        );
    };
    for (server, port) in [(Server::Location, ports.0), (Server::File, ports.1)] {
        let mut wrong_address = Link::bind(foreign, port).unwrap();
        for (peer, sink) in [
            (Peer(SocketAddr::from((foreign, port))), &mut wrong_address),
            (at(&wrong_port), &mut wrong_port),
        ] {
            let mut client = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
            assert_eq!(
                client.send_checked(LOCAL, peer, b"guard", endpoints, &mut || Ok(())),
                CheckedSend::Refused(SendRefusal::Destination),
            );
            owner_refuses(server, peer, sink);
        }
    }
    owner_refuses(Server::Location, endpoints[1], &mut file);
    owner_refuses(Server::File, endpoints[0], &mut location);
}

const MAX_SMOKE_WAITS: usize = 2_500;

struct SleepingClock<'a> {
    inner: &'a SeededClock,
    waits: std::sync::atomic::AtomicUsize,
    entered: Arc<std::sync::atomic::AtomicBool>,
    cancel: Arc<Flag>,
}

impl Clock for SleepingClock<'_> {
    fn boot(&self) -> Result<BootInstant, ironafs_time::ClockError> {
        self.inner.boot()
    }

    fn awake(&self) -> Result<AwakeInstant, ironafs_time::ClockError> {
        self.inner.awake()
    }

    fn wall(&self) -> Result<WallTime, ironafs_time::ClockError> {
        self.inner.wall()
    }

    fn sample(&self) -> Result<ironafs_time::Stamp, ironafs_time::ClockError> {
        self.inner.sample()
    }

    fn wait(
        &self,
        signal: &dyn ironafs_time::Watch,
        deadline: &Deadline,
        cancel: &dyn ironafs_time::Watch,
    ) -> ironafs_time::Waited {
        use std::sync::atomic::Ordering;
        let count = self.waits.fetch_add(1, Ordering::SeqCst) + 1;
        self.entered.store(true, Ordering::SeqCst);
        if count >= MAX_SMOKE_WAITS {
            self.cancel.fire();
        }
        thread::sleep(Duration::from_millis(1));
        self.inner.wait(signal, deadline, cancel)
    }
}

/// Delegates to a real [`Link`] while signalling when the owner enters
/// `wait_read` so the responder can hold its reply until the wait is active.
/// Independently fires `cancel` after `MAX_SMOKE_WAITS` waits so a lost reply
/// fails instead of hanging.
struct WaitProbe {
    link: Link,
    waited: Arc<std::sync::atomic::AtomicUsize>,
    entered: Arc<std::sync::atomic::AtomicBool>,
    saw_unsupported: Arc<std::sync::atomic::AtomicBool>,
    cancel: Arc<Flag>,
}

impl Datagram for WaitProbe {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        self.link.receive(bytes)
    }

    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()> {
        self.link.send(local, peer, bytes)
    }

    fn send_checked(
        &mut self,
        local: Local,
        peer: Peer,
        bytes: &[u8],
        endpoints: [Peer; 2],
        time: &mut dyn FnMut() -> Result<(), SendCutoff>,
    ) -> CheckedSend<Io<()>> {
        self.link.send_checked(local, peer, bytes, endpoints, time)
    }

    fn can_wait_read(&self) -> bool {
        self.link.can_wait_read()
    }

    fn wait_read(&mut self) -> Result<ironafs_client::WaitRead, ErrorKind> {
        use std::sync::atomic::Ordering;
        let count = self.waited.fetch_add(1, Ordering::SeqCst) + 1;
        self.entered.store(true, Ordering::SeqCst);
        let result = self.link.wait_read();
        if matches!(result, Ok(ironafs_client::WaitRead::Unsupported)) {
            self.saw_unsupported.store(true, Ordering::SeqCst);
        }
        if count >= MAX_SMOKE_WAITS {
            self.cancel.fire();
        }
        result
    }
}

struct FailOnDrop<'a> {
    sent: bool,
    cancel: &'a Flag,
}

impl Drop for FailOnDrop<'_> {
    fn drop(&mut self) {
        if !self.sent {
            self.cancel.fire();
        }
    }
}

fn serve_one_reply_after_wait(
    mut server: Link,
    client_address: Peer,
    gate: &std::sync::atomic::AtomicBool,
    stop: &std::sync::atomic::AtomicBool,
    cancel: &Flag,
) {
    use std::sync::atomic::Ordering;

    let mut guard = FailOnDrop {
        sent: false,
        cancel,
    };
    let mut bytes = [0; PACKET_MAX + 1];
    for _ in 0..2_000 {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        match server.receive(&mut bytes) {
            Io::Accepted(request) => {
                assert_eq!(request.peer, client_address);
                let mut armed = false;
                for _ in 0..2_000 {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    if gate.load(Ordering::SeqCst) {
                        armed = true;
                        break;
                    }
                    thread::sleep(Duration::from_millis(1));
                }
                assert!(armed, "owner did not enter the expected wait before reply");
                let mut reply = bytes[..28].to_vec();
                reply[21] = 4;
                reply.extend_from_slice(b"pong");
                assert_eq!(server.send(LOCAL, client_address, &reply), Io::Accepted(()));
                guard.sent = true;
                return;
            }
            Io::WouldBlock => thread::sleep(Duration::from_millis(1)),
            Io::Error(kind) => panic!("{kind}"),
        }
    }
    panic!("no request arrived");
}

#[test]
fn loopback_fetch_with_link_delivers_reply_and_reports_platform_wait_support() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    let model =
        ironafs_rx_lab::model::ModelLink::new(ironafs_rx_lab::model::Models::new().unwrap());
    assert!(!model.can_wait_read());

    let server = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let client = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    assert_eq!(client.can_wait_read(), cfg!(target_os = "linux"));

    let peer = at(&server);
    let client_address = at(&client);
    let stop = Arc::new(AtomicBool::new(false));
    let waited = Arc::new(AtomicUsize::new(0));
    let wait_entered = Arc::new(AtomicBool::new(false));
    let clock_entered = Arc::new(AtomicBool::new(false));
    let saw_unsupported = Arc::new(AtomicBool::new(false));
    let cancel = Arc::new(Flag::default());
    let gate = if cfg!(target_os = "linux") {
        Arc::clone(&wait_entered)
    } else {
        Arc::clone(&clock_entered)
    };
    let stop_responder = Arc::clone(&stop);
    let cancel_responder = Arc::clone(&cancel);
    let responder = thread::spawn(move || {
        serve_one_reply_after_wait(
            server,
            client_address,
            &gate,
            &stop_responder,
            &cancel_responder,
        );
    });

    let seeded = SeededClock::starting_at(
        BootInstant::from_nanos(0),
        AwakeInstant::from_nanos(0),
        WallTime::UNIX_EPOCH,
    );
    let clock = SleepingClock {
        inner: &seeded,
        waits: AtomicUsize::new(0),
        entered: Arc::clone(&clock_entered),
        cancel: Arc::clone(&cancel),
    };
    let random = SeededRng::new(11);
    let cell = CellName::new(b"test.example").unwrap();
    let context = Context {
        cell: &cell,
        protocol: Protocol::Afs3,
        configuration: 1,
        credential: (1, 1),
    };
    let mut owner = Owner::new(
        WaitProbe {
            link: client,
            waited: Arc::clone(&waited),
            entered: Arc::clone(&wait_entered),
            saw_unsupported: Arc::clone(&saw_unsupported),
            cancel: Arc::clone(&cancel),
        },
        &clock,
        &random,
        LOCAL,
        Some(Policy::new(context, None, None, false, false)),
        &[],
        (Duration::ZERO, 1024),
    )
    .unwrap();
    let connection = owner
        .open(Server::File, peer, ServiceId(1), &NullClass)
        .unwrap();
    let arrival = clock.sample().unwrap();
    let deadline =
        deadline_after(&clock, ClockKind::Boot, &arrival, Duration::from_secs(5)).unwrap();
    let result = owner.fetch(Call {
        connection,
        server: Server::File,
        bytes: b"ping",
        request_cap: 4,
        reply_cap: 4,
        deadline,
        cancel,
        planning: None,
    });
    stop.store(true, Ordering::Relaxed);
    responder.join().unwrap();
    let reply = result.unwrap();
    assert_eq!(reply.reply.bytes, b"pong");

    if cfg!(target_os = "linux") {
        assert!(waited.load(Ordering::SeqCst) >= 1);
        assert!(!saw_unsupported.load(Ordering::SeqCst));
    } else {
        assert_eq!(waited.load(Ordering::SeqCst), 0);
        assert!(clock.waits.load(Ordering::SeqCst) >= 1);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn link_wait_read_returns_timed_out_or_interrupted_when_quiet_and_ready_when_queued() {
    use ironafs_client::WaitRead;

    let mut sender = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let mut receiver = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let target = at(&receiver);

    assert!(matches!(
        receiver.wait_read().unwrap(),
        WaitRead::TimedOut | WaitRead::Interrupted
    ));

    assert_eq!(sender.send(LOCAL, target, b"wake"), Io::Accepted(()));
    let mut ready = false;
    for _ in 0..2_000 {
        match receiver.wait_read().unwrap() {
            WaitRead::Ready => {
                ready = true;
                break;
            }
            WaitRead::TimedOut | WaitRead::Interrupted => {}
            WaitRead::Unsupported => panic!("Linux Link::wait_read returned Unsupported"),
        }
    }
    assert!(ready, "Linux Link::wait_read did not return Ready");

    let mut bytes = [0; PACKET_MAX + 1];
    let read = next(&mut receiver, &mut bytes);
    assert_eq!((read.len, &bytes[..read.len]), (4, &b"wake"[..]));
}

#[cfg(all(unix, not(target_os = "linux")))]
#[test]
fn mount_link_wait_mount_reports_unsupported_off_linux() {
    use std::os::{fd::AsFd as _, unix::net::UnixStream};

    use ironafs_client::WaitMount;
    use ironafs_rx_lab::{MountLink, mount::stop};

    let (device, _device_peer) = UnixStream::pair().unwrap();
    let (stop_reader, _stop_writer) = stop::channel().unwrap();
    let link = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let mut mount = MountLink::new(link, device.as_fd(), &stop_reader).unwrap();
    assert!(!mount.network_change_available());
    assert_eq!(mount.wait_mount(1), Ok(WaitMount::Unsupported));
}

#[cfg(target_os = "linux")]
#[test]
fn mount_link_new_rejects_blocking_device_and_accepts_nonblocking_alias() {
    use std::os::{fd::AsFd as _, unix::net::UnixStream};

    use ironafs_rx_lab::{MountLink, mount::stop};

    let (blocking, _blocking_peer) = UnixStream::pair().unwrap();
    let (stop_reader, _stop_writer) = stop::channel().unwrap();
    let link = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let err = MountLink::new(link, blocking.as_fd(), &stop_reader).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::InvalidInput);

    // Enabling O_NONBLOCK on the open file description satisfies MountLink::new
    // through both the original descriptor and a duplicated alias.
    blocking.set_nonblocking(true).unwrap();
    let alias = blocking.as_fd().try_clone_to_owned().unwrap();
    let link = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let mount = MountLink::new(link, alias.as_fd(), &stop_reader).unwrap();
    let link = mount.into_link();
    let _mount = MountLink::new(link, blocking.as_fd(), &stop_reader).unwrap();
}

#[cfg(target_os = "linux")]
#[test]
fn mount_link_wait_mount_wakes_for_device_udp_and_stop_and_reports_stop_failures() {
    use std::{
        io::{Read as _, Write as _},
        os::{fd::AsFd as _, unix::net::UnixStream},
    };

    use ironafs_client::{MountEvents, WaitMount};
    use ironafs_rx_lab::{MountLink, mount::stop};

    let mut sender = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let receiver = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let target = at(&receiver);
    let (device, mut device_peer) = UnixStream::pair().unwrap();
    device.set_nonblocking(true).unwrap();
    let (stop_reader, mut stop_writer) = stop::channel().unwrap();

    let mut mount = MountLink::new(receiver, device.as_fd(), &stop_reader).unwrap();
    assert!(!mount.network_change_available());

    for bad in [0, -1, 251, i64::MAX] {
        assert_eq!(
            mount.wait_mount(bad),
            Err(ErrorKind::InvalidInput),
            "timeout {bad}"
        );
    }

    let mut saw_timeout = false;
    for _ in 0..16 {
        match mount.wait_mount(1).unwrap() {
            WaitMount::TimedOut => {
                saw_timeout = true;
                break;
            }
            WaitMount::Interrupted => {}
            other => panic!("unexpected quiet mount wait outcome: {other:?}"),
        }
    }
    assert!(
        saw_timeout,
        "quiet MountLink::wait_mount did not observe TimedOut within 16 tries"
    );

    // Device readability wakes without consuming the device byte.
    device_peer.write_all(b"d").unwrap();
    assert_eq!(
        mount.wait_mount(25).unwrap(),
        WaitMount::Ready {
            device: MountEvents {
                readable: true,
                ..MountEvents::default()
            },
            udp: MountEvents::default(),
            stop_byte: false,
        }
    );
    let mut dev_byte = [0];
    assert_eq!((&device).read(&mut dev_byte).unwrap(), 1);
    assert_eq!(dev_byte, *b"d");

    // UDP readability wakes without consuming the datagram.
    assert_eq!(sender.send(LOCAL, target, b"udp"), Io::Accepted(()));
    let mut udp_ready = false;
    for _ in 0..2_000 {
        match mount.wait_mount(25).unwrap() {
            WaitMount::Ready {
                device: dev,
                udp,
                stop_byte: false,
            } if dev == MountEvents::default() && udp.readable => {
                udp_ready = true;
                break;
            }
            WaitMount::TimedOut | WaitMount::Interrupted => {}
            other => panic!("unexpected UDP wait outcome: {other:?}"),
        }
    }
    assert!(udp_ready, "MountLink::wait_mount did not wake for UDP");
    let mut buf = [0; PACKET_MAX + 1];
    let Io::Accepted(read) = mount.receive(&mut buf) else {
        panic!("MountLink::wait_mount consumed the UDP datagram");
    };
    assert_eq!((read.len, &buf[..read.len]), (3, &b"udp"[..]));

    // Stop writer latches, fires watch, writes one wake byte; wait_mount consumes it.
    assert_eq!(stop_writer.stop(), stop::StopWrite::Wrote);
    assert_eq!(
        mount.wait_mount(25).unwrap(),
        WaitMount::Ready {
            device: MountEvents::default(),
            udp: MountEvents::default(),
            stop_byte: true,
        }
    );
    assert_eq!(stop_reader.try_read_byte().unwrap(), stop::StopRead::Empty);

    // Closing the writer after stopping writes a second wake byte; after it is
    // read, the closed stop channel reports EOF/hangup as a wait error.
    assert_eq!(stop_writer.close(), stop::StopWrite::Wrote);
    assert_eq!(
        mount.wait_mount(25).unwrap(),
        WaitMount::Ready {
            device: MountEvents::default(),
            udp: MountEvents::default(),
            stop_byte: true,
        }
    );
    let closed_error = mount.wait_mount(25).unwrap_err();
    assert!(
        matches!(
            closed_error,
            ErrorKind::UnexpectedEof | ErrorKind::BrokenPipe
        ),
        "unexpected closed stop error: {closed_error:?}"
    );
}

#[cfg(unix)]
#[test]
fn mount_link_forwards_send_checked_can_wait_read_and_wait_read() {
    use std::os::{fd::AsFd as _, unix::net::UnixStream};

    use ironafs_client::{SendRefusal, WaitRead};
    use ironafs_rx_lab::{MountLink, mount::stop};

    let sender_link = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let receiver_link = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let sender_peer = at(&sender_link);
    let receiver_peer = at(&receiver_link);
    let expected_can_wait = receiver_link.can_wait_read();

    let (device, _device_peer) = UnixStream::pair().unwrap();
    device.set_nonblocking(true).unwrap();
    let (stop_reader, _stop_writer) = stop::channel().unwrap();

    let mut sender = MountLink::new(sender_link, device.as_fd(), &stop_reader).unwrap();
    let mut receiver = MountLink::new(receiver_link, device.as_fd(), &stop_reader).unwrap();

    assert_eq!(sender.can_wait_read(), expected_can_wait);
    assert_eq!(receiver.can_wait_read(), expected_can_wait);
    assert_eq!(receiver.can_wait_read(), cfg!(target_os = "linux"));

    // Cutoff refusal runs before any UDP send, distinguishing forwarded
    // send_checked from the trait default (SendRefusal::Destination).
    let mut cutoff_samples = 0_usize;
    let refused = sender.send_checked(
        LOCAL,
        receiver_peer,
        b"mount",
        [receiver_peer, receiver_peer],
        &mut || {
            cutoff_samples += 1;
            Err(SendCutoff::Mark)
        },
    );
    assert_eq!(
        refused,
        CheckedSend::Refused(SendRefusal::Cutoff(SendCutoff::Mark))
    );
    assert_eq!(cutoff_samples, 1);

    if cfg!(target_os = "linux") {
        assert!(matches!(
            receiver.wait_read().unwrap(),
            WaitRead::TimedOut | WaitRead::Interrupted
        ));
    } else {
        assert_eq!(receiver.wait_read(), Ok(WaitRead::Unsupported));
    }

    let mut send_samples = 0_usize;
    let sent = sender.send_checked(
        LOCAL,
        receiver_peer,
        b"mount",
        [receiver_peer, receiver_peer],
        &mut || {
            send_samples += 1;
            Ok(())
        },
    );
    assert_eq!(
        sent,
        CheckedSend::Attempted {
            result: Io::Accepted(()),
            cutoff: None,
        }
    );
    assert_eq!(send_samples, 2);

    if cfg!(target_os = "linux") {
        let mut ready = false;
        for _ in 0..2_000 {
            match receiver.wait_read().unwrap() {
                WaitRead::Ready => {
                    ready = true;
                    break;
                }
                WaitRead::TimedOut | WaitRead::Interrupted => {}
                WaitRead::Unsupported => panic!("Linux MountLink::wait_read returned Unsupported"),
            }
        }
        assert!(ready, "Linux MountLink::wait_read did not return Ready");
    }

    let mut receiver_link = receiver.into_link();
    let mut bytes = [0; PACKET_MAX + 1];
    let read = next(&mut receiver_link, &mut bytes);
    assert_eq!(
        (read.len, &bytes[..read.len], read.local, read.peer),
        (5, &b"mount"[..], LOCAL, sender_peer)
    );
}
