// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![cfg(test)]

//! Integration tests for `ironafs-netgen`, through its public API, where
//! the standard library is available: a hook that panics, a hook that asks
//! the source to stop, and the fuzz target's checks on its tracked seeds.

mod decode_invariants;
mod monitor;
mod seed_replay;
