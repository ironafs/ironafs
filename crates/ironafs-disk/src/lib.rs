// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The production driver of the `Disk` interface: real file I/O in the
//! state directory (ADR 0004, C4, point 3; seams and scheduling
//! specification, 5.5).
//!
//! TODO(#99): only the driver's logic is here, and only its tests use it.
//! No system has a production `Host` yet: its calls relative to a
//! directory's handle wait for their sites in `ironafs-os` (the
//! specification's section 13, Q17), so the library offers nothing.

#[cfg(unix)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "no production host uses the driver yet")
)]
mod driver;
mod gate;
#[cfg(unix)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "no production host uses the driver yet")
)]
mod host;
