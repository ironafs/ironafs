// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::cell::measurement::{
    first_push::inputs::{
        self,
        tests::{EXPECTED, MANIFEST, PINS, hash},
    },
    readback::tests::tar,
    tests::trace_evidence,
};
use crate::cell::runtime::tests::{FakeRun, failed, ok};

const CONFIG: &str = r#"{"os":"linux","architecture":"amd64","config":{"Cmd":["bash"],"Env":["PATH=/usr/bin"],"WorkingDir":""}}"#;

struct Archive {
    config: String,
    config_blob: String,
    manifest: String,
    index: String,
    layout: String,
    docker: String,
    manifest_id: Digest,
    config_id: Digest,
}

impl Archive {
    fn new(config: &str) -> Self {
        let config_id = hash(config.as_bytes());
        let manifest = format!(
            r#"{{"schemaVersion":2,"config":{{"mediaType":"application/vnd.oci.image.config.v1+json","digest":"sha256:{config_id}","size":{}}},"layers":[]}}"#,
            config.len()
        );
        Self::with_manifest(config, &manifest)
    }

    fn with_manifest(config: &str, manifest: &str) -> Self {
        let config_id = hash(config.as_bytes());
        let manifest_id = hash(manifest.as_bytes());
        let index = format!(
            r#"{{"schemaVersion":2,"manifests":[{{"digest":"sha256:{manifest_id}","size":{}}}]}}"#,
            manifest.len()
        );
        Self {
            config: config.to_owned(),
            config_blob: config.to_owned(),
            manifest: manifest.to_owned(),
            index,
            layout: r#"{"imageLayoutVersion":"1.0.0"}"#.to_owned(),
            docker: format!(r#"[{{"Config":"blobs/sha256/{config_id}"}}]"#),
            manifest_id,
            config_id,
        }
    }

    fn bytes(&self, extra: &[(&str, u8, &str, &str)]) -> Vec<u8> {
        let mut entries = vec![
            ("oci-layout", b'0', self.layout.as_str(), ""),
            ("index.json", b'0', self.index.as_str(), ""),
            ("manifest.json", b'0', self.docker.as_str(), ""),
        ];
        let manifest = format!("blobs/sha256/{}", self.manifest_id);
        let config = format!("blobs/sha256/{}", self.config_id);
        entries.extend([
            (manifest.as_str(), b'0', self.manifest.as_str(), ""),
            (config.as_str(), b'0', self.config_blob.as_str(), ""),
        ]);
        entries.extend_from_slice(extra);
        tar(&entries)
    }
}

fn input() -> inputs::Inputs {
    inputs::load(
        MANIFEST.as_bytes(),
        Digest::parse_hex(EXPECTED).unwrap(),
        PINS,
        |bytes| Ok(hash(bytes)),
    )
    .unwrap()
}

fn check(name: &str, archive: &Archive, venue: &Venue, result: Ran) -> Result<Digest, Refusal> {
    let expected = input();
    let (_, expected_image) = expected.select("ubuntu-24.04", Arch::Amd64).unwrap();
    let image = Image {
        arch: Arch::Amd64,
        manifest: archive.manifest_id,
        config_digest: archive.config_id,
        config_bytes: archive.config.len() as u64,
        config: Config::observed(
            identity::unique_json(CONFIG)
                .unwrap()
                .get("config")
                .unwrap(),
        )
        .unwrap(),
    };
    assert_eq!(image.config, expected_image.config);
    let id = match venue.id_mode {
        IdMode::Config => image.config_digest,
        IdMode::Manifest => image.manifest,
    };
    let mut run = FakeRun::strict();
    run.script("save fixture", result);
    trace_evidence(name, Engine::Docker, run, |trace| {
        checked_save(
            trace,
            &format!("sha256:{id}"),
            "save fixture",
            venue,
            &image,
            &|bytes| Ok(hash(bytes)),
        )
    })
    .0
}

#[test]
fn checked_save_joins_both_modes_to_the_host_hashed_config() {
    let inputs = input();
    let (classic, _) = inputs.select("ubuntu-24.04", Arch::Amd64).unwrap();
    let (manifest, _) = inputs.select("ubuntu-26.04", Arch::Amd64).unwrap();
    let archive = Archive::new(CONFIG);
    for (name, venue) in [("classic", classic), ("manifest", manifest)] {
        assert_eq!(
            check(name, &archive, venue, ok(&archive.bytes(&[]))),
            Ok(archive.manifest_id)
        );
    }
}

#[test]
fn checked_save_refuses_invalid_layout_descriptor_and_docker_join() {
    let inputs = input();
    let (venue, _) = inputs.select("ubuntu-24.04", Arch::Amd64).unwrap();
    for (name, alter, reason) in [
        (
            "save-layout-dup",
            (
                "layout",
                r#"{"imageLayoutVersion":"1.0.0","\u0069mageLayoutVersion":"1.0.0"}"#,
            ),
            "save layout",
        ),
        (
            "save-index-dup",
            (
                "index",
                r#"{"schemaVersion":2,"manifests":[],"manifests":[]}"#,
            ),
            "save index",
        ),
        (
            "save-index-empty",
            ("index", r#"{"schemaVersion":2,"manifests":[]}"#),
            "save descriptor",
        ),
        (
            "save-index-two",
            ("index", r#"{"schemaVersion":2,"manifests":[{},{}]}"#),
            "save descriptor",
        ),
        (
            "save-docker-two",
            ("docker", "[{},{}]"),
            "Docker save manifest",
        ),
        (
            "save-docker-dup",
            ("docker", r#"[{"Config":"x","Config":"y"}]"#),
            "Docker save manifest",
        ),
        (
            "save-docker-pointer",
            ("docker", r#"[{"Config":"../config.json"}]"#),
            "Docker config pointer",
        ),
    ] {
        let mut archive = Archive::new(CONFIG);
        match alter.0 {
            "layout" => archive.layout = alter.1.to_owned(),
            "index" => archive.index = alter.1.to_owned(),
            _ => archive.docker = alter.1.to_owned(),
        }
        assert_eq!(
            check(name, &archive, venue, ok(&archive.bytes(&[]))),
            Err(Refusal::Reject(reason))
        );
    }
}

#[test]
fn checked_save_requires_descriptor_platform_rule_and_checked_blob_bytes() {
    let inputs = input();
    let (venue, _) = inputs.select("ubuntu-24.04", Arch::Amd64).unwrap();
    for (name, suffix, expected) in [
        (
            "save-platform-match",
            r#","platform":{"os":"linux","architecture":"amd64"}"#,
            None,
        ),
        (
            "save-platform-null",
            r#","platform":null"#,
            Some("saved descriptor platform"),
        ),
        (
            "save-platform-other",
            r#","platform":{"os":"linux","architecture":"arm64"}"#,
            Some("saved descriptor platform"),
        ),
    ] {
        let mut archive = Archive::new(CONFIG);
        archive.index = archive.index.replacen("}]}", &format!("{suffix}}}]}}"), 1);
        let wanted = expected.map_or(Ok(archive.manifest_id), |reason| {
            Err(Refusal::Reject(reason))
        });
        assert_eq!(
            check(name, &archive, venue, ok(&archive.bytes(&[]))),
            wanted
        );
    }
    let mut archive = Archive::new(CONFIG);
    archive.index = archive.index.replacen(
        &format!("\"size\":{}", archive.manifest.len()),
        "\"size\":1",
        1,
    );
    assert_eq!(
        check(
            "save-manifest-size",
            &archive,
            venue,
            ok(&archive.bytes(&[]))
        ),
        Err(Refusal::Reject("saved manifest digest"))
    );
    let mut archive = Archive::new(CONFIG);
    archive.manifest = archive.manifest.replacen("layers", "layerz", 1);
    assert_eq!(
        check(
            "save-manifest-bytes",
            &archive,
            venue,
            ok(&archive.bytes(&[]))
        ),
        Err(Refusal::Reject("saved manifest digest"))
    );
    let manifest = Archive::new(CONFIG).manifest;
    let bad = manifest.replacen(&format!("\"size\":{}", CONFIG.len()), "\"size\":1", 1);
    let archive = Archive::with_manifest(CONFIG, &bad);
    assert_eq!(
        check("save-config-size", &archive, venue, ok(&archive.bytes(&[]))),
        Err(Refusal::Reject("saved config reference"))
    );
    let bad = manifest.replacen("\"layers\":[]", "\"layers\":[],\"layers\":[]", 1);
    let archive = Archive::with_manifest(CONFIG, &bad);
    assert_eq!(
        check(
            "save-manifest-duplicate",
            &archive,
            venue,
            ok(&archive.bytes(&[]))
        ),
        Err(Refusal::Reject("saved manifest JSON"))
    );
}

#[test]
fn checked_save_rejects_unsafe_forms_and_incomplete_capture() {
    let inputs = input();
    let (venue, _) = inputs.select("ubuntu-24.04", Arch::Amd64).unwrap();
    let archive = Archive::new(CONFIG);
    for (name, entry) in [
        (
            "save-hard-link",
            ("out-of-scope", b'1', "", "other-unselected"),
        ),
        ("save-extension", ("extension", b'K', "out-of-scope\0", "")),
        ("save-repeated", ("index.json", b'0', "{}", "")),
    ] {
        assert_eq!(
            check(name, &archive, venue, ok(&archive.bytes(&[entry]))),
            Err(Refusal::Reject("save archive"))
        );
    }
    assert_eq!(
        check(
            "save-file-ancestor",
            &archive,
            venue,
            ok(&archive.bytes(&[("blobs", b'0', "not a directory", "")]))
        ),
        Err(Refusal::Reject("save blob ancestor"))
    );
    assert_eq!(
        check(
            "save-file-slash",
            &archive,
            venue,
            ok(&archive.bytes(&[("unselected/", b'0', "", "")]))
        ),
        Err(Refusal::Reject("save archive"))
    );
    let mut short = archive.bytes(&[]);
    short.truncate(short.len() - 513);
    assert_eq!(
        check("save-truncated", &archive, venue, ok(&short)),
        Err(Refusal::Missing("save archive"))
    );
    assert_eq!(
        check("save-process-exit", &archive, venue, failed(1, b"failed")),
        Err(Refusal::Missing("save archive"))
    );
    let mut dirty = ok(&archive.bytes(&[]));
    dirty.stderr = b"warning".to_vec();
    assert_eq!(
        check("save-process-stderr", &archive, venue, dirty),
        Err(Refusal::Missing("save archive"))
    );
}

#[test]
fn checked_save_refuses_bad_typed_config_even_when_its_bytes_match_the_pin() {
    let inputs = input();
    let (venue, _) = inputs.select("ubuntu-24.04", Arch::Amd64).unwrap();
    for (name, config, expected) in [
        (
            "save-config-dup",
            CONFIG.replacen(
                "\"Cmd\":[\"bash\"]",
                "\"Cmd\":[\"dash\"],\"Cmd\":[\"bash\"]",
                1,
            ),
            "saved config JSON",
        ),
        (
            "save-config-platform",
            CONFIG.replacen("amd64", "arm64", 1),
            "saved config platform",
        ),
        (
            "save-config-order",
            CONFIG.replacen("\"PATH=/usr/bin\"", "\"EXTRA=1\",\"PATH=/usr/bin\"", 1),
            "saved config projection",
        ),
        (
            "save-config-user",
            CONFIG.replacen("\"Cmd\"", "\"User\":0,\"Cmd\"", 1),
            "saved config projection",
        ),
        (
            "save-config-entrypoint",
            CONFIG.replacen("\"Cmd\"", "\"Entrypoint\":\"wrong\",\"Cmd\"", 1),
            "saved config projection",
        ),
        (
            "save-config-volumes",
            CONFIG.replacen("\"Cmd\"", "\"Volumes\":[],\"Cmd\"", 1),
            "saved config projection",
        ),
    ] {
        let archive = Archive::new(&config);
        assert_eq!(
            check(name, &archive, venue, ok(&archive.bytes(&[]))),
            Err(Refusal::Reject(expected))
        );
    }
}

#[test]
fn checked_save_accepts_exact_legacy_config_pointer_in_manifest_mode() {
    let inputs = input();
    let (venue, _) = inputs.select("ubuntu-26.04", Arch::Amd64).unwrap();
    let mut archive = Archive::new(CONFIG);
    let config_name = format!("{}.json", archive.config_id);
    archive.docker = format!(r#"[{{"Config":"{config_name}"}}]"#);
    let bytes = archive.bytes(&[(&config_name, b'0', CONFIG, "")]);
    assert_eq!(
        check("save-docker-legacy-pointer", &archive, venue, ok(&bytes)),
        Ok(archive.manifest_id)
    );
}

#[test]
fn checked_save_applies_required_platform_and_exact_mapping() {
    let mut archive = Archive::new(CONFIG);
    let required = MANIFEST.replacen("allow-omitted", "required", 1);
    let inputs = inputs::load(
        required.as_bytes(),
        hash(required.as_bytes()),
        PINS,
        |bytes| Ok(hash(bytes)),
    )
    .unwrap();
    let (venue, _) = inputs.select("ubuntu-24.04", Arch::Amd64).unwrap();
    assert_eq!(
        check(
            "save-required-platform",
            &archive,
            venue,
            ok(&archive.bytes(&[]))
        ),
        Err(Refusal::Reject("saved descriptor platform"))
    );
    let mapped = MANIFEST.replacen(
        r#""mode":"save-only","saved_descriptor_digest":null"#,
        &format!(
            r#""mode":"base","saved_descriptor_digest":"{}""#,
            archive.manifest_id
        ),
        1,
    );
    let inputs = inputs::load(mapped.as_bytes(), hash(mapped.as_bytes()), PINS, |bytes| {
        Ok(hash(bytes))
    })
    .unwrap();
    let (venue, _) = inputs.select("ubuntu-24.04", Arch::Amd64).unwrap();
    assert_eq!(
        check(
            "save-mapped-platform",
            &archive,
            venue,
            ok(&archive.bytes(&[]))
        ),
        Ok(archive.manifest_id)
    );
    archive = Archive::with_manifest(
        CONFIG,
        &archive
            .manifest
            .replacen("\"layers\"", "\"annotations\":{},\"layers\"", 1),
    );
    assert_eq!(
        check(
            "save-wrong-mapping",
            &archive,
            venue,
            ok(&archive.bytes(&[]))
        ),
        Err(Refusal::Reject("saved descriptor mapping"))
    );
}
