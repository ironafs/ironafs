// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The measurements of `docs/specs/network-generation.md`, section 13,
//! made through row 23's site alone (no new call): Q5, the notify socket's
//! bind with the nexthop bit and what it then receives; Q7, the round trip
//! of each dump and of the barrier behind a backlog, with the caps' worst
//! case of links and addresses; Q8, every wait's report with the receive
//! that followed, over overflows and churn; Q9, the duration of each send
//! while another process keeps the routing tables busy; and Q10, the
//! sequence and the port id in the notification of a change another process
//! made.
//!
//! Each is an ignored test, run as root in a network namespace of its own
//! (`unshare --net`), one at a time, with `--nocapture`: it prints one
//! summary line per result, with key=value fields. Q7 also prints one line
//! per barrier attempt, and one per stall of the notify socket's queue,
//! which a test of its own tries to provoke. The tests fail only when the
//! measurement could not be made. Counts and durations come from
//! `IRONAFS_MEASURE_ROUNDS` (Q7 and Q9; 1–1,000, default 1,000) and
//! `IRONAFS_MEASURE_SECONDS` (1–4,800; Q8, default 3,600, and Q7's stall,
//! default 60). Q7 and Q9 run both churn modes by default.
//! `IRONAFS_MEASURE_CHURN` selects only `none` or `routes`. Q7 takes the
//! size of a new socket's receive buffer from
//! `IRONAFS_MEASURE_RECEIVE_BUFFER`, read outside the namespace, where the
//! namespace does not show it.
//! Times are read from the awake clock (`CLOCK_MONOTONIC`), in
//! nanoseconds.

use std::fmt::Write as _;
use std::fs;
use std::io::{BufRead as _, BufReader, Write as _};
use std::os::fd::AsRawFd;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use super::super::super::{RouteSocket, Wake};
use super::{
    AF_INET, AF_INET6, Event, FRA_SRC, HEADER, IFA_ADDRESS, IFLA_MTU, NLM_F_REQUEST, NLMSG_DONE,
    NLMSG_ERROR, PATIENCE, RTA_DST, RTM_GETADDR, RTM_GETLINK, RTM_NEWADDR, RTM_NEWLINK,
    RTM_NEWROUTE, RTM_NEWRULE, batch, dump, events, ip, link_mtu, listed, messages, now, object,
    whole_messages,
};
use crate::dump::harness::{Command, command, role, run};
use crate::route::{Ready, Receipt, RouteError, Waited};

/// `NLMSG_NOOP`, and `NLM_F_ACK`: the barrier is a no-op that asks for an
/// acknowledgement (`netlink(7)`).
const NLMSG_NOOP: u16 = 1;
const NLM_F_ACK: u16 = 4;

/// The caps' worst case (spec 5.5, point 3).
const LINKS: usize = 1024;
const ADDRESSES: usize = 4096;

/// How long one round waits for its answer before it is a failed round:
/// the provisional deadlines' 10 seconds (spec 5.8, point 8), past which
/// the monitor would have ended the attempt anyway.
const ROUND_LIMIT: Duration = Duration::from_secs(10);

/// The awake time allowed to drain queued notifications before a barrier.
const PREP_DRAIN_LIMIT_NS: u64 = 100_000_000;

/// The awake time allowed to refill the notify queue after draining it.
const PREP_REFILL_LIMIT_NS: u64 = 10_000_000_000;

/// How long an unread notify queue may stay as it is, while another process
/// changes routes all the time, before it is a stall to be explained.
const STALL_LIMIT: Duration = Duration::from_secs(1);

/// The receive buffer, as the monitor's (spec 5.5, point 1).
const BUFFER: usize = 65_536;

/// The kernel's release, as `uname -r` prints it.
fn kernel() -> String {
    fs::read_to_string("/proc/sys/kernel/osrelease")
        .unwrap()
        .trim()
        .to_owned()
}

/// A positive number up to the measurement's budget, or the default if unset.
fn setting(name: &str, default: u64, max: u64) -> u64 {
    match std::env::var(name) {
        Ok(value) => value
            .parse()
            .ok()
            .filter(|value| (1..=max).contains(value))
            .unwrap_or_else(|| panic!("{name} must be an integer from 1 through {max}")),
        Err(std::env::VarError::NotPresent) => default,
        Err(error) => panic!("cannot read {name}: {error}"),
    }
}

/// A request of `kind` with sequence `sequence` and `flags`.
fn request(kind: u16, flags: u16, sequence: u32) -> Vec<u8> {
    let mut bytes = if kind == NLMSG_NOOP {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&16_u32.to_ne_bytes());
        bytes.extend_from_slice(&kind.to_ne_bytes());
        bytes.extend_from_slice(&flags.to_ne_bytes());
        bytes.extend_from_slice(&0_u32.to_ne_bytes());
        bytes.extend_from_slice(&0_u32.to_ne_bytes());
        bytes
    } else {
        dump(kind)
    };
    bytes[8..12].copy_from_slice(&sequence.to_ne_bytes());
    bytes
}

/// The `NLMSG_ERROR` answers in one datagram: each its error and the
/// sequence of the header it echoes.
fn answers(datagram: &[u8]) -> Vec<(i32, u32)> {
    messages(datagram)
        .into_iter()
        .filter(|(kind, payload)| *kind == NLMSG_ERROR && payload.len() >= 4 + HEADER)
        .map(|(_, payload)| {
            (
                i32::from_ne_bytes(payload[0..4].try_into().unwrap()),
                u32::from_ne_bytes(payload[12..16].try_into().unwrap()),
            )
        })
        .collect()
}

/// The sequence of each `NLMSG_DONE` in one datagram, and how many
/// messages of `kind` it holds.
fn dones_and_count(datagram: &[u8], kind: u16) -> (Vec<u32>, usize) {
    let mut dones = Vec::new();
    let mut count = 0;
    let mut rest = datagram;
    while rest.len() >= HEADER {
        let length = u32::from_ne_bytes(rest[0..4].try_into().unwrap()) as usize;
        let found = u16::from_ne_bytes(rest[4..6].try_into().unwrap());
        if found == NLMSG_DONE {
            dones.push(u32::from_ne_bytes(rest[8..12].try_into().unwrap()));
        } else if found == kind {
            count += 1;
        }
        rest = &rest[((length + 3) & !3).min(rest.len())..];
    }
    (dones, count)
}

