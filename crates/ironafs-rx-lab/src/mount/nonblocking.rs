// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Linux `O_NONBLOCK` flag value, `/proc/self/fdinfo` parser, and C11 header
//! assertion builder (seams and scheduling §5.7a, point 5).

use std::io;

#[cfg(test)]
mod tests;

/// `O_NONBLOCK` from Linux `<fcntl.h>` on `x86_64` and `aarch64` (`0o4000`,
/// `0x800`, 2048).
pub(crate) const LINUX_O_NONBLOCK: i32 = 0o4000;

/// Checks whether the octal `flags:` line of a Linux `/proc/self/fdinfo/<fd>`
/// text has all bits of `flag` set.
///
/// # Errors
///
/// Returns `InvalidInput` if `flag` is negative, or `InvalidData` if the
/// `flags:` line is absent or not valid octal.
pub(crate) fn fdinfo_has_nonblocking(info: &str, flag: i32) -> io::Result<bool> {
    let bit = u64::try_from(flag).map_err(|_| io::ErrorKind::InvalidInput)?;
    if bit == 0 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let flags = info
        .lines()
        .find_map(|line| line.strip_prefix("flags:"))
        .and_then(|value| u64::from_str_radix(value.trim(), 8).ok())
        .ok_or(io::ErrorKind::InvalidData)?;
    Ok((flags & bit) == bit)
}

/// Builds the C11 compile-time assertion proving `<fcntl.h>` defines
/// `O_NONBLOCK` as `int` with value `expected`.
#[cfg(test)]
pub(crate) fn c11_o_nonblock_source(expected: i32) -> String {
    format!(
        "#define _DEFAULT_SOURCE 1\n\
         #include <fcntl.h>\n\
         _Static_assert(O_NONBLOCK == {expected}, \"O_NONBLOCK value mismatch\");\n\
         _Static_assert(_Generic((O_NONBLOCK), int: 1), \"O_NONBLOCK type mismatch\");\n"
    )
}
