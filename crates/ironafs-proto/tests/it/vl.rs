// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Canonical name and UUID requests, entry qualification and address refusals.

use std::net::Ipv4Addr;

use ironafs_proto::vl::{self, GetAddrs, Lookup, LookupDiagnostics, Version};
use ironafs_proto::{ErrorKind, VolumeId};

use super::invariants::SEED_SERVER as FIRST;
use super::invariants::vl::address_frame;
use super::invariants::wire::word;
use super::support::{capture, fixture, put_word};

const DEMO: &[u8] = b"vol.demo";
const DEMO2: &[u8] = b"vol.demo2";
const TWO: &str = "vl/vl-entry-2-sites.reply.hex";
const THREE: &str = "vl/vl-entry-3-sites.reply.hex";
const ADDRS: &str = "vl/vl-get-addrs.reply.hex";

fn lookup(name: &[u8], version: Version) -> Lookup<'_> {
    Lookup::new(name, name, version).unwrap()
}

#[test]
fn lookup_requests_use_canonical_xdr_name_and_caps() {
    for (name, golden) in [
        (DEMO, capture("vl/vl-lookup-8.request.hex")),
        (DEMO2, capture("vl/vl-lookup-9.request.hex")),
        (
            b"vol.demo23",
            fixture("0000020f0000000a766f6c2e64656d6f32330000"),
        ),
        (
            b"vol.demo234",
            fixture("0000020f0000000b766f6c2e64656d6f32333400"),
        ),
    ] {
        assert_eq!(lookup(name, Version::ReadWrite).encode().unwrap(), golden);
    }
    for len in 1..=64 {
        let name = vec![b'x'; len];
        let encoded = lookup(&name, Version::ReadWrite).encode().unwrap();
        let name_len =
            usize::try_from(u32::from_be_bytes(encoded[4..8].try_into().unwrap())).unwrap();
        assert_eq!(&encoded[8..8 + name_len], name);
        assert_eq!(encoded.len(), 8 + len.next_multiple_of(4));
        assert!(encoded[8 + name_len..].iter().all(|byte| *byte == 0));
    }
    assert_eq!(
        (
            vl::SERVICE_ID,
            vl::PORT,
            Lookup::REQUEST_CAP,
            Lookup::REPLY_CAP
        ),
        (52, 7003, 128, 4096)
    );
}

#[test]
fn lookup_rejects_unsendable_names() {
    for name in [&b""[..], b"a/b", b"a\0b", b"a\xffb", &[b'x'; 65]] {
        for (wire, base) in [(name, DEMO), (DEMO, name)] {
            assert_eq!(
                Lookup::new(wire, base, Version::ReadWrite)
                    .unwrap_err()
                    .kind,
                ErrorKind::NameInvalid,
                "{wire:?}, {base:?}"
            );
        }
    }
}