/// The outcome of one waited receive: a datagram's length, or the error.
enum Got {
    Datagram(usize),
    Error(RouteError),
    Nothing,
}

/// One wait on `socket` (with a wake no one signals) for at most `limit`,
/// then, if the socket was reported, one receive.
fn waited_receive(socket: &RouteSocket, wake: &Wake, buffer: &mut [u8], limit: Duration) -> Got {
    match socket.wait(wake, limit) {
        Ok(Waited::Ready(ready)) if ready.socket() => match socket.receive(buffer) {
            Ok(Receipt::Datagram(count)) => Got::Datagram(count),
            Ok(Receipt::NothingQueued | Receipt::Interrupted) => Got::Nothing,
            Err(error) => Got::Error(error),
        },
        Ok(_) => Got::Nothing,
        Err(error) => Got::Error(error),
    }
}

/// The longest, median and 99th percentile of `samples`, in nanoseconds.
fn summary(samples: &mut [u64]) -> String {
    if samples.is_empty() {
        return "n=0".to_owned();
    }
    samples.sort_unstable();
    let at = |fraction: f64| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "a percentile's index into a measurement's samples"
        )]
        let index = ((samples.len() - 1) as f64 * fraction).round() as usize;
        samples[index]
    };
    format!(
        "n={} p50_ns={} p99_ns={} max_ns={}",
        samples.len(),
        at(0.5),
        at(0.99),
        samples[samples.len() - 1]
    )
}

/// The caps' worst case in this namespace: `LINKS` links (lo and dummy
/// links, down, so they hold no link-local address) and `ADDRESSES`
/// addresses (lo's two and IPv6 addresses on the dummies).
fn worst_case() {
    ip("link set lo up");
    let mut lines = String::new();
    for index in 0..LINKS - 1 {
        writeln!(lines, "link add d{index} type dummy").unwrap();
    }
    batch(&lines);
    let mut lines = String::new();
    for index in 0..ADDRESSES - 2 {
        let link = index % (LINKS - 1);
        writeln!(
            lines,
            "address add 2001:db8:{:x}::{:x}/128 dev d{link}",
            index / 0x1_0000,
            index % 0x1_0000 + 1
        )
        .unwrap();
    }
    batch(&lines);
}

/// A process that adds and removes routes in a loop until it is dropped:
/// the route churn of Q7 to Q9.
struct Churn {
    stop: Arc<AtomicBool>,
    writer: Option<thread::JoinHandle<()>>,
    reader: Option<thread::JoinHandle<()>>,
    complaints: Arc<Mutex<Complaints>>,
    child: Child,
}

/// What the churn's process wrote to its standard error: how many lines,
/// and the last.
#[derive(Default)]
struct Complaints {
    lines: u64,
    last: String,
}

impl Churn {
    fn start() -> Self {
        Self::of(Command::new("ip").args(["-force", "-batch", "-"]))
    }

    /// The churn whose lines `command` reads.
    fn of(command: &mut Command) -> Self {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let errors = BufReader::new(child.stderr.take().unwrap());
        let complaints = Arc::new(Mutex::new(Complaints::default()));
        let heard = Arc::clone(&complaints);
        // Read all the time, so that a full pipe never blocks the process.
        let reader = thread::spawn(move || {
            for line in errors.split(b'\n').map_while(Result::ok) {
                let mut heard = heard.lock().unwrap();
                heard.lines += 1;
                heard.last = String::from_utf8_lossy(&line).into_owned();
            }
        });
        let mut input = child.stdin.take().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        let writer = thread::spawn(move || {
            let mut lines = String::new();
            for index in 0..2000 {
                writeln!(
                    lines,
                    "route add 198.18.{}.{}/32 dev lo",
                    index / 250,
                    index % 250
                )
                .unwrap();
            }
            for index in 0..2000 {
                writeln!(
                    lines,
                    "route del 198.18.{}.{}/32 dev lo",
                    index / 250,
                    index % 250
                )
                .unwrap();
            }
            while !stopping.load(Ordering::Relaxed) {
                if input.write_all(lines.as_bytes()).is_err() {
                    return;
                }
            }
        });
        Self {
            stop,
            writer: Some(writer),
            reader: Some(reader),
            complaints,
            child,
        }
    }

    /// Whether the process still runs, or its exit status, and what it wrote
    /// to its standard error.
    fn state(&mut self) -> String {
        let state = match self.child.try_wait().unwrap() {
            None => "running".to_owned(),
            Some(status) => {
                // All it wrote is read once its end of the pipe is closed.
                if let Some(reader) = self.reader.take() {
                    reader.join().unwrap();
                }
                format!("ended ({status})")
            }
        };
        let complaints = self.complaints.lock().unwrap();
        format!(
            "{state}, {} lines on its standard error, the last {:?}",
            complaints.lines, complaints.last
        )
    }
}

impl Drop for Churn {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // A process that no longer reads would hold the writer, and a
        // failed measurement with it.
        if thread::panicking() {
            let _ = self.child.kill();
        }
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

#[test]
fn a_churn_tells_whether_it_runs_and_how_it_ended() {
    let mut reading = Churn::of(Command::new("sh").args(["-c", "exec cat"]));
    assert_eq!(
        reading.state(),
        "running, 0 lines on its standard error, the last \"\""
    );
    drop(reading);
    let mut ended =
        Churn::of(Command::new("sh").args(["-c", "echo one >&2; echo two >&2; exit 3"]));
    let started = now();
    while ended.child.try_wait().unwrap().is_none() {
        assert!(u128::from(now() - started) < PATIENCE.as_nanos());
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
        ended.state(),
        "ended (exit status: 3), 2 lines on its standard error, the last \"two\""
    );
}

/// The bytes queued on the socket whose descriptor is `descriptor`
/// (`/proc/net/netlink`'s `Rmem`, found by the socket's inode).
fn queued(descriptor: i32) -> Option<u64> {
    let link = fs::read_link(format!("/proc/self/fd/{descriptor}")).ok()?;
    let inode = link
        .to_str()?
        .strip_prefix("socket:[")?
        .strip_suffix(']')?
        .to_owned();
    let table = fs::read_to_string("/proc/net/netlink").ok()?;
    table.lines().skip(1).find_map(|line| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        (fields.get(9) == Some(&inode.as_str()))
            .then(|| fields.get(4).and_then(|rmem| rmem.parse().ok()))
            .flatten()
    })
}

