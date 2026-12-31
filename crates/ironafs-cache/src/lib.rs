// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! IronAFS's cache state (ADR 0004, C4, point 1) and the `Disk` interface
//! over the state directory (C3, point 3; C4, point 7).
//!
//! Holds the anonymous listing trial's keys, proof, location record and
//! bounded images. The state directory interface supplies paths and plans
//! to its owner. The crate makes no calls through the interface.

#![no_std]

extern crate alloc;

pub mod directory;
mod disk;
pub mod location;
pub mod proof;
mod store_path;

pub use disk::{Disk, DiskError, DiskOp, Durability, EntryKind, Plan, PlanStep, ReadRange, Space};
pub use store_path::{MAX_COMPONENTS, MAX_NAME_BYTES, StoreDir, StoreName, StorePath};
