// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![cfg(test)]

//! The socket against the system's own loopback.

#[cfg(target_os = "linux")]
mod linux;
mod loopback;
