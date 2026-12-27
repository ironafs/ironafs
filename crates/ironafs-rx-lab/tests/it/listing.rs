// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! One run through the public listing interface with two in-process servers.

use std::{
    cell::Cell,
    collections::VecDeque,
    io::{self, Write},
    net::Ipv4Addr,
    time::Duration,
};

use ironafs_client::{Datagram, Io, ListingError, Received};
use ironafs_proto::{Error, ErrorKind, Procedure, fs, vl};
use ironafs_rx::{NoReplyCause, NotSentCause, Peer, machine::Local};
use ironafs_rx_lab::{BadArgument, Counts, LINK_ENDPOINT, Plan, RunError, run};
use ironafs_test_support::{SeededClock, SeededRng};
use ironafs_time::{Clock, ClockKind, Rng, RngError};

mod model;
#[cfg(target_os = "linux")]
mod process;
mod troubles;

use model::{Model, NAMES, Reply, VOLUME};

const ARGS: [&str; 5] = [
    "192.0.2.1",
    "test.invalid",
    VOLUME,
    "192.0.2.2",
    "192.0.2.3",
];
const LABELS: [&str; 5] = [
    "LOCAL-ADDRESS",
    "CELL",
    "VOLUME",
    "LOCATION-SERVER",
    "FILESERVER",
];

#[test]
fn parse_requires_each_argument_and_checks_its_form() {
    for (at, (name, bad)) in LABELS
        .into_iter()
        .zip([
            "localhost",
            "bad/cell",
            "vol/other",
            "192.0.2.2:7003",
            "::1",
        ])
        .enumerate()
    {
        assert_eq!(Plan::parse(&ARGS[..at]), Err(BadArgument(name)));
        let mut args = ARGS;
        args[at] = bad;
        assert_eq!(Plan::parse(args), Err(BadArgument(name)));
    }
    for bad in ["", "nul\0", "non-ascii-ä", &"a".repeat(65)] {
        let mut args = ARGS;
        args[2] = bad;
        assert_eq!(Plan::parse(args), Err(BadArgument("VOLUME")));
    }
}

#[test]
fn parse_accepts_several_fileservers_but_refuses_group_and_wildcard_addresses() {
    let plan = Plan::parse(ARGS.into_iter().chain(["192.0.2.4", "192.0.2.5"])).unwrap();
    assert_eq!(plan.local, Ipv4Addr::new(192, 0, 2, 1));
    assert_eq!(plan.location, Ipv4Addr::new(192, 0, 2, 2));
    assert_eq!(plan.volume, VOLUME.as_bytes());
    assert_eq!(
        plan.files,
        [
            Ipv4Addr::new(192, 0, 2, 3),
            Ipv4Addr::new(192, 0, 2, 4),
            Ipv4Addr::new(192, 0, 2, 5)
        ]
    );
    for address in ["0.0.0.0", "224.0.0.1", "255.255.255.255"] {
        for at in [0, 3, 4] {
            let mut args = ARGS;
            args[at] = address;
            assert_eq!(Plan::parse(args), Err(BadArgument(LABELS[at])));
        }
        assert_eq!(
            Plan::parse(ARGS.into_iter().chain([address])),
            Err(BadArgument("FILESERVER"))
        );
    }
}

struct Transport<'a> {
    model: &'a mut Model,
    pending: VecDeque<(Peer, Vec<u8>)>,
    location: Ipv4Addr,
    fileserver: Ipv4Addr,
    dropped: &'a Cell<usize>,
    fault: Option<(&'a SeededClock, ClockFault)>,
}

impl Datagram for Transport<'_> {
    fn receive(&mut self, out: &mut [u8]) -> Io<Received> {
        let Some((peer, bytes)) = self.pending.pop_front() else {
            return Io::WouldBlock;
        };
        if let Some((clock, ClockFault::Receive)) = self.fault {
            clock.set_failing(ClockKind::Boot, true);
        }
        out[..bytes.len()].copy_from_slice(&bytes);
        Io::Accepted(Received {
            len: bytes.len(),
            cut: false,
            local: LINK_ENDPOINT,
            peer,
        })
    }

    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()> {
        assert_eq!(local, LINK_ENDPOINT);
        let port = peer.0.port();
        assert_eq!(
            peer.0,
            match port {
                vl::PORT => (self.location, port).into(),
                fs::PORT => (self.fileserver, port).into(),
                _ => panic!("unexpected destination"),
            }
        );
        self.pending.extend(
            self.model
                .receive(port, bytes)
                .into_iter()
                .map(|packet| (peer, packet)),
        );
        Io::Accepted(())
    }
}

