// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Listing limits and name rendering.

use super::{BUDGET, Counts, escape};

#[test]
fn budget_is_the_largest_single_call_charge() {
    assert_eq!(BUDGET, 264_224);
}

#[test]
fn every_name_octet_uses_the_specified_escape() {
    let expected = [
        r"\x00\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\x0c\x0d\x0e\x0f",
        r"\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\x1d\x1e\x1f",
        " !\"#$%&'()*+,-./",
        "0123456789:;<=>?",
        "@ABCDEFGHIJKLMNO",
        r"PQRSTUVWXYZ[\\]^_",
        "`abcdefghijklmno",
        r"pqrstuvwxyz{|}~\x7f",
        r"\x80\x81\x82\x83\x84\x85\x86\x87\x88\x89\x8a\x8b\x8c\x8d\x8e\x8f",
        r"\x90\x91\x92\x93\x94\x95\x96\x97\x98\x99\x9a\x9b\x9c\x9d\x9e\x9f",
        r"\xa0\xa1\xa2\xa3\xa4\xa5\xa6\xa7\xa8\xa9\xaa\xab\xac\xad\xae\xaf",
        r"\xb0\xb1\xb2\xb3\xb4\xb5\xb6\xb7\xb8\xb9\xba\xbb\xbc\xbd\xbe\xbf",
        r"\xc0\xc1\xc2\xc3\xc4\xc5\xc6\xc7\xc8\xc9\xca\xcb\xcc\xcd\xce\xcf",
        r"\xd0\xd1\xd2\xd3\xd4\xd5\xd6\xd7\xd8\xd9\xda\xdb\xdc\xdd\xde\xdf",
        r"\xe0\xe1\xe2\xe3\xe4\xe5\xe6\xe7\xe8\xe9\xea\xeb\xec\xed\xee\xef",
        r"\xf0\xf1\xf2\xf3\xf4\xf5\xf6\xf7\xf8\xf9\xfa\xfb\xfc\xfd\xfe\xff",
    ];
    for (row, octets) in (0..=u8::MAX)
        .collect::<Vec<_>>()
        .as_chunks::<16>()
        .0
        .iter()
        .enumerate()
    {
        let mut actual = String::new();
        escape(octets, &mut actual);
        assert_eq!(actual, expected[row], "first octet {:02x}", octets[0]);
    }
}

#[test]
fn end_counts_use_the_outgoing_machines_resend_total() {
    let mut outgoing = ironafs_rx::machine::Counts::default();
    outgoing.request_retransmits += 37;
    let counts = Counts::from_owner(1, 2, 3, &outgoing);
    assert_eq!(
        counts.to_string(),
        "suspect=1 hints=2 refused=3 request_retransmits=37"
    );
}

#[test]
fn listing_recovers_a_lost_location_request_and_seeded_no_loss_makes_no_copy() {
    use std::{
        cell::RefCell,
        sync::{Arc, atomic::AtomicBool},
    };

    use ironafs_test_support::{SeededClock, SeededRng};

    use super::{Plan, run};
    use crate::model::{
        FILE, LOCATION, Models, VOLUME,
        trace::{Loss, TraceLink, assert_copy, checksum},
    };

    let plan = Plan::parse([
        "127.0.0.1",
        "model.invalid",
        VOLUME,
        &LOCATION.to_string(),
        &FILE.to_string(),
    ])
    .unwrap();
    for seed in 1..=3 {
        let mut expected = Vec::new();
        for missing in [None, Some(527), Some(533)] {
            let clock = SeededClock::from_seed(seed);
            let sent = RefCell::new(Vec::new());
            let mut link = TraceLink::new(Models::new().unwrap(), &clock, &sent);
            link.loss = missing.map(|opcode| Loss {
                armed: Arc::new(AtomicBool::new(true)),
                opcode,
            });
            let mut output = Vec::new();
            let (counts, verdict) = run(&plan, link, &clock, &SeededRng::new(9), &mut output);
            assert!(verdict.is_ok(), "{missing:?}: {verdict:?}");
            assert_eq!(counts.request_retransmits, u64::from(missing.is_some()));
            assert_copy(
                &sent.borrow(),
                missing.unwrap_or(0),
                usize::from(missing.is_some()),
            );
            if missing.is_some() {
                assert_eq!(output, expected);
            } else {
                assert!(output.windows(4).any(|part| part == b"one\n"));
                let packets = sent.borrow();
                assert_eq!(packets.len(), 8);
                assert_eq!(
                    checksum(packets.iter().flat_map(|(_, bytes)| bytes)),
                    7_692_348_482_077_654_461
                );
                expected = output;
            }
        }
    }
}
