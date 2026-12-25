// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Linux network-change monitor's state machine
//! (docs/specs/network-generation.md, 5.7, 5.8 and section 7). It does no
//! I/O and reads no clock. A driver installs both route sockets, sends
//! what each side is committed to ([`Monitor::commit`]), and reports, with
//! a fresh clock sample, what each wait and receive returned.
//!
//! The monitor keeps a table of links and of addresses only to tell a
//! lifetime refresh, or a link message that leaves usability unchanged,
//! from a change. Every other message of its groups is a change. Anything
//! that can hide a change moves the generation at once and starts a fresh
//! snapshot, whose completion moves it again.
//!
//! An outstanding request is an attempt ([`crate::attempt`]). It ends in
//! one place ([`Monitor::end`]), once.

use alloc::collections::BTreeMap;

use ironafs_time::Stamp;

use crate::Reader;
use crate::attempt::{
    Attempt, AttemptId, Dispatch, Due, Flags, Instance, Kind, Outcome, Sample, Side, Socket,
};
use crate::consumer::{Cause, Change, Consumers, Loss};
use crate::generation::{Publisher, StopRequest, Stopped};
use crate::netlink::{AddressKey, Dump, Event, LinkState, NLMSG_NOOP, event, messages};

#[cfg(test)]
mod tests;

/// Snapshots that may fail in a row before the source stops (5.5,
/// point 4). A dirty snapshot taken again is not a failure, and neither is
/// one whose dump was interrupted.
pub(crate) const SNAPSHOT_ATTEMPTS: u32 = 8;

/// The tables' caps (5.5, point 3).
pub(crate) const LINKS_MAX: usize = 1024;
pub(crate) const ADDRESSES_MAX: usize = 4096;

/// What a receive on a route socket returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Received<'a> {
    /// A whole datagram from the kernel.
    Datagram(&'a [u8]),
    /// Nothing was queued.
    Nothing,
    /// A signal interrupted the call.
    Interrupted,
    /// A datagram whose sender is not the kernel, dropped unread.
    Foreign,
    /// The kernel dropped notifications for lack of room.
    Overflow,
    /// The datagram was larger than the buffer.
    Truncated,
    /// Any other failure.
    Failed,
}

/// What one side's worker must act on. The driver compares it before and
/// after each of its lock holds, and signals the worker if it changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Work {
    stopped: bool,
    renew: bool,
    wanted: Option<Kind>,
    live: Option<AttemptId>,
}

/// A table of what decides usability, capped. Over its cap it cannot
/// recognise a refresh, so every message of its kind is a change until a
/// snapshot fits again.
#[derive(Debug)]
struct Table<K, V> {
    entries: BTreeMap<K, V>,
    cap: usize,
    over: bool,
}

impl<K: Ord, V: PartialEq> Table<K, V> {
    fn new(cap: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            cap,
            over: false,
        }
    }

    /// Records `key` as `value`; whether that is a change.
    fn put(&mut self, key: K, value: V) -> bool {
        if self.over {
            return true;
        }
        let full = self.entries.len() >= self.cap;
        match self.entries.get_mut(&key) {
            Some(held) if *held == value => false,
            Some(held) => {
                *held = value;
                true
            }
            None if full => {
                self.over = true;
                self.entries.clear();
                true
            }
            None => {
                self.entries.insert(key, value);
                true
            }
        }
    }
}

/// An address's usability: its flags and scope.
type AddressState = (u32, u8);

/// A snapshot in progress and its fresh tables.
#[derive(Debug)]
struct Snapshot {
    /// What it needs next: the link dump, then the address dump, then the
    /// barrier, whose acknowledgement publishes it.
    needs: Kind,
    /// A link or address notification arrived while it ran: when its
    /// barrier comes back it is taken again instead of published.
    dirty: bool,
    links: Table<i32, LinkState>,
    addresses: Table<AddressKey, AddressState>,
}

/// The monitor: the counter's only writer, the live tables, and the
/// snapshot in progress.
#[derive(Debug)]
pub struct Monitor {
    publisher: Publisher,
    links: Table<i32, LinkState>,
    addresses: Table<AddressKey, AddressState>,
    snapshot: Option<Snapshot>,
    notify: Socket,
    request: Socket,
    /// The last number given to a socket instance, and to an attempt.
    last_instance: u64,
    last_attempt: u64,
    /// Snapshots failed since the last one completed.
    failures: u32,
    /// Whether a snapshot has completed: until then nothing is published.
    started: bool,
}

