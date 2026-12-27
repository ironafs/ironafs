// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Seed replay and round trips with the same reference checks as the fuzz targets.

use std::fs::read;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use ironafs_proto::vl::Version::{ReadOnly, ReadWrite};
use ironafs_proto::{ErrorKind, ObjectKind, ServerUuid};

use super::support::capture;

pub(super) mod fs;
pub(super) mod vl;
pub(super) mod wire;

use fs::FetchCase;
use wire::put_word;

pub(super) const SEED_SERVER: ServerUuid = ServerUuid([
    1, 35, 69, 103, 137, 171, 28, 222, 129, 240, 2, 0, 198, 0, 127, 1,
]);

pub(super) fn fuzz_seed_dir(target: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fuzz/seeds")
        .join(target)
}

#[track_caller]
fn seed(service: &str, name: &str, cap_length: Option<usize>) -> Vec<u8> {
    let path = fuzz_seed_dir(&format!("ironafs-proto_{service}_decode")).join(name);
    let bytes = read(path).unwrap();
    if let Some(length) = cap_length {
        assert_eq!(bytes.len(), length, "{name}");
    } else {
        assert_eq!(
            bytes,
            capture(&format!("{service}/{name}.reply.hex")),
            "{name}"
        );
    }
    bytes
}

#[test]
fn vl_seed_replay_checks_named_acceptances_and_refusals() {
    use ErrorKind::{Offline, ReplyInvalid};

    for (seed_name, name, cap_length, rw, ro, address) in [
        (
            "vl-entry-2-sites",
            &b"vol.demo"[..],
            None,
            Ok(()),
            Ok(()),
            Err(ReplyInvalid),
        ),
        (
            "vl-entry-3-sites",
            b"vol.demo2",
            None,
            Ok(()),
            Ok(()),
            Err(ReplyInvalid),
        ),
        (
            "vl-entry-rw-only",
            b"vol.only1",
            None,
            Ok(()),
            Err(Offline),
            Err(ReplyInvalid),
        ),
        (
            "vl-get-addrs",
            b"vol.demo",
            None,
            Err(ReplyInvalid),
            Err(ReplyInvalid),
            Ok(()),
        ),
        (
            "reply-at-cap",
            b"vol.demo",
            Some(4096),
            Err(ReplyInvalid),
            Err(ReplyInvalid),
            Err(ReplyInvalid),
        ),
        (
            "reply-over-cap",
            b"vol.demo",
            Some(4097),
            Err(ReplyInvalid),
            Err(ReplyInvalid),
            Err(ReplyInvalid),
        ),
    ] {
        let bytes = seed("vl", seed_name, cap_length);
        assert_eq!(
            vl::check_entry(&bytes, name, ReadWrite),
            rw,
            "{seed_name} RW"
        );
        assert_eq!(
            vl::check_entry(&bytes, name, ReadOnly),
            ro,
            "{seed_name} RO"
        );
        assert_eq!(
            vl::check_address(&bytes, SEED_SERVER),
            address,
            "{seed_name} addresses"
        );
        vl::check(&bytes);
    }
}

#[test]
fn fs_seed_replay_checks_named_acceptances_and_refusals() {
    use ErrorKind::{FetchLengthMismatch, ReplyInvalid};
    use ObjectKind::{File, Link};

    for (name, cap_length, kind, length, status, fetch) in [
        (
            "fs-fetch-data64-count-10",
            None,
            Link,
            10,
            Err(ReplyInvalid),
            Ok(()),
        ),
        (
            "fs-fetch-data64-count-11",
            None,
            Link,
            11,
            Err(ReplyInvalid),
            Ok(()),
        ),
        (
            "fs-fetch-data64-count-40",
            None,
            File,
            40,
            Err(ReplyInvalid),
            Ok(()),
        ),
        (
            "fs-fetch-status-directory",
            None,
            File,
            40,
            Ok(()),
            Err(ReplyInvalid),
        ),
        (
            "reply-at-cap",
            Some(1_050_624),
            File,
            40,
            Err(ReplyInvalid),
            Err(ReplyInvalid),
        ),
        (
            "reply-over-cap",
            Some(1_050_625),
            File,
            40,
            Err(ReplyInvalid),
            Err(ReplyInvalid),
        ),
    ] {
        let bytes = seed("fs", name, cap_length);
        assert_eq!(fs::check_status(&bytes), status, "{name} status");
        assert_eq!(
            fs::check_fetch(
                &bytes,
                FetchCase {
                    kind,
                    length,
                    offset: 0
                }
            ),
            fetch,
            "{name} fetch"
        );
        if cap_length.is_some() {
            assert_eq!(
                fs::check_fetch(
                    &bytes,
                    FetchCase {
                        kind,
                        length: 39,
                        offset: 0
                    }
                ),
                Err(FetchLengthMismatch),
                "{name} count takes precedence"
            );
        }
        fs::check(&bytes);
    }
}

#[test]
fn vl_request_and_reply_round_trips_cover_name_lengths_and_every_uuid_octet() {
    let original = seed("vl", "vl-entry-3-sites", None);
    for len in 1..=64 {
        let name: Vec<_> = (0..len).map(|i| b'a' + i % 26).collect();
        let mut wire = original.clone();
        for (at, byte) in name.iter().copied().chain([0]).enumerate() {
            put_word(&mut wire, at, u32::from(byte));
        }
        for version in [ReadWrite, ReadOnly] {
            assert_eq!(vl::check_entry(&wire, &name, version), Ok(()));
        }
    }
    for value in 0_u8..=255 {
        let mut id = SEED_SERVER;
        for (index, byte) in (0_u8..).zip(&mut id.0) {
            *byte = value.wrapping_add(index);
        }
        let address = Ipv4Addr::new(value, 254, value, 255 - value);
        assert_eq!(
            vl::check_address(&vl::address_frame(id, address), id),
            Ok(())
        );
    }
}

#[test]
fn fs_request_and_reply_round_trips_cover_counts_modes_and_raw_masks() {
    for (kind_word, kind, counts) in [
        (1, ObjectKind::File, &[0, 1, 2, 3, 4, 40][..]),
        (2, ObjectKind::Directory, &[2048, 51_200]),
        (3, ObjectKind::Link, &[1, 2, 3, 4096]),
    ] {
        for &count in counts {
            let mut status = capture("fs/fs-fetch-status-directory.reply.hex");
            for (at, value) in [
                (1, kind_word),
                (3, count),
                (6, 0x8000_0000),
                (13, 981_173_106),
            ] {
                put_word(&mut status, at, value);
            }
            for (a, b, mode, version) in [
                (0, 0, 0, 0),
                (9, 9, 0o4755, 23),
                (9, 0x8000_0009, 0o7777, 0),
                (u32::MAX, u32::MAX, u32::MAX, 23),
            ] {
                put_word(&mut status, 4, version);
                put_word(&mut status, 7, a);
                put_word(&mut status, 8, b);
                put_word(&mut status, 9, mode);
                assert_eq!(fs::check_status(&status), Ok(()));
                let data = vec![0x61; usize::try_from(count).unwrap()];
                let frame = fs::encode_fetch(&data, &status);
                assert_eq!(
                    fs::check_fetch(
                        &frame,
                        FetchCase {
                            kind,
                            length: count,
                            offset: 0
                        }
                    ),
                    Ok(())
                );
                fs::check(&frame);
            }
        }
    }
}
