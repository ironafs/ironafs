// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the ingress records for each request from the operating system
//! (ADR 0004, C39, points 2 and 3).
//!
//! A layer's reader threads only read requests, record their arrival and
//! hand them on (C39, point 2). A worker's wait has a deadline counted from
//! the arrival, and a cancel token (C39, point 3). The core, never the
//! layer, builds that deadline, on the boot clock, from this record's
//! `arrival` (the contract specification, 5.8, point 2). The daemon takes
//! the arrival sample itself, for an out-of-process binding too, so no
//! layer hands the core a deadline or an arrival.

use core::fmt;

use ironafs_time::{Stamp, WatchRef};

/// A request's id on its binding, which completions and `cancel` name. It
/// is unique only among the binding's open requests (the contract
/// specification, 5.2, point 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RequestId(pub u64);

/// A request as the ingress recorded it.
///
/// An ingress whose clock sample failed records no arrival and builds no
/// `Ingress`: a request that needs an [`Envelope`](crate::Envelope)
/// completes at once with [`VfsError::TimedOut`](crate::VfsError::TimedOut),
/// since no deadline is set without a valid sample (C37, point 5; the
/// contract specification, 5.8, point 2). Only one binding operation,
/// `volume_sync`, needs an `Ingress` (5.1, point 1).
pub struct Ingress {
    /// The request's id.
    pub request: RequestId,
    /// The daemon's sample when the request arrived.
    pub arrival: Stamp,
    /// Set when the request is cancelled or interrupted.
    pub cancel: WatchRef,
}

impl fmt::Debug for Ingress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Ingress")
            .field("request", &self.request)
            .field("arrival", &self.arrival)
            .field("cancelled", &self.cancel.is_set())
            .finish()
    }
}
