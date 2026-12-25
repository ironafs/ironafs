// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![cfg(test)]

//! Integration tests for `ironafs-fuse`, through its public API.

mod decode;
mod decode_invariants;
mod directory;
mod driver;
mod driver_support;
mod seed_replay;
