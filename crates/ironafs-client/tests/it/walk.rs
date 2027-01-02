// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Seeded scripts of owner steps against a model of ADR 0015, points 1 to 6,
//! and of the refusals of seams-and-scheduling.md, 5.4.

use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    io::ErrorKind,
    sync::Arc,
    time::Duration,
};

use ironafs_client::{
    CallError, Close, Context, Io, Owner, Policy, PublishError, ResultReply, Server, Ticket,
};
use ironafs_config::{CellName, Protocol};
use ironafs_rx::{ConnId, NoReplyCause, NotSentCause, NullClass, RpcError, ServiceId};
use ironafs_test_support::{Flag, SeededRng};
use ironafs_time::{Clock, Rng, Watch};

use super::script::{BODY, Draw, Script, Time, call, callback, cell, owner, packet, peer};

const SEEDS: u64 = 2_000;
const STEPS: usize = 240;
const MARGIN: Duration = Duration::from_millis(50);
const BOUND: Duration = Duration::from_millis(50);
const SILENCE: Duration = Duration::from_secs(60);

/// How often each end was seen, so that no rule passes unused.
type Seen = BTreeMap<&'static str, usize>;

struct Link {
    id: ConnId,
    word: u32,
    kind: Server,
    policy: u64,
    ended: bool,
}

/// A closing that has not finished.
struct Closing {
    start: Duration,
    regressions: u32,
    policy: Option<u64>,
}

#[derive(Clone)]
struct Proof {
    ticket: Ticket,
    link: usize,
    count: u64,
    period: u32,
    deadline: Duration,
    regressions: u32,
}

struct Read {
    link: usize,
    cancel: Arc<Flag>,
    cancelled: bool,
    /// The end of the call itself, and with that of its plan.
    end: Duration,
    deadline: Duration,
    plan: Option<Proof>,
    /// The suspect count at the first hand-off, and at the last one.
    counts: Option<(u64, u64)>,
    period: u32,
    regressions: u32,
    number: u32,
    handed_at: Option<Duration>,
    /// The call numbers handed off: two if a crossed read was tried again.
    tries: BTreeSet<u32>,
    /// Whether the transport took the last one.
    accepted: bool,
    settled_call: Option<u32>,
    unclear_clock: bool,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a separate fact of the model"
)]
struct Walk<'a> {
    seed: u64,
    draw: SeededRng,
    time: &'a Time,
    cell: &'a CellName,
    script: Script,
    site: Owner<'a, Script>,
    now: Duration,
    regressions: u32,
    unclear_clock: bool,
    policy: Option<u64>,
    lost: bool,
    /// Shutdown or the lasting veto, which refuse the same.
    stopped: bool,
    open: bool,
    closing: Option<Closing>,
    period: u32,
    count: u64,
    links: Vec<Link>,
    read: Option<Read>,
    proofs: (Option<Proof>, Option<Proof>),
    written: usize,
    sends: VecDeque<Io<()>>,
    /// Whether each queued datagram is suspect and which call it can settle.
    arrivals: VecDeque<(bool, Option<(u32, u32)>)>,
    replies: BTreeSet<(u32, u32)>,
    aborts: BTreeSet<(u32, u32)>,
}

fn context(cell: &CellName, configuration: u64) -> Policy<'_> {
    let context = Context {
        cell,
        protocol: Protocol::Afs3,
        configuration: u128::from(configuration).to_be_bytes(),
        credential: (1, 1),
    };
    Policy::new(context, None, None, false, false)
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap())
}

