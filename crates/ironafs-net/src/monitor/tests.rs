// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The monitor's driver over a scripted site and a test clock
//! (docs/specs/network-generation.md, 5.8, point 11).
//!
//! Most tests hold both workers on their own thread and take their turns,
//! or single steps of a turn, in the order the test names, so no scheduler
//! is involved. `startup` runs real threads, and `kernel` the monitor on
//! the running Linux kernel.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ironafs_netgen::{Cause, Consumer, Consumers, Loss, Move, Reader, Side};
use ironafs_test_support::SeededClock;

use super::MonitorError;
use super::site::split;
use super::state::{Claim, Shared};
use super::worker::Worker;

#[cfg(all(target_os = "linux", not(miri)))]
mod kernel;
mod script;
mod startup;
mod turns;

use script::Scripted;

#[cfg(all(target_os = "linux", not(miri)))]
#[test]
fn only_the_notify_worker_joins_the_change_groups() {
    use super::site::{Route, Site};

    // RouteSocket keeps its descriptor private. Find the new socket by
    // inode, since its netlink port need not be the process id.
    let sockets = || {
        std::fs::read_dir("/proc/self/fd")
            .unwrap()
            .filter_map(|entry| std::fs::read_link(entry.unwrap().path()).ok())
            .collect::<Vec<_>>()
    };
    for (side, groups) in [(Side::Request, 0), (Side::Notify, 0x8004_05d1)] {
        let before = sockets();
        let _socket = Route.socket(side).unwrap();
        let after = sockets();
        let table = std::fs::read_to_string("/proc/net/netlink").unwrap();
        let mut lines = table.lines();
        let header = lines.next().unwrap();
        let column = |name| header.split_whitespace().position(|s| s == name).unwrap();
        let inode = column("Inode");
        let joined = lines.find_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            let link = std::path::PathBuf::from(format!("socket:[{}]", fields[inode]));
            (after.contains(&link) && !before.contains(&link))
                .then(|| u32::from_str_radix(fields[column("Groups")], 16).unwrap())
        });
        assert_eq!(joined, Some(groups), "{side:?}");
    }
}

#[cfg(all(target_os = "linux", not(miri)))]
#[test]
fn the_request_workers_pause_waits_for_the_timeout_or_a_signal() {
    use super::site::{Route, Site};
    use ironafs_os::{OsClock, Ready, Waited, read_clock};

    let wake = Route.wake(Side::Request).unwrap();
    let timeout = Duration::from_millis(50);
    let now = || read_clock(OsClock::Awake).unwrap();
    let before = now();
    assert_eq!(Route.pause(&wake, timeout).unwrap(), Waited::TimedOut);
    assert!(Duration::from_nanos(now() - before) >= timeout);
    Route.signal(&wake).unwrap();
    assert_eq!(
        Route.pause(&wake, timeout).unwrap(),
        Waited::Ready(Ready {
            woken: true,
            ..Ready::default()
        })
    );
}

/// A hook that does what it was given.
struct Hook<F>(F);

impl<F: FnMut(Move) + Send> Consumer for Hook<F> {
    fn moved(&mut self, change: Move) {
        (self.0)(change);
    }
}

/// Every move the source told, in order.
#[derive(Clone, Default)]
struct Told(Arc<Mutex<Vec<Move>>>);

impl Told {
    fn all(&self) -> MutexGuard<'_, Vec<Move>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The causes of the moves, in order.
    fn causes(&self) -> Vec<Cause> {
        self.all()
            .iter()
            .filter_map(|change| match change {
                Move::To(_, cause) => Some(*cause),
                Move::Stopped => None,
            })
            .collect()
    }

    fn losses(&self) -> Vec<Loss> {
        self.causes()
            .into_iter()
            .filter_map(|cause| match cause {
                Cause::Lost(loss) => Some(loss),
                _ => None,
            })
            .collect()
    }

    fn stops(&self) -> usize {
        self.all()
            .iter()
            .filter(|change| **change == Move::Stopped)
            .count()
    }

