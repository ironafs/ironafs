// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The values of the contract between the core and the layers
//! (`docs/specs/vfs-contract.md`; ADR 0004, C7):
//!
//! - who acts: caller and handle capabilities ([`CallerCap`],
//!   [`HandleCap`]), minted through [`Mint`] from the operating system's
//!   own statement of the caller ([`Attestation`]) (5.3; C8, C13);
//! - when a request arrived, and its cancel token ([`Ingress`]; 5.8,
//!   point 2; C39, point 3);
//! - what failed: the one semantic error type ([`VfsError`]; 5.12; C46);
//! - why data is committed ([`CommitReason`]; 5.7, point 6; C9);
//! - what changed: the invalidation stream and the reports that answer it
//!   ([`Event`], [`Ack`], [`PurgeFailed`]; 5.10; C17);
//! - room to grow: bounded extension lists ([`Extensions`]; 5.2, point 5;
//!   N41), and the reserved operations ([`Reserved`]; 5.6, point 8; N46);
//! - the name of one directory entry ([`Name`]) and its Linux codec
//!   ([`linux`]) (5.2; L29).
//!
//! The operations and the traits that carry them are not here yet. Every
//! value a layer supplies is untrusted input, so nothing here panics on one.

#![no_std]

extern crate alloc;

mod capability;
mod commit;
mod error;
mod extension;
mod ingress;
mod invalidation;
mod name;
mod reserved;

pub use capability::{
    Attestation, BindingId, CallerCap, ContextId, CredentialGeneration, HandleCap, HandleId, Mint,
};
pub use commit::CommitReason;
pub use error::{Surface, VfsError};
pub use extension::{
    Extension, ExtensionError, Extensions, MAX_EXTENSION_BYTES, MAX_EXTENSION_ITEM_BYTES,
    MAX_EXTENSIONS,
};
pub use ingress::{Ingress, RequestId};
pub use invalidation::{
    Ack, Effects, Entries, Event, Invalidation, NodeId, Overflow, PurgeFailed, Revision, Rights,
    Scope,
};
pub use name::{MAX_NAME_BYTES, Name, NameError, linux};
pub use reserved::Reserved;