impl Monitor {
    /// A monitor whose first snapshot is outstanding, and the reader of
    /// its generation, unavailable until that snapshot completes. `make`
    /// builds the consumers' hooks, and may give each a reader. Nothing is
    /// asked for until the driver has installed both sockets
    /// ([`Monitor::installed`]).
    pub fn new(make: impl FnOnce(&Reader) -> Consumers) -> (Self, Reader) {
        let (mut publisher, reader) = Publisher::new(make);
        publisher.withhold();
        let mut monitor = Self {
            publisher,
            links: Table::new(LINKS_MAX),
            addresses: Table::new(ADDRESSES_MAX),
            snapshot: None,
            notify: Socket::absent(),
            request: Socket::absent(),
            last_instance: 0,
            last_attempt: 0,
            failures: 0,
            started: false,
        };
        monitor.begin_snapshot();
        (monitor, reader)
    }

    /// The driver has put a fresh socket in place for `side`, its sequences
    /// starting again: its instance. A notify socket has already joined its
    /// groups, so every notification from now on reaches it.
    ///
    /// # Errors
    ///
    /// [`Stopped`] once the source has stopped.
    pub fn installed(&mut self, side: Side) -> Result<Instance, Stopped> {
        self.live()?;
        let Some(number) = self.last_instance.checked_add(1) else {
            self.stop();
            return Err(Stopped);
        };
        self.last_instance = number;
        let instance = Instance(number);
        *self.socket_mut(side) = Socket::installed(instance);
        Ok(instance)
    }

    /// The driver could not make a fresh socket for `side`. Without a
    /// notify socket no change can be followed, so the source stops; a
    /// missing request socket is a failed snapshot, and is still to be
    /// made.
    ///
    /// # Errors
    ///
    /// [`Stopped`] once the source has stopped, including by this call.
    pub fn not_installed(&mut self, side: Side) -> Result<(), Stopped> {
        self.live()?;
        match side {
            Side::Notify => {
                self.stop();
                Err(Stopped)
            }
            Side::Request => {
                self.request.renew = true;
                self.request.pause = false;
                self.request.counted = true;
                self.snapshot_failed(Loss::Failed)
            }
        }
    }

    /// Whether the driver must make `side`'s socket again and install it
    /// before anything more is sent on it: at the start; for the notify
    /// socket, after a loss on it, whose queue may hold records older than
    /// the loss; for the request socket, after a dump that did not
    /// complete, which may still be running.
    #[must_use]
    pub fn must_renew(&self, side: Side) -> bool {
        self.socket(side).renew && !self.is_stopped()
    }

    /// Whether an uncounted loss requires a wait before socket renewal.
    /// An interrupted dump or a request receive fault with no dump live
    /// leaves only that wait to bound the tries.
    #[must_use]
    pub fn must_pause(&self, side: Side) -> bool {
        self.socket(side).pause && !self.is_stopped()
    }

    /// What `side`'s worker must act on.
    #[must_use]
    pub fn work(&self, side: Side) -> Work {
        Work {
            stopped: self.is_stopped(),
            renew: self.must_renew(side),
            wanted: self.wanted(side),
            live: self.attempt(side).map(|attempt| attempt.id),
        }
    }

    /// Whether `side` has an attempt to register: its snapshot needs one,
    /// both sockets allow it, and none is live.
    #[must_use]
    pub fn is_wanted(&self, side: Side) -> bool {
        self.wanted(side).is_some()
    }

    /// When `side`'s live attempt ends unanswered.
    #[must_use]
    pub fn due(&self, side: Side) -> Option<Due> {
        self.attempt(side).map(|attempt| attempt.due)
    }

    /// `side`'s live attempt; a stopped source has none.
    fn attempt(&self, side: Side) -> Option<Attempt> {
        self.socket(side).attempt.filter(|_| !self.is_stopped())
    }

    fn wanted(&self, side: Side) -> Option<Kind> {
        // A dump taken before the notify socket has joined its groups
        // could miss a change.
        if self.is_stopped()
            || self.notify.renew
            || self.socket(side).renew
            || self.socket(side).attempt.is_some()
        {
            return None;
        }
        self.snapshot
            .as_ref()
            .map(|snapshot| snapshot.needs)
            .filter(|kind| kind.side() == side)
    }

