// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::cell::measurement::sha256::Sha256;

pub(in crate::cell::measurement) const MANIFEST: &str =
    include_str!("../../../../../tests/fixtures/cell/first-push-manifest.json");
pub(in crate::cell::measurement) const PINS: &[u8] = include_bytes!("../../../../../cell/pins.txt");
pub(in crate::cell::measurement) const EXPECTED: &str =
    "e39faa0b9939d85a06966a6edab4e8c53554db362135b342a5dfe2c82c7200ea";
pub(in crate::cell::measurement) const PUBLISHED_MANIFEST: &str =
    include_str!("../../../../../cell/measurement-first-push/manifest.json");

pub(in crate::cell::measurement) fn global_manifest() -> String {
    PUBLISHED_MANIFEST.replacen(
        r#""base_export_hardlinks": "measured-perl-pair""#,
        r#""base_export_hardlinks": "global""#,
        1,
    )
}

pub(in crate::cell::measurement) fn missing_apt_inputs() -> String {
    let partial = MANIFEST.replacen(
        r#""apt_inputs":[{"path":"etc/apt/apt.conf","kind":"absent"}]"#,
        r#""apt_inputs":"MISSING""#,
        1,
    );
    assert_ne!(partial, MANIFEST);
    partial
}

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
fn alternate_manifest_requires_the_exact_measured_packet() {
    let global = global_manifest();
    let global_digest = hash(global.as_bytes());
    let digest = hash(PUBLISHED_MANIFEST.as_bytes());
    assert_eq!(
        digest.to_string(),
        "482bcc58dc8033dfa99f49981d5830f2f48d17d6b7db8b86b2c90f73e13592af"
    );
    assert_eq!(
        global_digest.to_string(),
        "98b410a4dbfdcbed9078244f40705d5a6d7bd6687a7cd40448d5e5ebad84385c"
    );
    let load_packet = |bytes, pin| load(bytes, pin, PINS, |b| Ok(hash(b)));
    let changed = format!("{PUBLISHED_MANIFEST}\n");
    assert_eq!(
        load_packet(changed.as_bytes(), digest).unwrap_err(),
        "manifest digest"
    );
    assert_eq!(
        load_packet(changed.as_bytes(), hash(changed.as_bytes())).unwrap_err(),
        "export hard links"
    );
    let strict = load_packet(global.as_bytes(), global_digest).unwrap();
    let packet = load_packet(PUBLISHED_MANIFEST.as_bytes(), digest).unwrap();
    for (name, arch) in VENUES {
        let (venue, _) = packet.select(name, arch).unwrap();
        assert_eq!(venue.save_only, name.starts_with("ubuntu-24.04"));
        assert_eq!(
            packet.export_hardlinks(venue),
            if venue.save_only {
                Hardlinks::Global
            } else {
                Hardlinks::MeasuredPerlPair
            }
        );
        assert_eq!(
            strict.export_hardlinks(strict.select(name, arch).unwrap().0),
            Hardlinks::Global
        );
    }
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
fn manifest_refuses_non_ascii_base_inventory_paths() {
    refuse_altered(&[
        (
            "usr/share/keyrings/fixture-0.pgp",
            "usr/share/keyrings/clé.pgp",
            "manifest path",
        ),
        ("usr/bin/sh", "usr/bin/šh", "manifest path"),
    ]);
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

#[test]
fn manifest_select_refuses_unknown_venue_and_wrong_native_platform() {
    let inputs = load(MANIFEST.as_bytes(), hash(MANIFEST.as_bytes()), PINS, |b| {
        Ok(hash(b))
    })
    .unwrap();
    assert_eq!(
        inputs.select("unknown", Arch::Amd64).unwrap_err(),
        "venue name"
    );
    assert_eq!(
        inputs.select("ubuntu-24.04", Arch::Arm64).unwrap_err(),
        "venue platform"
    );
}

#[test]
fn manifest_closure_binds_ready_and_pending_records() {
    let digest = hash(b"synthetic closure");
    for status in ["pending", "ready"] {
        let ready = format!(r#"{{"status":"{status}","sha256":"{digest}"}}"#);
        assert!(check_closure(&identity::unique_json(&ready).unwrap()).is_ok());
    }
    assert!(
        check_closure(&identity::unique_json(r#"{"status":"pending","sha256":null}"#).unwrap())
            .is_ok()
    );
    for (record, error) in [
        (r#"{"status":"ready","sha256":null}"#, "closure record"),
        (r#"{"status":"reviewed","sha256":null}"#, "closure record"),
        (
            r#"{"status":"pending","sha256":"wrong"}"#,
            "manifest digest format",
        ),
        (r#"{"status":"pending"}"#, "manifest fields"),
        (
            r#"{"status":"pending","sha256":null,"extra":true}"#,
            "manifest fields",
        ),
    ] {
        assert_eq!(
            check_closure(&identity::unique_json(record).unwrap()).unwrap_err(),
            error
        );
    }
}

fn fixture_array(key: &str) -> Vec<Value> {
    let Value::Object(entries) = identity::unique_json(MANIFEST).unwrap() else {
        panic!("fixture object");
    };
    let (_, Value::Array(items)) = entries.into_iter().find(|(name, _)| name == key).unwrap()
    else {
        panic!("fixture array");
    };
    items
}

#[test]
fn manifest_refuses_wrong_counts_and_duplicate_record_keys() {
    let pins = definition::parse(std::str::from_utf8(PINS).unwrap()).unwrap();
    let manifest_images = images(&Value::Array(fixture_array("images")), &pins.image).unwrap();
    let mut image_rows = fixture_array("images");
    let mut venue_rows = fixture_array("venues");
    image_rows.pop();
    venue_rows.pop();
    assert_eq!(
        images(&Value::Array(image_rows), &pins.image).unwrap_err(),
        "image count"
    );
    assert_eq!(
        venues(&Value::Array(venue_rows), &manifest_images).unwrap_err(),
        "venue count"
    );
    let image = || fixture_array("images").remove(0);
    let mut extra_images = fixture_array("images");
    extra_images.push(image());
    let mut extra_venues = fixture_array("venues");
    extra_venues.push(fixture_array("venues").remove(0));
    assert_eq!(
        images(&Value::Array(extra_images), &pins.image).unwrap_err(),
        "image count"
    );
    assert_eq!(
        venues(&Value::Array(extra_venues), &manifest_images).unwrap_err(),
        "venue count"
    );
    let mut venue_rows = fixture_array("venues");
    *venue_rows.last_mut().unwrap() = fixture_array("venues").remove(0);
    assert_eq!(
        images(&Value::Array(vec![image(), image()]), &pins.image).unwrap_err(),
        "duplicate image platform"
    );
    assert_eq!(
        venues(&Value::Array(venue_rows), &manifest_images).unwrap_err(),
        "duplicate venue"
    );
}

#[test]
fn manifest_refuses_bad_identity_values() {
    let wrong = hash(b"wrong digest");
    for (field, error) in [
        ("image_index_digest", "image index association"),
        ("platform_manifest_digest", "venue pin association"),
    ] {
        let needle = format!("\"{field}\":\"");
        let (_, suffix) = MANIFEST.split_once(&needle).unwrap();
        let (old, _) = suffix.split_once('"').unwrap();
        refuse_altered(&[(
            &format!("{needle}{old}\""),
            &format!("{needle}{wrong}\""),
            error,
        )]);
    }
    refuse_altered(&[
        (
            r#""config_bytes":103"#,
            r#""config_bytes":0"#,
            "config length",
        ),
        (
            r#""config_bytes":103"#,
            r#""config_bytes":16777217"#,
            "config length",
        ),
        (
            r#""platform":"linux/amd64""#,
            r#""platform":"linux/i386""#,
            "platform",
        ),
        (
            &hash(PINS).to_string(),
            &hash(PINS).to_string().to_uppercase(),
            "manifest digest format",
        ),
    ]);
}

#[test]
fn manifest_refuses_malformed_pins_after_exact_hash() {
    for (pins, expected) in [
        (b"\xff".as_slice(), "pins UTF-8"),
        (b"unexpected pin line\n", "pin definition"),
    ] {
        let fixture = MANIFEST.replace(&hash(PINS).to_string(), &hash(pins).to_string());
        assert_eq!(
            load(fixture.as_bytes(), hash(fixture.as_bytes()), pins, |b| Ok(
                hash(b)
            ))
            .unwrap_err(),
            expected
        );
    }
}

#[test]
fn manifest_refuses_bad_venue_selectors_and_report_mode() {
    refuse_altered(&[
        (r#""kind":"docker""#, r#""kind":"podman""#, "venue rule"),
        (
            "oci-single-with-docker-manifest-ustar",
            "different-save",
            "venue rule",
        ),
        ("allow-omitted", "any-platform", "descriptor platform rule"),
        (r#""mode":"base""#, r#""mode":"report""#, "venue mode"),
        (r#""shape":"pairs""#, r#""shape":"null""#, "store selector"),
        (
            r#""key":"driver-type""#,
            r#""key":"other""#,
            "store selector",
        ),
        (r#""value":null"#, r#""value":4"#, "store selector"),
        (r#""value":null"#, r#""value":"""#, "store selector"),
        (
            r#""client_version":"28.0.4""#,
            r#""client_version":"?""#,
            "store selector",
        ),
        (
            r#""server_version":"28.0.4""#,
            r#""server_version":"?""#,
            "store selector",
        ),
        (
            r#""driver":"overlay2""#,
            r#""driver":"overlay+2""#,
            "store selector",
        ),
    ]);
}

#[test]
fn manifest_refuses_conflicting_ancestors_and_nonempty_digest_for_empty_pending_file() {
    let lookups = r#""lookups":[{"path":"usr","kind":"directory"}]"#;
    refuse_altered(&[
        (
            lookups,
            r#""lookups":[{"path":"etc/apt","kind":"symlink","target":"other"}]"#,
            "APT input ancestor",
        ),
        (
            lookups,
            r#""lookups":[{"path":"usr","kind":"absent"},{"path":"usr/bin","kind":"directory"}]"#,
            "lookup ancestor",
        ),
        (
            lookups,
            r#""lookups":[{"path":"etc/apt/apt.conf","kind":"directory"}]"#,
            "APT input identity",
        ),
        (
            lookups,
            r#""lookups":[{"path":"etc/apt/apt.conf/child","kind":"absent"}]"#,
            "APT input ancestor",
        ),
        (
            &hash(b"").to_string(),
            &hash(b"different").to_string(),
            "pending digest",
        ),
    ]);
}

pub(in crate::cell::measurement) fn base_fixture() -> base::Base {
    let inputs = load(
        MANIFEST.as_bytes(),
        Digest::parse_hex(EXPECTED).unwrap(),
        PINS,
        |bytes| Ok(hash(bytes)),
    )
    .unwrap();
    inputs
        .images
        .into_values()
        .find(|image| image.arch == Arch::Amd64)
        .unwrap()
        .base
}

fn set_member(object: &mut Value, key: &str, value: Value) {
    let Value::Object(members) = object else {
        panic!("fixture object");
    };
    let (_, entry) = members.iter_mut().find(|(name, _)| name == key).unwrap();
    *entry = value;
}

#[test]
fn pending_venue_requires_every_selector_field_to_be_missing() {
    let original = fixture_array("venues").remove(0);
    let pending = || Value::String("MISSING".to_owned());
    let fields = [
        "client_version",
        "server_version",
        "driver",
        "driver_status",
        "id_mode",
        "descriptor_platform",
        "saved_descriptor_digest",
    ];
    for retained in fields {
        let mut mixed = fixture_array("venues").remove(0);
        set_member(&mut mixed, "mode", pending());
        for key in fields {
            if key != retained {
                set_member(&mut mixed, key, pending());
            }
        }
        assert_eq!(venue(&mixed), Err("pending venue selector"), "{retained}");
    }

    let mut inactive = original;
    for key in fields.into_iter().chain(["mode"]) {
        set_member(&mut inactive, key, pending());
    }
    assert_eq!(venue(&inactive), Ok(None));
}

#[test]
fn active_venue_refuses_missing_selector_fields_and_invalid_mode_mapping_pairs() {
    for (field, error) in [
        ("client_version", "store selector"),
        ("server_version", "store selector"),
        ("driver", "store selector"),
        ("driver_status", "manifest fields"),
        ("id_mode", "venue mode"),
        ("descriptor_platform", "descriptor platform rule"),
    ] {
        let mut entry = fixture_array("venues").remove(0);
        set_member(&mut entry, field, Value::String("MISSING".to_owned()));
        assert_eq!(venue(&entry), Err(error), "{field}");
    }
    let mut entry = fixture_array("venues").remove(0);
    let status =
        identity::unique_json(r#"{"shape":"pairs","key":"driver-type","value":"MISSING"}"#)
            .unwrap();
    set_member(&mut entry, "driver_status", status);
    assert_eq!(venue(&entry), Err("store selector"));

    for (id, mode, saved, error) in [
        ("config", "MISSING", "null", "pending venue selector"),
        ("config", "base", r#""MISSING""#, "manifest digest format"),
        (
            "manifest",
            "MISSING",
            r#""MISSING""#,
            "pending venue selector",
        ),
        ("config", "base", "null", "venue mode"),
        ("manifest", "save-only", "null", "venue mode"),
    ] {
        let mut entry = fixture_array("venues").remove(0);
        set_member(&mut entry, "id_mode", Value::String(id.to_owned()));
        set_member(&mut entry, "mode", Value::String(mode.to_owned()));
        set_member(
            &mut entry,
            "saved_descriptor_digest",
            identity::unique_json(saved).unwrap(),
        );
        assert_eq!(venue(&entry), Err(error), "{id}/{mode}/{saved}");
    }
}

#[test]
fn partial_lookups_accept_only_a_single_terminal_missing_marker_after_records() {
    let lookup = r#"{"path":"usr","kind":"directory"}"#;
    let pending = r#""MISSING""#;
    for (label, data) in [
        ("bare", format!("[{pending}]")),
        ("nonterminal", format!("[{pending},{lookup}]")),
        ("duplicate", format!("[{lookup},{pending},{pending}]")),
    ] {
        let mut image = fixture_array("images").remove(0);
        set_member(&mut image, "lookups", identity::unique_json(&data).unwrap());
        assert_eq!(
            base::parse(&image, Arch::Amd64).unwrap_err(),
            "malformed",
            "{label}"
        );
    }
    let mut image = fixture_array("images").remove(0);
    set_member(
        &mut image,
        "lookups",
        identity::unique_json(&format!("[{lookup},{pending}]")).unwrap(),
    );
    assert!(base::parse(&image, Arch::Amd64).unwrap().incomplete);
}
