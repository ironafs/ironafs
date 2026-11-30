// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `Disk` driver over `std::fs` (ADR 0004, C4, point 3), in its
//! gate-only phase: the Cargo feature `fault` and its one gate, and nothing
//! else. Every fault and crash-point entry point is reached only through
//! the gate (test strategy, S4).

mod gate;
