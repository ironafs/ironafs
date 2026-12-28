// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Null class metadata and in-place DATA treatment.

use crate::{Peer, packet::Frame};

use super::{NullClass, SecurityLevel, SecurityObject};

#[test]
fn null_class_has_no_protection_or_overhead() {
    let class: &dyn SecurityObject = &NullClass;
    assert_eq!(class.index(), 0);
    assert_eq!(class.level(), SecurityLevel::None);
    assert_eq!(class.overhead(), 0);
}

#[test]
fn null_seal_and_open_borrow_any_data() {
    // G1's header with a nonzero class-specific field.
    let datagram = b"\x2b\x1c\x9d\x07\x0f\x3a\x5c\x42\0\0\0\x01\0\0\0\x01\
                     \0\0\0\x01\x01\x05\0\0\xa5\xa5\x12\x34";
    let header = Frame::decode(datagram, Peer("192.0.2.1:7000".parse().unwrap()))
        .unwrap()
        .header();
    assert_eq!(header.security_specific, 0xa5a5);
    for payload in [b"".as_slice(), b"\0\0\0\x07"] {
        let sealed = NullClass.seal(&header, payload);
        assert!(core::ptr::eq(sealed.payload, payload));
        assert_eq!(sealed.security_specific, 0);
        assert!(core::ptr::eq(NullClass.open(&header, payload), payload));
    }
}
