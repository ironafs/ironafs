// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! IronAFS's cache state (ADR 0004, C4, point 1) and the `Disk` and
//! `RootWriter` interfaces over the state directory (C3, point 3; C4,
//! point 7).
//!
//! For now it holds the interfaces only: [`Disk`], [`RootWriter`], their
//! error, and the paths, root names and plans they take (seams and
//! scheduling specification, 5.5). It is a pure crate: it holds formats, decisions
//! and plans, and never calls either itself (`cargo xtask check-seams`).

#![no_std]

extern crate alloc;

mod disk;
mod root_name;
mod store_path;

pub use disk::{
    Disk, DiskError, DiskOp, EntryKind, Plan, PlanStep, ReadRange, RootPlan, RootStep, RootWriter,
    Space,
};
pub use root_name::{CLEAN_DIR, RootFamily, RootPage, RootRecord, RootReplace, RootTemp};
pub use store_path::{MAX_COMPONENTS, MAX_NAME_BYTES, StoreDir, StoreName, StorePath};
