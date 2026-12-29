// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Call-path tests for the Linux mount wait.

#[cfg(not(miri))]
mod kernel;
#[cfg(miri)]
mod stand_in;
