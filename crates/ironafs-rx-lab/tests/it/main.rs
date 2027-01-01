// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![cfg(test)]

//! The lab's own parts through their public interface.

#[cfg(target_os = "linux")]
mod lab;
mod link;
mod listing;
mod service;

mod mount_programs;