    const fn socket(&self, side: Side) -> &Socket {
        match side {
            Side::Notify => &self.notify,
            Side::Request => &self.request,
        }
    }

    const fn socket_mut(&mut self, side: Side) -> &mut Socket {
        match side {
            Side::Notify => &mut self.notify,
            Side::Request => &mut self.request,
        }
    }

    /// Ends `side`'s attempt if `sample` shows it unanswered in time, or
    /// is a failed sample.
    ///
    /// # Errors
    ///
    /// [`Stopped`] once the source has stopped, including by this call.
    pub fn expire(&mut self, side: Side, sample: &Sample) -> Result<(), Stopped> {
        self.live()?;
        match self.socket(side).attempt {
            Some(attempt) if attempt.due.has_ended(sample) => {
                self.end(attempt.id, Outcome::Failed(Loss::Failed))
            }
            _ => Ok(()),
        }
    }

    /// Registers the attempt `side` has to make, if any, and commits it to
    /// one send, which the driver makes even if the attempt ends first.
    /// `now` is a sample taken in the same lock hold. A socket that has
    /// issued its last sequence registers nothing and must be made again:
    /// for the notify socket, as after a failed receive.
    ///
    /// # Errors
    ///
    /// [`Stopped`] once the source has stopped, including by this call.
    pub fn commit(&mut self, side: Side, now: &Stamp) -> Result<Option<Dispatch>, Stopped> {
        self.live()?;
        let Some(kind) = self.wanted(side) else {
            return Ok(None);
        };
        let Some(number) = self.last_attempt.checked_add(1) else {
            self.stop();
            return Err(Stopped);
        };
        let registered = self.socket_mut(side).register(AttemptId(number), kind, now);
        if let Some(attempt) = registered {
            self.last_attempt = number;
            return Ok(Some(attempt.dispatch()));
        }
        if side == Side::Notify && self.notify.renew {
            self.lost(Loss::Failed)?;
        }
        Ok(None)
    }

    /// Commits the attempt `id` to its send once more, after a signal
    /// interrupted it: `None` if the attempt has ended, or ends now because
    /// `sample` shows it late.
    ///
    /// # Errors
    ///
    /// [`Stopped`] once the source has stopped, including by this call.
    pub fn recommit(
        &mut self,
        id: AttemptId,
        sample: &Sample,
    ) -> Result<Option<Dispatch>, Stopped> {
        self.live()?;
        let Some(side) = self.live_attempt(id).map(|attempt| attempt.kind.side()) else {
            return Ok(None);
        };
        self.expire(side, sample)?;
        Ok(self.live_attempt(id).map(|attempt| attempt.dispatch()))
    }

    /// The send the attempt `id` was committed to failed: whether that ended
    /// the attempt. Nothing happens if it had already ended.
    ///
    /// # Errors
    ///
    /// [`Stopped`] once the source has stopped, including by this call.
    pub fn send_failed(&mut self, id: AttemptId) -> Result<bool, Stopped> {
        self.live()?;
        let was_live = self.live_attempt(id).is_some();
        self.end(id, Outcome::Failed(Loss::Failed))?;
        Ok(was_live)
    }

    fn live_attempt(&self, id: AttemptId) -> Option<Attempt> {
        [self.notify.attempt, self.request.attempt]
            .into_iter()
            .flatten()
            .find(|attempt| attempt.id == id)
    }

    /// The one end of an attempt. It acts only while `id` is live, so the
    /// first of a send failure, an expiry and an answer decides, and the
    /// others find it gone.
    fn end(&mut self, id: AttemptId, outcome: Outcome) -> Result<(), Stopped> {
        let Some(attempt) = self.live_attempt(id) else {
            return Ok(());
        };
        self.socket_mut(attempt.kind.side()).attempt = None;
        // The kernel may still be answering an unfinished dump on that
        // socket. A late acknowledgement of a barrier matches nothing.
        if matches!(attempt.kind, Kind::Dump(_)) && outcome != Outcome::Completed {
            self.request.renew = true;
            self.request.counted = matches!(outcome, Outcome::Failed(_));
        }
        match outcome {
            Outcome::Completed | Outcome::Abandoned => Ok(()),
            Outcome::Interrupted => {
                self.request.pause = true;
                self.recover(Loss::Interrupted)
            }
            Outcome::Failed(loss) => self.snapshot_failed(loss),
        }
    }

