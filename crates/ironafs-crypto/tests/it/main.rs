// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![cfg(test)]

//! Integration tests for `ironafs-crypto`, through its public API, where the
//! standard library is available.

mod hmac_vectors;
mod random;
mod rfc4231;
mod seed_replay;
mod sha256_split;
mod sha256_split_invariants;
mod sha256_vectors;
mod support;
#[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
mod wipe;
mod wycheproof;
