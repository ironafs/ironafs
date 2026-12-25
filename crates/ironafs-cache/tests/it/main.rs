// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![cfg(test)]

//! Integration tests for `ironafs-cache`, through its public API, where the
//! standard library is available.

mod epoch_source;
mod fence_model;
mod fixture;
mod node_model;