impl Drop for Transport<'_> {
    fn drop(&mut self) {
        match self.fault {
            Some((clock, ClockFault::Drop)) => clock.set_failing(ClockKind::Boot, true),
            Some((clock, ClockFault::DropBack)) => {
                clock
                    .regress(ClockKind::Boot, Duration::from_nanos(1))
                    .unwrap();
            }
            _ => {}
        }
        self.dropped.set(self.dropped.get() + 1);
    }
}

#[derive(Clone, Copy)]
enum ClockFault {
    Receive,
    Drop,
    /// The clock goes back at the drop, and can be read again after it.
    DropBack,
}

/// Each invocation owns its sole transport through shutdown and drops it once.
#[track_caller]
fn attempt(
    plan: &Plan,
    model: &mut Model,
    clock: &SeededClock,
    random: &dyn Rng,
    out: &mut dyn Write,
    fault: Option<ClockFault>,
) -> (Counts, Result<(), RunError>) {
    let dropped = Cell::new(0);
    let io = Transport {
        model,
        pending: VecDeque::new(),
        location: Ipv4Addr::new(192, 0, 2, 2),
        fileserver: Ipv4Addr::new(192, 0, 2, 3),
        dropped: &dropped,
        fault: fault.map(|when| (clock, when)),
    };
    let outcome = run(plan, io, clock, random, out);
    assert_eq!(dropped.get(), 1);
    outcome
}

#[test]
fn run_lists_names_in_order_and_draws_a_new_identity_each_time() {
    let mut plan = Plan::parse(ARGS.into_iter().chain(["192.0.2.4"])).unwrap();
    plan.files.rotate_left(1);
    let random = SeededRng::new(67);
    let clock = SeededClock::from_seed(18);
    let mut previous = None;
    for _ in 0..2 {
        let mut model = Model::new(plan.files[1], Reply::Directory);
        let mut out = Vec::new();
        let (counts, result) = attempt(&plan, &mut model, &clock, &random, &mut out, None);
        result.unwrap();
        assert_eq!(out, NAMES);
        assert_eq!(
            counts,
            Counts {
                suspect: 1,
                hints: 0,
                refused: 0
            }
        );
        assert_eq!((model.calls, model.answers), (5, 2));
        assert!(model.uuid.is_some());
        assert_ne!(model.uuid, previous);
        previous = model.uuid;
    }
}

#[test]
fn run_lists_names_after_acknowledging_first_contact_and_split_reply() {
    let plan = Plan::parse(ARGS).unwrap();
    let mut model = Model::new(plan.files[0], Reply::FirstContact);
    let mut out = Vec::new();
    let (counts, result) = attempt(
        &plan,
        &mut model,
        &SeededClock::from_seed(18),
        &SeededRng::new(67),
        &mut out,
        None,
    );
    result.unwrap();
    assert_eq!(out, NAMES);
    assert_eq!((model.calls, model.answers), (5, 2));
    model.assert_acks_sent();
    // Only 213 is suspect. The exact 65538 question is exempt, and ACKs are control packets.
    assert_eq!(counts.suspect, 1);
}

#[test]
fn run_drops_procedure_205_silently_and_counts_it() {
    let plan = Plan::parse(ARGS).unwrap();
    let mut model = Model::new(plan.files[0], Reply::InitState);
    let mut out = Vec::new();
    let (counts, result) = attempt(
        &plan,
        &mut model,
        &SeededClock::from_seed(18),
        &SeededRng::new(67),
        &mut out,
        None,
    );
    result.unwrap();
    assert_eq!(out, NAMES);
    assert_eq!((model.calls, model.answers, counts.suspect), (5, 2, 2));
}

#[test]
fn run_can_fetch_the_largest_directory() {
    let plan = Plan::parse(ARGS).unwrap();
    let mut model = Model::new(plan.files[0], Reply::Directory);
    model.largest_root();
    let mut out = Vec::new();
    let (_, result) = attempt(
        &plan,
        &mut model,
        &SeededClock::from_seed(18),
        &SeededRng::new(67),
        &mut out,
        None,
    );
    result.unwrap();
    assert_eq!(out, NAMES);
    assert_eq!((model.calls, model.answers), (5, 2));
}

