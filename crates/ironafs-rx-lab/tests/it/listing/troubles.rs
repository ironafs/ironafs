// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole runs with up to three seeded troubles of the network or the clock,
//! judged by rules that hold whatever happens: names only from a current
//! status, nothing sent late, blind or to a stranger, and an end in time.

use std::{
    cell::RefCell,
    collections::{BTreeMap, VecDeque},
    io::ErrorKind,
    net::Ipv4Addr,
    time::Duration,
};

use ironafs_client::{Datagram, Io, ListingError, Received};
use ironafs_proto::{fs, vl};
use ironafs_rx::{
    NoReplyCause, NotSentCause, Peer,
    machine::Local,
    packet::{HEADER_SIZE, PAYLOAD_MAX},
};
use ironafs_rx_lab::{
    LINK_ENDPOINT, Plan, RunError,
    model::{FILE as FILESERVER, LOCATION},
    run,
};
use ironafs_test_support::{Property, SeededClock, SeededRng, Source};
use ironafs_time::{AwakeInstant, BootInstant, Clock, ClockKind};

use super::{
    ARGS,
    model::{CHILD, CHILD_NAMES, FILE, Model, NAMES, PIECE, Reply, question_packet},
};

const TIME: Duration = Duration::from_secs(120);
const MARGIN: Duration = Duration::from_millis(50);
/// How long the program is held up at each read once nothing is on its way.
const PAUSE: Duration = Duration::from_millis(500);
const STRANGER: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 66);

/// What happens to one read or, for the last three, to one send.
#[derive(Clone, Debug)]
enum Trouble {
    Twice,
    ReadError,
    Lost,
    Late(u64),
    Cut(usize),
    Flip(usize),
    /// A datagram of any octets from an unknown address, read first.
    Stranger(Vec<u8>),
    /// A reset question, from the fileserver's address or an unknown one.
    Reset(bool),
    Suspend(u64),
    Back(bool),
    ClockFails(bool),
    SendLost,
    SendError,
    SendBlocks,
}

use Trouble::{
    Back, ClockFails, Cut, Flip, Late, Lost, ReadError, Reset, SendBlocks, SendError, SendLost,
    Stranger, Suspend, Twice,
};

/// Whether to use more reply packets, and where to inject each trouble.
#[derive(Clone, Debug)]
struct Case {
    largest: bool,
    troubles: Vec<(usize, Trouble)>,
}

const LABELS: [&str; 14] = [
    "twice",
    "read error",
    "lost",
    "late",
    "cut",
    "flip",
    "stranger",
    "reset",
    "suspend",
    "back",
    "clock fails",
    "send lost",
    "send error",
    "send blocks",
];

fn generate(source: &mut Source, file: bool, last_send: [usize; 2]) -> Case {
    let largest = source.weighted(&[3, 1]) == 1;
    let reads = if largest && file {
        210
    } else if largest {
        50
    } else {
        17
    };
    let troubles = source.vec_of(0..=3, |source| {
        let kind = source.usize_in(0..=LABELS.len() - 1);
        source.mark_label(LABELS[kind]);
        let trouble = match kind {
            0 => Twice,
            1 => ReadError,
            2 => Lost,
            3 => Late(source.u64_in(1..=20)),
            4 => Cut(source.usize_in(0..=60)),
            5 => Flip(source.usize_in(0..=HEADER_SIZE * 8 - 1)),
            6 => Stranger(source.bytes(0..=64)),
            7 => Reset(source.bool()),
            8 => Suspend(source.u64_in(1..=130_000)),
            9 => Back(source.bool()),
            10 => ClockFails(source.bool()),
            11 => SendLost,
            12 => SendError,
            _ => SendBlocks,
        };
        let last = if of_send(&trouble) {
            last_send[usize::from(largest)]
        } else {
            reads
        };
        (source.usize_in(0..=last), trouble)
    });
    Case { largest, troubles }
}

const fn of_send(trouble: &Trouble) -> bool {
    matches!(trouble, SendLost | SendError | SendBlocks)
}

struct Packet {
    due: AwakeInstant,
    peer: Peer,
    bytes: Vec<u8>,
    cut: bool,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a separate fact of the run"
)]
/// What a run did, as its transport saw it.
#[derive(Default)]
struct Seen {
    /// Time added by suspends, on top of what waiting took.
    jumped: Duration,
    /// The clock failed or went back.
    clock_lost: bool,
    /// A datagram the table counts was read after the last status request was sent.
    crossed: bool,
    /// An answer was not taken. It is never sent again (rx.md, 5.7).
    unanswered: bool,
    /// A datagram had arrived but was not read when the run gave up its socket.
    unread: bool,
    /// Send indices and labels of faults actually applied by the transport.
    send_faults: Vec<(usize, usize)>,
}

