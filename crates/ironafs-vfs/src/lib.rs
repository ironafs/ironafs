// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The contract between the core and the layers
//! (`docs/specs/vfs-contract.md`; ADR 0004, C7): the operations a layer
//! asks of the core ([`Core`]), in their three kinds, with the
//! [`Envelope`] each caller and handle operation carries and the
//! [`Completion`] each request ends with, which holds its [`Reply`] or its
//! error and the ignored extensions (5.1, 5.4 to 5.6), and the values they
//! carry:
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
//!   ([`linux`]) (5.2; L29);
//! - what the core reports: a node's status ([`Attributes`]) and a file
//!   system's figures ([`FsStatistics`]) (5.7);
//! - what the read-only operations carry: an open ([`Open`]), a read's
//!   range ([`ByteRange`]), a listing's pages ([`Listing`]), a link's
//!   target ([`LinkTarget`]) and an access mask ([`AccessMask`]), each
//!   refusing what is over its cap when it is built (5.2).
//!
//! [`Core`] holds the operations of the read-only milestone. The
//! operations that change a volume, and the trait a binding implements
//! for the core to submit replies and push events to, are not here yet.
//! Every value a layer supplies is untrusted input, so nothing here panics
//! on one.

#![no_std]

extern crate alloc;

mod attributes;
mod bits;
mod capability;
mod commit;
mod error;
mod extension;
mod ingress;
mod invalidation;
mod link;
mod listing;
mod name;
mod open;
mod operation;
mod range;
mod reserved;

pub use attributes::{
    Attributes, Displayed, FileSize, FsStatistics, Mode, NodeKind, Promise, PromiseKind,
    PromiseScope, StatusChange,
};
pub use bits::{AccessMask, OpenFlags, ShareAccess};
pub use capability::{
    Attestation, BindingId, CallerCap, ContextId, CredentialGeneration, HandleCap, HandleId, Mint,
};
pub use commit::CommitReason;
pub use error::{Surface, VfsError};
pub use extension::{
    Extension, ExtensionError, Extensions, IgnoredExtensions, MAX_EXTENSION_BYTES, MAX_EXTENSIONS,
};
pub use ingress::{Ingress, RequestId};
pub use invalidation::{
    Ack, Effects, Entries, Event, Invalidation, NodeId, Overflow, PurgeFailed, Revision, Rights,
    Scope,
};
pub use ironafs_budget::{
    Account, Allocation, PROCESS_BYTES, Reservation, ReserveError, SortedMap,
};
pub use ironafs_time::WallTime;
pub use link::{LinkTarget, LinkTargetError, MAX_LINK_TARGET_BYTES};
pub use listing::{
    Cookie, DirectoryEntry, ENTRY_FIXED_BYTES, EntryName, Listing, ListingBudget, MAX_LISTING_BYTES,
};
pub use name::{MAX_NAME_BYTES, Name, NameError, linux};
pub use open::{AccessMode, Disposition, Open, OpenTarget};
pub use operation::{Answered, Completion, Core, Envelope, ReadData, Reply};
pub use range::{ByteRange, MAX_DATA_BYTES};
pub use reserved::Reserved;