#[test]
fn lookup_qualifies_only_whole_flag_combinations() {
    use ErrorKind::{Offline, ReplyInvalid};
    use Version::{ReadOnly, ReadWrite};

    let excess_rows = [
        0x14, 0x12, 0x12, 0x12, 0x12, 0x12, 0x12, 0x12, 0x12, 0x12, 0x12, 0x12, 0x12,
    ];
    for (entry_flags, flags, rw, ro, unknown) in [
        (0x1000, &[0x14][..], &[0x14][..], &[][..], 0),
        (0x1000, &[0x14, 0x32], &[0x14], &[], 0),
        (0x3000, &[0x14, 0x12], &[0x14], &[0x12], 0),
        (0x3000, &[0x14, 0x12, 0x12], &[0x14], &[0x12, 0x12], 0),
        (0x1000, &[0x14, 0x12], &[], &[], 0),
        (0x3000, &[0x14], &[], &[], 0),
        (0x3000, &[0x14, 0x32], &[], &[], 0),
        (0x7000, &[0x14, 0x12], &[], &[], 0),
        (u32::MAX, &[0x14, 0x12], &[], &[], 0),
        (0x3000, &[0x12, 0x14], &[], &[], 0),
        (0x3000, &[0x16, 0x12], &[], &[], 1),
        (0x3000, &[0x14, 0x16], &[], &[], 1),
        (0x3000, &[], &[], &[], 0),
        (0x3000, &[0x16; 13], &[], &[], 13),
    ]
    .into_iter()
    .chain((4..=13).map(|count| (0x3000, &excess_rows[..count], &[][..], &[][..], 0)))
    {
        let mut wire = capture(THREE);
        put_word(&mut wire, 65, u32::try_from(flags.len()).unwrap());
        put_word(&mut wire, 252, entry_flags);
        for (row, &flag) in flags.iter().enumerate() {
            put_word(&mut wire, 235 + row, flag);
        }
        for (version, expected) in [(ReadWrite, rw), (ReadOnly, ro)] {
            let request = lookup(DEMO2, version);
            put_word(&mut wire, 248, 9);
            put_word(&mut wire, 249, 11);
            check_invalid_entry(request, &wire, flags.len());
            for (rw_id, ro_id) in [
                (9, 11),
                (0, 0),
                (0, 11),
                (9, 0),
                (0x7fff_ffff, 0x7fff_ffff),
                (0x8000_0000, 11),
                (9, 0x8000_0000),
                (u32::MAX, u32::MAX),
            ] {
                put_word(&mut wire, 248, rw_id);
                put_word(&mut wire, 249, ro_id);
                let id = if version == ReadWrite { rw_id } else { ro_id };
                let mut diagnostics = LookupDiagnostics::default();
                let result = request.decode(&wire, &mut diagnostics);
                assert_eq!(diagnostics.site_unknown_flags, unknown, "{flags:x?}");
                if id >= 0x8000_0000 {
                    assert_eq!(
                        result
                            .map(|_| ())
                            .map_err(|error| (error.kind, error.field)),
                        Err((ReplyInvalid, "volume id")),
                        "{entry_flags:x}, {flags:x?}, {version:?}, id {id}"
                    );
                    continue;
                }
                let reply = result.unwrap();
                assert_eq!(
                    (reply.read_write_id, reply.read_only_id),
                    (VolumeId(rw_id), ro_id)
                );
                assert_eq!(
                    reply.read_write_server,
                    (!rw.is_empty()).then_some(FIRST),
                    "{entry_flags:x}, {flags:x?}, {version:?}, read/write id {rw_id}"
                );
                if expected.is_empty() || id == 0 {
                    let field = if expected.is_empty() {
                        "site flags"
                    } else {
                        "volume id"
                    };
                    assert_eq!(
                        reply
                            .entry
                            .map(|_| ())
                            .map_err(|error| (error.kind, error.field)),
                        Err((Offline, field)),
                        "{entry_flags:x}, {flags:x?}, {version:?}, id {id}"
                    );
                } else {
                    let entry = reply.entry.unwrap();
                    assert_eq!(entry.volume, VolumeId(id));
                    assert_eq!(entry.flags, entry_flags);
                    let first_row = u8::from(version == ReadOnly);
                    assert!(
                        entry
                            .sites()
                            .map(|site| (site.row, site.flags))
                            .eq((first_row..).zip(expected.iter().copied()))
                    );
                }
            }
        }
    }
}

#[track_caller]
fn check_invalid_entry(request: Lookup<'_>, wire: &[u8], rows: usize) {
    use ErrorKind::{ReplyInvalid, VlEntryMismatch};

    let mut invalid = Vec::new();
    for (word, value, kind, field) in [
        (0, 128, ReplyInvalid, "name words"),
        (0, u32::from(b'x'), VlEntryMismatch, "name"),
        (65, 14, ReplyInvalid, "site count"),
    ] {
        let mut frame = wire.to_vec();
        put_word(&mut frame, word, value);
        invalid.push((frame, kind, field));
    }
    let mut unterminated = wire.to_vec();
    for word in DEMO2.len()..65 {
        put_word(&mut unterminated, word, u32::from(b'x'));
    }
    invalid.push((unterminated, ReplyInvalid, "name words"));
    for row in 0..rows {
        for (word, value) in [(1, 65_536), (2, 65_536), (3, 128), (10, 0xffff_ff7f)] {
            for missing in [false, true] {
                let mut frame = wire.to_vec();
                put_word(&mut frame, 66 + 11 * row + word, value);
                if missing {
                    put_word(&mut frame, 248, 0);
                    put_word(&mut frame, 249, 0);
                }
                invalid.push((frame, ReplyInvalid, "identity"));
            }
        }
    }
    for len in [1047, 1049] {
        let mut frame = wire.to_vec();
        frame.resize(len, 0);
        invalid.push((frame, ReplyInvalid, "reply"));
    }
    for (frame, kind, field) in invalid {
        let error = request
            .decode(&frame, &mut LookupDiagnostics::default())
            .unwrap_err();
        assert_eq!((error.kind, error.field), (kind, field), "rows {rows}");
    }
}