    /// A wait on `side`'s socket reported an error, a hangup or both: held
    /// until the next receive on it resolves them ([`Monitor::received`]),
    /// a later report adding to an earlier one. Until then no snapshot is
    /// published.
    pub fn flagged(&mut self, side: Side, error: bool, hangup: bool) {
        if error || hangup {
            let pending = &mut self.socket_mut(side).pending;
            let hangup = hangup || pending.is_some_and(|flags| flags.hangup);
            *pending = Some(Flags { hangup });
        }
    }

    /// Whether an error or a hangup on `side`'s socket awaits a receive.
    #[must_use]
    pub fn is_flagged(&self, side: Side) -> bool {
        self.socket(side).pending.is_some() && !self.is_stopped()
    }

    /// A failed wait counts once as a failed snapshot, whether or not it
    /// ends an attempt. After a failure of the request socket that was
    /// counted, and until that socket is made again, it adds nothing: the
    /// worker then waits on the wake alone, and that is one failure.
    ///
    /// # Errors
    ///
    /// [`Stopped`] once the source has stopped, including by this call.
    pub fn wait_failed(&mut self, side: Side) -> Result<(), Stopped> {
        self.live()?;
        // On the notify socket the failed receive is itself the count, and
        // with a dump live, that dump's end.
        if side == Side::Request && self.request.attempt.is_none() {
            if self.request.counted {
                return Ok(());
            }
            self.request.renew = true;
            self.request.pause = false;
            self.request.counted = true;
            return self.snapshot_failed(Loss::Failed);
        }
        self.faulted(side, Loss::Failed)
    }

    /// A receive on `side`'s socket returned `received`. `sample` was taken
    /// in this lock hold: a late attempt ends before the datagram is read,
    /// but a failed receive on the notify socket ends the barrier itself, late
    /// or not, and is the one count, and so is any fault of the request
    /// socket with its dump. Nothing is read of a socket instance since
    /// replaced.
    ///
    /// # Errors
    ///
    /// [`Stopped`] once the source has stopped, including by this call.
    pub fn received(
        &mut self,
        side: Side,
        instance: Instance,
        sample: &Sample,
        received: Received<'_>,
    ) -> Result<(), Stopped> {
        self.live()?;
        if self.socket(side).instance != Some(instance) {
            return Ok(());
        }
        let fault = match (self.socket_mut(side).pending.take(), received) {
            // Only an overflow explains an error, and nothing explains a
            // hangup: any datagram is dropped unread.
            (Some(Flags { hangup: false }) | None, Received::Overflow) => Some(Loss::Overflow),
            (Some(_), _) | (None, Received::Failed) => Some(Loss::Failed),
            (None, Received::Truncated) => Some(Loss::Truncated),
            (None, _) => None,
        };
        if !matches!(
            (side, fault),
            (Side::Notify, Some(Loss::Failed)) | (Side::Request, Some(_))
        ) {
            self.expire(side, sample)?;
        }
        match (fault, received) {
            (Some(loss), _) => self.faulted(side, loss),
            (None, Received::Datagram(datagram)) => match side {
                Side::Notify => self.notification(datagram),
                Side::Request => self.reply(datagram),
            },
            (None, _) => Ok(()),
        }
    }

    /// `side`'s socket lost data or failed. On the notify socket any change
    /// may be lost, and a failed receive is counted, so a socket that opens
    /// and never receives stops the source. On the request socket the live
    /// dump fails; with none live, the generation is withheld all the same,
    /// uncounted, and the driver waits before it makes the socket again.
    fn faulted(&mut self, side: Side, loss: Loss) -> Result<(), Stopped> {
        match (side, self.socket(side).attempt) {
            (Side::Notify, _) => {
                if loss == Loss::Failed {
                    self.count_failure()?;
                }
                self.lost(loss)
            }
            (Side::Request, Some(attempt)) => self.end(attempt.id, Outcome::Failed(loss)),
            (Side::Request, None) => {
                self.request.renew = true;
                self.request.pause = true;
                self.request.counted = false;
                self.recover(loss)
            }
        }
    }

