// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A scripted site: sockets, wakes and threads that do what a test says,
//! record what the workers did, and refuse what no worker may do.

use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::{self, JoinHandle, ThreadId};
use std::time::Duration;

use ironafs_netgen::Side;
use ironafs_os::{Ready, Receipt, RouteError, Sent, Waited};

use crate::monitor::site::{Body, Site};
use crate::monitor::state::{Pair, is_number_held_here};
use crate::monitor::worker::ROUTE_WAIT_HORIZON;

/// `NLMSG_NOOP`, `NLMSG_ERROR`, `NLMSG_DONE`, `RTM_NEWROUTE`,
/// `NLM_F_CAPPED`.
const NOOP: u16 = 1;
const ERROR: u16 = 2;
const DONE: u16 = 3;
const ROUTE: u16 = 24;
const CAPPED: u16 = 0x100;

/// A netlink message.
pub(super) fn message(kind: u16, flags: u16, sequence: u32, body: &[u8]) -> Vec<u8> {
    let length = u32::try_from(16 + body.len()).unwrap();
    let mut bytes = length.to_ne_bytes().to_vec();
    bytes.extend(kind.to_ne_bytes());
    bytes.extend(flags.to_ne_bytes());
    bytes.extend(sequence.to_ne_bytes());
    bytes.extend(0_u32.to_ne_bytes());
    bytes.extend(body);
    bytes
}

/// A route notification.
pub(super) fn route() -> Vec<u8> {
    message(ROUTE, 0, 0, &[0; 12])
}

/// The end of the dump of `sequence`, which the kernel marked inconsistent
/// (`NLM_F_MULTI | NLM_F_DUMP_INTR`).
pub(super) fn interrupted(sequence: u32) -> Vec<u8> {
    message(DONE, 0x12, sequence, &0_i32.to_ne_bytes())
}

/// The end of the dump of `sequence`.
pub(super) fn done(sequence: u32) -> Vec<u8> {
    message(DONE, 2, sequence, &0_i32.to_ne_bytes())
}

/// The acknowledgement of the barrier of `sequence`.
pub(super) fn ack(sequence: u32) -> Vec<u8> {
    let mut body = 0_i32.to_ne_bytes().to_vec();
    body.extend(message(NOOP, 5, sequence, &[]));
    message(ERROR, CAPPED, sequence, &body)
}

/// The refusal of the request of `sequence`.
pub(super) fn refusal(sequence: u32) -> Vec<u8> {
    let mut body = (-16_i32).to_ne_bytes().to_vec();
    body.extend(message(18, 0x301, sequence, &[]));
    message(ERROR, 0, sequence, &body)
}

/// What a receive returns.
pub(super) enum Reply {
    Datagram(Vec<u8>),
    Interrupted,
    Error(RouteError),
}

/// One send, as the kernel saw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SentRequest {
    pub(super) side: Side,
    /// Which of its side's sockets it went out on, from 1.
    pub(super) socket: u32,
    pub(super) sequence: u32,
}

/// Something that happens as a call is made, before the call acts.
type Event = Box<dyn FnMut() + Send>;

#[derive(Default)]
struct Script {
    made: Pair<u32>,
    closed: Arc<Mutex<Pair<u32>>>,
    /// Per side and socket: the last sequence sent, and whether that send
    /// was interrupted.
    sequences: BTreeMap<(bool, u32), (u32, bool)>,
    sends: Vec<SentRequest>,
    replies: BTreeMap<(bool, u32), VecDeque<Reply>>,
    send_results: Pair<VecDeque<Result<Sent, RouteError>>>,
    wait_results: Pair<VecDeque<Result<Waited, RouteError>>>,
    timeouts: Pair<Vec<Duration>>,
    /// What waits on a wake alone return, and the timeouts they were given.
    pause_results: Pair<VecDeque<Result<Waited, RouteError>>>,
    pauses: Pair<Vec<Duration>>,
    receives: Pair<usize>,
    signalled: Pair<bool>,
    signals: Pair<usize>,
    at_clear: Pair<Option<Event>>,
    at_send: Pair<Option<Event>>,
    at_wait: Pair<Option<Event>>,
    at_pause: Pair<Option<Event>>,
    at_receive: Pair<Option<Event>>,
    faults: Faults,
    /// Whether a wait blocks until something is reported.
    blocking: bool,
    /// Whether requests go unanswered.
    silent: bool,
    /// A blocking wait returns "timed out": the horizon has passed.
    timed_out: bool,
    ended: Vec<Receiver<()>>,
}

