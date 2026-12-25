// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fence against a reference model, over random operation sequences
//! and over every short sequence of a small domain, with and without
//! eviction.
//!
//! The model keeps every tuple recorded and, for each, which of its values
//! an event has changed since: a break naming its file, a break of its
//! volume, the eviction of its object or volume record, an advance of its
//! server, a pause of its server's socket, and a suspend or clock jump. It
//! decides evictions itself, by the table's documented rule (when full, the
//! record made or raised longest ago goes, never one the operation uses),
//! and after every operation asserts that the table holds exactly the
//! records it expects, no more and no fewer. Every check must report
//! exactly what the model expects: a reply recorded before any change of
//! its object, volume, server, socket, clocks or epoch is refused after it
//! (ADR 0004, C16, point 2; C25, point 3), and nothing else fails a fence.
//!
//! The local volume epochs are modelled from the rule, not from the table's
//! way of keeping it. The model remembers, for each call, the epoch its
//! context held when it was sent, and whether any observation of the
//! context has set or changed its epoch since. A reply passes only if its
//! context held an epoch then and no observation has changed it, whoever
//! made the observation, the reply's own included; and it passes if nothing
//! else changed either. A reply that is only handed over passes also if its
//! context held no epoch then, and has observed none since. When the
//! context's evidence record goes, so does the volume's record in the table,
//! and every reply recorded before it is refused from then on.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use ironafs_cache::{
    CellIndex, ClockWatch, ContextKey, EpochSource, FenceLimits, FenceTable, FenceTuple, FileId,
    MIN_FENCE_BYTES, SLOT_BYTES, Server, ServerTuple, Stamp, Suspicion, VolumeEpoch, VolumeId,
};
use ironafs_test_support::{Exhaustive, Property, Source};
use ironafs_vfs::CredentialGeneration;

use crate::fixture::{CELL, context, file};

/// Servers in the domain; volume `v` is on server `v % SERVERS`, and each
/// server's key is on its own socket.
const SERVERS: usize = 2;

/// The domain's contexts: 1 and 2 are one context before and after a
/// credential change, 3 is another. Their order is that of their keys.
fn context_key(ctx: u64) -> ContextKey {
    ContextKey {
        generation: CredentialGeneration(1 + u64::from(ctx == 2)),
        ..context(ctx.div_ceil(2))
    }
}

/// The domain's volumes: 1 and 2 have one volume id in two cells, 3 has
/// another id.
fn volume_key(volume: u32) -> (CellIndex, VolumeId) {
    let cell = if volume == 2 { CellIndex(2) } else { CELL };
    (cell, VolumeId(volume.div_ceil(2)))
}

/// File `vnode` of the domain's volume `volume`.
fn file_id(volume: u32, vnode: u32) -> FileId {
    let (cell, id) = volume_key(volume);
    FileId {
        cell,
        ..file(id.0, vnode)
    }
}

/// A clock watch that reports the moves the model makes, once.
struct Watch(Rc<Cell<u32>>);

impl ClockWatch for Watch {
    fn moved(&mut self) -> bool {
        self.0.replace(0) > 0
    }
}

#[derive(Clone, Copy, Debug)]
enum Op {
    Record {
        context: u64,
        volume: u32,
        vnode: u32,
    },
    BreakFile {
        volume: u32,
        vnode: u32,
    },
    BreakVolume {
        volume: u32,
    },
    Advance {
        server: usize,
    },
    Pause {
        server: usize,
    },
    Jump,
    /// An observation of the context confirms the epoch it last had for the
    /// volume, writing the copy again, or writes a new one.
    SetEpoch {
        context: u64,
        volume: u32,
        confirms: bool,
    },
    Check {
        pick: usize,
    },
    /// The context's evidence record of the volume is evicted.
    Forget {
        context: u64,
        volume: u32,
    },
    /// The reply of the last keepalive to the server is handled, and the
    /// next one is sent.
    Keepalive {
        server: usize,
    },
}

const KINDS: usize = 10;