/// The bytes queued on `socket`, which the kernel must list.
fn queue(socket: &RouteSocket) -> u64 {
    queued(socket.socket.as_raw_fd()).expect("measure the socket's queue")
}

/// The first size of `socket`'s unread queue other than `from`, or `None` if
/// it stays so for `limit`.
fn queue_change(socket: &RouteSocket, from: u64, limit: Duration) -> Option<u64> {
    let started = now();
    while u128::from(now() - started) < limit.as_nanos() {
        thread::sleep(Duration::from_millis(1));
        let size = queue(socket);
        if size != from {
            return Some(size);
        }
    }
    None
}

/// The name of what a wait reported on the route socket.
fn wait_name(waited: &Result<Waited, RouteError>) -> String {
    match waited {
        Ok(Waited::Ready(ready)) => [
            (ready.readable, "readable"),
            (ready.error, "error"),
            (ready.hangup, "hangup"),
        ]
        .into_iter()
        .filter_map(|(reported, name)| reported.then_some(name))
        .collect::<Vec<_>>()
        .join("+"),
        Ok(Waited::TimedOut) => "timed_out".to_owned(),
        Ok(Waited::Interrupted) => "interrupted".to_owned(),
        Err(_) => "failed".to_owned(),
    }
}

/// The name of a receive's outcome.
const fn receive_name(received: &Result<Receipt, RouteError>) -> &'static str {
    match received {
        Ok(Receipt::Datagram(_)) => "datagram",
        Ok(Receipt::NothingQueued) => "nothing",
        Ok(Receipt::Interrupted) => "interrupted",
        Err(RouteError::Overflow(_)) => "overflow",
        Err(_) => "failed",
    }
}

/// A notify socket whose unread queue stood still for [`STALL_LIMIT`] under
/// churn, while a second notify socket was told of changes.
struct Stall {
    /// The queue's size.
    fill: u64,
    /// What a wait reported, before anything was received.
    waited: String,
    /// Whether the queue still stood there once the second socket had been
    /// told of a change; if not, the churn had only paused.
    silent: bool,
    /// What the one receive made then returned.
    received: &'static str,
    /// Whether the queue moved again after that receive.
    resumed: bool,
}

impl Stall {
    /// Looks at `socket`, whose queue stands at `fill`. A socket that stays
    /// silent after one receive is replaced by the second one, as the
    /// monitor replaces its own after every overflow.
    ///
    /// Panics with the churn's state if the second socket is told of
    /// nothing either: then the churn, not the socket, has stopped.
    fn look(
        socket: &mut RouteSocket,
        wake: &Wake,
        buffer: &mut [u8],
        churn: &mut Churn,
        fill: u64,
    ) -> Self {
        let waited = wait_name(&socket.wait(wake, Duration::from_millis(1)));
        let second = RouteSocket::notify().unwrap();
        assert!(
            queue(&second) > 0 || queue_change(&second, 0, STALL_LIMIT).is_some(),
            "the queue stands at {fill} bytes and a second socket is told of no change: \
             the churn is {}",
            churn.state()
        );
        let silent = queue(socket) == fill;
        let received = receive_name(&socket.receive(buffer));
        let left = queue(socket);
        let resumed = queue_change(socket, left, STALL_LIMIT).is_some();
        if !resumed {
            *socket = second;
        }
        Self {
            fill,
            waited,
            silent,
            received,
            resumed,
        }
    }
}

impl std::fmt::Display for Stall {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "fill:{},wait:{},silent:{},receive:{},resumed:{}",
            self.fill, self.waited, self.silent, self.received, self.resumed
        )
    }
}

/// The notify socket's receive buffer: the size the kernel gives a new
/// socket (`rmem_default`, socket(7)), as the row leaves it. Some kernels
/// show that file only in the first network namespace (Linux
/// 6.8.0-147-generic does), so a run in another is told the value read
/// outside.
fn receive_buffer() -> u64 {
    let shown = fs::read_to_string("/proc/sys/net/core/rmem_default")
        .ok()
        .and_then(|size| size.trim().parse().ok());
    let size = setting(
        "IRONAFS_MEASURE_RECEIVE_BUFFER",
        shown.unwrap_or_default(),
        u64::from(u32::MAX),
    );
    assert!(
        size > 0,
        "this namespace does not show /proc/sys/net/core/rmem_default: set \
         IRONAFS_MEASURE_RECEIVE_BUFFER to what it holds outside"
    );
    size
}

/// What a wait reported and the receive that followed show: `None` if the
/// report is explained, or why it is not (ADR 0005, sheet 23: `POLLERR` is
/// explained only by an error return of that receive, an overflow or
/// another failed receive; `POLLHUP` by no receive outcome).
fn unexplained(ready: Ready, outcome: &Result<Receipt, RouteError>) -> Option<&'static str> {
    if ready.hangup {
        return Some("hangup");
    }
    let error_return = matches!(
        outcome,
        Err(RouteError::Overflow(_) | RouteError::Receive(_))
    );
    (ready.error && !error_return).then_some("error with no error return")
}

