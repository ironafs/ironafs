// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Two of the simulator's invariants (ADR 0004, O45, point 3), as checks
//! a scenario feeds as its tasks act and runs after every step
//! ([`crate::sched::Setup::check_each_step`]). Tasks run one at a time,
//! so the order of the calls is the order of the run.

use std::collections::BTreeMap;

use super::types::{Addr, ClientId, Fid};

#[cfg(test)]
mod tests;

/// The name of a broken continuity invariant, in the trace's terminal
/// line.
pub const CONTINUITY: &str = "a14-stale-read";

/// The name of a broken break-ordering invariant.
pub const BREAK_ORDER: &str = "break-order";

/// An opaque identifier for one callback promise recorded by
/// [`Continuity`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PromiseId(u64);

/// One failed break delivery for a `(server, client)` pair, and whether
/// that client has completed a call to that server since the failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Obligation {
    fid: Fid,
    version: u64,
    called_after: bool,
}

/// Failed-break obligations recorded for one `(server, client)` pair.
#[derive(Clone, Debug, Default)]
struct PeerState {
    obligations: Vec<Obligation>,
}

/// One granted promise tracked by [`Continuity`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TrackedPromise {
    server: Addr,
    client: ClientId,
    fid: Fid,
    version: u64,
    /// Number of prior failed-break obligations for `(server, client)`
    /// when this promise was granted; earlier failures do not taint a
    /// fresh promise obtained after recovery.
    created_at: usize,
}

/// After the simulated server failed to deliver a break, a stale read
/// under trust is allowed only until the client's next completed call to
/// that server (O45, point 3, the third invariant; assumption A14).
///
/// Each granted promise is tracked by a [`PromiseId`] tied to its
/// `(server, client)` pair, file, version and position in that pair's
/// obligation sequence. A failed break puts every currently outstanding
/// promise of that `(server, client)` pair in doubt without clearing
/// earlier completed-call boundaries, and a fresh promise granted after
/// recovery does not inherit earlier failures.
#[derive(Clone, Debug, Default)]
pub struct Continuity {
    peers: BTreeMap<(Addr, ClientId), PeerState>,
    promises: BTreeMap<PromiseId, TrackedPromise>,
    next_promise: u64,
    broken: bool,
}

impl Continuity {
    /// Records a callback promise granted by `server` to `client` for
    /// `fid` at data version `version`.
    #[must_use]
    pub fn promise_granted(
        &mut self,
        server: Addr,
        client: ClientId,
        fid: Fid,
        version: u64,
    ) -> PromiseId {
        let id = PromiseId(self.next_promise);
        self.next_promise = self.next_promise.saturating_add(1);
        let peer = self.peers.get(&(server, client));
        let created_at = peer.map_or(0, |state| state.obligations.len());
        self.promises.insert(
            id,
            TrackedPromise {
                server,
                client,
                fid,
                version,
                created_at,
            },
        );
        id
    }

    /// `server` failed to deliver a break to `client` for `fid` at
    /// promised version `version`: every attempt was lost.
    pub fn break_failed(&mut self, server: Addr, client: ClientId, fid: Fid, version: u64) {
        let peer = self.peers.entry((server, client)).or_default();
        peer.obligations.push(Obligation {
            fid,
            version,
            called_after: false,
        });
    }

    /// A call of `client` to `server` completed with a reply.
    pub fn call_completed(&mut self, server: Addr, client: ClientId) {
        if let Some(peer) = self.peers.get_mut(&(server, client)) {
            for obligation in &mut peer.obligations {
                obligation.called_after = true;
            }
        }
    }

    /// The client served `promise` while the server's current version of
    /// that file is `version_now`, under callback trust or not.
    pub fn read(&mut self, promise: PromiseId, version_now: u64, trusted: bool) {
        if !trusted {
            return;
        }
        let Some(&tracked) = self.promises.get(&promise) else {
            return;
        };
        let Some(peer) = self.peers.get(&(tracked.server, tracked.client)) else {
            return;
        };
        let obligations = peer.obligations.get(tracked.created_at..).unwrap_or(&[]);
        for ob in obligations {
            if !ob.called_after {
                continue;
            }
            let same_break = ob.fid == tracked.fid && ob.version == tracked.version;
            if tracked.version != version_now || same_break {
                self.broken = true;
                return;
            }
        }
    }

    /// # Errors
    ///
    /// [`CONTINUITY`] once a forbidden read has been fed.
    pub const fn check(&self) -> Result<(), &'static str> {
        if self.broken { Err(CONTINUITY) } else { Ok(()) }
    }
}

/// Where a break becomes effective (C16, points 3 and 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Binding {
    /// A binding in the daemon's process: effective when the core
    /// records the break.
    InProcess,
    /// A binding in its own process: effective when its front end has
    /// applied the epoch advance.
    FrontEnd,
}

/// No read reply starts to be submitted after a break of the version it
/// carries is effective at its binding (O45, point 3, the first
/// invariant).
#[derive(Clone, Debug, Default)]
pub struct BreakOrder {
    /// Per binding and file, the newest version a break has made stale.
    broken: BTreeMap<(Binding, Fid), u64>,
    violated: bool,
}

impl BreakOrder {
    /// A break of `fid`'s version `version` became effective at
    /// `binding`.
    pub fn effective(&mut self, binding: Binding, fid: Fid, version: u64) {
        let newest = self.broken.entry((binding, fid)).or_insert(version);
        *newest = (*newest).max(version);
    }

    /// A reply carrying `fid`'s version `version` started to be submitted
    /// at `binding`.
    pub fn submitted(&mut self, binding: Binding, fid: Fid, version: u64) {
        if self
            .broken
            .get(&(binding, fid))
            .is_some_and(|newest| version <= *newest)
        {
            self.violated = true;
        }
    }

    /// # Errors
    ///
    /// [`BREAK_ORDER`] once a forbidden submission has been fed.
    pub const fn check(&self) -> Result<(), &'static str> {
        if self.violated {
            Err(BREAK_ORDER)
        } else {
            Ok(())
        }
    }
}