impl Walk<'_> {
    fn pick(&self, below: u32) -> u32 {
        let mut bytes = [0; 4];
        self.draw.fill(&mut bytes).unwrap();
        u32::from_be_bytes(bytes) % below
    }

    fn since(&self, start: Duration) -> Duration {
        self.now.checked_sub(start).unwrap()
    }

    /// The policy that permits a connection now. No later policy counts
    /// while a closing runs.
    fn permitted(&self) -> Option<u64> {
        self.closing.as_ref().map_or(self.policy, |c| c.policy)
    }

    fn refuses(&self, kind: Server) -> bool {
        self.stopped
            || self.permitted().is_none()
            || (kind == Server::File && (self.lost || self.closing.is_some()))
    }

    /// Ends each connection that is no longer permitted, for good.
    fn settle(&mut self) {
        let permitted = self.permitted();
        let refused = [Server::File, Server::Location].map(|kind| (kind, self.refuses(kind)));
        for link in &mut self.links {
            link.ended |= permitted != Some(link.policy)
                || refused.iter().any(|&(kind, no)| no && kind == link.kind);
        }
    }

    /// The end of a closing at the first owner step that can finish it.
    fn finish(&mut self, failed: bool, seen: &mut Seen) {
        if let Some(closing) = self.closing.take() {
            let clean = !failed
                && closing.regressions == self.regressions
                && self.since(closing.start) <= BOUND;
            self.stopped |= !clean;
            self.open = false;
            self.settle();
            *seen
                .entry(if clean { "clean" } else { "veto" })
                .or_default() += 1;
        }
    }

    fn close(&mut self, failed: bool) {
        let command = match self.pick(12) {
            0 => {
                self.lost = true;
                Close::ServiceLost
            }
            1 => {
                self.stopped = true;
                Close::Shutdown
            }
            2..=5 if !self.links.is_empty() => {
                let index = self.pick(u32::try_from(self.links.len()).unwrap()) as usize;
                self.links[index].ended = true;
                self.site.close(Close::Connection(self.links[index].id));
                return;
            }
            6 | 7 => {
                self.policy = None;
                Close::Policy(None)
            }
            _ => {
                let configuration = u64::from(self.pick(2)) + 1;
                self.policy = Some(configuration);
                Close::Policy(Some(context(self.cell, configuration)))
            }
        };
        if let Some(closing) = &mut self.closing {
            if closing.policy != self.policy {
                closing.policy = None;
            }
        } else if self.open && (self.lost || self.stopped || self.policy.is_none()) {
            self.closing = Some(Closing {
                start: self.now,
                regressions: self.regressions,
                policy: self.policy,
            });
            self.period += 1;
            self.stopped |= failed;
        }
        self.settle();
        self.site.close(command);
    }

    fn open(&mut self, failed: bool, seen: &mut Seen) {
        let kind = [Server::File, Server::File, Server::Location][self.pick(3) as usize];
        let late = |closing: &Closing| {
            closing.regressions != self.regressions || self.since(closing.start) > BOUND
        };
        let expected = if failed {
            Err(NotSentCause::ClockFailed)
        } else if self.closing.as_ref().is_some_and(late) {
            self.finish(false, seen);
            Err(NotSentCause::Closed)
        } else if self.refuses(kind) {
            Err(NotSentCause::Closed)
        } else {
            Ok(())
        };
        let opened = self.site.open(kind, peer(), ServiceId(1), &NullClass);
        assert_eq!(
            opened.as_ref().map(|_| ()).map_err(Clone::clone),
            expected.map_err(RpcError::NotSent),
            "{self}: open {kind:?}"
        );
        if let Ok(id) = opened {
            self.open |= kind == Server::File;
            self.links.push(Link {
                id,
                word: 4 * u32::try_from(self.links.len() + 1).unwrap(),
                kind,
                policy: self.permitted().unwrap(),
                ended: false,
            });
        }
    }

    fn begin(&mut self, failed: bool, seen: &mut Seen) {
        if self.links.is_empty() {
            return;
        }
        // The newest connections are the ones most often still open.
        let back = self
            .pick(3)
            .min(u32::try_from(self.links.len()).unwrap() - 1) as usize;
        let index = match &self.proofs.0 {
            Some(plan) if !self.links[plan.link].ended && self.pick(4) != 0 => plan.link,
            _ => self.links.len() - 1 - back,
        };
        let kind = self.links[index].kind;
        let length = Duration::from_millis([60, 1_000, 120_000][self.pick(12).min(2) as usize]);
        let plan = self
            .proofs
            .0
            .clone()
            .filter(|plan| plan.link == index && self.pick(4) != 0);
        let deadline = self.time.deadline_in(length);
        let cancelled = self.seed.is_multiple_of(5);
        let cancel = Arc::new(if cancelled {
            Flag::set()
        } else {
            Flag::default()
        });
        let mut read = call(
            self.links[index].id,
            deadline,
            plan.as_ref().map(|plan| &plan.ticket),
        );
        read.server = kind;
        read.cancel = cancel.clone();
        if failed {
            self.time.samples([None]);
        }
        self.finish(failed, seen);
        let expected = if self.links[index].ended {
            Err(RpcError::NotSent(NotSentCause::Closed))
        } else if self.read.is_some() {
            Err(RpcError::NotSent(NotSentCause::Admission))
        } else {
            Ok(())
        };
        assert_eq!(self.site.begin(read), expected, "{self}: begin on {index}");
        if expected.is_ok() {
            let end = self.now + length;
            self.read = Some(Read {
                link: index,
                cancel,
                cancelled,
                end,
                deadline: plan.as_ref().map_or(end, |plan| plan.deadline.min(end)),
                unclear_clock: self.unclear_clock
                    || failed
                    || plan
                        .as_ref()
                        .is_some_and(|plan| plan.regressions != self.regressions),
                plan,
                counts: None,
                period: 0,
                regressions: self.regressions,
                number: 0,
                handed_at: None,
                tries: BTreeSet::new(),
                accepted: false,
                settled_call: None,
            });
        }
    }

    /// Checks each datagram handed to the transport by the step that ended.
    fn sent(&mut self, seen: &mut Seen) {
        for bytes in self.script.writes().split_off(self.written) {
            self.written += 1;
            let result = self.sends.pop_front().unwrap_or(Io::Accepted(()));
            let read = self.read.as_mut().expect("nothing is sent without a call");
            let link = &self.links[read.link];
            if word(&bytes, 0) == 81 {
                assert!(self.open && self.closing.is_none(), "{} answer", self.seed);
                assert!(link.kind == Server::File && !link.ended && read.accepted);
                assert!(
                    !read.cancelled && self.now < read.end && read.regressions == self.regressions,
                    "{} answer",
                    self.seed
                );
                *seen.entry("answer").or_default() += 1;
                continue;
            }
            assert_eq!((word(&bytes, 0), word(&bytes, 4)), (42, link.word));
            assert!(!link.ended, "seed {}: a refused connection sent", self.seed);
            if bytes[20] != 1 {
                assert!(read.handed_at.is_some());
                if word(&bytes, 32) == 2 {
                    // The model sends single-DATA replies. E = 2 covers the whole reply.
                    read.settled_call = Some(word(&bytes, 8));
                }
                let name = if bytes[44] == 8 {
                    "ack"
                } else {
                    // Only a completion ACK may follow the end of its call.
                    let live = !read.cancelled && self.now < read.end;
                    assert!(
                        live && read.regressions == self.regressions,
                        "seed {}: ack",
                        self.seed
                    );
                    "asked ack"
                };
                *seen.entry(name).or_default() += 1;
                continue;
            }
            assert_eq!(&bytes[28..], BODY);
            assert!(!read.cancelled, "seed {}: sent after a cancel", self.seed);
            assert!(read.end >= self.now + MARGIN, "seed {}: late", self.seed);
            assert!(
                self.now < read.deadline,
                "seed {}: sent on an expired plan",
                self.seed
            );
            let plan = read.plan.as_ref();
            assert!(plan.is_none_or(|plan| plan.count == self.count));
            let measured = plan.map_or(read.regressions, |plan| plan.regressions);
            assert!(measured == self.regressions && read.regressions == self.regressions);
            read.number = word(&bytes, 8);
            if result != Io::WouldBlock {
                read.handed_at = Some(self.now);
                let first = read.counts.map_or(self.count, |counts| counts.0);
                read.counts = Some((first, self.count));
                read.period = self.period;
                read.tries.insert(read.number);
                let most = 1 + usize::from(read.plan.is_none() && link.kind == Server::File);
                assert!(read.tries.len() <= most, "seed {}: a try more", self.seed);
                read.accepted = result == Io::Accepted(());
            }
        }
    }

    /// Counts the datagrams that the step took from the socket.
    fn received(&mut self) {
        while self.arrivals.len() > self.script.unread() {
            let (suspect, terminal) = self.arrivals.pop_front().unwrap();
            self.count += u64::from(suspect && self.open);
            if let Some(read) = &mut self.read {
                let link = &self.links[read.link];
                if terminal == Some((link.word, read.number))
                    && !link.ended
                    && !read.cancelled
                    && read.regressions == self.regressions
                    && self.now < read.deadline
                    && read
                        .handed_at
                        .is_some_and(|at| self.now.saturating_sub(at) < SILENCE)
                {
                    read.settled_call = Some(read.number);
                }
            }
        }
        assert_eq!(self.site.suspect_count(), self.count, "{self}");
    }

    fn turn(&mut self, failed: bool, seen: &mut Seen) {
        let idle = failed && self.closing.is_none();
        self.finish(failed, seen);
        let before = (self.written, self.script.unread());
        let _ = self.site.turn();
        self.sent(seen);
        if let Some(read) = &mut self.read {
            // It can also fire inside a read, once the turn has sent.
            read.cancelled = read.cancel.is_set();
        }
        if idle {
            assert_eq!((self.written, self.script.unread()), before, "{self}");
        }
        self.received();
    }

    fn take(&mut self, failed: bool, seen: &mut Seen) {
        self.finish(failed, seen);
        let verdict = self.site.take();
        self.sent(seen);
        self.received();
        if let Some(verdict) = verdict {
            self.judge(verdict, seen);
            assert!(self.site.take().is_none(), "{self}: a second verdict");
        }
    }

    fn judge(&mut self, verdict: Result<ResultReply<'_>, CallError>, seen: &mut Seen) {
        let read = self.read.take().expect("a verdict needs a call");
        let link = &self.links[read.link];
        let at = (link.word, read.number);
        let measured = read
            .plan
            .as_ref()
            .map_or(read.regressions, |plan| plan.regressions);
        let unended = !link.ended && !read.cancelled && read.regressions == self.regressions;
        let current = unended && self.now < read.deadline && measured == self.regressions;
        // Only here can a second try be queued, which this walk cannot see.
        let again = read.plan.is_none()
            && read.tries.len() == 1
            && link.kind == Server::File
            && read
                .tries
                .iter()
                .any(|&number| self.replies.contains(&(link.word, number)))
            && read.counts.is_some_and(|c| c.0 != self.count);
        let handed = read.handed_at.is_some();
        let left = read.deadline.saturating_sub(self.now);
        let cause = match verdict {
            Ok(reply) => {
                assert!(
                    current && self.replies.contains(&at),
                    "{self}: success of {at:?}, ended {}, cancelled {}, until {:?}",
                    link.ended,
                    read.cancelled,
                    read.deadline
                );
                let ticket = reply
                    .ticket
                    .expect("every accepted reply has a hand-off ticket");
                if link.kind == Server::File {
                    assert_eq!(read.counts.unwrap().1, self.count, "{self}: crossed");
                    assert_eq!(read.period, self.period, "{self}: crossed closing");
                    let proof = Some(Proof {
                        ticket,
                        link: read.link,
                        count: self.count,
                        period: self.period,
                        deadline: read.deadline,
                        regressions: read.regressions,
                    });
                    self.proofs = match read.plan {
                        Some(plan) => (Some(plan), proof),
                        None => (proof, None),
                    };
                }
                "success"
            }
            Err(CallError::Stale) => {
                assert!(current, "{self}: stale");
                assert!(link.kind == Server::File, "{self}: stale location");
                assert!(!handed || self.replies.contains(&at), "{self}: no reply");
                // A crossed call without a plan has its second try first.
                let crossed = match (&read.plan, read.counts) {
                    (Some(plan), _) => plan.count < self.count,
                    (None, Some((first, second))) => {
                        read.tries.len() == 2 && first < second && second < self.count
                    }
                    (None, None) => false,
                };
                assert!(crossed, "{self}: stale at once");
                "stale"
            }
            Err(CallError::Rpc(RpcError::Aborted { code, .. })) => {
                let current = unended && self.now < read.end;
                assert!(current && code == -1 && self.aborts.contains(&at), "{self}");
                "abort"
            }
            Err(CallError::Rpc(error)) => {
                use {NoReplyCause as Handed, NotSentCause as Queued};
                let (was_handed, name) = match error {
                    RpcError::NotSent(Queued::Closed) => (false, "closed"),
                    RpcError::NoReply(Handed::Closed) => (true, "closed"),
                    RpcError::NotSent(Queued::Cancelled) => (false, "cancelled"),
                    RpcError::NoReply(Handed::Cancelled) => (true, "cancelled"),
                    RpcError::NotSent(Queued::Deadline) => (false, "deadline"),
                    RpcError::NoReply(Handed::Deadline) => (true, "deadline"),
                    RpcError::NotSent(Queued::ClockFailed) => (false, "clock"),
                    RpcError::NoReply(Handed::ClockFailed) => (true, "clock"),
                    RpcError::NoReply(Handed::PeerLost) => (true, "silence"),
                    other => panic!("{self}: {other:?}"),
                };
                assert_eq!(was_handed, handed, "{self}: {name}");
                let true_cause = match name {
                    "closed" => link.ended,
                    "cancelled" => read.cancelled,
                    "deadline" if handed && !again => left.is_zero(),
                    // A plan's own deadline needs no time for the hand-off.
                    "deadline" => left.is_zero() || read.end.saturating_sub(self.now) < MARGIN,
                    "clock" => read.unclear_clock,
                    _ => self.since(read.handed_at.unwrap()) >= SILENCE,
                };
                assert!(true_cause, "{self}: {name} is not true");
                if name != "closed" && handed {
                    self.retire_unanswered(&read, again);
                }
                name
            }
        };
        *seen.entry(cause).or_default() += 1;
    }

    fn retire_unanswered(&mut self, read: &Read, retry_queued: bool) {
        if retry_queued || read.settled_call != Some(read.number) {
            self.links[read.link].ended = true;
            if retry_queued {
                // The model cannot see a retry that never reached the transport.
                self.site.close(Close::Connection(self.links[read.link].id));
            }
        }
    }

    fn publish(&mut self, failed: bool, seen: &mut Seen) {
        let (Some(plan), Some(result)) = self.proofs.clone() else {
            return;
        };
        let failed_after = failed && self.closing.is_none();
        self.finish(failed, seen);
        let (cancelled, rights) = (self.pick(8) == 0, self.pick(8) != 0);
        let cancel = if cancelled {
            Flag::set()
        } else {
            Flag::default()
        };
        let published = self
            .site
            .publish([&plan.ticket, &result.ticket], &cancel, |_| rights, ());
        self.sent(seen);
        self.received();
        let any = |broken: &dyn Fn(&Proof) -> bool| broken(&plan) || broken(&result);
        let (name, expected) = if !self.open || any(&|proof| self.links[proof.link].ended) {
            (
                "unpublished",
                Err(PublishError::Refused(NotSentCause::Closed)),
            )
        } else if cancelled {
            (
                "unpublished",
                Err(PublishError::Refused(NotSentCause::Cancelled)),
            )
        } else if failed_after || any(&|proof| proof.regressions != self.regressions) {
            (
                "doubted",
                Err(PublishError::Refused(NotSentCause::ClockFailed)),
            )
        } else if any(&|proof| self.now >= proof.deadline) {
            (
                "expired",
                Err(PublishError::Refused(NotSentCause::Deadline)),
            )
        } else if self.read.is_some()
            || any(&|proof| proof.count != self.count || proof.period != self.period)
        {
            ("crossed", Err(PublishError::Stale))
        } else if !rights {
            ("no rights", Err(PublishError::Rights))
        } else {
            ("published", Ok(()))
        };
        assert_eq!(published, expected, "{self}");
        assert!(published.is_err() || self.script.unread() == 0, "{self}");
        *seen.entry(name).or_default() += 1;
    }

    /// Puts one datagram in the socket.
    fn arrive(&mut self) {
        let (word, number, handed) = self.read.as_ref().map_or((0, 1, false), |read| {
            let word = self.links[read.link].word;
            (word, read.number, read.handed_at.is_some())
        });
        let at = (word, number);
        let mut suspect = false;
        let mut terminal = None;
        let bytes = match self.pick(20) {
            6..=15 if handed => {
                self.replies.insert(at);
                terminal = Some(at);
                let flags = [4, 6][self.pick(2) as usize];
                packet([42, word, number, 1, 5], 1, flags, 1, b"done")
            }
            3 if handed => {
                self.aborts.insert(at);
                terminal = Some(at);
                packet([42, word, number, 0, 5], 4, 0, 1, &(-1_i32).to_be_bytes())
            }
            // These answer another call, which may still be to come.
            other @ 4..=5 => {
                let (word, number) = [(word, number + 1), (word + 4, number)][other as usize - 4];
                self.replies.insert((word, number));
                terminal = Some((word, number));
                packet([42, word, number, 1, 5], 1, 4, 1, b"other")
            }
            0 => {
                suspect = true;
                callback(self.pick(9) + 2)
            }
            1 => {
                suspect = true;
                callback(2)[..21].to_vec()
            }
            _ => callback(1),
        };
        self.arrivals.push_back((suspect, terminal));
        self.script.read(bytes);
    }

    fn step(&mut self, seen: &mut Seen) {
        let failed = self.pick(80) == 0;
        let step = match self.pick(96) {
            // Two proofs are soon out of date, so many steps use them at once.
            at if at % 3 == 0 && self.read.is_none() && self.proofs.1.is_some() => 42,
            // Most steps would finish a closing, so half of them do not.
            at if at % 2 == 0 && self.closing.is_some() => [0, 1, 2, 48][at as usize / 2 % 4],
            at => at,
        };
        if failed {
            self.unclear_clock = true;
            if let Some(read) = &mut self.read {
                read.unclear_clock = true;
            }
            // A call takes the samples for its deadline first.
            if !(4..=13).contains(&step) {
                self.time.samples([None]);
            }
        }
        match step {
            0 => self.close(failed),
            1..=3 => self.open(failed, seen),
            4..=13 => self.begin(failed, seen),
            14..=33 | 70..=95 => self.turn(failed, seen),
            34..=41 => self.take(failed, seen),
            42..=45 => self.publish(failed, seen),
            46 => {
                self.finish(failed, seen);
                self.site.finish_close();
            }
            47 if self.pick(2) == 0 => {
                if let Some(read) = &mut self.read {
                    read.cancel.fire();
                    read.cancelled = true;
                }
            }
            47 => {
                if let Some(read) = &self.read {
                    let cancel = read.cancel.clone();
                    self.script.during_next_read(move || cancel.fire());
                }
            }
            48..=50 => {
                let at = self.pick(12) as usize;
                let by = [1, 1, 1, 10, 10, 30, 30, 50, 51, 1_000, 1_000, 60_000][at];
                self.now += Duration::from_millis(by);
                self.time.advance(Duration::from_millis(by));
            }
            51 if self.pick(3) == 0 => {
                self.time.clear();
                self.time.regress(Duration::from_millis(1));
                // Unread, the step back could be overtaken and never seen.
                self.time.sample().unwrap();
                self.regressions += 1;
                self.unclear_clock = true;
                if let Some(read) = &mut self.read {
                    read.unclear_clock = true;
                }
            }
            52 => {
                let result = [Io::WouldBlock, Io::Error(ErrorKind::ConnectionRefused)];
                let result = result[self.pick(2) as usize];
                self.script.send_result(result);
                self.sends.push_back(result);
            }
            _ => self.arrive(),
        }
        self.time.clear();
        self.sent(seen);
        self.received();
        if !failed && matches!(step, 1..=3 | 14..=33 | 70..=95) {
            self.unclear_clock = false;
        }
    }
}

