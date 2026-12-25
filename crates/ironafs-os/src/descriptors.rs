// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Descriptor checks for the Linux kernel tests.

use std::os::fd::RawFd;

/// The number of this process's open descriptors. The count includes the
/// directory descriptor the read itself holds, the same on every call, so
/// two counts compare.
pub(crate) fn open_descriptors() -> usize {
    std::fs::read_dir("/proc/self/fd").unwrap().count()
}

/// `O_CLOEXEC` in `/proc/self/fdinfo`'s octal `flags`.
const O_CLOEXEC: u32 = 0o2_000_000;

/// Checks that the kernel will close the descriptor on exec.
#[track_caller]
pub(crate) fn assert_close_on_exec(descriptor: RawFd) {
    let info = std::fs::read_to_string(format!("/proc/self/fdinfo/{descriptor}")).unwrap();
    let flags = info
        .lines()
        .find_map(|line| line.strip_prefix("flags:"))
        .map(|flags| u32::from_str_radix(flags.trim(), 8).unwrap())
        .unwrap();
    assert_eq!(flags & O_CLOEXEC, O_CLOEXEC, "{info}");
}