/// What fails, and keeps failing.
#[derive(Default)]
pub(super) struct Faults {
    pub(super) sockets: Pair<bool>,
    pub(super) wakes: Pair<bool>,
    pub(super) signals: Pair<bool>,
    pub(super) clears: Pair<bool>,
    pub(super) threads: Pair<Option<ThreadFault>>,
}

/// How a thread does not start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ThreadFault {
    Refused,
    /// The worker is slow to reach its handoff.
    Delayed,
    /// The call unwinds.
    Unwinds,
    /// It starts, and ends before its worker does anything.
    EndsAtOnce,
}

/// The scripted site. Clones share one script.
#[derive(Clone, Default)]
pub(super) struct Scripted {
    shared: Arc<(Mutex<Script>, Condvar)>,
    state: StateNumber,
}

/// The number of the state this site serves, once it is made: only that
/// state's lock is refused during a call.
#[derive(Clone, Default)]
struct StateNumber(Arc<OnceLock<u64>>);

impl StateNumber {
    fn is_held_here(&self) -> bool {
        self.0.get().copied().is_some_and(is_number_held_here)
    }
}

/// How long a test waits for a thread to end: long past what any host
/// needs, so only a thread that never ends reaches it.
const THREAD_END: Duration = Duration::from_secs(30);

/// A scripted socket.
pub(super) struct Socket {
    state: StateNumber,
    side: Side,
    number: u32,
    closed: Arc<Mutex<Pair<u32>>>,
}

impl Drop for Socket {
    fn drop(&mut self) {
        // Not while unwinding, where a second panic would abort.
        assert!(
            thread::panicking() || !self.state.is_held_here(),
            "a socket closed under the state lock"
        );
        let mut closed = self.closed.lock().unwrap_or_else(PoisonError::into_inner);
        *closed.of_mut(self.side) += 1;
    }
}

/// A scripted wake, and the thread that made it.
pub(super) struct Wake {
    side: Side,
    maker: ThreadId,
}

fn key(socket: &Socket) -> (bool, u32) {
    (socket.side == Side::Notify, socket.number)
}

pub(super) fn broken() -> io::Error {
    io::Error::other("scripted")
}

impl Scripted {
    fn script(&self) -> MutexGuard<'_, Script> {
        self.shared.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn changed(&self) {
        self.shared.1.notify_all();
    }

    /// Runs the event a test put at one call, without the script's lock.
    fn happen(&self, event: impl Fn(&mut Script) -> &mut Option<Event>) {
        assert!(
            !self.state.is_held_here(),
            "a call made under the state lock"
        );
        let taken = event(&mut self.script()).take();
        if let Some(mut taken) = taken {
            taken();
            event(&mut self.script()).get_or_insert(taken);
        }
    }

    /// Refuses, from now on, a call made under the lock of the state of
    /// `number`.
    pub(super) fn serves(&self, number: u64) {
        assert!(self.state.0.set(number).is_ok());
    }

    /// Leaves requests unanswered from now on, or answers them.
    pub(super) fn set_silent(&self, silent: bool) {
        self.script().silent = silent;
    }

    /// Makes each wait block until something is reported.
    pub(super) fn set_blocking(&self) {
        self.script().blocking = true;
    }

    pub(super) fn fail(&self, fault: impl FnOnce(&mut Faults)) {
        fault(&mut self.script().faults);
    }

    /// Queues `reply` on `side`'s newest socket.
    pub(super) fn reply(&self, side: Side, reply: Reply) {
        let mut script = self.script();
        let number = *script.made.of(side);
        let key = (side == Side::Notify, number);
        script.replies.entry(key).or_default().push_back(reply);
        drop(script);
        self.changed();
    }

    /// Queues what `side`'s next wait returns.
    pub(super) fn wait_returns(&self, side: Side, waited: Result<Waited, RouteError>) {
        self.script().wait_results.of_mut(side).push_back(waited);
    }

    /// Queues what `side`'s next wait on its wake alone returns.
    pub(super) fn pause_returns(&self, side: Side, waited: Result<Waited, RouteError>) {
        self.script().pause_results.of_mut(side).push_back(waited);
    }

    /// Queues what `side`'s next send returns.
    pub(super) fn send_returns(&self, side: Side, sent: Result<Sent, RouteError>) {
        self.script().send_results.of_mut(side).push_back(sent);
    }

    /// Takes back what `side`'s next send would have returned.
    pub(super) fn unqueue_send(&self, side: Side) {
        self.script().send_results.of_mut(side).pop_front();
    }