impl Op {
    fn index(self) -> usize {
        match self {
            Self::Record { .. } => 0,
            Self::BreakFile { .. } => 1,
            Self::BreakVolume { .. } => 2,
            Self::Advance { .. } => 3,
            Self::Pause { .. } => 4,
            Self::Jump => 5,
            Self::SetEpoch { .. } => 6,
            Self::Check { .. } => 7,
            Self::Keepalive { .. } => 8,
            Self::Forget { .. } => 9,
        }
    }
}

#[derive(Debug)]
struct Case {
    bytes: usize,
    ops: Vec<Op>,
}

/// The domain's sizes.
#[derive(Clone, Copy)]
struct Domain {
    contexts: u64,
    volumes: u32,
    vnodes: u32,
    picks: usize,
}

fn op(source: &mut Source, domain: Domain) -> Op {
    let volume =
        |source: &mut Source| u32::try_from(source.u64_in(1..=u64::from(domain.volumes))).unwrap();
    let vnode =
        |source: &mut Source| u32::try_from(source.u64_in(1..=u64::from(domain.vnodes))).unwrap();
    match source.usize_in(0..=KINDS - 1) {
        0 => Op::Record {
            context: source.u64_in(1..=domain.contexts),
            volume: volume(source),
            vnode: vnode(source),
        },
        1 => Op::BreakFile {
            volume: volume(source),
            vnode: vnode(source),
        },
        2 => Op::BreakVolume {
            volume: volume(source),
        },
        3 => Op::Advance {
            server: source.usize_in(0..=SERVERS - 1),
        },
        4 => Op::Pause {
            server: source.usize_in(0..=SERVERS - 1),
        },
        5 => Op::Jump,
        6 => Op::SetEpoch {
            context: source.u64_in(1..=domain.contexts),
            volume: volume(source),
            confirms: source.bool(),
        },
        7 => Op::Keepalive {
            server: source.usize_in(0..=SERVERS - 1),
        },
        8 => Op::Forget {
            context: source.u64_in(1..=domain.contexts),
            volume: volume(source),
        },
        _ => Op::Check {
            pick: source.usize_in(0..=domain.picks),
        },
    }
}

/// What a tuple takes from server `server`.
fn server<'a>(
    suspect: &[Stamp; SERVERS],
    pause: &'a [AtomicU64; SERVERS],
    server: usize,
) -> Server<'a> {
    Server {
        suspect_epoch: suspect[server],
        pause: &pause[server],
    }
}

fn server_of(volume: u32) -> usize {
    usize::try_from(volume).unwrap() % SERVERS
}

/// One recorded tuple and what the model says has changed since. The
/// local volume epoch is compared with the model's at each check instead.
#[derive(Debug)]
struct Ticket {
    context: u64,
    volume: u32,
    vnode: u32,
    tuple: FenceTuple,
    changed: Suspicion,
    /// The epoch the context held for the volume when the tuple was
    /// recorded.
    sent_under: Option<VolumeEpoch>,
    /// Whether an observation has set or changed it since.
    observed: bool,
}

/// The last keepalive sent to a server.
#[derive(Debug)]
struct Keepalive {
    tuple: ServerTuple,
    changed: bool,
}

/// A record, as the model names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Object(u64, u32, u32),
    Volume(u64, u32),
}

/// The model's own store: which records exist and when each was made or
/// last raised, decided without asking the table.
struct Store {
    capacity: usize,
    clock: u64,
    raised: BTreeMap<Key, u64>,
}

impl Store {
    /// Makes the records of `keys` that are absent, evicting the records
    /// raised longest ago, other than `keys`, until they fit; returns what
    /// it evicted.
    fn make(&mut self, keys: &[Key]) -> Vec<Key> {
        let absent: Vec<Key> = keys
            .iter()
            .copied()
            .filter(|key| !self.raised.contains_key(key))
            .collect();
        let mut evicted = Vec::new();
        while self.raised.len() + absent.len() > self.capacity {
            let Some(victim) = self
                .raised
                .iter()
                .filter(|(key, _)| !keys.contains(key))
                .min_by_key(|(_, raised)| **raised)
                .map(|(key, _)| *key)
            else {
                break;
            };
            self.raised.remove(&victim);
            evicted.push(victim);
        }
        self.raise(absent);
        evicted
    }

