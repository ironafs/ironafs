// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compile-time checks shared by the two row-local Linux poll declarations.

/// Checks the size, alignment and field offsets of Linux pollfd and the
/// agreement of the C constants with the Rust result validators.
pub(crate) const fn poll_layout_matches(
    [size, alignment, fd, events, revents]: [usize; 5],
    [readable, err, hup, nval]: [i16; 4],
) -> bool {
    size == 8
        && alignment == 4
        && fd == 0
        && events == 4
        && revents == 6
        && readable == crate::poll_read::POLLIN
        && err == crate::poll_read::POLLERR
        && hup == crate::poll_read::POLLHUP
        && nval == crate::poll_read::POLLNVAL
}