    /// The machine resumed from suspend: changes the network saw meanwhile
    /// may not have reached the kernel yet. A loss that leaves the notify
    /// socket's queue whole.
    ///
    /// # Errors
    ///
    /// [`Stopped`] once the source has stopped.
    pub fn resumed(&mut self) -> Result<(), Stopped> {
        self.live()?;
        self.recover(Loss::Resumed)
    }

    /// Stops the source without calling any hook: for a driver unwinding
    /// from a hook's panic, where calling the hooks again could panic
    /// twice. The generation becomes unavailable, and every later call
    /// fails.
    pub fn halt(&mut self) {
        self.snapshot = None;
        self.publisher.halt();
    }

    /// Applies one datagram of the notify socket.
    fn notification(&mut self, datagram: &[u8]) -> Result<(), Stopped> {
        // The barrier live when the datagram arrived, and what the whole
        // datagram answers it. Every record is applied in order, the fresh
        // tables taking the live ones' place at the acknowledgement, and
        // the snapshot is published once, after the last record. A fault
        // still unresolved on the request socket holds the answer off:
        // resolving it abandons the snapshot. One on this socket was resolved
        // by the receive that brought the datagram.
        let barrier = self.notify.attempt;
        let answer = match answer(datagram, barrier.map(|barrier| barrier.sequence)) {
            Answer::Accepted if self.is_flagged(Side::Request) => Answer::None,
            answer => answer,
        };
        let mut release = false;
        for message in messages(datagram) {
            let Ok((sequence, found)) =
                message.and_then(|message| Ok((message.sequence, event(&message)?)))
            else {
                return self.lost(Loss::Malformed);
            };
            // A link or address message while a snapshot runs may describe
            // a state the dump read before or after it: the snapshot is
            // dirty, and is taken again once its barrier comes back, never
            // merged. One read before the first dump is asked for marks it
            // too, which costs a round trip and needs no rule of its own.
            if matches!(
                found,
                Event::Link(_) | Event::LinkGone(_) | Event::Address(_) | Event::AddressGone(_)
            ) && let Some(snapshot) = self.snapshot.as_mut()
            {
                snapshot.dirty = true;
            }
            let change = match found {
                Event::Route => Some(Change::Route),
                Event::Rule => Some(Change::Rule),
                Event::Nexthop => Some(Change::Nexthop),
                Event::Link(link) => self
                    .links
                    .put(link.index, link.state)
                    .then_some(Change::Link),
                Event::LinkGone(index) => {
                    self.links.entries.remove(&index);
                    if let Ok(index) = u32::try_from(index) {
                        self.addresses.entries.retain(|key, _| key.index != index);
                    }
                    Some(Change::Link)
                }
                Event::Address(address) => self
                    .addresses
                    .put(address.key, (address.flags, address.scope))
                    .then_some(Change::Address),
                Event::AddressGone(address) => {
                    self.addresses.entries.remove(&address.key);
                    Some(Change::Address)
                }
                Event::Overrun => return self.lost(Loss::Malformed),
                Event::Error(_) | Event::Acknowledged(_) => {
                    if answer == Answer::Accepted
                        && found == Event::Acknowledged(NLMSG_NOOP)
                        && let Some(barrier) = barrier
                        && barrier.sequence == sequence
                    {
                        self.end(barrier.id, Outcome::Completed)?;
                        release = self.barrier_back();
                    }
                    None
                }
                Event::Done | Event::Skipped => None,
            };
            if let Some(change) = change {
                // Ends the datagram if a hook asked the source to stop.
                self.advance(Cause::Changed(change))?;
            }
        }
        if answer == Answer::Refused
            && let Some(barrier) = barrier
        {
            return self.end(barrier.id, Outcome::Failed(Loss::Refused));
        }
        if release {
            self.release()?;
        }
        Ok(())
    }

