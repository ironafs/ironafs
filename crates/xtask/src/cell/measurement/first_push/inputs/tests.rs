// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::cell::measurement::sha256::Sha256;

pub(in crate::cell::measurement) const MANIFEST: &str =
    include_str!("../../../../../tests/fixtures/cell/first-push-manifest.json");
pub(in crate::cell::measurement) const PINS: &[u8] = include_bytes!("../../../../../cell/pins.txt");
pub(in crate::cell::measurement) const EXPECTED: &str =
    "e39faa0b9939d85a06966a6edab4e8c53554db362135b342a5dfe2c82c7200ea";

pub(in crate::cell::measurement) fn hash(bytes: &[u8]) -> Digest {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finish()
}

#[test]
fn manifest_accepts_the_pinned_fixture() {
    assert_eq!(
        load(
            MANIFEST.as_bytes(),
            Digest::parse_hex(EXPECTED).unwrap(),
            PINS,
            |bytes| Ok(hash(bytes))
        )
        .err(),
        None
    );
}

#[test]
fn manifest_refuses_wrong_bytes_before_decoding() {
    assert_eq!(
        load(
            b"{",
            Digest::parse_hex(EXPECTED).unwrap(),
            PINS,
            |bytes| Ok(hash(bytes))
        )
        .unwrap_err(),
        "manifest digest"
    );
}

#[test]
fn manifest_refuses_invalid_json_and_excess_depth() {
    for (bytes, error) in [
        (b"\xef\xbb\xbf{}".as_slice(), "manifest JSON"),
        (b"{\"\xff\":0}", "manifest UTF-8"),
        (br#"{"format":1,"\u0066ormat":1}"#, "manifest JSON"),
        (br#"{"a":[[[[[[[[]]]]]]]]}"#, "manifest depth"),
        (br#"{"a":"\uD800"}"#, "manifest JSON"),
        (b"{} {}", "manifest JSON"),
    ] {
        assert_eq!(
            load(bytes, hash(bytes), PINS, |bytes| Ok(hash(bytes))).unwrap_err(),
            error
        );
    }
    assert_eq!(
        load(
            &vec![b' '; (256 << 10) + 1],
            Digest([0; 32]),
            PINS,
            |_| panic!("hash called")
        )
        .unwrap_err(),
        "manifest length"
    );
}

#[test]
fn manifest_refuses_invalid_records_and_pin_joins() {
    refuse_altered(&[
        ("\"format\":1", "\"format\":2", "manifest format"),
        (
            "\"format\":1",
            "\"format\":1,\"extra\":true",
            "manifest fields",
        ),
        ("\"format\":1,", "", "manifest fields"),
        ("\"format\":1", "\"format\":1e0", "manifest format"),
        (
            "\"base_export_hardlinks\":\"global\"",
            "\"base_export_hardlinks\":\"scoped\"",
            "export hard links",
        ),
        (
            "\"repository_rule\":\"debian-docker-hub-v5\"",
            "\"repository_rule\":\"broader\"",
            "venue rule",
        ),
        (
            "\"driver_status\":{\"shape\":\"pairs\"",
            "\"driver_status\":{\"shape\":\"omitted\"",
            "store selector",
        ),
        (
            "\"platform\":\"linux/amd64\"",
            "\"platform\":\"linux/arm64\"",
            "image pin association",
        ),
        (
            "\"suite\":\"trixie\"",
            "\"suite\":\"other\"",
            "snapshot pin association",
        ),
        (
            "\"venue\":\"ubuntu-24.04\"",
            "\"venue\":\"ubuntu-24.04-arm\"",
            "venue platform",
        ),
        (
            "\"venue\":\"ubuntu-24.04\"",
            "\"venue\":\"ubuntu-25.04\"",
            "venue name",
        ),
    ]);
    assert_eq!(
        load(
            MANIFEST.as_bytes(),
            Digest::parse_hex(EXPECTED).unwrap(),
            b"altered pins",
            |bytes| Ok(hash(bytes))
        )
        .unwrap_err(),
        "pins digest"
    );
}

#[test]
fn manifest_refuses_invalid_base_comparison_shapes() {
    refuse_altered(&[
        (
            "\"kind\":\"absent\"}],\"keyrings\"",
            "\"kind\":\"symlink\",\"target\":\"bad\"}],\"keyrings\"",
            "APT input symlink",
        ),
        (
            "\"path\":\"var/lib/dpkg/triggers/Lock\",\"kind\":\"file\",\"bytes\":0",
            "\"path\":\"var/lib/dpkg/triggers/Lock\",\"kind\":\"file\",\"bytes\":0,\"sha256\":null",
            "manifest fields",
        ),
        (
            "\"name\":\"fixture-1\"",
            "\"name\":\"fixture-0\"",
            "duplicate package row",
        ),
        ("\"role\":\"sqv\"", "\"role\":\"sh\"", "duplicate tool role"),
        (
            "\"lookups\":[{\"path\":\"usr\",\"kind\":\"directory\"}]",
            "\"lookups\":[{\"path\":\"usr/bin/sh\",\"kind\":\"absent\"}]",
            "tool endpoint identity",
        ),
        (
            "\"lookups\":[{\"path\":\"usr\",\"kind\":\"directory\"}]",
            "\"lookups\":[{\"path\":\"usr/bin\",\"kind\":\"symlink\",\"target\":\"../../bad\"}]",
            "inventory target",
        ),
        (
            "\"mode\":\"base\",\"saved_descriptor_digest\":null",
            "\"mode\":\"save-only\",\"saved_descriptor_digest\":null",
            "venue mode",
        ),
        (
            "\"snapshot\":{",
            "\"snapshot\":{\"inrelease_bytes\":100,",
            "manifest fields",
        ),
        (
            "\"cmd\":[\"bash\"]",
            "\"cmd\":[\"\\u0000\"]",
            "config string",
        ),
    ]);
}

#[track_caller]
fn refuse_altered(cases: &[(&str, &str, &str)]) {
    for &(before, after, error) in cases {
        assert!(MANIFEST.contains(before), "{before}");
        let bytes = MANIFEST.replacen(before, after, 1);
        assert_eq!(
            load(bytes.as_bytes(), hash(bytes.as_bytes()), PINS, |bytes| Ok(
                hash(bytes)
            ))
            .unwrap_err(),
            error,
            "{after}"
        );
    }
}

#[test]
fn manifest_distinguishes_unavailable_hash_from_bad_digest() {
    let expected = Digest::parse_hex(EXPECTED).unwrap();
    assert_eq!(
        load(MANIFEST.as_bytes(), expected, PINS, |_| Err("missing")).unwrap_err(),
        "input hash unavailable"
    );
    assert_eq!(
        load(MANIFEST.as_bytes(), expected, PINS, |_| Err("malformed")).unwrap_err(),
        "malformed host hash"
    );
    assert_eq!(
        load(
            MANIFEST.as_bytes(),
            expected,
            &vec![b' '; (128 << 10) + 1],
            |bytes| Ok(hash(bytes))
        )
        .unwrap_err(),
        "pins length"
    );
}
