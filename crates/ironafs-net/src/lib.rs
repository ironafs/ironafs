// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! IronAFS's network drivers (ADR 0004, C4, point 3). On Linux: the
//! network-change monitor, which moves the network generation
//! (docs/specs/network-generation.md). Nothing outside this crate can start
//! it until its measurements are in (5.8, point 8).

#[cfg(any(target_os = "linux", test))]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "only this crate's tests may start the monitor until the \
                  measurements of docs/specs/network-generation.md, 13.1, are in"
    )
)]
mod monitor;