#[test]
fn the_q8_logger_finds_each_report_its_receive_does_not_explain() {
    let error = Ready {
        error: true,
        ..Ready::default()
    };
    let hangup = Ready {
        hangup: true,
        ..Ready::default()
    };
    let readable = Ready {
        readable: true,
        ..Ready::default()
    };
    let overflow = || Err(RouteError::Overflow(std::io::Error::from_raw_os_error(105)));
    assert_eq!(unexplained(error, &overflow()), None);
    assert_eq!(
        unexplained(
            error,
            &Err(RouteError::Receive(std::io::Error::from_raw_os_error(9)))
        ),
        None
    );
    assert_eq!(unexplained(readable, &Ok(Receipt::Datagram(20))), None);
    assert_eq!(unexplained(readable, &Ok(Receipt::NothingQueued)), None);
    for outcome in [
        Ok(Receipt::Datagram(20)),
        Ok(Receipt::NothingQueued),
        Err(RouteError::Empty),
    ] {
        assert_eq!(
            unexplained(error, &outcome),
            Some("error with no error return")
        );
    }
    assert_eq!(unexplained(hangup, &overflow()), Some("hangup"));
    assert_eq!(
        unexplained(hangup, &Ok(Receipt::NothingQueued)),
        Some("hangup")
    );
}

#[test]
#[ignore = "a measurement (spec Q5): as root in a network namespace of its own, with iproute2"]
fn q5_the_notify_socket_binds_with_the_nexthop_bit_and_receives_each_kind() {
    ip("link set lo up");
    let bound = RouteSocket::notify();
    let mut line = format!("measure q5 kernel={} bind=", kernel());
    match &bound {
        Ok(_) => line.push_str("ok"),
        Err(error) => write!(line, "failed({error})").unwrap(),
    }
    let Ok(socket) = bound else {
        println!("{line}");
        return;
    };
    let wake = Wake::new().unwrap();
    let mut buffer = vec![0_u8; BUFFER];
    for (name, add, delete, wanted) in [
        (
            "links",
            "link set lo mtu 1500",
            "link set lo mtu 65536",
            link_mtu(1500),
        ),
        (
            "addresses",
            "address add 192.0.2.1/24 dev lo",
            "address del 192.0.2.1/24 dev lo",
            object(RTM_NEWADDR, AF_INET, "192.0.2.1", 24),
        ),
        (
            "routes",
            "-6 route add 2001:db8:2::/64 dev lo",
            "-6 route del 2001:db8:2::/64 dev lo",
            object(RTM_NEWROUTE, AF_INET6, "2001:db8:2::", 64),
        ),
        (
            "rules",
            "rule add from 203.0.113.0/24 table 100",
            "rule del from 203.0.113.0/24 table 100",
            object(RTM_NEWRULE, AF_INET, "203.0.113.0", 24),
        ),
    ] {
        ip(add);
        let started = now();
        let mut seen = false;
        while !seen && now() - started < 5_000_000_000 {
            if let Got::Datagram(count) =
                waited_receive(&socket, &wake, &mut buffer, Duration::from_secs(1))
            {
                seen = events(&buffer[..count]).contains(&wanted);
            }
        }
        ip(delete);
        write!(line, " {name}={}", if seen { "seen" } else { "missed" }).unwrap();
    }
    // The barrier's acknowledgement on this kernel (spec, open items).
    let started = now();
    socket
        .send(&request(NLMSG_NOOP, NLM_F_REQUEST | NLM_F_ACK, 7))
        .unwrap();
    let mut acknowledged = false;
    while !acknowledged && now() - started < 5_000_000_000 {
        if let Got::Datagram(count) =
            waited_receive(&socket, &wake, &mut buffer, Duration::from_secs(1))
        {
            acknowledged = answers(&buffer[..count]).contains(&(0, 7));
        }
    }
    let nexthop = Command::new("ip")
        .args(["nexthop", "add", "id", "7", "dev", "lo"])
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success();
    write!(
        line,
        " noop_ack={} nexthop_objects={}",
        if acknowledged { "yes" } else { "no" },
        if nexthop { "yes" } else { "no" }
    )
    .unwrap();
    println!("{line}");
}

/// One dump round trip on `socket`: from the send to the `NLMSG_DONE`
/// that answers `sequence`, the send's own duration, and the count of
/// `kind` messages; `None` for a failed round.
fn dump_round(
    socket: &RouteSocket,
    wake: &Wake,
    buffer: &mut [u8],
    kind: u16,
    sequence: u32,
) -> Option<(u64, u64, usize)> {
    let message = request(kind, NLM_F_REQUEST | 0x300, sequence);
    let started = now();
    if socket.send(&message).is_err() {
        return None;
    }
    let sent = now() - started;
    let answered = if kind == RTM_GETLINK {
        RTM_NEWLINK
    } else {
        RTM_NEWADDR
    };
    let mut count = 0;
    loop {
        if now() - started > u64::try_from(ROUND_LIMIT.as_nanos()).unwrap() {
            return None;
        }
        match waited_receive(socket, wake, buffer, Duration::from_secs(1)) {
            Got::Datagram(length) => {
                let (dones, found) = dones_and_count(&buffer[..length], answered);
                count += found;
                if dones.contains(&sequence) {
                    return Some((now() - started, sent, count));
                }
            }
            Got::Error(_) => return None,
            Got::Nothing => {}
        }
    }
}

/// How a barrier attempt ended, with its elapsed time on acknowledgement.
enum BarrierOutcome {
    Acknowledged(u64),
    TimedOut,
    SendFailed,
}

/// A barrier attempt with its send duration, pre-send queue fill, and
/// overflow errors observed while waiting for its answer.
struct BarrierRound {
    outcome: BarrierOutcome,
    send_time: u64,
    fill: u64,
    pre_send_overflows: u64,
    overflowed: bool,
}

#[derive(Default)]
struct BarrierCounts {
    overflowed: usize,
    failed_with_overflow: usize,
    failed_without_overflow: usize,
}