    pub(super) fn at_clear(&self, side: Side, event: impl FnMut() + Send + 'static) {
        *self.script().at_clear.of_mut(side) = Some(Box::new(event));
    }

    pub(super) fn at_send(&self, side: Side, event: impl FnMut() + Send + 'static) {
        *self.script().at_send.of_mut(side) = Some(Box::new(event));
    }

    pub(super) fn at_wait(&self, side: Side, event: impl FnMut() + Send + 'static) {
        *self.script().at_wait.of_mut(side) = Some(Box::new(event));
    }

    pub(super) fn at_pause(&self, side: Side, event: impl FnMut() + Send + 'static) {
        *self.script().at_pause.of_mut(side) = Some(Box::new(event));
    }

    pub(super) fn at_receive(&self, side: Side, event: impl FnMut() + Send + 'static) {
        *self.script().at_receive.of_mut(side) = Some(Box::new(event));
    }

    pub(super) fn sends(&self) -> Vec<SentRequest> {
        self.script().sends.clone()
    }

    pub(super) fn made(&self, side: Side) -> u32 {
        *self.script().made.of(side)
    }

    pub(super) fn closed(&self, side: Side) -> u32 {
        let closed = Arc::clone(&self.script().closed);
        *closed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .of(side)
    }

    pub(super) fn timeouts(&self, side: Side) -> Vec<Duration> {
        self.script().timeouts.of(side).clone()
    }

    /// The timeouts of `side`'s waits on its wake alone.
    pub(super) fn pauses(&self, side: Side) -> Vec<Duration> {
        self.script().pauses.of(side).clone()
    }

    pub(super) fn receives(&self, side: Side) -> usize {
        *self.script().receives.of(side)
    }

    pub(super) fn is_signalled(&self, side: Side) -> bool {
        *self.script().signalled.of(side)
    }

    pub(super) fn signals(&self, side: Side) -> usize {
        *self.script().signals.of(side)
    }

    /// Waits until every thread started so far has ended: how many.
    pub(super) fn threads_ended(&self) -> usize {
        let ended = std::mem::take(&mut self.script().ended);
        for thread in &ended {
            assert_eq!(
                thread.recv_timeout(THREAD_END),
                Err(RecvTimeoutError::Disconnected),
                "a thread that does not end"
            );
        }
        ended.len()
    }
}

impl Site for Scripted {
    type Socket = Socket;
    type Wake = Wake;

    fn socket(&self, side: Side) -> Result<Socket, RouteError> {
        assert!(
            !self.state.is_held_here(),
            "a socket made under the state lock"
        );
        let mut script = self.script();
        if *script.faults.sockets.of(side) {
            return Err(RouteError::Open(broken()));
        }
        *script.made.of_mut(side) += 1;
        Ok(Socket {
            state: self.state.clone(),
            side,
            number: *script.made.of(side),
            closed: Arc::clone(&script.closed),
        })
    }

    fn wake(&self, side: Side) -> Result<Wake, RouteError> {
        if *self.script().faults.wakes.of(side) {
            return Err(RouteError::WakeOpen(broken()));
        }
        Ok(Wake {
            side,
            maker: thread::current().id(),
        })
    }

    /// Accepts a socket's sequences only in order from 1, each once, and
    /// one again only after an interruption: anything else was never
    /// committed on that socket.
    fn send(&self, socket: &Socket, request: &[u8]) -> Result<Sent, RouteError> {
        self.happen(|script| script.at_send.of_mut(socket.side));
        let kind = u16::from_ne_bytes(request[4..6].try_into().unwrap());
        let sequence = u32::from_ne_bytes(request[8..12].try_into().unwrap());
        let mut script = self.script();
        let result = script
            .send_results
            .of_mut(socket.side)
            .pop_front()
            .unwrap_or(Ok(Sent::All));
        let (last, interrupted) = script
            .sequences
            .get(&key(socket))
            .copied()
            .unwrap_or_default();
        assert!(
            sequence == last + 1 || (interrupted && sequence == last),
            "sequence {sequence} after {last}"
        );
        script.sequences.insert(
            key(socket),
            (sequence, matches!(result, Ok(Sent::Interrupted))),
        );
        script.sends.push(SentRequest {
            side: socket.side,
            socket: socket.number,
            sequence,
        });
        if !script.silent && matches!(result, Ok(Sent::All)) {
            let answer = if kind == NOOP {
                ack(sequence)
            } else {
                done(sequence)
            };
            script
                .replies
                .entry(key(socket))
                .or_default()
                .push_back(Reply::Datagram(answer));
        }
        drop(script);
        self.changed();
        result
    }