    /// Seven hooks: the first records, the last then does `act`.
    fn hooks(&self, act: impl FnMut(Move) + Send + 'static) -> Consumers {
        let told = self.clone();
        let silent = || -> Box<dyn Consumer> { Box::new(Hook(|_| {})) };
        Consumers {
            negative_cache: Box::new(Hook(move |change| told.all().push(change))),
            grants: silent(),
            server_trust: silent(),
            dns_records: silent(),
            dns_rankings: silent(),
            dns_late_replies: silent(),
            dns_flat_list: Box::new(Hook(act)),
        }
    }
}

/// A claim no other test holds.
fn claim() -> Claim {
    Claim::take(Box::leak(Box::new(AtomicBool::new(false)))).unwrap()
}

/// A monitor's state over `script`, none of its workers started, and its
/// reader; the last hook does `act`.
fn made(
    script: &Scripted,
    clock: &Arc<SeededClock>,
    claim: Claim,
    told: &Told,
    act: impl FnMut(Move) + Send + 'static,
) -> Result<(Reader, Arc<Shared<Scripted>>), MonitorError> {
    let (reader, shared) = Shared::new(script.clone(), clock.clone(), claim, |_| told.hooks(act))?;
    script.serves(shared.number);
    Ok((reader, shared))
}

/// A monitor whose workers the test drives itself.
struct Rig {
    script: Scripted,
    clock: Arc<SeededClock>,
    shared: Arc<Shared<Scripted>>,
    reader: Reader,
    told: Told,
    notify: Worker<Scripted>,
    request: Worker<Scripted>,
}

impl Rig {
    fn new() -> Self {
        Self::with(|_| {})
    }

    /// A rig whose last hook does `act`.
    fn with(act: impl FnMut(Move) + Send + 'static) -> Self {
        let script = Scripted::default();
        let clock = Arc::new(SeededClock::from_seed(7));
        let told = Told::default();
        let (reader, shared) = made(&script, &clock, claim(), &told, act).unwrap();
        let worker = |side| {
            let (owner, signal) = split(super::site::Site::wake(&script, side).unwrap());
            assert!(shared.signals.of(side).set(signal).is_ok());
            Worker::new(side, Arc::clone(&shared), owner)
        };
        let (notify, request) = (worker(Side::Notify), worker(Side::Request));
        Self {
            script,
            clock,
            shared,
            reader,
            told,
            notify,
            request,
        }
    }

    /// A rig whose first snapshot is published.
    fn started() -> Self {
        let mut rig = Self::new();
        rig.recover();
        rig
    }

    /// Takes turns until a generation is readable.
    #[track_caller]
    fn recover(&mut self) {
        for _ in 0..8 {
            if self.reader.current().is_ok() {
                return;
            }
            self.request.turn().unwrap();
            self.notify.turn().unwrap();
        }
        panic!("no snapshot was published");
    }

    /// Takes the request worker's turns until both dumps are answered: the
    /// barrier is then wanted.
    fn dumps(&mut self) {
        while !self.wants_barrier() {
            self.request.turn().unwrap();
        }
    }

    fn wants_barrier(&self) -> bool {
        self.shared
            .hold(Some(Side::Notify), |state| {
                Ok(state.monitor.is_wanted(Side::Notify))
            })
            .unwrap()
    }

    fn resumed(&self) {
        self.shared
            .hold(None, |state| state.monitor.resumed())
            .unwrap();
    }

    /// Whether `side` has a live attempt.
    fn is_live(&self, side: Side) -> bool {
        self.shared
            .hold(Some(side), |state| Ok(state.monitor.due(side).is_some()))
            .unwrap()
    }

    fn worker(&mut self, side: Side) -> &mut Worker<Scripted> {
        match side {
            Side::Notify => &mut self.notify,
            Side::Request => &mut self.request,
        }
    }

    fn now(&self) -> ironafs_time::AwakeInstant {
        ironafs_time::Clock::sample(&*self.clock).unwrap().awake
    }

    /// How many requests `side` has sent.
    fn sent(&self, side: Side) -> usize {
        let sends = self.script.sends();
        sends.iter().filter(|sent| sent.side == side).count()
    }

    fn advance(&self, seconds: u64) {
        self.clock.advance(Duration::from_secs(seconds)).unwrap();
    }
}
