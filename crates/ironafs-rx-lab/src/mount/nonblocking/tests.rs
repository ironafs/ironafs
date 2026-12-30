// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cross-platform checks for Linux `O_NONBLOCK` fdinfo parsing and C11 proof
//! generation.

use std::io::ErrorKind;

use super::{LINUX_O_NONBLOCK, c11_o_nonblock_source, fdinfo_has_nonblocking};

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
fn c11_proof_source_embeds_exact_linux_o_nonblock_constant_and_int_check() {
    let source = c11_o_nonblock_source(LINUX_O_NONBLOCK);
    assert!(source.contains("#include <fcntl.h>\n"));
    assert!(source.contains("_Static_assert(O_NONBLOCK == 2048,"));
    assert!(source.contains("_Generic((O_NONBLOCK), int: 1)"));
}
