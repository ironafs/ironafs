// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cross-platform checks for Linux `O_NONBLOCK` fdinfo parsing and C11 proof
//! generation.

use std::io::ErrorKind;

use super::{
    LINUX_O_NONBLOCK, TYPE_MISMATCH_MSG, TargetArch, TargetLibc, VALUE_MISMATCH_MSG,
    c11_o_nonblock_source, check_c11_negative_control, compiler_mismatch_msg,
    fdinfo_has_nonblocking,
};

#[test]
fn fdinfo_parser_reads_octal_flags_and_rejects_malformed_or_zero_flag() {
    assert!(fdinfo_has_nonblocking("pos:\t0\nflags:\t0104002\n", LINUX_O_NONBLOCK).unwrap());
    assert!(!fdinfo_has_nonblocking("pos:\t0\nflags:\t0100002\n", LINUX_O_NONBLOCK).unwrap());
    assert_eq!(
        fdinfo_has_nonblocking("flags:\t0104002\n", 0)
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidInput
    );
    assert_eq!(
        fdinfo_has_nonblocking("flags:\t0104002\n", -1)
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidInput
    );
    for bad in ["pos:\t0\n", "flags:\tnot-octal\n", "flags:\t08\n"] {
        assert_eq!(
            fdinfo_has_nonblocking(bad, LINUX_O_NONBLOCK)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidData,
            "{bad:?}"
        );
    }
}

#[test]
fn c11_proof_source_embeds_target_identity_and_o_nonblock_checks() {
    for (arch, arch_macro) in [
        (TargetArch::X86_64, "__x86_64__"),
        (TargetArch::Aarch64, "__aarch64__"),
    ] {
        for (libc, expected_libc_guard) in [
            (TargetLibc::Gnu, Some("#if !defined(__GLIBC__)\n")),
            (
                TargetLibc::Musl,
                Some("#if defined(__GLIBC__) || !defined(__DEFINED_ssize_t)\n"),
            ),
            (TargetLibc::Other, None),
        ] {
            let source = c11_o_nonblock_source(LINUX_O_NONBLOCK, arch, libc);
            assert!(source.contains("#include <sys/types.h>\n"));
            assert!(source.contains("#include <fcntl.h>\n"));
            assert!(
                source.contains(&format!("#if !defined({arch_macro})\n")),
                "{arch:?} {libc:?}: {source}"
            );
            match expected_libc_guard {
                Some(guard) => assert!(source.contains(guard), "{arch:?} {libc:?}: {source}"),
                None => assert!(!source.contains("__GLIBC__"), "{arch:?} {libc:?}: {source}"),
            }
            assert!(source.contains("_Static_assert(O_NONBLOCK == 2048,"));
            assert!(source.contains("_Generic((O_NONBLOCK), int: 1)"));
        }
    }
}

#[test]
fn check_c11_negative_control_requires_nonzero_exit_code_and_expected_message() {
    let arch_msg = compiler_mismatch_msg("x86_64", "architecture");
    let libc_msg = compiler_mismatch_msg("musl", "C library");

    for expected in [
        arch_msg.as_str(),
        libc_msg.as_str(),
        VALUE_MISMATCH_MSG,
        TYPE_MISMATCH_MSG,
    ] {
        let stderr = format!("probe.c:4:2: error: {expected}\n");
        assert!(
            check_c11_negative_control(Some(1), stderr.as_bytes(), expected).is_ok(),
            "{expected}"
        );
        // Signal termination (code == None) must fail even if the message appeared.
        assert!(
            check_c11_negative_control(None, stderr.as_bytes(), expected).is_err(),
            "signal exit must be rejected for {expected}"
        );
        // Zero exit code must fail even if the message appeared.
        assert!(
            check_c11_negative_control(Some(0), stderr.as_bytes(), expected).is_err(),
            "zero exit must be rejected for {expected}"
        );
        // Non-zero exit without the expected diagnostic must fail.
        assert!(
            check_c11_negative_control(Some(1), b"cc: internal error\n", expected).is_err(),
            "missing diagnostic must be rejected for {expected}"
        );
        assert!(
            check_c11_negative_control(Some(1), b"", expected).is_err(),
            "empty stderr must be rejected for {expected}"
        );
    }

    // A different control's diagnostic must not satisfy this control.
    let value_stderr = format!("probe.c:7:1: error: static assertion failed: {VALUE_MISMATCH_MSG}");
    assert!(check_c11_negative_control(Some(1), value_stderr.as_bytes(), &libc_msg).is_err());
    assert!(check_c11_negative_control(Some(1), value_stderr.as_bytes(), &arch_msg).is_err());
    assert!(
        check_c11_negative_control(Some(1), value_stderr.as_bytes(), TYPE_MISMATCH_MSG).is_err()
    );
}
