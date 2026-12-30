// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The finite model's use of the shared journal checker.

pub(super) use super::journal::check::{Lost, Violation, check};

#[cfg(test)]
mod tests;
