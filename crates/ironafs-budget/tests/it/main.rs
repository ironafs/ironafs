// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Contract tests for the process byte account.

#![cfg(test)]

mod account;
mod allocation;
#[cfg(target_os = "linux")]
mod linux_memory;
mod safety;
mod workload;