impl std::fmt::Display for Walk<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "seed {} at {:?}, open {}, closing {}, policy {:?}, lost {}, stopped {}",
            self.seed,
            self.now,
            self.open,
            self.closing.is_some(),
            self.policy,
            self.lost,
            self.stopped
        )
    }
}

#[test]
fn seeded_steps_keep_every_connection_call_and_ticket_within_the_rules() {
    let mut seen = Seen::new();
    for seed in 0..SEEDS {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        time.advance(Duration::from_secs(1));
        let mut walk = Walk {
            seed,
            draw: SeededRng::new(seed),
            time: &time,
            cell: &cell,
            script: script.clone(),
            site: owner(&time, &draw, &cell, script),
            now: Duration::ZERO,
            regressions: 0,
            unclear_clock: false,
            policy: Some(1),
            lost: false,
            stopped: false,
            open: false,
            closing: None,
            period: 0,
            count: 0,
            links: Vec::new(),
            read: None,
            proofs: (None, None),
            written: 0,
            sends: VecDeque::new(),
            arrivals: VecDeque::new(),
            replies: BTreeSet::new(),
            aborts: BTreeSet::new(),
        };
        for _ in 0..STEPS {
            walk.step(&mut seen);
        }
        // Every call ends once its deadline is behind it.
        walk.now += Duration::from_secs(121);
        time.advance(Duration::from_secs(121));
        for _ in 0..4 {
            walk.turn(false, &mut seen);
            walk.take(false, &mut seen);
        }
        assert!(walk.read.is_none(), "{walk}: a call never ended");
    }
    for end in [
        "success",
        "stale",
        "abort",
        "closed",
        "cancelled",
        "deadline",
        "clock",
        "silence",
        "answer",
        "ack",
        "clean",
        "veto",
        "published",
        "unpublished",
        "doubted",
        "expired",
        "crossed",
        "no rights",
        "asked ack",
    ] {
        assert!(seen.get(end).is_some_and(|&n| n >= 20), "{end}: {seen:?}");
    }
}