#[test]
fn run_refuses_missing_volume_unlisted_site_denial_and_abort_without_output() {
    use Procedure::{FetchData64, FetchStatus, GetEntryByName};
    let plan = Plan::parse(ARGS.into_iter().chain(["127.0.0.3"])).unwrap();
    let other = Ipv4Addr::new(192, 0, 2, 9);
    for (address, outcome, calls, answers, expected) in [
        (
            plan.files[0],
            Reply::Missing,
            1,
            0,
            ListingError::Protocol(Error {
                procedure: GetEntryByName,
                kind: ErrorKind::Aborted,
                field: "outcome",
            }),
        ),
        (
            other,
            Reply::Directory,
            2,
            0,
            ListingError::Address(Error {
                procedure: Procedure::GetAddrs,
                kind: ErrorKind::Offline,
                field: "site address outside allowed set",
            }),
        ),
        (
            // Named by the operator, but the location server is not local.
            plan.files[1],
            Reply::Directory,
            2,
            0,
            ListingError::Address(Error {
                procedure: Procedure::GetAddrs,
                kind: ErrorKind::Offline,
                field: "unusable site address",
            }),
        ),
        (
            plan.files[0],
            Reply::Denied,
            5,
            2,
            ListingError::Denied(FetchData64),
        ),
        (
            plan.files[0],
            Reply::Abort,
            3,
            0,
            ListingError::Protocol(Error {
                procedure: FetchStatus,
                kind: ErrorKind::Aborted,
                field: "outcome",
            }),
        ),
    ] {
        let mut out = Vec::new();
        let mut model = Model::new(address, outcome);
        let (counts, result) = attempt(
            &plan,
            &mut model,
            &SeededClock::from_seed(18),
            &SeededRng::new(67),
            &mut out,
            None,
        );
        assert!(
            matches!(result, Err(RunError::Listing(actual)) if actual == expected),
            "{result:?}"
        );
        assert_eq!(out, b"");
        assert_eq!((model.calls, model.answers), (calls, answers));
        assert_eq!(counts.suspect, u64::from(answers == 2));
    }
}

#[test]
fn run_ends_silence_at_the_single_boot_deadline() {
    let plan = Plan::parse(ARGS).unwrap();
    let mut model = Model::new(plan.files[0], Reply::Silent);
    let clock = SeededClock::from_seed(18);
    let start = clock.boot().unwrap();
    // Leave less awake time than Rx's peer-loss timer, so the original
    // request deadline is the first end a silent peer meets.
    let random = LateDraw {
        clock: &clock,
        random: SeededRng::new(67),
        pause: Duration::from_secs(110),
    };
    let mut out = Vec::new();
    let (_, result) = attempt(&plan, &mut model, &clock, &random, &mut out, None);
    assert!(
        matches!(
            result,
            Err(RunError::Listing(ListingError::NoReply(
                Procedure::GetEntryByName,
                NoReplyCause::Deadline,
            )))
        ),
        "{result:?}"
    );
    assert_eq!(
        clock.boot().unwrap().checked_duration_since(start),
        Some(Duration::from_secs(120))
    );
    assert_eq!(model.calls, 1);
    assert_eq!(out, b"");
}

/// Models the process being descheduled before the first outgoing hand-off.
struct LateDraw<'a> {
    clock: &'a SeededClock,
    random: SeededRng,
    pause: Duration,
}

impl Rng for LateDraw<'_> {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RngError> {
        if bytes.len() == 16 {
            self.clock.suspend(self.pause).unwrap();
        }
        self.random.fill(bytes)
    }
}

#[test]
fn run_hands_off_at_fifty_milliseconds_but_refuses_inside_the_margin() {
    let plan = Plan::parse(ARGS).unwrap();
    for (elapsed, accepted) in [(119_950, true), (119_951, false)] {
        let mut model = Model::new(plan.files[0], Reply::Directory);
        let clock = SeededClock::from_seed(18);
        let mut out = Vec::new();
        let random = LateDraw {
            clock: &clock,
            random: SeededRng::new(67),
            pause: Duration::from_millis(elapsed),
        };
        let (_, result) = attempt(&plan, &mut model, &clock, &random, &mut out, None);
        if accepted {
            result.unwrap();
            assert_eq!(out, NAMES);
            assert_eq!(model.calls, 5);
        } else {
            assert!(
                matches!(
                    result,
                    Err(RunError::Listing(ListingError::NotSent(
                        Procedure::GetEntryByName,
                        NotSentCause::Deadline,
                    )))
                ),
                "{result:?}"
            );
            assert_eq!(out, b"");
            assert_eq!(model.calls, 0);
        }
    }
}

#[test]
fn run_refuses_failed_clock_and_random_draw_without_output() {
    let plan = Plan::parse(ARGS).unwrap();
    for failure in [RunError::Clock, RunError::Random] {
        let mut model = Model::new(plan.files[0], Reply::Directory);
        let clock = SeededClock::from_seed(18);
        clock.set_failing(ClockKind::Boot, matches!(failure, RunError::Clock));
        let random = SeededRng::new(67);
        random.set_failing(matches!(failure, RunError::Random));
        let mut out = Vec::new();
        let (counts, result) = attempt(&plan, &mut model, &clock, &random, &mut out, None);
        let error = result.unwrap_err();
        assert_eq!(
            std::mem::discriminant(&error),
            std::mem::discriminant(&failure)
        );
        assert_eq!(counts, Counts::default());
        assert_eq!(model.calls, 0);
        assert_eq!(out, b"");
    }
}

