// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The route-netlink decoder against datagrams written from the layout of
//! docs/specs/network-generation.md, 5.4: golden datagrams, the reject
//! corpus of 5.6, and a seeded sweep of truncations and changed bytes.

use alloc::vec::Vec;

use ironafs_test_support::Source;

use super::{
    Address, AddressKey, Dump, Event, Link, LinkState, Malformed, dump_request, event, messages,
};
use crate::netlink::build::{self, AF_INET, AF_INET6};

/// An `NLMSG_ERROR` body: `error`, then a zeroed request header.
fn error_body(error: i32) -> Vec<u8> {
    let mut body = error.to_ne_bytes().to_vec();
    body.extend([0; 16]);
    body
}

/// Every event of a datagram, or the first error.
fn events(datagram: &[u8]) -> Result<Vec<Event>, Malformed> {
    let mut found = Vec::new();
    for message in messages(datagram) {
        found.push(event(&message?)?);
    }
    Ok(found)
}

// Golden bytes, written by hand from 5.4 (little-endian hosts: the
// x86_64 and aarch64 targets).

/// `RTM_NEWADDR`, 40 bytes: 192.0.2.1/24 on link 2, flags 0x80
/// (permanent), scope 0, with `IFA_ADDRESS` and `IFA_LOCAL`.
#[cfg(target_endian = "little")]
const NEW_ADDRESS_V4: [u8; 40] = [
    40, 0, 0, 0, // length
    20, 0, // RTM_NEWADDR
    0, 0, // flags
    7, 0, 0, 0, // sequence
    0, 0, 0, 0, // port id
    2, 24, 0x80, 0, // family AF_INET, prefix 24, flags, scope
    2, 0, 0, 0, // index 2
    8, 0, 1, 0, 192, 0, 2, 1, // IFA_ADDRESS
    8, 0, 2, 0, 192, 0, 2, 1, // IFA_LOCAL
];

/// `RTM_NEWLINK`, 48 bytes: link 3, flags `UP`, `RUNNING`, `LOWER_UP` plus
/// BROADCAST, `IFLA_OPERSTATE` 6 (up) padded to 8, and `IFLA_IFNAME`
/// "eth".
#[cfg(target_endian = "little")]
const NEW_LINK: [u8; 48] = [
    48, 0, 0, 0, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // header
    0, 0, 1, 0, // family, pad, type 1 (ether)
    3, 0, 0, 0, // index 3
    0x43, 0x00, 0x01, 0x00, // flags: UP | BROADCAST | RUNNING | LOWER_UP
    0, 0, 0, 0, // change mask
    5, 0, 16, 0, 6, 0, 0, 0, // IFLA_OPERSTATE = 6, three bytes of padding
    8, 0, 3, 0, b'e', b't', b'h', 0, // IFLA_IFNAME "eth"
];

