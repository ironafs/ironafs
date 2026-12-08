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
            r#"{{"schemaVersion":2,"manifests":[{{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"sha256:{manifest_id}","size":{}}}]}}"#,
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
    let image = expected_image(archive);
    check_against(name, venue, &image, result)
}

fn expected_image(archive: &Archive) -> Image {
    Image {
        arch: Arch::Amd64,
        manifest: archive.manifest_id,
        config_digest: archive.config_id,
        config_bytes: archive.config.len() as u64,
        config: projection(CONFIG),
        base: inputs::tests::base_fixture(),
    }
}

fn projection(raw: &str) -> Config {
    Config::observed(identity::unique_json(raw).unwrap().get("config").unwrap()).unwrap()
}

fn check_against(name: &str, venue: &Venue, image: &Image, result: Ran) -> Result<Digest, Refusal> {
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
            image,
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
        Err(Refusal::Reject("save archive"))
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

#[test]
fn checked_save_binds_manifest_id_and_independent_config_identity() {
    let inputs = input();
    let (venue, _) = inputs.select("ubuntu-26.04", Arch::Amd64).unwrap();
    let archive = Archive::new(CONFIG);
    let mut image = expected_image(&archive);
    image.manifest = hash(b"different distribution manifest");
    assert_eq!(
        check_against("different-manifest", venue, &image, ok(&archive.bytes(&[]))),
        Err(Refusal::Reject("saved descriptor mapping"))
    );

    let wrong_digest = hash(b"different publisher config");
    let foreign = Archive::with_manifest(
        CONFIG,
        &archive
            .manifest
            .replace(&archive.config_id.to_string(), &wrong_digest.to_string()),
    );
    let image = expected_image(&foreign);
    assert_eq!(
        check_against("different-config", venue, &image, ok(&foreign.bytes(&[]))),
        Err(Refusal::Reject("saved config reference"))
    );
    let mut image = expected_image(&archive);
    image.config_bytes += 1;
    assert_eq!(
        check_against(
            "different-config-length",
            venue,
            &image,
            ok(&archive.bytes(&[]))
        ),
        Err(Refusal::Reject("saved config reference"))
    );
}

#[test]
fn checked_save_refuses_changed_config_bytes_independently_of_its_descriptor() {
    let inputs = input();
    let (venue, _) = inputs.select("ubuntu-26.04", Arch::Amd64).unwrap();
    let mut archive = Archive::new(CONFIG);
    archive.config_blob = CONFIG.replacen(
        r#""os":"linux","architecture":"amd64""#,
        r#""architecture":"amd64","os":"linux""#,
        1,
    );
    assert_ne!(archive.config_blob, CONFIG);
    assert_eq!(projection(&archive.config_blob), projection(CONFIG));
    assert_eq!(
        check(
            "config-blob-digest",
            &archive,
            venue,
            ok(&archive.bytes(&[]))
        ),
        Err(Refusal::Reject("saved config digest"))
    );

    // The manifest and publisher expectation agree on the wrong length,
    // but the blob still has the correct digest.
    let manifest = archive.manifest.replacen(
        &format!("\"size\":{}", CONFIG.len()),
        &format!("\"size\":{}", CONFIG.len() + 1),
        1,
    );
    let archive = Archive::with_manifest(CONFIG, &manifest);
    let mut image = expected_image(&archive);
    image.config_bytes += 1;
    assert_eq!(
        check_against("config-blob-size", venue, &image, ok(&archive.bytes(&[]))),
        Err(Refusal::Reject("saved config digest"))
    );
}

#[test]
fn checked_save_binds_docker_pointer_spelling_and_its_actual_member() {
    let inputs = input();
    let (venue, _) = inputs.select("ubuntu-26.04", Arch::Amd64).unwrap();
    let mut archive = Archive::new(CONFIG);
    let wrong = format!("blobs/sha256/{}", hash(b"wrong pointer"));
    let legacy = format!("{}.json", archive.config_id);
    for (name, pointer, extra) in [
        (
            "pointer-other",
            wrong.as_str(),
            vec![(wrong.as_str(), b'0', CONFIG, "")],
        ),
        ("pointer-legacy-missing", legacy.as_str(), vec![]),
        (
            "pointer-legacy-tampered",
            legacy.as_str(),
            vec![(legacy.as_str(), b'0', "tampered", "")],
        ),
    ] {
        archive.docker = format!(r#"[{{"Config":"{pointer}"}}]"#);
        assert_eq!(
            check(name, &archive, venue, ok(&archive.bytes(&extra))),
            Err(Refusal::Reject("Docker config pointer")),
            "{name}"
        );
    }
}

#[test]
fn checked_save_checks_typed_config_values_and_order() {
    let inputs = input();
    let (venue, _) = inputs.select("ubuntu-26.04", Arch::Amd64).unwrap();
    for (name, old, new, reason) in [
        ("config-os", "linux", "windows", "saved config platform"),
        ("config-cmd", "bash", "dash", "saved config projection"),
        (
            "config-workdir",
            r#""WorkingDir":"""#,
            r#""WorkingDir":"/srv""#,
            "saved config projection",
        ),
        (
            "config-root-name",
            r#""Cmd":"#,
            r#""User":"root","Cmd":"#,
            "saved config projection",
        ),
        (
            "config-other-user",
            r#""Cmd":"#,
            r#""User":"1000","Cmd":"#,
            "saved config projection",
        ),
        (
            "config-volume-value",
            r#""Cmd":"#,
            r#""Volumes":{"/v":{}},"Cmd":"#,
            "saved config projection",
        ),
        (
            "config-entrypoint-value",
            r#""Cmd":"#,
            r#""Entrypoint":["/bin/sh"],"Cmd":"#,
            "saved config projection",
        ),
    ] {
        let archive = Archive::new(&CONFIG.replacen(old, new, 1));
        assert_eq!(
            check(name, &archive, venue, ok(&archive.bytes(&[]))),
            Err(Refusal::Reject(reason)),
            "{name}"
        );
    }
    let expected_raw = CONFIG.replacen(r#""PATH=/usr/bin""#, r#""PATH=/usr/bin","EXTRA=1""#, 1);
    let reversed = expected_raw.replacen(
        r#""PATH=/usr/bin","EXTRA=1""#,
        r#""EXTRA=1","PATH=/usr/bin""#,
        1,
    );
    let archive = Archive::new(&reversed);
    let mut image = expected_image(&archive);
    image.config = projection(&expected_raw);
    assert_eq!(
        check_against("config-env-order", venue, &image, ok(&archive.bytes(&[]))),
        Err(Refusal::Reject("saved config projection"))
    );
}

#[test]
fn checked_save_requires_oci_layout_version_and_manifest_descriptor_type() {
    let inputs = input();
    let (venue, _) = inputs.select("ubuntu-26.04", Arch::Amd64).unwrap();
    let mut archive = Archive::new(CONFIG);
    archive.layout = archive.layout.replace("1.0.0", "2.0.0");
    assert_eq!(
        check("layout-version", &archive, venue, ok(&archive.bytes(&[]))),
        Err(Refusal::Reject("save layout"))
    );
    let mut archive = Archive::new(CONFIG);
    archive.index = archive.index.replace(
        r#""mediaType":"application/vnd.oci.image.manifest.v1+json","#,
        "",
    );
    assert_eq!(
        check("descriptor-media", &archive, venue, ok(&archive.bytes(&[]))),
        Err(Refusal::Reject("save descriptor"))
    );
}

fn rechecksum(header: &mut [u8]) {
    header[148..156].fill(b' ');
    let sum: u32 = header.iter().copied().map(u32::from).sum();
    header[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
}

#[test]
fn checked_save_rejects_non_posix_headers() {
    let inputs = input();
    let (venue, _) = inputs.select("ubuntu-26.04", Arch::Amd64).unwrap();
    let archive = Archive::new(CONFIG);
    for (name, magic) in [
        ("v7-magic", b"\0\0\0\0\0\0\0\0"),
        ("gnu-magic", b"ustar  \0"),
        ("wrong-ustar-version", b"ustar\x0001"),
    ] {
        let mut bytes = archive.bytes(&[]);
        bytes[257..265].copy_from_slice(magic);
        rechecksum(&mut bytes[..512]);
        assert_eq!(
            check(name, &archive, venue, ok(&bytes)),
            Err(Refusal::Reject("save archive")),
            "{name}"
        );
    }
}

#[test]
fn checked_save_rejects_non_file_or_directory_members_anywhere() {
    let inputs = input();
    let (venue, _) = inputs.select("ubuntu-26.04", Arch::Amd64).unwrap();
    let archive = Archive::new(CONFIG);
    for (name, member, kind, payload) in [
        ("symlink", "unselected", b'2', ""),
        ("char-device", "unselected", b'3', ""),
        ("block-device", "unselected", b'4', ""),
        ("fifo", "unselected", b'6', ""),
        ("root-file", ".", b'0', ""),
        ("dot-root-file", "./.", b'0', ""),
        ("blob-symlink", "blobs", b'2', ""),
    ] {
        let extra = [(member, kind, payload, "other")];
        assert_eq!(
            check(name, &archive, venue, ok(&archive.bytes(&extra))),
            Err(Refusal::Reject("save archive")),
            "{name}"
        );
    }
}

#[test]
fn checked_save_rejects_extensions_even_when_the_next_member_is_valid() {
    let inputs = input();
    let (venue, _) = inputs.select("ubuntu-26.04", Arch::Amd64).unwrap();
    let archive = Archive::new(CONFIG);
    for (name, kind, payload) in [
        ("gnu-long-path", b'L', "unselected\0"),
        ("pax-header", b'x', "19 path=unselected\n"),
        ("gnu-long-link", b'K', "unselected\0"),
    ] {
        let extension = tar(&[("extension", kind, payload, "")]);
        let mut bytes = archive.bytes(&[("unselected", b'0', "", "")]);
        let last_header = bytes.len() - 3 * 512;
        bytes.splice(last_header..last_header, extension[..1024].iter().copied());
        assert_eq!(
            check(name, &archive, venue, ok(&bytes)),
            Err(Refusal::Reject("save archive")),
            "{name}"
        );
    }
}

#[test]
fn checked_save_refuses_nonempty_blob_directory_before_reading_its_body() {
    let inputs = input();
    let (venue, _) = inputs.select("ubuntu-26.04", Arch::Amd64).unwrap();
    let archive = Archive::new(CONFIG);
    let mut header = tar(&[("blobs", b'5', "", "")]);
    header[124..136].copy_from_slice(format!("{:011o}\0", FILE_LIMIT + 1).as_bytes());
    rechecksum(&mut header[..512]);
    // Capture only the header. The invalid size must be rejected before EOF.
    header.truncate(512);
    assert_eq!(
        check("oversize-blob-ancestor", &archive, venue, ok(&header)),
        Err(Refusal::Reject("save archive"))
    );
}