struct Rough<'a> {
    model: &'a mut Model,
    clock: &'a SeededClock,
    start: BootInstant,
    troubles: Vec<(usize, Trouble)>,
    queue: VecDeque<Packet>,
    reads: usize,
    sends: usize,
    seen: &'a RefCell<Seen>,
}

impl Rough<'_> {
    /// Takes the troubles set for this read or send, in their given order.
    fn take(&mut self, send: bool) -> Vec<Trouble> {
        let index = if send { self.sends } else { self.reads };
        let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.troubles)
            .into_iter()
            .partition(|(at, trouble)| *at == index && of_send(trouble) == send);
        self.troubles = later;
        now.into_iter().map(|(_, trouble)| trouble).collect()
    }

    fn clock_trouble(&self, trouble: &Trouble) {
        let kind = |boot| {
            if boot {
                ClockKind::Boot
            } else {
                ClockKind::Awake
            }
        };
        let mut seen = self.seen.borrow_mut();
        match *trouble {
            Suspend(millis) => {
                let jump = Duration::from_millis(millis);
                self.clock.suspend(jump).unwrap();
                seen.jumped += jump;
            }
            Back(boot) => {
                // The clock sees a step back only against its last sample.
                let _ = self.clock.sample();
                self.clock
                    .regress(kind(boot), Duration::from_secs(1))
                    .unwrap();
                let _ = self.clock.sample();
                seen.clock_lost = true;
            }
            ClockFails(boot) => {
                self.clock.set_failing(kind(boot), true);
                seen.clock_lost = true;
            }
            _ => {}
        }
    }

    /// Puts a datagram from `peer` before `packet`, which is read next.
    fn before(&mut self, packet: &mut Packet, peer: Peer, bytes: Vec<u8>) {
        let first = Packet {
            due: packet.due,
            peer,
            bytes,
            cut: false,
        };
        self.queue.push_front(std::mem::replace(packet, first));
    }
}

/// Whether this receive raises the suspect count under callbacks.md, 5.1.1.
fn raises_count(bytes: &[u8], cut: bool) -> bool {
    let question = question_packet(1, "65538 question");
    let exact = !cut
        && bytes.len() == question.len()
        && bytes[7].is_multiple_of(4)
        && (1..1 << 31).contains(&u32::from_be_bytes(bytes[8..12].try_into().unwrap()))
        && bytes[12..16] == question[12..16]
        && bytes[20] == 1
        && matches!(bytes[21], 5 | 7)
        && bytes[22..] == question[22..];
    match (bytes.get(20), bytes.get(21)) {
        (Some(2 | 4), _) => false,
        (Some(1), Some(flags)) if flags & 0xf1 == 0 => false,
        _ => !exact,
    }
}

impl Drop for Rough<'_> {
    fn drop(&mut self) {
        let now = self.clock.awake();
        let due = |packet: &Packet| now.is_ok_and(|now| packet.due <= now);
        self.seen.borrow_mut().unread = self.queue.iter().any(due);
    }
}

