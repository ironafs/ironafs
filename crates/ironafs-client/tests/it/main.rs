// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![cfg(test)]

//! Scripted exchanges through the connection owner's public API.

use ironafs_client as client;

mod exchange;
mod fences;
mod idle;
mod idle_wait;
mod listing;
mod mount;
mod order;
mod refusals;
mod script;
mod transport;
mod vl_fs;
mod walk;
