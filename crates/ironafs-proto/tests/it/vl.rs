// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Canonical name and UUID requests, entry qualification and address refusals.

use std::net::Ipv4Addr;

use ironafs_proto::vl::{self, GetAddrs, Lookup, LookupDiagnostics, Version};
use ironafs_proto::{ErrorKind, ServerUuid, VolumeId};

use super::support::{capture, fixture, put_word};

const FIRST: ServerUuid = ServerUuid([
    1, 35, 69, 103, 137, 171, 28, 222, 129, 240, 2, 0, 198, 0, 127, 1,
]);
const DEMO: &[u8] = b"vol.demo";
const DEMO2: &[u8] = b"vol.demo2";
const ONLY: &[u8] = b"vol.only1";
const TWO: &str = "vl/vl-entry-2-sites.reply.hex";
const THREE: &str = "vl/vl-entry-3-sites.reply.hex";
const RW: &str = "vl/vl-entry-rw-only.reply.hex";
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
        assert_eq!(
            Lookup::new(name, DEMO, Version::ReadWrite)
                .unwrap_err()
                .kind,
            ErrorKind::NameInvalid
        );
    }
}

#[test]
fn lookup_qualifies_only_whole_flag_combinations() {
    let mut diagnostics = LookupDiagnostics::default();
    for (name, frame, version, volume, flags) in [
        (DEMO, TWO, Version::ReadWrite, 0x2000_0000, &[0x14][..]),
        (DEMO, TWO, Version::ReadOnly, 0x2000_0001, &[0x12][..]),
        (
            DEMO2,
            THREE,
            Version::ReadOnly,
            0x2000_0004,
            &[0x12, 0x12][..],
        ),
        (ONLY, RW, Version::ReadWrite, 0x2000_0009, &[0x14][..]),
    ] {
        let wire = capture(frame);
        let entry = lookup(name, version)
            .decode(&wire, &mut diagnostics)
            .unwrap();
        assert_eq!(entry.volume, VolumeId(volume));
        assert!(entry.sites().map(|s| s.flags).eq(flags.iter().copied()));
    }
    let mut plus_unreleased = capture(TWO);
    put_word(&mut plus_unreleased, 252, 0x1000);
    put_word(&mut plus_unreleased, 236, 0x32);
    let entry = lookup(DEMO, Version::ReadWrite)
        .decode(&plus_unreleased, &mut diagnostics)
        .unwrap();
    assert!(entry.sites().map(|site| site.flags).eq([0x14]));
    assert_eq!(
        lookup(DEMO, Version::ReadOnly)
            .decode(&plus_unreleased, &mut diagnostics)
            .unwrap_err()
            .kind,
        ErrorKind::Offline
    );
    for changes in [
        &[(65, 4)][..],
        &[(235, 0x12), (236, 0x14)],
        &[(252, 0x7000)],
        &[(235, 0x16)],
    ] {
        let mut bytes = capture(THREE);
        for &(word, value) in changes {
            put_word(&mut bytes, word, value);
        }
        assert_eq!(
            lookup(DEMO2, Version::ReadWrite)
                .decode(&bytes, &mut diagnostics)
                .unwrap_err()
                .kind,
            ErrorKind::Offline
        );
    }
    assert_eq!(diagnostics.site_unknown_flags, 1);
    assert_eq!(
        lookup(ONLY, Version::ReadOnly)
            .decode(&capture(RW), &mut diagnostics)
            .unwrap_err()
            .kind,
        ErrorKind::Offline
    );
}

#[test]
fn lookup_checks_entry_extent_name_count_and_selected_id() {
    let mut diagnostics = LookupDiagnostics::default();
    let bytes = capture(TWO);
    let request = lookup(DEMO, Version::ReadWrite);
    for len in [0, 1047, 1049, 4096, 4097] {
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
        (248, 0, ErrorKind::Offline),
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
            .volume,
        VolumeId(0x2000_0000)
    );
    let entry = request.decode(&bytes, &mut diagnostics).unwrap();
    for word in [9, 64, 88, 208, 209, 234, 237, 247, 249, 250, 251, 253, 261] {
        let mut changed = bytes.clone();
        put_word(&mut changed, word, u32::MAX);
        let decoded = request.decode(&changed, &mut diagnostics).unwrap();
        assert_eq!(decoded.volume, entry.volume);
        assert!(decoded.sites().eq(entry.sites()));
    }
    let suffixed = Lookup::new(b"vol.demo.readonly", DEMO, Version::ReadOnly).unwrap();
    assert_eq!(
        suffixed.decode(&bytes, &mut diagnostics).unwrap().volume,
        VolumeId(0x2000_0001)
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
    assert_eq!(request.decode(&bytes).unwrap().usable(false), Some(address));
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
        (12, 2),
        (13, 2),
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
fn address_policy_refuses_special_ranges_and_allows_configured_loopback() {
    let request = GetAddrs::new(FIRST);
    for (address, public, test_venue) in [
        ([0, 255, 255, 255], false, false),
        ([127, 5, 0, 8], false, true),
        ([169, 254, 1, 1], false, false),
        ([224, 1, 0, 1], false, false),
        ([239, 255, 0, 1], false, false),
        ([240, 0, 0, 1], false, false),
        ([255, 255, 255, 255], false, false),
        ([169, 253, 0, 1], true, true),
        ([223, 255, 255, 255], true, true),
    ] {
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
    let entry = request.decode(&bytes, &mut diagnostics).unwrap();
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
    let entry = request.decode(&repeated, &mut diagnostics).unwrap();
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
