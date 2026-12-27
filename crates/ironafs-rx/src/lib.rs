// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! IronAFS's Rx (ADR 0004, C4, point 1), which knows nothing of AFS
//! (point 4).
//!
//! The packet codec borrows Rx datagrams. The null class preserves DATA
//! payloads in place. The Rpc interface is the core's call seam.

#![no_std]

extern crate alloc;

pub mod acceptor;
pub mod datagram;
pub mod machine;
pub mod packet;
mod rpc;
mod security;

pub use rpc::{
    AddrFamily, ConnId, EndpointGeneration, Incoming, NoReplyCause, NotSentCause, Peer, Reply,
    ReplyEvidence, Response, Rpc, RpcError, SecurityFailure, SecurityObject, ServiceId,
};

pub use security::{NullClass, SecurityLevel};
