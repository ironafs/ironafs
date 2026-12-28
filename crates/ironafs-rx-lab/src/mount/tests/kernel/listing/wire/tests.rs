// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn record(name: &[u8]) -> Vec<u8> {
    let mut body = vec![0; (24 + name.len()).next_multiple_of(8)];
    put_u32(&mut body, 16, u32::try_from(name.len()).unwrap()).unwrap();
    body[24..24 + name.len()].copy_from_slice(name);
    body
}

#[test]
fn types_only_change_regular_file_records() {
    let original = [record(b"."), record(b".."), record(b"entry-name")].concat();
    let typed = regular_types(&original).unwrap();
    let mut expected = original;
    put_u32(&mut expected, 84, 8).unwrap();
    assert_eq!(typed, expected);
    assert_eq!(regular_types(&[]).unwrap(), [] as [u8; 0]);
    assert!(regular_types(&expected[..expected.len() - 1]).is_err());
}

#[test]
fn init_flags_use_the_extended_word_only_when_marked() {
    let mut body = vec![0; 64];
    put_u32(&mut body, 12, 3).unwrap();
    put_u32(&mut body, 32, 7).unwrap();
    assert_eq!(init_flags(&body, 32).unwrap(), 3);
    put_u32(&mut body, 12, INIT_EXT | 3).unwrap();
    assert_eq!(init_flags(&body, 32).unwrap(), (7 << 32) | (1 << 30) | 3);
    assert!(init_flags(&body[..32], 32).is_err());
}

#[test]
fn plus_flags_require_the_offer_and_protocol_minor() {
    let mut body = [0; 64];
    for (minor, offered, expected) in [
        (20, DO_PLUS | PLUS_AUTO, 0),
        (21, PLUS_AUTO, 0),
        (21, DO_PLUS, DO_PLUS),
        (21, DO_PLUS | PLUS_AUTO, DO_PLUS | PLUS_AUTO),
    ] {
        put_u32(&mut body, 4, minor).unwrap();
        put_u32(&mut body, 12, 0).unwrap();
        add_init_flags(&mut body, u64::from(offered), DO_PLUS | PLUS_AUTO).unwrap();
        assert_eq!(u32_at(&body, 12).unwrap(), expected);
    }
}

#[test]
fn read_body_requires_the_expected_length_and_no_extensions() {
    let mut frame = [0; 80];
    put_u32(&mut frame, 0, 80).unwrap();
    put_u32(&mut frame, 48, 42).unwrap();
    put_u32(&mut frame, 56, 4096).unwrap();
    assert_eq!(read_body(&frame).unwrap(), Some((4096, 42)));
    assert_eq!(read_body(&frame[..72]).unwrap(), None);
    put_u32(&mut frame, 36, 1).unwrap();
    assert_eq!(read_body(&frame).unwrap(), None);
}

#[test]
fn plus_records_keep_the_dirent_cookie_and_zero_the_dot_node_ids() {
    let mut lookup = [0; ENTRY_SIZE];
    put_u32(&mut lookup, 0, 42).unwrap();
    let template = entry_template(&lookup, 60).unwrap();
    assert_eq!(u64_at(&template, 16).unwrap(), 60);
    assert_eq!(u64_at(&template, 24).unwrap(), 60);
    assert_eq!(u64_at(&template, 32).unwrap(), 0);
    let mut file = record(b"name");
    put_u32(&mut file, 8, 99).unwrap();
    let body = [record(b"."), record(b".."), file].concat();
    let (payload, possible) = plus_payload(&body, &template, 480).unwrap();
    assert_eq!(payload.len(), 480);
    assert_eq!(possible, 1);
    assert_eq!(u64_at(&payload, 0).unwrap(), 0);
    assert_eq!(u64_at(&payload, 160).unwrap(), 0);
    assert_eq!(&payload[320..448], &template);
    assert_eq!(u64_at(&payload, 456).unwrap(), 99);
    assert_eq!(u32_at(&payload, 468).unwrap(), 8);
    assert!(plus_payload(&body, &template, 479).is_err());
    assert_eq!(plus_payload(&[], &template, 0).unwrap(), (vec![], 0));
}

#[test]
fn batch_filter_keeps_the_other_records_and_resizes_the_request() {
    let mut frame = [0; 80];
    put_u32(&mut frame, 0, 80).unwrap();
    put_u32(&mut frame, 40, 2).unwrap();
    put_u32(&mut frame, 48, 7).unwrap();
    put_u32(&mut frame, 56, 3).unwrap();
    put_u32(&mut frame, 64, 12).unwrap();
    put_u32(&mut frame, 72, 9).unwrap();
    assert_eq!(filter_batch(&mut frame, 7).unwrap(), 64);
    assert_eq!(u32_at(&frame, 0).unwrap(), 64);
    assert_eq!(u32_at(&frame, 40).unwrap(), 1);
    assert_eq!(u64_at(&frame, 48).unwrap(), 12);
    assert_eq!(u64_at(&frame, 56).unwrap(), 9);
    assert_eq!(filter_batch(&mut frame[..64], 12).unwrap(), 0);
}