impl Datagram for Rough<'_> {
    fn receive(&mut self, out: &mut [u8]) -> Io<Received> {
        if self.queue.is_empty() {
            self.clock.advance(PAUSE).unwrap();
        }
        let now = self.clock.awake();
        let Some(at) = self
            .queue
            .iter()
            .position(|packet| now.is_ok_and(|now| packet.due <= now))
        else {
            return Io::WouldBlock;
        };
        let mut packet = self.queue.remove(at).unwrap();
        let troubles = self.take(false);
        self.reads += 1;
        for trouble in troubles {
            self.clock_trouble(&trouble);
            match trouble {
                Twice => {
                    let (peer, bytes) = (packet.peer, packet.bytes.clone());
                    self.before(&mut packet, peer, bytes);
                }
                ReadError => {
                    self.queue.push_front(packet);
                    return Io::Error(ErrorKind::ConnectionRefused);
                }
                Lost => return Io::WouldBlock,
                Late(millis) => {
                    let late = Duration::from_millis(millis);
                    packet.due = packet.due.checked_add(late).unwrap();
                    self.queue.push_back(packet);
                    return Io::WouldBlock;
                }
                Cut(len) => {
                    packet.cut |= len < packet.bytes.len();
                    packet.bytes.truncate(len);
                }
                Flip(bit) => {
                    if let Some(octet) = packet.bytes.get_mut(bit / 8) {
                        *octet ^= 0x80 >> (bit % 8);
                    }
                }
                Stranger(bytes) => {
                    self.before(&mut packet, Peer((STRANGER, 7001).into()), bytes);
                }
                Reset(known) => {
                    let host = if known { FILESERVER } else { STRANGER };
                    let bytes = question_packet(9, "213 question");
                    self.before(&mut packet, Peer((host, fs::PORT).into()), bytes);
                }
                _ => {}
            }
        }
        self.seen.borrow_mut().crossed |= raises_count(&packet.bytes, packet.cut);
        out[..packet.bytes.len()].copy_from_slice(&packet.bytes);
        Io::Accepted(Received {
            len: packet.bytes.len(),
            cut: packet.cut,
            local: LINK_ENDPOINT,
            peer: packet.peer,
        })
    }

    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()> {
        assert_eq!(local, LINK_ENDPOINT);
        let port = peer.0.port();
        let host = match port {
            vl::PORT => LOCATION,
            fs::PORT => FILESERVER,
            _ => panic!("sent to an unknown port"),
        };
        assert_eq!(peer.0, (host, port).into());
        assert!(!self.seen.borrow().clock_lost, "sent without a sure clock");
        let request = matches!((bytes[20], bytes[21]), (1, 5 | 7));
        let margin = if request { MARGIN } else { Duration::ZERO };
        let now = self.clock.boot().unwrap();
        let elapsed = now.checked_duration_since(self.start).unwrap();
        assert!(elapsed + margin <= TIME, "sent after {elapsed:?}");

        let trouble = self.take(true).into_iter().next();
        let label = match trouble {
            Some(SendLost) => Some(0),
            Some(SendError) => Some(1),
            Some(SendBlocks) => Some(2),
            _ => None,
        };
        if let Some(label) = label {
            self.seen.borrow_mut().send_faults.push((self.sends, label));
        }
        self.sends += 1;
        self.seen.borrow_mut().unanswered |= trouble.is_some() && bytes[21] == 4;
        match trouble {
            Some(SendError) => return Io::Error(ErrorKind::HostUnreachable),
            Some(SendBlocks) => return Io::WouldBlock,
            _ => {}
        }
        if (bytes[20], bytes[21]) == (1, 5) && self.model.is_status(bytes) {
            self.seen.borrow_mut().crossed = false;
        }
        if trouble.is_none() {
            let due = self.clock.awake().unwrap();
            let replies = self.model.serve(port, bytes);
            self.queue.extend(replies.into_iter().map(|bytes| Packet {
                due,
                peer,
                bytes,
                cut: false,
            }));
        }
        Io::Accepted(())
    }
}

/// Runs one case, checks the rules and returns the outcome and observations.
fn judge(prefix: &[&str], case: &Case) -> (&'static str, Seen) {
    let plan = Plan::parse(prefix.iter().copied().chain(ARGS)).unwrap();
    let mut model = Model::new(FILESERVER, Reply::Directory);
    if !prefix.is_empty() {
        model.child();
    }
    if case.largest && !prefix.starts_with(&["--file"]) {
        model.largest_root();
    }
    let contents;
    let expected = match prefix.first() {
        Some(&"--file") => {
            contents = model.file(if case.largest { PIECE + 1 } else { 22 });
            contents.as_slice()
        }
        Some(&"--directory") => CHILD_NAMES,
        _ => NAMES,
    };
    let clock = SeededClock::from_seed(18);
    let start = clock.boot().unwrap();
    let seen = RefCell::default();
    let io = Rough {
        model: &mut model,
        clock: &clock,
        start,
        troubles: case.troubles.clone(),
        queue: VecDeque::new(),
        reads: 0,
        sends: 0,
        seen: &seen,
    };
    let mut out = Vec::new();
    let (_, result) = run(&plan, io, &clock, &SeededRng::new(67), &mut out);
    let seen = seen.into_inner();

    // With a sure clock, a run ends at its deadline, or right after the
    // pauses and suspends that the deadline fell into.
    let elapsed = (!seen.clock_lost).then(|| {
        let end = clock.boot().unwrap();
        end.checked_duration_since(start).unwrap()
    });
    assert!(elapsed.is_none_or(|time| time <= TIME + seen.jumped + PAUSE * 2));
    let harmless = |(_, trouble): &(_, Trouble)| matches!(trouble, Twice | ReadError | SendBlocks);
    if case.troubles.iter().all(harmless) && !seen.unanswered {
        assert!(result.is_ok(), "{result:?}");
    }
    let Err(error) = result else {
        assert_eq!(out, expected);
        assert!(!seen.crossed, "output after a datagram crossed the status");
        assert!(!seen.unread, "output before the last datagram was read");
        let elapsed = elapsed.expect("output without a sure clock");
        assert!(elapsed < TIME, "output after {elapsed:?}");
        return ("output", seen);
    };
    assert_eq!(out, b"");
    let end = match error {
        RunError::Listing(ListingError::NoReply(_, NoReplyCause::PeerLost)) => "silence",
        RunError::Listing(
            ListingError::NoReply(_, NoReplyCause::Deadline)
            | ListingError::NotSent(_, NotSentCause::Deadline),
        ) => "deadline",
        RunError::Clock
        | RunError::Listing(
            ListingError::NoReply(_, NoReplyCause::ClockFailed)
            | ListingError::NotSent(_, NotSentCause::ClockFailed),
        ) => "clock",
        RunError::Listing(ListingError::Stale(_)) => "stale",
        _ => "other",
    };
    (end, seen)
}