    /// Makes or raises `keys`, in this order.
    fn raise(&mut self, keys: Vec<Key>) {
        for key in keys {
            self.clock += 1;
            self.raised.insert(key, self.clock);
        }
    }

    /// Raises every record `matches` names, in context order, as the table
    /// does.
    fn raise_all(&mut self, matches: impl Fn(&Key) -> bool) {
        let keys = self.raised.keys().copied().filter(|key| matches(key));
        self.raise(keys.collect());
    }
}

/// What a run exercised.
#[derive(Default)]
struct Coverage {
    ran: [u64; KINDS],
    /// Checks that held and that failed.
    verdicts: [u64; 2],
    /// Checks that failed on the local volume epoch alone, of tuples
    /// recorded with none and with one.
    epochs: [u64; 2],
    /// Keepalives whose fence held and failed.
    keepalives: [u64; 2],
    evictions: u64,
}

/// The world the table lives in: the callback state records' epochs, the
/// sockets' pause generations, the clocks, and the incarnation code's
/// epochs.
struct World {
    table: FenceTable<Watch>,
    moves: Rc<Cell<u32>>,
    epochs: EpochSource,
    suspect: [Stamp; SERVERS],
    pause: [AtomicU64; SERVERS],
    jumped: bool,
    store: Store,
    tickets: Vec<Ticket>,
    keepalives: [Option<Keepalive>; SERVERS],
    /// The last epoch any observation of each context wrote for each
    /// volume, whether or not the table still holds it.
    observed: BTreeMap<(u64, u32), VolumeEpoch>,
    /// The epochs the table holds copies of.
    copies: BTreeMap<(u64, u32), VolumeEpoch>,
    last_epoch: u64,
}

impl World {
    fn new(bytes: usize) -> Result<Self, String> {
        let epochs = EpochSource::new();
        let mut suspect = [Stamp::NONE; SERVERS];
        for value in &mut suspect {
            *value = epochs.take().ok_or("epochs exhausted")?;
        }
        let moves = Rc::new(Cell::new(0));
        Ok(Self {
            table: FenceTable::new(FenceLimits { bytes }, Watch(Rc::clone(&moves)))
                .map_err(|error| error.to_string())?,
            moves,
            epochs,
            suspect,
            pause: [AtomicU64::new(0), AtomicU64::new(0)],
            jumped: false,
            store: Store {
                capacity: bytes / SLOT_BYTES,
                clock: 0,
                raised: BTreeMap::new(),
            },
            tickets: Vec::new(),
            keepalives: [None, None],
            observed: BTreeMap::new(),
            copies: BTreeMap::new(),
            last_epoch: 0,
        })
    }

    fn mark(&mut self, applies: impl Fn(&Ticket) -> bool, change: impl Fn(&mut Suspicion)) {
        for ticket in &mut self.tickets {
            if applies(ticket) {
                change(&mut ticket.changed);
            }
        }
    }

    /// The table consults the clocks before a recording and a check: a
    /// jump since the last fails every tuple recorded before it.
    fn clocks_observed(&mut self) {
        if std::mem::take(&mut self.jumped) {
            self.mark(|_| true, |changed| changed.resume = true);
            for server in 0..SERVERS {
                self.mark_keepalive(server);
            }
        }
    }

    fn mark_keepalive(&mut self, server: usize) {
        if let Some(keepalive) = &mut self.keepalives[server] {
            keepalive.changed = true;
        }
    }

    /// Makes the records of `keys` that are absent. What that evicts
    /// changes the tuples recorded under it, and an evicted volume record
    /// loses its copy of the epoch.
    fn make(&mut self, keys: &[Key], coverage: &mut Coverage) {
        for key in self.store.make(keys) {
            coverage.evictions += 1;
            match key {
                Key::Object(ctx, volume, vnode) => self.mark(
                    |ticket| (ticket.context, ticket.volume, ticket.vnode) == (ctx, volume, vnode),
                    |changed| changed.object = true,
                ),
                Key::Volume(ctx, volume) => self.lose_volume(ctx, volume),
            }
        }
    }