#[test]
fn run_retires_after_the_clock_fails_on_a_reply() {
    let plan = Plan::parse(ARGS).unwrap();
    let mut model = Model::new(plan.files[0], Reply::Directory);
    let mut out = Vec::new();
    let (_, result) = attempt(
        &plan,
        &mut model,
        &SeededClock::from_seed(18),
        &SeededRng::new(67),
        &mut out,
        Some(ClockFault::Receive),
    );
    assert!(
        matches!(
            result,
            Err(RunError::Listing(ListingError::NoReply(
                Procedure::GetEntryByName,
                NoReplyCause::ClockFailed,
            )))
        ),
        "{result:?}"
    );
    assert_eq!(model.calls, 1);
    assert_eq!(out, b"");
}

#[test]
fn run_refuses_output_if_the_clock_fails_after_listing_acceptance() {
    let plan = Plan::parse(ARGS).unwrap();
    for fault in [ClockFault::Drop, ClockFault::DropBack] {
        let mut model = Model::new(plan.files[0], Reply::Directory);
        let mut out = Vec::new();
        let (counts, result) = attempt(
            &plan,
            &mut model,
            &SeededClock::from_seed(18),
            &SeededRng::new(67),
            &mut out,
            Some(fault),
        );
        assert!(matches!(result, Err(RunError::Clock)), "{result:?}");
        assert_eq!((model.calls, model.answers), (5, 2));
        assert_eq!(counts.suspect, 1);
        assert_eq!(out, b"");
    }
}

#[test]
fn run_escapes_the_names_that_it_prints() {
    let plan = Plan::parse(ARGS).unwrap();
    let mut model = Model::new(plan.files[0], Reply::Directory);
    model.rename(b"small.txt", b"aaa\\\x07\x1b\x7f\xffx");
    let mut out = Vec::new();
    let (_, result) = attempt(
        &plan,
        &mut model,
        &SeededClock::from_seed(18),
        &SeededRng::new(67),
        &mut out,
        None,
    );
    result.unwrap();
    assert_eq!(
        out,
        b".\n..\naaa\\\\\\x07\\x1b\\x7f\\xffx\nmid.bin\nbig.bin\n"
    );
}

#[derive(Default)]
struct BrokenOutput {
    writes: usize,
}

impl Write for BrokenOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.writes += 1;
        assert_eq!(bytes, NAMES);
        Err(io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        panic!("a rejected write must end output")
    }
}

#[test]
fn run_fails_once_if_an_accepted_listing_cannot_be_written() {
    let plan = Plan::parse(ARGS).unwrap();
    let mut model = Model::new(plan.files[0], Reply::Directory);
    let mut out = BrokenOutput::default();
    let (counts, result) = attempt(
        &plan,
        &mut model,
        &SeededClock::from_seed(18),
        &SeededRng::new(67),
        &mut out,
        None,
    );
    assert!(
        matches!(result, Err(RunError::Output(error)) if error.kind() == io::ErrorKind::BrokenPipe)
    );
    assert_eq!((model.calls, model.answers), (5, 2));
    assert_eq!(counts.suspect, 1);
    assert_eq!(out.writes, 1);
}

/// A buffered writer whose destination refuses the buffer at flush time.
#[derive(Default)]
struct BrokenFlush {
    pending: Vec<u8>,
    flushes: usize,
}

impl Write for BrokenFlush {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.pending.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flushes += 1;
        assert_eq!(self.pending, NAMES);
        self.pending.clear();
        Err(io::ErrorKind::BrokenPipe.into())
    }
}

#[test]
fn run_reports_a_flush_error_after_an_accepted_listing() {
    let plan = Plan::parse(ARGS).unwrap();
    let mut model = Model::new(plan.files[0], Reply::Directory);
    let mut out = BrokenFlush::default();
    let (_, result) = attempt(
        &plan,
        &mut model,
        &SeededClock::from_seed(18),
        &SeededRng::new(67),
        &mut out,
        None,
    );
    assert!(
        matches!(result, Err(RunError::Output(error)) if error.kind() == io::ErrorKind::BrokenPipe)
    );
    assert_eq!((model.calls, model.answers), (5, 2));
    assert_eq!(out.flushes, 1);
    assert_eq!(out.pending, b"");
}
