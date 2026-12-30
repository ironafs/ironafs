// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finite scripts for the single-threaded idle-service owner.
//!
//! One Rust thread drives a nonblocking socket and device script. The
//! transport model and the real clock seam receive virtual time. The claim
//! checker reads the ordered observations without inspecting owner state.

mod cases;
mod check;
mod owner;
mod rx;
mod wire;

use std::time::Duration;

const REQUEST_TIME: Duration = Duration::from_secs(20);
const SECOND: Duration = Duration::from_secs(1);
const MS: Duration = Duration::from_millis(1);

use ironafs_time::{ClockKind, Waited};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Site {
    Entry,
    Ack,
    First,
    Incoming,
    Receive,
    Received,
    Settle,
    Claim,
    ClaimBatch(usize),
    Write,
    BeforeWait,
    Pause,
    DuringWait,
    AfterWait,
    Device,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    Cutoff,
    Signal,
    Policy,
    Clock,
    Exhausted,
    Rebind,
    Zero,
    NoDevice,
    DeviceError,
    UnsupportedWait,
    WaitFailed(WaitFailure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WaitFailure {
    DeviceInvalid,
    UdpHangup,
    UdpInvalid,
    StopEof,
    StopHangup,
    StopError,
    StopInvalid,
    StopRead,
    Poll,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum MountWake {
    Unsupported,
    #[default]
    Timeout,
    Interrupted,
    Udp,
    Device,
    DeviceError,
    DeviceHangup,
    Failed(WaitFailure),
}

impl End {
    fn rank(self) -> u8 {
        match self {
            Self::Cutoff => 3,
            Self::Clock | Self::Exhausted | Self::Rebind => 2,
            Self::Signal | Self::Policy => 1,
            _ => 0,
        }
    }

    fn terminal(self) -> bool {
        matches!(
            self,
            Self::Cutoff | Self::Clock | Self::Exhausted | Self::Rebind
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResultCode {
    Value(u8),
    Absent(u8),
    Access,
    Stale,
    SocketGap,
    TimedOut,
    Interrupted,
    Released,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    At(Site),
    Counted,
    Receive,
    Routed,
    Dropped,
    Empty,
    Tick,
    Ack,
    Draw,
    FirstBlocked,
    Handed(u64),
    ReplyAttempt(usize, bool),
    Settled,
    Wait(ClockKind, u64),
    Stop(End),
    PauseEnded(Waited),
    Closing,
    Revoked,
    Purged,
    SocketClosed,
    Released,
    Forgotten,
    Write(u64, ResultCode),
    HoldsReleased,
    Exit(bool),
}
