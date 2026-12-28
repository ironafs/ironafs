// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Volume location and file-service protocol values.

#![no_std]

extern crate alloc;

mod codec;
pub mod directory;
mod error;
mod grants;
mod ids;
mod wire_time;

pub use codec::{fs, vl};
pub use wire_time::TimeOutOfRange;

pub use error::{Aborted, Error, ErrorKind, Procedure};
pub use grants::{Decision, Operation, OperationGrants, RightsReport};
pub use ids::{
    DataVersion, FileId, ObjectKind, ProtectionId, ServerUuid, Uniquifier, Vnode, VolumeId,
};