    /// The table no longer has the volume's record.
    fn lose_volume(&mut self, ctx: u64, volume: u32) {
        self.mark(
            |ticket| (ticket.context, ticket.volume) == (ctx, volume),
            |changed| changed.volume = true,
        );
        self.copies.remove(&(ctx, volume));
    }

    /// The evidence record of `ctx` for `volume` goes, and with it the
    /// table's record.
    fn forget(&mut self, ctx: u64, volume: u32) -> Result<(), String> {
        let (cell, id) = volume_key(volume);
        let had = self.store.raised.remove(&Key::Volume(ctx, volume));
        if self.table.remove_volume(context_key(ctx), cell, id) != had.is_some() {
            return Err(format!("removed a record, or none, for {had:?}"));
        }
        self.observed.remove(&(ctx, volume));
        self.lose_volume(ctx, volume);
        Ok(())
    }

    /// Asserts that the table holds exactly the model's records.
    fn holds_what_the_model_holds(&self) -> Result<(), String> {
        let (mut objects, mut volumes) = (0, 0);
        for key in self.store.raised.keys() {
            let held = match *key {
                Key::Object(ctx, volume, vnode) => {
                    objects += 1;
                    self.table
                        .holds_object(context_key(ctx), file_id(volume, vnode))
                }
                Key::Volume(ctx, volume) => {
                    volumes += 1;
                    let (cell, id) = volume_key(volume);
                    self.table.holds_volume(context_key(ctx), cell, id)
                }
            };
            if !held {
                return Err(format!("the table lost {key:?}"));
            }
        }
        if (self.table.objects(), self.table.volumes()) != (objects, volumes) {
            return Err(format!(
                "the table holds {} objects and {} volumes, the model {objects} and {volumes}",
                self.table.objects(),
                self.table.volumes()
            ));
        }
        Ok(())
    }

    /// An observation of `ctx` writes an epoch for `volume`: the one last
    /// observed if it `confirms`, a new one otherwise or if there is none.
    fn set_epoch(
        &mut self,
        ctx: u64,
        volume: u32,
        confirms: bool,
        coverage: &mut Coverage,
    ) -> Result<(), String> {
        let last = self.observed.get(&(ctx, volume)).copied();
        let epoch = last.filter(|_| confirms).unwrap_or_else(|| {
            self.last_epoch += 1;
            VolumeEpoch(self.last_epoch)
        });
        self.make(&[Key::Volume(ctx, volume)], coverage);
        let (cell, id) = volume_key(volume);
        self.table
            .set_volume_epoch(context_key(ctx), cell, id, epoch)
            .map_err(|error| format!("epoch refused: {error}"))?;
        self.observed.insert((ctx, volume), epoch);
        self.copies.insert((ctx, volume), epoch);
        for ticket in &mut self.tickets {
            ticket.observed |= (ticket.context, ticket.volume) == (ctx, volume)
                && ticket.sent_under != Some(epoch);
        }
        Ok(())
    }

    fn record(
        &mut self,
        ctx: u64,
        volume: u32,
        vnode: u32,
        coverage: &mut Coverage,
    ) -> Result<(), String> {
        self.clocks_observed();
        self.make(
            &[Key::Object(ctx, volume, vnode), Key::Volume(ctx, volume)],
            coverage,
        );
        let tuple = self
            .table
            .record(
                context_key(ctx),
                file_id(volume, vnode),
                server(&self.suspect, &self.pause, server_of(volume)),
            )
            .map_err(|error| format!("record refused: {error}"))?;
        let copy = self.copies.get(&(ctx, volume)).copied();
        if tuple.volume_epoch() != copy {
            return Err(format!("recorded {tuple:?}, expected epoch {copy:?}"));
        }
        self.tickets.push(Ticket {
            context: ctx,
            volume,
            vnode,
            tuple,
            changed: Suspicion::default(),
            sent_under: copy,
            observed: false,
        });
        Ok(())
    }