    /// Applies one datagram of the request socket: part of the answer to
    /// the live dump. Messages of any other sequence are stale and skipped.
    fn reply(&mut self, datagram: &[u8]) -> Result<(), Stopped> {
        let Some(current) = self.request.attempt else {
            return Ok(());
        };
        // The whole datagram is checked before any of it is applied, so a
        // `NLMSG_DONE` never completes a snapshot ahead of bad bytes, and
        // an overrun of any sequence fails the dump.
        // After the dump's terminator, nothing more of its sequence may
        // follow, and an error of its sequence refuses it.
        let mut ended = false;
        for message in messages(datagram) {
            let Ok((sequence, found)) =
                message.and_then(|message| Ok((message.sequence, event(&message)?)))
            else {
                return self.end(current.id, Outcome::Failed(Loss::Malformed));
            };
            if found == Event::Overrun {
                return self.end(current.id, Outcome::Failed(Loss::Malformed));
            }
            if sequence == current.sequence {
                match found {
                    Event::Error(_) | Event::Acknowledged(_) => {
                        return self.end(current.id, Outcome::Failed(Loss::Refused));
                    }
                    _ if ended => return self.end(current.id, Outcome::Failed(Loss::Malformed)),
                    Event::Done => ended = true,
                    _ => {}
                }
            }
        }
        for message in messages(datagram) {
            let Some(snapshot) = self.snapshot.as_mut() else {
                return Ok(());
            };
            let Ok(message) = message else {
                return self.end(current.id, Outcome::Failed(Loss::Malformed));
            };
            if message.sequence != current.sequence {
                continue;
            }
            if message.interrupted() {
                return self.end(current.id, Outcome::Interrupted);
            }
            match event(&message) {
                Err(_) => return self.end(current.id, Outcome::Failed(Loss::Malformed)),
                // Each dump fills its own table: a record it did not ask
                // for is skipped.
                Ok(Event::Link(link)) if current.kind == Kind::Dump(Dump::Links) => {
                    snapshot.links.put(link.index, link.state);
                }
                Ok(Event::Address(address)) if current.kind == Kind::Dump(Dump::Addresses) => {
                    snapshot
                        .addresses
                        .put(address.key, (address.flags, address.scope));
                }
                Ok(Event::Error(_) | Event::Acknowledged(_)) => {
                    return self.end(current.id, Outcome::Failed(Loss::Refused));
                }
                // Nothing after the terminator is applied: the next request
                // is not yet registered.
                Ok(Event::Done) => {
                    snapshot.needs = match current.kind {
                        Kind::Dump(Dump::Links) => Kind::Dump(Dump::Addresses),
                        _ => Kind::Barrier,
                    };
                    return self.end(current.id, Outcome::Completed);
                }
                Ok(_) => {}
            }
        }
        Ok(())
    }

    /// The notify socket lost data or failed: as [`Monitor::recover`], and
    /// the driver makes that socket again before the snapshot starts, since
    /// its queue may hold records older than the loss.
    fn lost(&mut self, loss: Loss) -> Result<(), Stopped> {
        self.notify.renew = true;
        self.recover(loss)
    }

    /// The snapshot in progress failed: as [`Monitor::recover`], and
    /// counted.
    fn snapshot_failed(&mut self, loss: Loss) -> Result<(), Stopped> {
        self.count_failure()?;
        self.recover(loss)
    }

    /// Counts one failed snapshot. The source stops after
    /// [`SNAPSHOT_ATTEMPTS`] with none completed between them.
    fn count_failure(&mut self) -> Result<(), Stopped> {
        self.failures = self.failures.saturating_add(1);
        if self.failures >= SNAPSHOT_ATTEMPTS {
            self.stop();
            return Err(Stopped);
        }
        Ok(())
    }

    /// Something may have hidden a change: the generation becomes
    /// unavailable, every consumer is told at once, and a fresh snapshot
    /// starts, abandoning one in progress with its attempt; its completion
    /// publishes again.
    fn recover(&mut self, loss: Loss) -> Result<(), Stopped> {
        for attempt in [self.notify.attempt, self.request.attempt]
            .into_iter()
            .flatten()
        {
            self.end(attempt.id, Outcome::Abandoned)?;
        }
        self.begin_snapshot();
        if self.started {
            self.publisher.withhold();
        }
        self.advance(Cause::Lost(loss))
    }

    /// Applies a stop a hook asked for ([`Monitor::stop_request`]): the
    /// driver ends each of its lock holds with this, so none is released
    /// with a request pending.
    ///
    /// # Errors
    ///
    /// [`Stopped`] once the source has stopped, including by this call.
    pub fn settle(&mut self) -> Result<(), Stopped> {
        self.live()
    }

    /// Fails once the source has stopped; stops it first if a hook asked
    /// for that.
    fn live(&mut self) -> Result<(), Stopped> {
        if self.stop_asked() {
            self.stop();
        }
        if self.is_stopped() {
            Err(Stopped)
        } else {
            Ok(())
        }
    }