impl BarrierCounts {
    /// Count the observations from one attempt, including acknowledged rounds.
    fn record(&mut self, outcome: &BarrierOutcome, overflowed: bool) {
        self.overflowed += usize::from(overflowed);
        match (outcome, overflowed) {
            (BarrierOutcome::Acknowledged(_), _) => {}
            (BarrierOutcome::TimedOut | BarrierOutcome::SendFailed, true) => {
                self.failed_with_overflow += 1;
            }
            (BarrierOutcome::TimedOut | BarrierOutcome::SendFailed, false) => {
                self.failed_without_overflow += 1;
            }
        }
    }
}

#[test]
fn failed_barriers_are_counted_with_their_own_overflow_observation() {
    let mut with = BarrierCounts::default();
    with.record(&BarrierOutcome::TimedOut, true);
    with.record(&BarrierOutcome::Acknowledged(1), false);
    let mut without = BarrierCounts::default();
    without.record(&BarrierOutcome::TimedOut, false);
    without.record(&BarrierOutcome::Acknowledged(1), true);
    assert_eq!((with.overflowed, without.overflowed), (1, 1));
    assert_eq!(
        (with.failed_with_overflow, with.failed_without_overflow),
        (1, 0)
    );
    assert_eq!(
        (
            without.failed_with_overflow,
            without.failed_without_overflow
        ),
        (0, 1)
    );
}

/// Drain the notify socket before building a fresh backlog for this sequence.
fn drain_before_barrier(socket: &RouteSocket, buffer: &mut [u8], sequence: u32) -> u64 {
    let started = now();
    let mut overflows = 0;
    loop {
        assert!(
            now() - started < PREP_DRAIN_LIMIT_NS,
            "barrier sequence={sequence} preparation drain exhausted, pre_send_overflows={overflows}"
        );
        match socket.receive(buffer) {
            Ok(Receipt::NothingQueued) => return overflows,
            Ok(Receipt::Datagram(_) | Receipt::Interrupted) => {}
            Err(RouteError::Overflow(_)) => overflows += 1,
            Err(error) => panic!("barrier sequence={sequence} preparation drain failed: {error}"),
        }
    }
}

/// Refill the drained queue: the size observed at or above the target, and
/// the overflows that stalls on the way showed.
fn refill_before_barrier(
    socket: &mut RouteSocket,
    wake: &Wake,
    buffer: &mut [u8],
    mut churn: Option<&mut Churn>,
    target: u64,
    sequence: u32,
) -> (u64, u64) {
    let waiting = now();
    let mut overflows = 0;
    let mut fill = queue(socket);
    while fill < target {
        assert!(
            now() - waiting < PREP_REFILL_LIMIT_NS,
            "barrier sequence={sequence} preparation refill exhausted, fill={fill}, target={target}"
        );
        if let Some(churn) = churn.as_deref_mut() {
            if let Some(size) = queue_change(socket, fill, STALL_LIMIT) {
                fill = size;
                continue;
            }
            let stall = Stall::look(socket, wake, buffer, churn, fill);
            // Printed at once: a later failure must not lose it.
            println!("measure q7-refill-stall sequence={sequence} {stall}");
            overflows += u64::from(stall.received == "overflow");
        } else {
            batch(
                "address add 2001:db8:ff::1/128 dev lo\n\
                 address del 2001:db8:ff::1/128 dev lo\n",
            );
        }
        fill = queue(socket);
    }
    (fill, overflows)
}

/// One barrier round after verifying the notify queue's prepared backlog.
fn barrier_round(
    socket: &mut RouteSocket,
    wake: &Wake,
    buffer: &mut [u8],
    churn: Option<&mut Churn>,
    target: u64,
    sequence: u32,
) -> BarrierRound {
    let drained = drain_before_barrier(socket, buffer, sequence);
    let (fill, stalled) = refill_before_barrier(socket, wake, buffer, churn, target, sequence);
    let pre_send_overflows = drained + stalled;
    let started = now();
    let sent = socket.send(&request(NLMSG_NOOP, NLM_F_REQUEST | NLM_F_ACK, sequence));
    let send_time = now() - started;
    let mut overflowed = false;
    let outcome = if sent.is_err() {
        BarrierOutcome::SendFailed
    } else {
        loop {
            if now() - started > u64::try_from(ROUND_LIMIT.as_nanos()).unwrap() {
                break BarrierOutcome::TimedOut;
            }
            match waited_receive(socket, wake, buffer, Duration::from_secs(1)) {
                Got::Datagram(length) => {
                    if answers(&buffer[..length]).contains(&(0, sequence)) {
                        break BarrierOutcome::Acknowledged(now() - started);
                    }
                }
                Got::Error(RouteError::Overflow(_)) => overflowed = true,
                Got::Error(_) | Got::Nothing => {}
            }
        }
    };
    BarrierRound {
        outcome,
        send_time,
        fill,
        pre_send_overflows,
        overflowed,
    }
}

