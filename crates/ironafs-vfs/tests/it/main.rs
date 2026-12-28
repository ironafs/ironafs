// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![cfg(test)]

//! Integration tests for `ironafs-vfs`, through its public API, where the
//! standard library is available.

mod extension;
mod ingress;
mod invalidation;
mod name;
mod name_invariants;
mod operation_values;
