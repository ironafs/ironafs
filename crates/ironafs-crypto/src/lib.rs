// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! IronAFS's cryptography interface (ADR 0004, C5, point 1).
//!
//! Protocol crates reach cryptography only through this crate; the
//! implementations behind it are supplied when the client is composed. It
//! is a pure crate: no I/O and no `unsafe` (C4, point 1).
//!
//! It holds the cryptographic random source: [`EntropySource`], which the
//! composition implements over the operating system's own source, and
//! [`CryptoRng`], the production [`Rng`](ironafs_time::Rng) built only
//! from one (C4, point 7). Keepalive call identities are drawn from it, so
//! an off-path sender cannot guess them (C32, point 1).
//!
//! Under the dated exception in ADR 0004, C5, point 1, IronAFS provides
//! SHA-256 for the control IPC schema digest over public data and
//! HMAC-SHA-256 for opaque references under an installation key.

#![no_std]

extern crate alloc;

mod hmac256;
pub mod ipc_schema_sha256;
pub mod opaque_reference_hmac;
mod random;
mod sha256;

pub use random::{CryptoRng, EntropyError, EntropySource};
