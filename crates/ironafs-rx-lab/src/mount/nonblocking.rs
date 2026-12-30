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

/// Target architecture asserted by [`c11_o_nonblock_source`].
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TargetArch {
    X86_64,
    Aarch64,
}

/// Target C library asserted by [`c11_o_nonblock_source`].
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TargetLibc {
    Gnu,
    Musl,
    Other,
}

/// Diagnostic text emitted by [`c11_o_nonblock_source`] on value mismatch.
#[cfg(test)]
pub(crate) const VALUE_MISMATCH_MSG: &str = "O_NONBLOCK value mismatch";

/// Diagnostic text emitted by [`c11_o_nonblock_source`] on type mismatch.
#[cfg(test)]
pub(crate) const TYPE_MISMATCH_MSG: &str = "O_NONBLOCK type mismatch";

/// Diagnostic text emitted by [`c11_o_nonblock_source`] when the compiler's
/// architecture does not match `arch`.
#[cfg(test)]
pub(crate) const fn arch_mismatch_msg(arch: TargetArch) -> &'static str {
    match arch {
        TargetArch::X86_64 => "the C compiler is not x86_64's: wrong architecture",
        TargetArch::Aarch64 => "the C compiler is not aarch64's: wrong architecture",
    }
}

/// Diagnostic text emitted by [`c11_o_nonblock_source`] when the compiler's C
/// library does not match `libc`.
#[cfg(test)]
pub(crate) const fn libc_mismatch_msg(libc: TargetLibc) -> Option<&'static str> {
    match libc {
        TargetLibc::Gnu => Some("the C compiler is not glibc's: wrong C library"),
        TargetLibc::Musl => Some("the C compiler is not musl's: wrong C library"),
        TargetLibc::Other => None,
    }
}

/// Builds the C11 compile-time assertion proving the compiler targets `arch`
/// and `libc` and `<fcntl.h>` defines `O_NONBLOCK` as `int` with value
/// `expected`.
#[cfg(test)]
pub(crate) fn c11_o_nonblock_source(expected: i32, arch: TargetArch, libc: TargetLibc) -> String {
    let arch_macro = match arch {
        TargetArch::X86_64 => "__x86_64__",
        TargetArch::Aarch64 => "__aarch64__",
    };
    let arch_msg = arch_mismatch_msg(arch);
    let arch_check = format!("#if !defined({arch_macro})\n#error \"{arch_msg}\"\n#endif\n");
    let libc_check = match libc {
        TargetLibc::Gnu => {
            let msg = libc_mismatch_msg(libc).unwrap_or_default();
            format!("#if !defined(__GLIBC__)\n#error \"{msg}\"\n#endif\n")
        }
        TargetLibc::Musl => {
            let msg = libc_mismatch_msg(libc).unwrap_or_default();
            format!(
                "#if defined(__GLIBC__) || !defined(__DEFINED_ssize_t)\n#error \"{msg}\"\n#endif\n"
            )
        }
        TargetLibc::Other => String::new(),
    };
    format!(
        "#define _DEFAULT_SOURCE 1\n\
         #include <sys/types.h>\n\
         #include <fcntl.h>\n\
         {arch_check}\
         {libc_check}\
         _Static_assert(O_NONBLOCK == {expected}, \"{VALUE_MISMATCH_MSG}\");\n\
         _Static_assert(_Generic((O_NONBLOCK), int: 1), \"{TYPE_MISMATCH_MSG}\");\n"
    )
}

/// Verifies that a negative C11 header-proof control ended with a normal
/// non-zero exit code (not a signal) and emitted `expected_diagnostic`.
#[cfg(test)]
pub(crate) fn check_c11_negative_control(
    exit_code: Option<i32>,
    stderr: &[u8],
    expected_diagnostic: &str,
) -> Result<(), String> {
    let Some(code) = exit_code else {
        return Err(format!(
            "compiler terminated by signal instead of failing with {expected_diagnostic:?}"
        ));
    };
    if code == 0 {
        return Err(format!(
            "negative control unexpectedly succeeded instead of failing with {expected_diagnostic:?}"
        ));
    }
    let text = String::from_utf8_lossy(stderr);
    if !text.contains(expected_diagnostic) {
        return Err(format!(
            "negative control exited with {code} without {expected_diagnostic:?}: {text}"
        ));
    }
    Ok(())
}
