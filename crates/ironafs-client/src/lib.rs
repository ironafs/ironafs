// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Client-side ordering of requests, transport admission and verdicts.

mod datagram;
mod mount;
mod mount_tables;
mod owner;
mod policy;
pub mod time;

pub use datagram::{
    CheckedSend, Datagram, Io, MountEvents, Received, SendCutoff, SendRefusal, WaitMount, WaitRead,
};
pub use mount::{
    HandleKind, HeldReply, MountConfig, MountRequest, MountRunner, MountStopped, SettledReply,
};
pub use owner::{
    Call, CallError, Close, Cutoff, FirstSend, IDENTITY_QUESTION, IdleStep, IdleWaitFailure,
    ListingError, ListingRequest, Located, LocatedError, LocationEvidence, Owner, OwnerStop,
    PublishError, ReadCheck, ResultReply, RouteSnapshotError, SendLimit, Ticket, UncheckedRead,
};
pub use policy::{Context, Policy, Server};
