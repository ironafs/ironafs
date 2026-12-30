// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Observations shared by the finite model and the direct loop tests.

use std::{net::SocketAddr, time::Duration};

use ironafs_time::{Stamp, Waited};

pub mod check;

/// The arrival-to-claim limit checked by the model.
pub const REQUEST_TIME: Duration = Duration::from_secs(20);
/// The maximum age boundary for fresh empty-socket evidence.
pub const SECOND: Duration = Duration::from_secs(1);

/// The result carried by an attempted device reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultCode {
    /// The value from an observed version.
    Value(u8),
    /// The absence decided at an observed version.
    Absent(u8),
    /// A server-backed success without a data version in the device reply.
    Unversioned,
    /// An authority refusal.
    Access,
    /// A crossed ticket or binding refusal.
    Stale,
    /// Missing fresh empty-socket evidence.
    SocketGap,
    /// A request deadline refusal.
    TimedOut,
    /// An ordinary stop or cancellation.
    Interrupted,
    /// A completed release.
    Released,
    /// A model error that needs a server claim.
    Error(i32),
    /// A model result that needs a deadline check only.
    Local(i32),
    /// A successful device reply to a request handled by the driver.
    DriverSuccess,
    /// The nonzero status of a real device reply.
    DeviceError(i32),
}

/// A datagram with the loss evidence known to the fixture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Datagram {
    /// The actual source endpoint.
    pub peer: SocketAddr,
    /// The received prefix.
    pub bytes: Vec<u8>,
    /// Whether the datagram was truncated.
    pub cut: bool,
    /// The corresponding changed version, if known to the fixture.
    pub change: Option<u8>,
    /// A reported loss of the specified version.
    pub report: Option<u8>,
}

impl Datagram {
    /// Records an untruncated datagram before any fixture loss is attached.
    #[must_use]
    pub fn new(peer: SocketAddr, bytes: Vec<u8>) -> Self {
        Self {
            peer,
            bytes,
            cut: false,
            change: None,
            report: None,
        }
    }
}

/// Input queued for, and delivered to, the owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Receive {
    /// A datagram delivered to the owner.
    Packet(Datagram),
    /// A receive error and any fixture version it reports lost.
    Error(Option<u8>),
    /// A receive interruption.
    Interrupted,
}

/// One observation in serving order.
#[derive(Clone, Debug)]
pub enum Observation {
    /// A successful full clock sample taken by the owner.
    Sample(Stamp),
    /// A successful fixture sample. It can invalidate proof but cannot claim.
    WorldSample(Stamp),
    /// The owner's full clock sample failed and caused a terminal stop.
    OwnerSampleFailed,
    /// A fixture-only sample failed. Time and evidence are invalid, but the
    /// owner has not seen the failure and has not stopped on its account.
    WorldSampleFailed,
    /// A receive that returned `WouldBlock`.
    Empty,
    /// An input queued for receive.
    Queued(Receive),
    /// The input delivered by receive.
    Input(Receive),
    /// A stop became visible to the fixture before the serving loop saw it.
    WorldStop,
    /// An ordinary stop observed by the serving loop.
    Stop,
    /// A terminal stop, after which even an owed device reply is forbidden.
    TerminalStop,
    /// Process cutoff. Even a previously claimed write cannot start.
    Cutoff,
    /// A clock wait result.
    Wait(Waited),
    /// The arrival of a frame that requires a reply, with its device id.
    Request(u64),
    /// The arrival of a frame that requires no reply, with its device id.
    NoReply(u64),
    /// An observed route change.
    Route,
    /// The old and new observed location incarnations.
    Location(Option<u64>, Option<u64>),
    /// An unreported drop of an input announcing a version.
    Drop(u8),
    /// A fileserver hand-off and its version floor. Zero means the call
    /// supplies no comparable version.
    Handed(u64, u8),
    /// The crossed opening attempt was discarded before its one repeat.
    DiscardFileAttempt,
    /// A datagram left the owner, including work outside a device request.
    Sent,
    /// The core accepted the arrival and took responsibility for the last check.
    CoreEntered,
    /// The driver asked for the request's last check.
    Checking,
    /// The open request crossed the claim boundary.
    Claimed,
    /// The last check claimed only an error, either held or supplied at check.
    ErrorClaimed,
    /// The last check claimed a timeout replacement.
    TimeoutClaimed,
    /// One device write with its id, result and acceptance.
    Write(u64, ResultCode, bool),
}