    fn check(&mut self, index: usize, coverage: &mut Coverage) -> Result<(), String> {
        self.clocks_observed();
        let ticket = &self.tickets[index];
        // An evicted copy fails the volume's counter, and this flag too
        // until the copy is written back.
        let held = self.copies.contains_key(&(ticket.context, ticket.volume));
        let want = Suspicion {
            volume_epoch: ticket.sent_under.is_none() || ticket.observed || !held,
            ..ticket.changed
        };
        let (key, target) = (
            context_key(ticket.context),
            file_id(ticket.volume, ticket.vnode),
        );
        let server = server(&self.suspect, &self.pause, server_of(ticket.volume));
        let got = self.table.check(key, target, server, &ticket.tuple);
        if got != want {
            return Err(format!(
                "{ticket:?}: check reported {got:?}, expected {want:?}"
            ));
        }
        let uncached = self
            .table
            .check_uncached(key, target, server, &ticket.tuple);
        let unchanged = ticket.changed == Suspicion::default();
        if uncached != (unchanged && !ticket.observed) {
            return Err(format!("{ticket:?}: the uncached check gave {uncached}"));
        }
        coverage.verdicts[usize::from(!got.is_clear())] += 1;
        if unchanged && !got.is_clear() {
            coverage.epochs[usize::from(ticket.sent_under.is_some())] += 1;
        }
        Ok(())
    }

    fn keepalive(&mut self, index: usize, coverage: &mut Coverage) -> Result<(), String> {
        self.clocks_observed();
        let server = server(&self.suspect, &self.pause, index);
        if let Some(last) = &self.keepalives[index] {
            let holds = self.table.check_server(server, &last.tuple);
            if holds == last.changed {
                return Err(format!("{last:?}: the keepalive's fence gave {holds}"));
            }
            coverage.keepalives[usize::from(!holds)] += 1;
        }
        let tuple = self
            .table
            .record_server(server)
            .map_err(|error| format!("keepalive refused: {error}"))?;
        self.keepalives[index] = Some(Keepalive {
            tuple,
            changed: false,
        });
        Ok(())
    }

    fn apply(&mut self, op: Op, coverage: &mut Coverage) -> Result<(), String> {
        match op {
            Op::Record {
                context,
                volume,
                vnode,
            } => self.record(context, volume, vnode, coverage)?,
            Op::BreakFile { volume, vnode } => {
                self.table.break_file(&file_id(volume, vnode));
                self.store.raise_all(
                    |key| matches!(*key, Key::Object(_, v, n) if (v, n) == (volume, vnode)),
                );
                self.mark(
                    |ticket| (ticket.volume, ticket.vnode) == (volume, vnode),
                    |changed| changed.object = true,
                );
            }
            Op::BreakVolume { volume } => {
                let (cell, id) = volume_key(volume);
                self.table.break_volume(cell, id);
                self.store
                    .raise_all(|key| matches!(*key, Key::Volume(_, held) if held == volume));
                self.mark(
                    |ticket| ticket.volume == volume,
                    |changed| changed.volume = true,
                );
            }
            Op::Advance { server } => {
                self.suspect[server] = self.epochs.take().ok_or("epochs exhausted")?;
                self.mark(
                    |ticket| server_of(ticket.volume) == server,
                    |changed| changed.suspect_epoch = true,
                );
                self.mark_keepalive(server);
            }
            Op::Pause { server } => {
                self.pause[server].fetch_add(1, Ordering::SeqCst);
                self.mark(
                    |ticket| server_of(ticket.volume) == server,
                    |changed| changed.pause = true,
                );
                self.mark_keepalive(server);
            }
            Op::Jump => {
                self.moves.set(self.moves.get() + 1);
                self.jumped = true;
            }
            Op::SetEpoch {
                context,
                volume,
                confirms,
            } => self.set_epoch(context, volume, confirms, coverage)?,
            Op::Check { pick } => {
                if !self.tickets.is_empty() {
                    self.check(pick % self.tickets.len(), coverage)?;
                }
            }
            Op::Keepalive { server } => self.keepalive(server, coverage)?,
            Op::Forget { context, volume } => self.forget(context, volume)?,
        }
        Ok(())
    }
}