    /// Moves the generation, once a snapshot has completed; before that
    /// nothing is published and no consumer has been given a generation,
    /// so none is told, and the first completion's move covers it.
    fn advance(&mut self, cause: Cause) -> Result<(), Stopped> {
        if !self.started {
            return Ok(());
        }
        if self.publisher.advance(cause).is_err() {
            self.stop();
            return Err(Stopped);
        }
        Ok(())
    }

    fn begin_snapshot(&mut self) {
        self.snapshot = Some(Snapshot {
            needs: Kind::Dump(Dump::Links),
            dirty: false,
            links: Table::new(LINKS_MAX),
            addresses: Table::new(ADDRESSES_MAX),
        });
    }

    /// The barrier came back: the fresh tables replace the live ones, and
    /// whether the snapshot is to be published ([`Monitor::release`]) once
    /// the rest of its datagram is applied; or, if dirty, it is taken again.
    /// A retake is not a failed snapshot, and moves nothing: nothing is
    /// readable while a snapshot runs, and each change that made it dirty
    /// moved the generation itself.
    fn barrier_back(&mut self) -> bool {
        match self.snapshot.take() {
            Some(snapshot) if !snapshot.dirty => {
                self.links = snapshot.links;
                self.addresses = snapshot.addresses;
                true
            }
            Some(_) => {
                self.begin_snapshot();
                false
            }
            None => false,
        }
    }

    /// The snapshot is published: the generation moves.
    fn release(&mut self) -> Result<(), Stopped> {
        self.failures = 0;
        self.started = true;
        if self.publisher.release(Cause::Snapshot).is_err() {
            self.stop();
            return Err(Stopped);
        }
        Ok(())
    }

    /// Whether the source has stopped, or a hook that unwound halted it. A
    /// stop only asked for ([`Monitor::stop_asked`]) does not count until
    /// it is applied.
    #[must_use]
    pub fn is_stopped(&self) -> bool {
        self.publisher.is_stopped()
    }

    /// Whether a hook has asked for a stop that is not applied yet.
    #[must_use]
    pub fn stop_asked(&self) -> bool {
        !self.is_stopped() && self.publisher.stop_request().is_asked()
    }

    /// The handle with which a hook asks the source to stop. A hook runs
    /// under its driver's lock, so it cannot stop the source itself: the
    /// stop happens once the move it is told of has been told to every
    /// consumer, before that move is published and before any further
    /// record is applied.
    #[must_use]
    pub fn stop_request(&self) -> StopRequest {
        self.publisher.stop_request().clone()
    }

    /// Stops the source: every consumer is told, the generation becomes
    /// unavailable, and every later call fails. A driver whose thread ends
    /// calls it, so readers never keep a generation nobody moves.
    pub fn stop(&mut self) {
        self.snapshot = None;
        self.publisher.stop();
    }
}

/// What one notify datagram answers the barrier live when it arrived.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    /// Nothing, or the datagram is not whole (its bad message is a loss).
    None,
    /// Exactly one control reply of the barrier's sequence: an
    /// acknowledgement of error 0 echoing `NLMSG_NOOP`.
    Accepted,
    /// Any other control reply of the barrier's sequence, or more than one.
    Refused,
}

/// What `datagram` answers the barrier `pinned`. Only a control reply
/// (`NLMSG_ERROR` or `NLMSG_DONE`) can: a change's notification answers
/// nothing, whatever sequence it carries, which may be the one another
/// process gave the request that made the change.
fn answer(datagram: &[u8], pinned: Option<u32>) -> Answer {
    let Some(pinned) = pinned else {
        return Answer::None;
    };
    let mut answer = Answer::None;
    for message in messages(datagram) {
        let Ok((sequence, found)) =
            message.and_then(|message| Ok((message.sequence, event(&message)?)))
        else {
            return Answer::None;
        };
        if found == Event::Overrun {
            return Answer::None;
        }
        let control = matches!(
            found,
            Event::Acknowledged(_) | Event::Error(_) | Event::Done
        );
        if control && sequence == pinned {
            answer = match (answer, found) {
                (Answer::None, Event::Acknowledged(NLMSG_NOOP)) => Answer::Accepted,
                _ => Answer::Refused,
            };
        }
    }
    answer
}