/// `NLMSG_DONE` with `NLM_F_MULTI | NLM_F_DUMP_INTR`, and a 4-byte body.
#[cfg(target_endian = "little")]
const DONE_INTERRUPTED: [u8; 20] = [
    20, 0, 0, 0, 3, 0, 0x12, 0, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

#[test]
#[cfg(target_endian = "little")]
fn golden_address_decodes_its_local_address_and_flags() {
    let mut local = [0_u8; 16];
    local[..4].copy_from_slice(&[192, 0, 2, 1]);
    assert_eq!(
        events(&NEW_ADDRESS_V4),
        Ok(alloc::vec![Event::Address(Address {
            key: AddressKey {
                family: AF_INET,
                index: 2,
                prefix_length: 24,
                address: local,
                peer: local,
            },
            flags: 0x80,
            scope: 0,
        })])
    );
    let message = messages(&NEW_ADDRESS_V4).next().unwrap().unwrap();
    assert_eq!(message.sequence, 7);
    assert!(!message.interrupted());
}

#[test]
#[cfg(target_endian = "little")]
fn golden_link_keeps_only_its_usability_and_skips_unknown_attributes() {
    assert_eq!(
        events(&NEW_LINK),
        Ok(alloc::vec![Event::Link(Link {
            index: 3,
            state: LinkState {
                usability: 0x0001_0041,
                operstate: Some(6),
                group: None,
                master: None,
                name: Some((*b"eth\0\0\0\0\0\0\0\0\0\0\0\0\0", 4)),
            },
        })])
    );
}

#[test]
#[cfg(target_endian = "little")]
fn golden_done_reports_an_interrupted_dump() {
    let message = messages(&DONE_INTERRUPTED).next().unwrap().unwrap();
    assert!(message.interrupted());
    assert_eq!(message.sequence, 9);
    assert_eq!(event(&message), Ok(Event::Done));
}

#[test]
fn a_done_with_a_negative_status_is_the_dump_s_error() {
    let datagram = build::message(3, 2, 9, &(-12_i32).to_ne_bytes());
    assert_eq!(events(&datagram), Ok(alloc::vec![Event::Error(-12)]));
    let datagram = build::message(3, 2, 9, &1_i32.to_ne_bytes());
    assert_eq!(events(&datagram), Ok(alloc::vec![Event::Done]));
}

#[test]
fn an_error_of_zero_acknowledges_the_request_it_echoes() {
    let mut body = 0_i32.to_ne_bytes().to_vec();
    body.extend(build::message(1, 5, 4, &[]));
    assert_eq!(
        events(&build::message(2, 0x100, 4, &body)),
        Ok(alloc::vec![Event::Acknowledged(1)])
    );
}

#[test]
#[cfg(target_endian = "little")]
fn dump_request_is_the_header_and_a_padded_rtgenmsg() {
    assert_eq!(
        dump_request(Dump::Links, 5),
        [
            20, 0, 0, 0, 18, 0, 0x01, 0x03, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        ]
    );
    assert_eq!(
        dump_request(Dump::Addresses, 0x0102_0304),
        [
            20, 0, 0, 0, 22, 0, 0x01, 0x03, 4, 3, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0
        ]
    );
}

#[test]
fn ifa_flags_replaces_the_one_byte_flags_and_ifa_local_wins() {
    let datagram = build::address(20, AF_INET6, 3, 64, 0x80, |body| {
        build::attribute(body, 1, &[0xfe; 16]);
        build::attribute(body, 8, &0x0000_0220_u32.to_ne_bytes());
        build::attribute(
            body,
            2,
            &[0x20, 1, 0xd, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
        );
    });
    let found = events(&datagram).unwrap();
    let [Event::Address(address)] = found.as_slice() else {
        panic!("{found:?}");
    };
    assert_eq!(address.flags, 0x220);
    assert_eq!(address.key.address[..2], [0x20, 1]);
    assert_eq!(address.key.family, AF_INET6);
}

#[test]
fn removed_link_and_address_route_rule_nexthop_and_control_types_are_told_apart() {
    let mut datagram = Vec::new();
    datagram.extend(build::link(17, 4, 0, |_| {}));
    datagram.extend(build::address(21, AF_INET, 4, 8, 0, |body| {
        build::attribute(body, 1, &[10, 0, 0, 1]);
    }));
    for kind in [24, 25, 32, 33, 104, 105] {
        datagram.extend(build::message(kind, 0, 0, &[0; 12]));
    }
    datagram.extend(build::message(2, 0, 0, &error_body(-105)));
    datagram.extend(build::message(2, 0, 0, &error_body(1)));
    datagram.extend(build::message(4, 0, 0, &[]));
    datagram.extend(build::message(1, 0, 0, &[]));
    datagram.extend(build::message(99, 0, 0, &[1, 2, 3]));
    let found = events(&datagram).unwrap();
    assert_eq!(found.len(), 13);
    assert_eq!(found[0], Event::LinkGone(4));
    assert!(matches!(
        found[1],
        Event::AddressGone(Address {
            key: AddressKey {
                index: 4,
                prefix_length: 8,
                ..
            },
            ..
        })
    ));
    assert_eq!(
        found[2..],
        [
            Event::Route,
            Event::Route,
            Event::Rule,
            Event::Rule,
            Event::Nexthop,
            Event::Nexthop,
            Event::Error(-105),
            Event::Error(1),
            Event::Overrun,
            Event::Skipped,
            Event::Skipped,
        ]
    );
}

#[test]
fn the_last_message_s_padding_may_be_absent() {
    // A 17-byte message: its aligned length (20) passes the datagram's end.
    let datagram = build::message(99, 0, 0, &[7]);
    assert_eq!(datagram.len(), 17);
    assert_eq!(events(&datagram), Ok(alloc::vec![Event::Skipped]));
}

#[test]
fn an_empty_datagram_has_no_message() {
    assert_eq!(events(&[]), Ok(alloc::vec![]));
}

// The reject corpus: each check of 5.6, one input each.

#[test]
fn fewer_than_sixteen_bytes_left_is_a_short_header() {
    let mut datagram = build::message(99, 0, 0, &[]);
    datagram.extend([0; 15]);
    assert_eq!(events(&datagram), Err(Malformed::ShortHeader));
}

#[test]
fn a_length_below_the_header_is_refused() {
    let mut datagram = build::message(99, 0, 0, &[]);
    datagram[..4].copy_from_slice(&15_u32.to_ne_bytes());
    assert_eq!(events(&datagram), Err(Malformed::BadLength));
}

#[test]
fn a_length_past_the_datagram_is_refused() {
    let mut datagram = build::message(99, 0, 0, &[0; 4]);
    datagram[..4].copy_from_slice(&21_u32.to_ne_bytes());
    assert_eq!(events(&datagram), Err(Malformed::BadLength));
    datagram[..4].copy_from_slice(&u32::MAX.to_ne_bytes());
    assert_eq!(events(&datagram), Err(Malformed::BadLength));
}

#[test]
fn a_short_link_or_address_body_is_refused() {
    assert_eq!(
        events(&build::message(16, 0, 0, &[0; 15])),
        Err(Malformed::ShortBody)
    );
    assert_eq!(
        events(&build::message(20, 0, 0, &[0; 7])),
        Err(Malformed::ShortBody)
    );
    // An error without the request's header, and a terminator without
    // its status.
    assert_eq!(
        events(&build::message(2, 0, 0, &[0; 19])),
        Err(Malformed::ShortBody)
    );
    assert_eq!(
        events(&build::message(3, 0, 0, &[0; 3])),
        Err(Malformed::ShortBody)
    );
}

#[test]
fn an_attribute_shorter_than_its_header_or_past_the_body_is_refused() {
    let datagram = build::link(16, 1, 0, |body| body.extend([3, 0, 16, 0]));
    assert_eq!(events(&datagram), Err(Malformed::BadAttribute));
    let datagram = build::link(16, 1, 0, |body| body.extend([9, 0, 16, 0, 6, 0, 0, 0]));
    assert_eq!(events(&datagram), Err(Malformed::BadAttribute));
    let datagram = build::link(16, 1, 0, |body| body.extend([5, 0]));
    assert_eq!(events(&datagram), Err(Malformed::BadAttribute));
}

#[test]
fn a_value_of_the_wrong_size_is_refused() {
    let datagram = build::link(16, 1, 0, |body| build::attribute(body, 16, &[6, 0]));
    assert_eq!(events(&datagram), Err(Malformed::BadValue));
    let datagram = build::address(20, AF_INET, 1, 8, 0, |body| {
        build::attribute(body, 1, &[10, 0, 0, 1]);
        build::attribute(body, 8, &[0, 0]);
    });
    assert_eq!(events(&datagram), Err(Malformed::BadValue));
    let datagram = build::address(20, AF_INET, 1, 8, 0, |body| {
        build::attribute(body, 1, &[0; 16]);
    });
    assert_eq!(events(&datagram), Err(Malformed::BadValue));
    let datagram = build::address(20, AF_INET6, 1, 8, 0, |body| {
        build::attribute(body, 2, &[0; 4]);
    });
    assert_eq!(events(&datagram), Err(Malformed::BadValue));
}

#[test]
fn an_address_of_another_family_is_skipped_and_one_with_none_is_refused() {
    // A dump of every family also returns addresses of other families.
    for kind in [20, 21] {
        let datagram = build::address(kind, 45, 1, 8, 0, |body| {
            build::attribute(body, 1, &[10]);
        });
        assert_eq!(events(&datagram), Ok(alloc::vec![Event::Skipped]));
    }
    // Its attributes are still walked.
    let datagram = build::address(20, 45, 1, 8, 0, |body| body.extend([9, 0, 1, 0]));
    assert_eq!(events(&datagram), Err(Malformed::BadAttribute));
    let datagram = build::address(20, AF_INET, 1, 8, 0, |_| {});
    assert_eq!(events(&datagram), Err(Malformed::NoAddress));
}

#[test]
fn a_point_to_point_address_is_told_apart_by_its_peer() {
    let with_peer = |peer: u8| {
        build::address(20, AF_INET, 5, 32, 0x80, |body| {
            build::attribute(body, 2, &[10, 0, 0, 1]);
            build::attribute(body, 1, &[10, 0, 0, peer]);
        })
    };
    let key = |datagram: &[u8]| match events(datagram).unwrap().as_slice() {
        [Event::Address(address)] => address.key,
        found => panic!("{found:?}"),
    };
    let first = key(&with_peer(2));
    assert_eq!(first.address[..4], [10, 0, 0, 1]);
    assert_eq!(first.peer[..4], [10, 0, 0, 2]);
    assert_ne!(first, key(&with_peer(3)));
}

#[test]
fn messages_stop_after_the_first_error() {
    let mut datagram = build::pad(build::message(16, 0, 0, &[0; 3]));
    datagram.extend(build::message(24, 0, 0, &[]));
    let mut iterator = messages(&datagram);
    let first = iterator.next().unwrap().unwrap();
    assert_eq!(event(&first), Err(Malformed::ShortBody));
    // The header walk itself is sound, so the next message is still read.
    assert!(iterator.next().unwrap().is_ok());
    let mut broken = build::message(24, 0, 0, &[]);
    broken[..4].copy_from_slice(&3_u32.to_ne_bytes());
    broken.extend(build::message(24, 0, 0, &[]));
    let mut iterator = messages(&broken);
    assert_eq!(
        iterator.next().map(Result::err),
        Some(Some(Malformed::BadLength))
    );
    assert!(iterator.next().is_none());
}

#[test]
fn every_truncation_and_changed_byte_decodes_or_is_refused_without_panic() {
    let parts = [
        build::link(16, 3, 0x41, |body| {
            build::attribute(body, 16, &[6]);
            build::attribute(body, 3, b"eth0\0");
        }),
        build::address(20, AF_INET6, 3, 64, 0, |body| {
            build::attribute(body, 1, &[0x20; 16]);
            build::attribute(body, 6, &[0; 16]);
            build::attribute(body, 8, &[0; 4]);
        }),
        build::message(24, 0, 0, &[0; 28]),
        build::message(3, 2, 0, &[0; 4]),
    ];
    let mut whole = Vec::new();
    // Where each whole message ends; every part is already a multiple of 4.
    let mut ends = alloc::vec![0];
    for part in &parts {
        whole.extend(part);
        ends.push(whole.len());
    }
    assert_eq!(events(&whole).unwrap().len(), 4);
    // Every prefix: accepted exactly when it ends at a message's end, with
    // that many messages; refused otherwise.
    for end in 0..=whole.len() {
        let result = events(whole.get(..end).unwrap());
        match ends.iter().position(|&at| at == end) {
            Some(count) => assert_eq!(result.map(|found| found.len()), Ok(count), "{end}"),
            None => assert!(result.is_err(), "a prefix of {end} bytes was accepted"),
        }
    }
    let seed = 0x6e65_7467_656e_0001_u64;
    let mut source = Source::from_seed(seed);
    for round in 0..20_000 {
        let mut changed = whole.clone();
        for _ in 0..source.usize_in(1..=4) {
            let at = source.usize_in(0..=changed.len() - 1);
            changed[at] = source.u8();
        }
        let cut = source.usize_in(0..=changed.len());
        // A panic fails the test; an accepted input holds no more messages
        // than its headers can fill.
        if let Ok(found) = events(&changed[..cut]) {
            assert!(found.len() <= cut / 16, "round {round}, seed {seed:#x}");
        }
    }
}

#[test]
fn a_link_s_group_master_and_name_are_read_and_their_sizes_checked() {
    for expected in [b"vpn0\0".as_slice(), b"0123456789abcde\0"] {
        let datagram = build::link(16, 3, 0, |body| {
            build::attribute(body, 27, &7_u32.to_ne_bytes());
            build::attribute(body, 10, &2_u32.to_ne_bytes());
            build::attribute(body, 3, expected);
        });
        let found = events(&datagram).unwrap();
        let [Event::Link(link)] = found.as_slice() else {
            panic!("{found:?}");
        };
        assert_eq!(link.state.group, Some(7));
        assert_eq!(link.state.master, Some(2));
        let (name, length) = link.state.name.unwrap();
        assert_eq!(&name[..length], expected);
    }
    for (kind, value) in [
        (27, &[0_u8; 2][..]),
        (10, &[0; 8][..]),
        (3, &[b'x'; 17][..]),
        (3, &[][..]),
    ] {
        let datagram = build::link(16, 3, 0, |body| build::attribute(body, kind, value));
        assert_eq!(events(&datagram), Err(Malformed::BadValue), "{kind}");
    }
}

#[test]
fn the_next_message_starts_after_the_padding() {
    // Lengths that need three, two, one and no bytes of padding.
    for extra in 1..=4 {
        let mut datagram = build::pad(build::message(24, 0, 0, &alloc::vec![0; 12 + extra]));
        datagram.extend(build::link(16, 3, 0, |_| {}));
        let found = events(&datagram).unwrap();
        let [Event::Route, Event::Link(link)] = found.as_slice() else {
            panic!("{extra}: {found:?}");
        };
        assert_eq!(link.index, 3, "{extra}");
    }
}