#[test]
#[ignore = "a measurement (spec Q7 and Q9): as root in a network namespace of its own, with iproute2"]
fn q7_and_q9_each_round_trip_and_send_at_the_caps_worst_case() {
    let rounds = setting("IRONAFS_MEASURE_ROUNDS", 1000, 1000);
    let modes: &[bool] = match std::env::var("IRONAFS_MEASURE_CHURN").as_deref() {
        Ok("none") => &[false],
        Ok("routes") => &[true],
        Err(std::env::VarError::NotPresent) => &[false, true],
        _ => panic!("IRONAFS_MEASURE_CHURN must be none or routes"),
    };
    let receive_buffer = receive_buffer();
    worst_case();
    let kernel = kernel();
    let request_socket = RouteSocket::request().unwrap();
    let mut notify = RouteSocket::notify().unwrap();
    let wake = Wake::new().unwrap();
    let mut buffer = vec![0_u8; BUFFER];

    let target = receive_buffer
        .checked_mul(3)
        .map(|bytes| bytes / 4)
        .filter(|target| *target > 0)
        .expect("compute a positive backlog target from the notify receive-buffer size");
    println!(
        "measure q7 kernel={kernel} backlog_target_bytes={target} receive_buffer={receive_buffer}"
    );

    for &churn in modes {
        // Keep sequence identities the same when either mode runs on its own.
        let mut sequence = if churn {
            1 + 3 * u32::try_from(rounds).unwrap()
        } else {
            1
        };
        let mut active_churn = churn.then(Churn::start);
        let label = if churn { "routes" } else { "none" };
        let mut dump_summaries = String::new();
        for (name, kind) in [("links", RTM_GETLINK), ("addresses", RTM_GETADDR)] {
            let mut times = Vec::new();
            let mut sends = Vec::new();
            let mut failed = 0;
            let mut counted = 0;
            for _ in 0..rounds {
                sequence += 1;
                match dump_round(&request_socket, &wake, &mut buffer, kind, sequence) {
                    Some((time, send, count)) => {
                        times.push(time);
                        sends.push(send);
                        counted = count;
                    }
                    None => failed += 1,
                }
            }
            writeln!(
                dump_summaries,
                "measure q7 kernel={kernel} churn={label} dump={name} objects={counted} \
                 failed={failed} {}\nmeasure q9 kernel={kernel} churn={label} send=dump-{name} {}",
                summary(&mut times),
                summary(&mut sends)
            )
            .unwrap();
        }
        let mut records = Vec::with_capacity(usize::try_from(rounds).unwrap());
        for _ in 0..rounds {
            sequence += 1;
            records.push((
                sequence,
                barrier_round(
                    &mut notify,
                    &wake,
                    &mut buffer,
                    active_churn.as_mut(),
                    target,
                    sequence,
                ),
            ));
        }
        drop(active_churn);
        print!("{dump_summaries}");

        report_barriers(&kernel, label, records);
    }
}

/// Report barrier evidence after the round loop and churn have ended.
fn report_barriers(kernel: &str, label: &str, records: Vec<(u32, BarrierRound)>) {
    let mut times = Vec::new();
    let mut sends = Vec::new();
    let mut counts = BarrierCounts::default();
    let mut fills = Vec::new();
    for (sequence, round) in records {
        let BarrierRound {
            outcome,
            send_time,
            fill,
            pre_send_overflows,
            overflowed,
        } = round;
        sends.push(send_time);
        fills.push(fill);
        counts.record(&outcome, overflowed);
        let outcome = match outcome {
            BarrierOutcome::Acknowledged(time) => {
                times.push(time);
                "acknowledged"
            }
            BarrierOutcome::TimedOut => "timed_out",
            BarrierOutcome::SendFailed => "send_failed",
        };
        println!(
            "measure q7-round kernel={kernel} churn={label} sequence={sequence} \
             outcome={outcome} pre_send_overflows={pre_send_overflows} \
             overflow_observed={overflowed} fill_bytes={fill} send_ns={send_time}"
        );
    }
    let BarrierCounts {
        overflowed,
        failed_with_overflow,
        failed_without_overflow,
    } = counts;
    let failed = failed_with_overflow + failed_without_overflow;
    fills.sort_unstable();
    println!(
        "measure q7 kernel={kernel} churn={label} barrier failed={failed} overflowed={overflowed} \
         failed_with_observed_overflow={failed_with_overflow} \
         failed_without_observed_overflow={failed_without_overflow} \
         fill_min={} fill_max={} {}",
        fills.first().copied().unwrap_or(0),
        fills.last().copied().unwrap_or(0),
        summary(&mut times)
    );
    println!(
        "measure q9 kernel={kernel} churn={label} send=barrier {}",
        summary(&mut sends)
    );
}

#[test]
#[ignore = "a measurement (spec Q7's stall): as root in a network namespace of its own, with iproute2"]
fn q7_whether_a_drained_socket_is_told_of_changes_again_after_an_overflow() {
    /// Enough stalls to describe; each costs seconds.
    const STALLS: usize = 5;
    let seconds = setting("IRONAFS_MEASURE_SECONDS", 60, 4800);
    ip("link set lo up");
    let mut socket = RouteSocket::notify().unwrap();
    let wake = Wake::new().unwrap();
    let mut buffer = vec![0_u8; BUFFER];
    let mut churn = Churn::start();
    let started = now();
    let (mut rounds, mut overflowed, mut resumed) = (0_u32, 0_u32, 0_u32);
    let mut least_unread = None;
    let mut after_overflow = false;
    let mut stalls = Vec::new();
    while now() - started < seconds * 1_000_000_000 && stalls.len() < STALLS {
        // The queue was drained: does it fill again with no receive?
        let left = queue(&socket);
        let Some(mut fill) = queue_change(&socket, left, STALL_LIMIT) else {
            let stall = Stall::look(&mut socket, &wake, &mut buffer, &mut churn, left);
            stalls.push(format!("after_overflow:{after_overflow},{stall}"));
            after_overflow = false;
            continue;
        };
        resumed += u32::from(after_overflow);
        // Left unread until it takes no more.
        while let Some(size) = queue_change(&socket, fill, Duration::from_millis(10)) {
            fill = size;
        }
        rounds += 1;
        after_overflow = drain_before_barrier(&socket, &mut buffer, rounds) > 0;
        if after_overflow {
            overflowed += 1;
            least_unread = Some(least_unread.map_or(fill, |least: u64| least.min(fill)));
        }
    }
    println!(
        "measure q7-stall kernel={} rounds={rounds} overflowed={overflowed} \
         least_unread_at_overflow={} resumed_without_receive={resumed} stalled={} stalls={}",
        kernel(),
        least_unread.unwrap_or(0),
        stalls.len(),
        if stalls.is_empty() {
            "none".to_owned()
        } else {
            stalls.join(";")
        }
    );
}