#[test]
fn lookup_checks_entry_extent_name_count_and_selected_id() {
    let mut diagnostics = LookupDiagnostics::default();
    let bytes = capture(TWO);
    let request = lookup(DEMO, Version::ReadWrite);
    assert_eq!(bytes.len(), 1048);
    for len in 0..1048 {
        assert_eq!(
            request
                .decode(&bytes[..len], &mut diagnostics)
                .unwrap_err()
                .kind,
            ErrorKind::ReplyInvalid,
            "truncated at {len} bytes"
        );
    }
    for len in [1049, 4096, 4097] {
        let mut resized = bytes.clone();
        resized.resize(len, 0);
        assert_eq!(
            request.decode(&resized, &mut diagnostics).unwrap_err().kind,
            ErrorKind::ReplyInvalid
        );
    }
    for (word, value, error) in [
        (0, 128, ErrorKind::ReplyInvalid),
        (0, 0x100, ErrorKind::ReplyInvalid),
        (0, u32::from(b'x'), ErrorKind::VlEntryMismatch),
        (65, 14, ErrorKind::ReplyInvalid),
        (65, u32::MAX, ErrorKind::ReplyInvalid),
        (248, 1 << 31, ErrorKind::ReplyInvalid),
        (67, 65536, ErrorKind::ReplyInvalid),
        (69, 129, ErrorKind::ReplyInvalid),
    ] {
        let mut changed = bytes.clone();
        put_word(&mut changed, word, value);
        assert_eq!(
            request.decode(&changed, &mut diagnostics).unwrap_err().kind,
            error,
            "word {word}"
        );
    }
    let mut unterminated = bytes.clone();
    for word in 8..=64 {
        put_word(&mut unterminated, word, u32::from(b'a'));
    }
    assert_eq!(
        request
            .decode(&unterminated, &mut diagnostics)
            .unwrap_err()
            .kind,
        ErrorKind::ReplyInvalid
    );
    put_word(&mut unterminated, 64, 0);
    let name: Vec<u8> = DEMO.iter().copied().chain([b'a'; 56]).collect();
    assert_eq!(
        lookup(&name, Version::ReadWrite)
            .decode(&unterminated, &mut diagnostics)
            .unwrap()
            .entry
            .unwrap()
            .volume,
        VolumeId(0x2000_0000)
    );
    let reply = request.decode(&bytes, &mut diagnostics).unwrap();
    assert_eq!(
        (reply.read_write_id, reply.read_only_id),
        (VolumeId(0x2000_0000), 0x2000_0001)
    );
    let entry = reply.entry.unwrap();
    for word in [9, 64, 88, 208, 209, 234, 237, 247, 249, 250, 251, 253, 261] {
        let mut changed = bytes.clone();
        put_word(&mut changed, word, u32::MAX);
        let decoded = request
            .decode(&changed, &mut diagnostics)
            .unwrap()
            .entry
            .unwrap();
        assert_eq!(decoded.volume, entry.volume);
        assert!(decoded.sites().eq(entry.sites()));
    }
    let suffixed = Lookup::new(b"vol.demo.readonly", DEMO, Version::ReadOnly).unwrap();
    assert_eq!(
        suffixed
            .decode(&bytes, &mut diagnostics)
            .unwrap()
            .entry
            .unwrap()
            .volume,
        VolumeId(0x2000_0001)
    );
}

#[test]
fn lookup_checks_the_whole_name_and_all_active_identities() {
    for (changes, kind) in [
        (&[(7, 0)][..], ErrorKind::VlEntryMismatch),
        (&[(8, u32::from(b'x'))], ErrorKind::VlEntryMismatch),
        (
            &[(0, u32::from(b'o')), (1, u32::from(b'v'))],
            ErrorKind::VlEntryMismatch,
        ),
        (&[(0, u32::from(b'x')), (1, 128)], ErrorKind::ReplyInvalid),
    ] {
        let mut wire = capture(TWO);
        for &(word, value) in changes {
            put_word(&mut wire, word, value);
        }
        let err = lookup(DEMO, Version::ReadWrite)
            .decode(&wire, &mut LookupDiagnostics::default())
            .unwrap_err();
        assert_eq!(err.kind, kind, "{changes:?}");
    }
    for version in [Version::ReadWrite, Version::ReadOnly] {
        let request = lookup(DEMO2, version);
        let selected = if version == Version::ReadWrite { 1 } else { 2 };
        for (row, valid) in [(0, false), (1, false), (2, false), (3, true), (12, true)] {
            let mut wire = capture(THREE);
            put_word(&mut wire, 66 + 11 * row + 1, 65_536);
            let result = request.decode(&wire, &mut LookupDiagnostics::default());
            if valid {
                assert_eq!(result.unwrap().entry.unwrap().sites().count(), selected);
            } else {
                assert_eq!(
                    result.unwrap_err().kind,
                    ErrorKind::ReplyInvalid,
                    "row {row}"
                );
            }
        }
    }
}