/// The last send index for each small and large untroubled listing.
/// The large root's 37 DATA draw 19 ACKs. The full file piece's 186 DATA
/// draw 93, and the second piece adds a request and completion ACK.
const MODES: [(&[&str], [usize; 2]); 3] = [
    (&[], [11, 29]),
    (&["--directory", CHILD], [15, 33]),
    (&["--file", FILE], [19, 113]),
];

#[test]
fn each_send_can_be_lost_fail_or_block() {
    for (prefix, last_sends) in MODES {
        for (largest, last_send) in [false, true].into_iter().zip(last_sends) {
            for index in 0..=last_send + 1 {
                for (label, trouble) in [SendLost, SendError, SendBlocks].into_iter().enumerate() {
                    let case = Case {
                        largest,
                        troubles: vec![(index, trouble)],
                    };
                    let (_, seen) = judge(prefix, &case);
                    let expected: Vec<_> = (index <= last_send)
                        .then_some((index, label))
                        .into_iter()
                        .collect();
                    assert_eq!(seen.send_faults, expected, "{prefix:?} {case:?}");
                }
            }
        }
    }
}

#[test]
fn seeded_troubles_leave_every_run_within_the_rules() {
    for (prefix, last_send) in MODES {
        let mut ends = BTreeMap::<_, u32>::new();
        let mut property = Property::new("a run with up to three troubles").cases(2_000);
        for label in LABELS {
            property = property.require_label(label, 100);
        }
        let file = prefix.starts_with(&["--file"]);
        property.check(
            |source| generate(source, file, last_send),
            |case| {
                let (end, _) = judge(prefix, case);
                *ends.entry(end).or_default() += 1;
            },
        );
        println!("{prefix:?}: {ends:?}");
        for end in ["output", "silence", "deadline", "clock", "stale"] {
            assert!(
                ends.get(end).is_some_and(|&n| n >= 5),
                "{prefix:?} {end}: {ends:?}"
            );
        }
    }
}

#[test]
fn nonzero_identity_fields_cross_the_planned_read() {
    for offset in [22, 24, 25] {
        let mut bytes = question_packet(1, "65538 question");
        bytes[offset] = 1;
        // Two VL replies, two callback questions and both status replies
        // precede the planned fetch's first DATA.
        let case = Case {
            largest: false,
            troubles: vec![(6, Stranger(bytes))],
        };
        let (end, seen) = judge(&[], &case);
        assert!(
            seen.crossed,
            "identity octet {offset}: the judge missed the crossing"
        );
        assert_eq!(end, "stale", "identity octet {offset}");
    }
}

#[test]
fn a_second_file_piece_can_arrive_twice_late_or_never() {
    // Two VL replies, two questions, two root status replies, two status
    // replies below the root, two split directories and one full file piece.
    let second = 12 + (PIECE + 128).div_ceil(PAYLOAD_MAX);
    for (trouble, end) in [
        (None, "output"),
        (Some(Twice), "output"),
        (Some(Late(15)), "output"),
        (Some(Lost), "output"),
        (Some(Suspend(120_000)), "deadline"),
        (Some(Reset(true)), "stale"),
    ] {
        let case = Case {
            largest: true,
            troubles: trouble
                .into_iter()
                .map(|trouble| (second, trouble))
                .collect(),
        };
        assert_eq!(judge(&["--file", FILE], &case).0, end, "{case:?}");
    }
}
