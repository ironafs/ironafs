// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![cfg(test)]

//! Integration tests for `ironafs-sim`. The model scripts run in process.
//! Golden traces, replay and witnesses use supervised children.

use ironafs_sim::model::{cell, fs, types};

mod callbacks;
mod golden;
mod models;
mod replay;
#[path = "../../src/model/fixtures/site.rs"]
mod site;
mod support;
mod witness;