#[test]
fn lookup_location_words_cover_the_checked_suffix_even_offline() {
    let request = lookup(DEMO, Version::ReadWrite);
    let mut wire = capture(TWO);
    put_word(&mut wire, 64, u32::MAX);
    put_word(&mut wire, 261, 0x1234_abcd);
    for has_site in [true, false] {
        if !has_site {
            for index in 65..=261 {
                put_word(
                    &mut wire,
                    index,
                    0xa5a5_0000 | u32::try_from(index).unwrap(),
                );
            }
            put_word(&mut wire, 65, 0);
            put_word(&mut wire, 248, 7);
        }
        let reply = request
            .decode(&wire, &mut LookupDiagnostics::default())
            .unwrap();
        assert_eq!(
            reply.entry.map(|_| ()).map_err(|error| error.kind),
            if has_site {
                Ok(())
            } else {
                Err(ErrorKind::Offline)
            }
        );
        let words: [u32; 197] = reply.location_words();
        for (index, value) in (65..=261).zip(words) {
            assert_eq!(
                value,
                word(&wire, index),
                "wire word {index}, site {has_site}"
            );
        }
    }
    put_word(&mut wire, 248, 1 << 31);
    assert_eq!(
        request
            .decode(&wire, &mut LookupDiagnostics::default())
            .unwrap_err()
            .kind,
        ErrorKind::ReplyInvalid
    );
}

#[test]
fn address_lookup_encodes_zero_extension_and_checks_exact_reply() {
    let request = GetAddrs::new(FIRST);
    assert_eq!(
        request.encode().unwrap(),
        capture("vl/vl-get-addrs.request.hex")
    );
    assert_eq!((GetAddrs::REQUEST_CAP, GetAddrs::REPLY_CAP), (256, 2048));
    let bytes = capture(ADDRS);
    let address = Ipv4Addr::new(203, 0, 113, 5);
    let checked = request.decode(&bytes).unwrap();
    assert_eq!(checked.server(), FIRST);
    assert_eq!(checked.usable(false), Some(address));
    for len in [0, 59, 61, 2048, 2049] {
        let mut changed = bytes.clone();
        changed.resize(len, 0);
        assert_eq!(
            request.decode(&changed).unwrap_err().kind,
            ErrorKind::ReplyInvalid
        );
    }
    for (word, value) in [
        (0, 0),
        (1, 0x1_89ab),
        (2, 0x1_1cde),
        (3, 129),
        (4, 0xffff_ff7f),
        (10, 128),
        (11, 0),
        (11, 2),
        (11, 13),
        (12, 0),
        (12, 2),
        (12, 13),
        (13, 0),
        (13, 2),
        (13, 13),
    ] {
        let mut changed = bytes.clone();
        put_word(&mut changed, word, value);
        assert_eq!(
            request.decode(&changed).unwrap_err().kind,
            ErrorKind::ReplyInvalid,
            "word {word}"
        );
    }
}

#[test]
fn address_reply_requires_signed_octets_even_when_the_identity_matches() {
    let mut id = FIRST;
    id.0[8..10].copy_from_slice(&[128, 255]);
    let request = GetAddrs::new(id);
    let mut wire = capture(ADDRS);
    put_word(&mut wire, 3, 0xffff_ff80);
    put_word(&mut wire, 4, 0xffff_ffff);
    assert_eq!(
        request.decode(&wire).unwrap().usable(false),
        Some(Ipv4Addr::new(203, 0, 113, 5))
    );
    for (at, word) in [(3, 128), (4, 255)] {
        let mut invalid = wire.clone();
        put_word(&mut invalid, at, word);
        assert_eq!(
            request.decode(&invalid).unwrap_err().kind,
            ErrorKind::ReplyInvalid
        );
    }
}