/// Runs `case`, counting what it exercised.
fn run(case: &Case, coverage: &mut Coverage) -> Result<(), String> {
    let mut world = World::new(case.bytes)?;
    for (step, &op) in case.ops.iter().enumerate() {
        world
            .apply(op, coverage)
            .map_err(|error| format!("step {step} {op:?}: {error}"))?;
        world
            .holds_what_the_model_holds()
            .map_err(|error| format!("step {step} {op:?}: {error}"))?;
        coverage.ran[op.index()] += 1;
        if world.table.bytes() > case.bytes
            || world.table.objects() + world.table.volumes() > world.table.capacity()
        {
            return Err(format!(
                "step {step}: {} bytes for a budget of {}",
                world.table.bytes(),
                case.bytes
            ));
        }
    }
    Ok(())
}

#[track_caller]
fn assert_covered(coverage: &Coverage, evicting: bool) {
    assert!(
        coverage.ran.iter().all(|&count| count > 0),
        "an operation never ran: {:?}",
        coverage.ran
    );
    assert!(
        coverage.verdicts.iter().all(|&count| count > 0),
        "checks never both held and failed: {:?}",
        coverage.verdicts
    );
    assert!(
        coverage.epochs.iter().all(|&count| count > 0),
        "the epoch alone never failed both kinds of tuple: {:?}",
        coverage.epochs
    );
    assert!(
        coverage.keepalives.iter().all(|&count| count > 0),
        "keepalives never both held and failed: {:?}",
        coverage.keepalives
    );
    assert_eq!(
        coverage.evictions > 0,
        evicting,
        "evictions: {}",
        coverage.evictions
    );
}

const DOMAIN: Domain = Domain {
    contexts: 3,
    volumes: 3,
    vnodes: 3,
    picks: 15,
};

#[test]
fn fence_refuses_every_reply_recorded_before_a_change() {
    let mut coverage = Coverage::default();
    Property::new("fence refuses every reply recorded before a change")
        .cases(16_384)
        .check(
            |source| Case {
                bytes: 64 * MIN_FENCE_BYTES,
                ops: source.vec_of(0..=48, |source| op(source, DOMAIN)),
            },
            |case| run(case, &mut coverage),
        );
    assert_covered(&coverage, false);
}

#[test]
fn fence_refuses_every_reply_recorded_before_a_change_under_eviction() {
    let mut coverage = Coverage::default();
    Property::new("fence refuses every reply recorded before a change, under eviction")
        .cases(32_768)
        .check(
            |source| Case {
                bytes: (2 + source.usize_in(0..=3)) * SLOT_BYTES,
                ops: source.vec_of(0..=48, |source| op(source, DOMAIN)),
            },
            |case| run(case, &mut coverage),
        );
    assert_covered(&coverage, true);
}

#[test]
fn fence_matches_its_reference_model_on_every_short_sequence() {
    // Every sequence of four operations over two credential generations, two volumes on
    // two servers, one vnode and three picks (four operations leave at most
    // three tuples to pick; the random runs pick among more), in a table
    // with room for three records, so that recordings evict; the sweep
    // prints how many it ran and the bound.
    let small = Domain {
        contexts: 2,
        volumes: 2,
        vnodes: 1,
        picks: 2,
    };
    let mut coverage = Coverage::default();
    Exhaustive::new("fence, every four-operation sequence", 900_000).check(
        |source| Case {
            bytes: 3 * SLOT_BYTES,
            ops: (0..4).map(|_| op(source, small)).collect(),
        },
        |case| run(case, &mut coverage),
    );
    assert_covered(&coverage, true);
}