#[test]
#[ignore = "a measurement (spec Q8): as root in a network namespace of its own, with iproute2"]
fn q8_every_report_is_explained_by_its_receive_over_overflows_and_churn() {
    let seconds = setting("IRONAFS_MEASURE_SECONDS", 3600, 4800);
    ip("link set lo up");
    let kernel = kernel();
    let socket = RouteSocket::notify().unwrap();
    let wake = Wake::new().unwrap();
    let mut buffer = vec![0_u8; BUFFER];
    let _churn = Churn::start();
    let started = now();
    let mut next_burst = 0_u64;
    let (mut waits, mut errors, mut hangups, mut overflows, mut bursts) = (0, 0, 0, 0, 0);
    let mut unexplained_reports = Vec::new();
    while now() - started < seconds * 1_000_000_000 {
        // Each minute, a burst the socket does not read: the overflow the
        // tests provoke.
        if now() - started >= next_burst {
            let mut lines = String::new();
            for index in 0..4000 {
                writeln!(lines, "address add 2001:db8:9::{index:x}/128 dev lo").unwrap();
            }
            for index in 0..4000 {
                writeln!(lines, "address del 2001:db8:9::{index:x}/128 dev lo").unwrap();
            }
            batch(&lines);
            bursts += 1;
            next_burst += 60_000_000_000;
        }
        let Ok(Waited::Ready(ready)) = socket.wait(&wake, Duration::from_secs(1)) else {
            continue;
        };
        waits += 1;
        errors += u64::from(ready.error);
        hangups += u64::from(ready.hangup);
        let outcome = socket.receive(&mut buffer);
        overflows += u64::from(matches!(outcome, Err(RouteError::Overflow(_))));
        if let Some(reason) = unexplained(ready, &outcome) {
            let outcome = match &outcome {
                Ok(receipt) => format!("{receipt:?}"),
                Err(error) => format!("{error}"),
            };
            unexplained_reports.push(format!("{reason}: {outcome}"));
        }
    }
    println!(
        "measure q8 kernel={kernel} seconds={seconds} bursts={bursts} waits={waits} \
         pollerr={errors} pollhup={hangups} overflows={overflows} unexplained={}",
        unexplained_reports.len()
    );
    for report in unexplained_reports.iter().take(20) {
        println!("measure q8 unexplained {report}");
    }
}

/// The entry test the other process of Q10 runs, and its role.
const OTHER_PROCESS: &str =
    "linux_rtnetlink::tests::kernel::measure::q10_the_other_process_makes_its_changes";
const OTHER_PROCESS_ROLE: &str = "q10-changes";

/// The first link of a network namespace, its loopback.
const LOOPBACK: u32 = 1;

/// `NLM_F_REQUEST | NLM_F_ACK`, and `NLM_F_CREATE | NLM_F_EXCL` for a new
/// object (`netlink(7)`).
const CHANGE: u16 = NLM_F_REQUEST | NLM_F_ACK;
const CREATE: u16 = CHANGE | 0x600;

/// `IFA_LOCAL` and `RTA_OIF` (`rtnetlink(7)`).
const IFA_LOCAL: u16 = 2;
const RTA_OIF: u16 = 4;

/// One change the other process of Q10 makes.
struct Change {
    name: &'static str,
    /// The sequence of the request, chosen so that no notification has it
    /// by chance.
    sequence: u32,
    request: Vec<u8>,
    /// The notification of the change.
    wanted: Event,
}

/// The change `name`: its request is one message of `kind` and `flags`, the
/// fixed part, then the attributes.
fn change(
    name: &'static str,
    sequence: u32,
    (kind, flags): (u16, u16),
    fixed: &[u8],
    attributes: &[(u16, &[u8])],
    wanted: Event,
) -> Change {
    let mut body = fixed.to_vec();
    for (tag, value) in attributes {
        body.extend(u16::try_from(4 + value.len()).unwrap().to_ne_bytes());
        body.extend(tag.to_ne_bytes());
        body.extend(*value);
    }
    // Every value here is a multiple of four bytes: nothing is padded.
    let length = u32::try_from(HEADER + body.len()).unwrap();
    let mut request = length.to_ne_bytes().to_vec();
    request.extend(kind.to_ne_bytes());
    request.extend(flags.to_ne_bytes());
    request.extend(sequence.to_ne_bytes());
    request.extend(0_u32.to_ne_bytes());
    request.extend(body);
    Change {
        name,
        sequence,
        request,
        wanted,
    }
}

/// Q10's changes, those of Q5: the loopback's MTU, an address on it, a route
/// through it and a policy rule, each a message of `rtnetlink(7)`.
fn q10_changes() -> [Change; 4] {
    let index = LOOPBACK.to_ne_bytes();
    // `struct ifinfomsg`: only the index is set, and no flag changes.
    let mut link = [0; 16];
    link[4..8].copy_from_slice(&index);
    // `struct ifaddrmsg`: family, prefix length, flags, scope, index.
    let mut address = [AF_INET, 24, 0, 0, 0, 0, 0, 0];
    address[4..].copy_from_slice(&index);
    // `struct rtmsg`: family, destination and source lengths, TOS, table,
    // protocol, scope, type, then the flags: the main table (254), protocol
    // "static" (4), everywhere (0), unicast (1).
    let route = [AF_INET6, 64, 0, 0, 254, 4, 0, 1, 0, 0, 0, 0];
    // A rule's is the same structure: look in table 100 (type unicast).
    let rule = [AF_INET, 0, 24, 0, 100, 0, 0, 1, 0, 0, 0, 0];
    let destination = object(RTM_NEWROUTE, AF_INET6, "2001:db8:2::", 64);
    [
        change(
            "links",
            0x5100_0001,
            (RTM_NEWLINK, CHANGE),
            &link,
            &[(IFLA_MTU, &1500_u32.to_ne_bytes())],
            link_mtu(1500),
        ),
        change(
            "addresses",
            0x5100_0002,
            (RTM_NEWADDR, CREATE),
            &address,
            &[(IFA_LOCAL, &[192, 0, 2, 1]), (IFA_ADDRESS, &[192, 0, 2, 1])],
            object(RTM_NEWADDR, AF_INET, "192.0.2.1", 24),
        ),
        change(
            "routes",
            0x5100_0003,
            (RTM_NEWROUTE, CREATE),
            &route,
            &[(RTA_DST, &destination.address), (RTA_OIF, &index)],
            object(RTM_NEWROUTE, AF_INET6, "2001:db8:2::", 64),
        ),
        change(
            "rules",
            0x5100_0004,
            (RTM_NEWRULE, CREATE),
            &rule,
            &[(FRA_SRC, &[203, 0, 113, 0])],
            object(RTM_NEWRULE, AF_INET, "203.0.113.0", 24),
        ),
    ]
}