#[test]
fn address_policy_refuses_special_ranges_and_allows_configured_loopback() {
    let request = GetAddrs::new(FIRST);
    let edges = [
        ([0, 255, 255, 255], false, false),
        ([127, 5, 0, 8], false, true),
        ([169, 254, 1, 1], false, false),
        ([224, 1, 0, 1], false, false),
        ([239, 255, 0, 1], false, false),
        ([240, 0, 0, 1], false, false),
        ([255, 255, 255, 255], false, false),
        ([169, 253, 0, 1], true, true),
        ([223, 255, 255, 255], true, true),
        ([1, 0, 0, 0], true, true),
        ([9, 255, 255, 255], true, true),
        ([10, 0, 0, 0], true, true),
        ([10, 255, 255, 255], true, true),
        ([11, 0, 0, 0], true, true),
        ([126, 255, 255, 255], true, true),
        ([127, 0, 0, 0], false, true),
        ([127, 255, 255, 255], false, true),
        ([128, 0, 0, 0], true, true),
        ([169, 254, 0, 0], false, false),
        ([169, 254, 255, 255], false, false),
        ([169, 255, 0, 0], true, true),
        ([192, 167, 255, 255], true, true),
        ([192, 168, 0, 0], true, true),
        ([192, 168, 255, 255], true, true),
        ([192, 169, 0, 0], true, true),
    ];
    for (address, public, test_venue) in edges
        .into_iter()
        .chain((224..=255).map(|first| ([first, 0, 0, 0], false, false)))
    {
        let mut bytes = capture(ADDRS);
        put_word(&mut bytes, 14, u32::from_be_bytes(address));
        let decoded = request.decode(&bytes).unwrap();
        assert_eq!(
            decoded.usable(false),
            public.then_some(Ipv4Addr::from(address))
        );
        assert_eq!(
            decoded.usable(true),
            test_venue.then_some(Ipv4Addr::from(address))
        );
    }
}

#[test]
fn resolution_excludes_failed_sites_and_calls_each_selected_identity_once() {
    let mut diagnostics = LookupDiagnostics::default();
    let bytes = capture(THREE);
    let request = lookup(DEMO2, Version::ReadOnly);
    let entry = request
        .decode(&bytes, &mut diagnostics)
        .unwrap()
        .entry
        .unwrap();
    let mut asked = Vec::new();
    let addr = Ipv4Addr::new(203, 0, 113, 5);
    let result = entry
        .resolve(false, &mut diagnostics, |request| {
            asked.push(request.server());
            request.decode(&capture(ADDRS))
        })
        .unwrap();
    assert_eq!(asked.len(), 2);
    assert!(result.contains(&Some(addr)));
    assert!(result.contains(&None));
    assert_eq!(diagnostics.site_unusable, 1);
    assert_eq!(
        entry
            .resolve(false, &mut diagnostics, |request| request.decode(&[]))
            .unwrap_err()
            .kind,
        ErrorKind::Offline
    );
    assert_eq!(diagnostics.site_unusable, 2);

    let mut repeated = bytes;
    repeated.copy_within(77 * 4..88 * 4, 88 * 4);
    let entry = request
        .decode(&repeated, &mut diagnostics)
        .unwrap()
        .entry
        .unwrap();
    asked.clear();
    let valid = GetAddrs::new(FIRST).decode(&capture(ADDRS)).unwrap();
    let result = entry.resolve(false, &mut diagnostics, |request| {
        asked.push(request.server());
        Ok(valid)
    });
    assert_eq!(asked.len(), 1);
    let expected = if asked == [FIRST] {
        Ok([Some(addr); 2])
    } else {
        Err(ErrorKind::Offline)
    };
    assert_eq!(result.map_err(|error| error.kind), expected);
}

#[test]
fn resolution_preserves_site_order_and_checks_loopback_and_reply_identity() {
    let bytes = capture(THREE);
    let mut diagnostics = LookupDiagnostics::default();
    let entry = lookup(DEMO2, Version::ReadOnly)
        .decode(&bytes, &mut diagnostics)
        .unwrap()
        .entry
        .unwrap();
    let sites: Vec<_> = entry.sites().map(|site| site.server).collect();
    let loopback = Ipv4Addr::LOCALHOST;
    let remote = Ipv4Addr::new(10, 0, 0, 2);
    let addresses = [loopback, remote];
    let replies: Vec<_> = sites
        .iter()
        .zip(addresses)
        .map(|(&server, address)| {
            GetAddrs::new(server)
                .decode(&address_frame(server, address))
                .unwrap()
        })
        .collect();
    for allow in [false, true] {
        let mut asked = Vec::new();
        let result = entry
            .resolve(allow, &mut diagnostics, |request| {
                let index = asked.len();
                asked.push(request.server());
                Ok(replies[index])
            })
            .unwrap();
        assert_eq!(asked, sites);
        assert_eq!(result, [allow.then_some(loopback), Some(remote)]);
        assert_eq!(diagnostics.site_unusable, u8::from(!allow));
    }
    let result = entry
        .resolve(true, &mut diagnostics, |request| {
            assert!(sites.contains(&request.server()));
            Ok(replies[1])
        })
        .unwrap();
    assert_eq!(result, [None, Some(remote)]);
    assert_eq!(diagnostics.site_unusable, 1);
}
