// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The two answers against what two servers accepted (callbacks.md, 12.1, CB2).

use ironafs_rx::{ServiceId, acceptor::Acceptor, acceptor::Request};
use ironafs_rx_lab::{IDENTITY_QUESTION, Identity};

const OWN: &str = include_str!("../fixtures/first-contact/cb2-own.txt");
const STOCK: &str = include_str!("../fixtures/first-contact/cb1-stock.txt");
const UUID: [u8; 16] = [
    0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0x4d, 0xef, 0x80, 0x7f, 0xfe, 0xdc, 0xba, 0x98, 0x76, 0x54,
];

fn payload(sample: &str, name: &str) -> Vec<u8> {
    let line = sample
        .lines()
        .find(|line| line.starts_with(name))
        .expect("the sample has the line");
    let hex = line.split_once('|').unwrap().1.trim();
    assert_eq!(hex.len() % 2, 0);
    hex.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn the_identity_answer_is_the_accepted_one_octet_for_octet() {
    let identity = Identity::new(UUID);
    let [_, question] = identity.procedures();
    assert_eq!(question.reply, payload(OWN, "65538 answer"));
    assert_eq!(question.reply.len(), 440);
    assert!(question.identity);
}

#[test]
fn both_questions_have_the_recorded_shape() {
    let identity = Identity::new(UUID);
    let [reset, question] = identity.procedures();
    for sample in [OWN, STOCK] {
        let asked = payload(sample, "65538 question");
        assert_eq!(asked, IDENTITY_QUESTION);
        assert!(matches!(question.request, Request::Exact(bytes) if bytes == asked));
        let asked = payload(sample, "213 question");
        let word = u32::from_be_bytes(*asked.first_chunk().unwrap());
        assert!(
            matches!(reset.request, Request::Word { word: w, length } if (w, length) == (word, asked.len()))
        );
        assert_eq!(reset.reply, payload(sample, "213 answer"));
    }
    assert!(!reset.identity);
}

#[test]
fn the_answer_differs_from_the_stock_one_only_where_the_page_says() {
    let (own, stock) = (payload(OWN, "65538 answer"), payload(STOCK, "65538 answer"));
    let differ: Vec<usize> = (0..110)
        .filter(|word| own[word * 4..][..4] != stock[word * 4..][..4])
        .collect();
    // The address count, the first address, netmask and MTU, the capability.
    assert_eq!(differ, [0, 12, 44, 76, 109]);
}

#[test]
fn every_uuid_octet_has_one_place() {
    let zero = Identity::new([0; 16]);
    let mut seen = Vec::new();
    for at in 0..16 {
        let mut uuid = [0; 16];
        uuid[at] = 0xff;
        let one = Identity::new(uuid);
        let changed: Vec<_> = (0..440)
            .filter(|&i| one.procedures()[1].reply[i] != zero.procedures()[1].reply[i])
            .collect();
        assert_eq!(changed.len(), 1, "octet {at}");
        seen.extend(changed);
    }
    assert_eq!(
        seen,
        [4, 5, 6, 7, 10, 11, 14, 15, 19, 23, 27, 31, 35, 39, 43, 47]
    );
}

#[test]
fn the_answering_side_takes_the_service() {
    let identity = Identity::new(UUID);
    assert!(Acceptor::new(ServiceId(1), &identity.procedures()).is_ok());
}

#[test]
fn the_uuid_is_not_in_debug_output() {
    let identity = Identity::new(UUID);
    assert_eq!(format!("{identity:?}"), "Identity { .. }");
}