/// The type, the sequence and the port id of a whole message's header.
fn header(message: &[u8]) -> (u16, u32, u32) {
    (
        u16::from_ne_bytes(message[4..6].try_into().unwrap()),
        u32::from_ne_bytes(message[8..12].try_into().unwrap()),
        u32::from_ne_bytes(message[12..16].try_into().unwrap()),
    )
}

#[test]
fn each_request_of_q10_names_the_object_whose_notification_it_waits_for() {
    for change in q10_changes() {
        // One whole message, whose length and attributes the reader checks.
        assert_eq!(whole_messages(&change.request), [&change.request[..]]);
        assert_eq!(events(&change.request), [change.wanted], "{}", change.name);
        assert_eq!(header(&change.request).1, change.sequence);
    }
}

/// The other process of Q10: makes each change with a socket of its own and
/// prints the kernel's answer to each (0, or the error), and its port id.
#[test]
#[ignore = "run only as a child of Q10's measurement, which selects its role"]
fn q10_the_other_process_makes_its_changes() {
    if role().as_deref() != Some(OTHER_PROCESS_ROLE) {
        return;
    }
    let socket = RouteSocket::request().unwrap();
    let wake = Wake::new().unwrap();
    let mut buffer = vec![0_u8; BUFFER];
    // The harness has begun a line of its own.
    println!();
    for change in q10_changes() {
        socket.send(&change.request).unwrap();
        let started = now();
        let mut answer = None;
        while answer.is_none() && now() - started < 5_000_000_000 {
            if let Got::Datagram(count) =
                waited_receive(&socket, &wake, &mut buffer, Duration::from_secs(1))
            {
                answer = answers(&buffer[..count])
                    .into_iter()
                    .find_map(|(error, echoed)| (echoed == change.sequence).then_some(error));
            }
        }
        match answer {
            Some(error) => println!("{}={error}", change.name),
            None => println!("{}=unanswered", change.name),
        }
    }
    println!("port={}", listed(&socket, "Pid"));
}

/// Receives on `socket` until nothing comes for a second, for at most ten:
/// the messages, each whole.
fn received_until_quiet(socket: &RouteSocket, wake: &Wake) -> Vec<Vec<u8>> {
    let mut buffer = vec![0_u8; BUFFER];
    let mut found = Vec::new();
    let started = now();
    while now() - started < 10_000_000_000 {
        match waited_receive(socket, wake, &mut buffer, Duration::from_secs(1)) {
            Got::Datagram(count) => found.extend(
                whole_messages(&buffer[..count])
                    .into_iter()
                    .map(<[u8]>::to_vec),
            ),
            Got::Error(error) => panic!("the notify socket failed: {error}"),
            Got::Nothing => break,
        }
    }
    found
}

#[test]
#[ignore = "a measurement (spec Q10): as root in a network namespace of its own, with iproute2"]
fn q10_what_a_notification_of_another_process_s_change_carries() {
    ip("link set lo up");
    let socket = RouteSocket::notify().unwrap();
    let wake = Wake::new().unwrap();
    // What bringing the loopback up still tells is not Q10's.
    received_until_quiet(&socket, &wake);
    let other = run(&mut command(OTHER_PROCESS, OTHER_PROCESS_ROLE));
    assert!(other.status.success(), "the other process: {other:?}");
    let told = received_until_quiet(&socket, &wake);
    let mut line = format!(
        "measure q10 kernel={} own_port={} other_port={}",
        kernel(),
        listed(&socket, "Pid"),
        other.value("port").unwrap()
    );
    let changes = q10_changes();
    for change in &changes {
        // Every notification of the object: its sequence and its port id.
        let carried: Vec<String> = told
            .iter()
            .filter(|message| events(message).contains(&change.wanted))
            .map(|message| {
                let (_, sequence, port) = header(message);
                format!("{sequence}:{port}")
            })
            .collect();
        let name = change.name;
        write!(
            line,
            " {name}={} {name}_answer={} {name}_sent={} {name}_carried={}",
            if carried.is_empty() { "missed" } else { "seen" },
            other.value(name).unwrap(),
            change.sequence,
            if carried.is_empty() {
                "none".to_owned()
            } else {
                carried.join(",")
            }
        )
        .unwrap();
    }
    // Whether a control reply to the other process reaches this socket too.
    let control = told
        .iter()
        .filter(|message| matches!(header(message).0, NLMSG_ERROR | NLMSG_DONE))
        .count();
    // This socket's own barrier, for the port id its acknowledgement carries.
    socket.send(&request(NLMSG_NOOP, CHANGE, 7)).unwrap();
    let own = received_until_quiet(&socket, &wake)
        .iter()
        .filter(|message| answers(message).contains(&(0, 7)))
        .map(|message| header(message))
        .map(|(_, sequence, port)| format!("{sequence}:{port}"))
        .collect::<Vec<_>>();
    write!(
        line,
        " records={} control_replies={control} noop_ack={} noop_carried={}",
        told.len(),
        if own.is_empty() { "no" } else { "yes" },
        if own.is_empty() {
            "none".to_owned()
        } else {
            own.join(",")
        }
    )
    .unwrap();
    // Undone where it was made, for the tests that share the namespace.
    for (name, undo) in [
        ("links", "link set lo mtu 65536"),
        ("addresses", "address del 192.0.2.1/24 dev lo"),
        ("routes", "-6 route del 2001:db8:2::/64 dev lo"),
        ("rules", "rule del from 203.0.113.0/24 table 100"),
    ] {
        if other.value(name) == Some("0") {
            ip(undo);
        }
    }
    println!("{line}");
}