    fn receive(&self, socket: &Socket, buffer: &mut [u8]) -> Result<Receipt, RouteError> {
        assert_eq!(buffer.len(), 65_536);
        self.happen(|script| script.at_receive.of_mut(socket.side));
        let mut script = self.script();
        *script.receives.of_mut(socket.side) += 1;
        let reply = script
            .replies
            .get_mut(&key(socket))
            .and_then(VecDeque::pop_front);
        match reply {
            None => Ok(Receipt::NothingQueued),
            Some(Reply::Interrupted) => Ok(Receipt::Interrupted),
            Some(Reply::Error(error)) => Err(error),
            Some(Reply::Datagram(datagram)) => {
                buffer[..datagram.len()].copy_from_slice(&datagram);
                Ok(Receipt::Datagram(datagram.len()))
            }
        }
    }

    fn wait(&self, socket: &Socket, wake: &Wake, timeout: Duration) -> Result<Waited, RouteError> {
        assert_eq!(wake.side, socket.side, "a wait on another worker's wake");
        assert_eq!(wake.maker, thread::current().id());
        assert!(timeout <= ROUTE_WAIT_HORIZON, "a wait of {timeout:?}");
        self.happen(|script| script.at_wait.of_mut(socket.side));
        let mut script = self.script();
        script.timeouts.of_mut(socket.side).push(timeout);
        if let Some(result) = script.wait_results.of_mut(socket.side).pop_front() {
            return result;
        }
        loop {
            let ready = Ready {
                readable: script
                    .replies
                    .get(&key(socket))
                    .is_some_and(|replies| !replies.is_empty()),
                woken: *script.signalled.of(socket.side),
                ..Ready::default()
            };
            if ready.readable || ready.woken {
                return Ok(Waited::Ready(ready));
            }
            if !script.blocking || script.timed_out {
                return Ok(Waited::TimedOut);
            }
            script = self
                .shared
                .1
                .wait(script)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn pause(&self, wake: &Wake, timeout: Duration) -> Result<Waited, RouteError> {
        assert_eq!(wake.maker, thread::current().id());
        assert!(timeout <= ROUTE_WAIT_HORIZON, "a pause of {timeout:?}");
        self.happen(|script| script.at_pause.of_mut(wake.side));
        let mut script = self.script();
        script.pauses.of_mut(wake.side).push(timeout);
        if let Some(result) = script.pause_results.of_mut(wake.side).pop_front() {
            return result;
        }
        while script.blocking && !script.timed_out && !*script.signalled.of(wake.side) {
            script = self
                .shared
                .1
                .wait(script)
                .unwrap_or_else(PoisonError::into_inner);
        }
        Ok(if *script.signalled.of(wake.side) {
            Waited::Ready(Ready {
                woken: true,
                ..Ready::default()
            })
        } else {
            Waited::TimedOut
        })
    }

    fn signal(&self, wake: &Wake) -> Result<(), RouteError> {
        assert!(
            !self.state.is_held_here(),
            "a signal made under the state lock"
        );
        let mut script = self.script();
        let failing = *script.faults.signals.of(wake.side);
        if failing {
            // The worker is left to its wait's timeout.
            script.timed_out = true;
        } else {
            *script.signalled.of_mut(wake.side) = true;
            *script.signals.of_mut(wake.side) += 1;
        }
        drop(script);
        self.changed();
        if failing {
            Err(RouteError::WakeSignal(broken()))
        } else {
            Ok(())
        }
    }

    fn clear(&self, wake: &Wake) -> Result<(), RouteError> {
        assert_eq!(wake.maker, thread::current().id());
        self.happen(|script| script.at_clear.of_mut(wake.side));
        let mut script = self.script();
        if *script.faults.clears.of(wake.side) {
            return Err(RouteError::WakeTransfer(4));
        }
        *script.signalled.of_mut(wake.side) = false;
        Ok(())
    }

    fn thread(&self, side: Side, body: Body) -> io::Result<JoinHandle<()>> {
        let fault = *self.script().faults.threads.of(side);
        assert_ne!(fault, Some(ThreadFault::Unwinds), "a planted unwind");
        if fault == Some(ThreadFault::Refused) {
            return Err(broken());
        }
        let (end, ended) = channel();
        self.script().ended.push(ended);
        thread::Builder::new().spawn(move || {
            let _end = end;
            if fault == Some(ThreadFault::Delayed) {
                for _ in 0..10_000 {
                    thread::yield_now();
                }
            }
            if fault != Some(ThreadFault::EndsAtOnce) {
                body();
            }
        })
    }
}
