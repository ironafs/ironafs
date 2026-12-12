// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Export and image save readback through synthetic archives.

use std::io::ErrorKind;

use super::super::tests::trace_evidence;
use super::{
    Arch, Base, Engine, Failure, Inventory, Observation, ancestor, filesystem_matches, image_save,
    inventory, selected,
};
use crate::cell::runtime::tests::{FakeRun, ok};

const CONFIG: &str = concat!(
    r#"{"os":"linux","architecture":"amd64","config":{"Env":["#,
    r#""PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"],"Cmd":["bash"]}}"#,
);
const IMAGE_ID: &str = "535c0aa0436d663693a4fa486aa5614da73973a4c63b2484fc9efc2d53bc8826";
const MANIFEST_ID: &str = "a65e17ff21d2e983825a0da17bd403e794522b21a1ae4d4d8e8f1331dbe226fd";
const OTHER_MANIFEST_ID: &str = "4a2af0928f0380e40cf40c9cf65f52f784cb53bc527576055cee64bc4453edc8";
const OTHER_ID: &str = "0000000000000000000000000000000000000000000000000000000000000000";

pub(in crate::cell::measurement) fn tar(files: &[(&str, u8, &str, &str)]) -> Vec<u8> {
    let mut tar = Vec::new();
    for (path, kind, contents, target) in files {
        let mut header = [0; 512];
        header[..path.len()].copy_from_slice(path.as_bytes());
        header[100..108].copy_from_slice(b"0000755\0");
        header[124..136].copy_from_slice(format!("{:011o}\0", contents.len()).as_bytes());
        header[148..156].fill(b' ');
        header[156] = *kind;
        header[157..157 + target.len()].copy_from_slice(target.as_bytes());
        header[257..265].copy_from_slice(b"ustar\x0000");
        let sum: u32 = header.iter().copied().map(u32::from).sum();
        header[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        tar.extend(header);
        tar.extend(contents.as_bytes());
        tar.resize(tar.len().next_multiple_of(512), 0);
    }
    tar.resize(tar.len() + 1024, 0);
    tar
}

fn export_fixture(files: &[(&str, u8, &str, &str)]) -> std::io::Result<Inventory> {
    let mut paths = vec![
        ("usr", b'5', "", ""),
        ("usr/share", b'5', "", ""),
        ("usr/share/keyrings", b'5', "", ""),
        ("usr/sbin", b'5', "", ""),
        ("usr/sbin/policy-rc.d", b'0', "#!/bin/sh\nexit 101\n", ""),
        ("etc", b'5', "", ""),
        ("etc/apt", b'5', "", ""),
    ];
    paths.extend_from_slice(files);
    inventory(
        &mut tar(&paths).as_slice(),
        |path, _| selected(path),
        ancestor,
    )
}

#[test]
fn export_accepts_and_compares_keyring_links_to_regular_siblings() {
    const LINK: &str = "usr/share/keyrings/keyring.gpg";
    for extension in [
        None,
        Some((b'x', "24 linkpath=keyring.pgp\n")),
        Some((b'K', "keyring.pgp\0")),
    ] {
        let mut files = Vec::new();
        if let Some((kind, contents)) = extension {
            files.push(("extension", kind, contents, ""));
        }
        files.extend([
            (
                LINK,
                b'2',
                "",
                if extension.is_some() {
                    "unused"
                } else {
                    "keyring.pgp"
                },
            ),
            ("usr/share/keyrings/keyring.pgp", b'0', "fixture", ""),
            ("usr/share/keyrings/other.pgp", b'0', "fixture", ""),
        ]);
        let base = export_fixture(&files).unwrap();
        assert_eq!(base.entries[LINK].kind, b'2');
        assert_eq!(base.entries[LINK].link.as_deref(), Some("keyring.pgp"));
        let installed = |target, contents| {
            export_fixture(&[
                ("usr/share/keyrings/other.pgp", b'0', "fixture", ""),
                ("usr/share/keyrings/keyring.pgp", b'0', contents, ""),
                (LINK, b'2', "", target),
            ])
            .unwrap()
        };
        assert!(filesystem_matches(
            &base,
            &installed("keyring.pgp", "fixture")
        ));
        assert!(!filesystem_matches(
            &base,
            &installed("other.pgp", "fixture")
        ));
        assert!(!filesystem_matches(
            &base,
            &installed("keyring.pgp", "fixturE")
        ));
    }
}

#[test]
fn export_refuses_hard_links_to_keyrings_before_or_after_the_target() {
    let files = [
        ("usr/share/keyrings/archive.gpg", b'0', "archive", ""),
        ("usr/share/keyrings/keyring.gpg", b'2', "", "keyring.pgp"),
        ("usr/share/keyrings/keyring.pgp", b'0', "sibling", ""),
    ];
    let clean = export_fixture(&files).unwrap();
    for target in [
        "usr/share/keyrings/archive.gpg",
        "usr/share/keyrings/keyring.pgp",
    ] {
        for alias in ["unselected", "usr/share/keyrings/alias.gpg"] {
            for position in [0, files.len()] {
                let mut entries = files.to_vec();
                entries.insert(position, (alias, b'1', "", target));
                assert_eq!(
                    export_fixture(&entries).err().map(|error| error.kind()),
                    Some(ErrorKind::InvalidData),
                    "{alias} at {position} targeting {target}"
                );
            }
        }
    }
    assert_eq!(clean.entries[files[0].0].bytes, b"archive");
    assert_eq!(clean.entries[files[2].0].bytes, b"sibling");
}

#[test]
fn export_refuses_invalid_keyring_links_and_links_in_other_selected_paths() {
    for (path, kind, target) in [
        ("usr/share/keyrings/keyring.gpg", b'2', "missing.pgp"),
        ("usr/share/keyrings/keyring.gpg", b'2', "directory.pgp"),
        ("usr/share/keyrings/keyring.gpg", b'2', "alias.pgp"),
        ("usr/share/keyrings/keyring.gpg", b'2', "./keyring.pgp"),
        (
            "usr/share/keyrings/keyring.gpg",
            b'2',
            "/usr/share/keyrings/keyring.pgp",
        ),
        (
            "usr/share/keyrings/keyring.gpg",
            b'1',
            "usr/share/keyrings/keyring.pgp",
        ),
        ("etc/apt/keyring.gpg", b'2', "keyring.pgp"),
    ] {
        let mut files = vec![
            (path, kind, "", target),
            ("usr/share/keyrings/keyring.pgp", b'0', "fixture", ""),
            ("usr/share/keyrings/directory.pgp", b'5', "", ""),
            ("etc/apt/keyring.pgp", b'0', "fixture", ""),
        ];
        if target == "alias.pgp" {
            files.push(("usr/share/keyrings/alias.pgp", b'2', "", "keyring.pgp"));
        }
        let result = export_fixture(&files);
        assert_eq!(
            result.err().map(|error| error.kind()),
            Some(ErrorKind::InvalidData),
            "{path} {target}"
        );
    }
}

fn save_fixture(descriptors: &str, blob_name: &str, manifest: &str, config_name: &str) -> Vec<u8> {
    let config_path = format!("blobs/sha256/{config_name}");
    tar(&[
        (&format!("blobs/sha256/{blob_name}"), b'0', manifest, ""),
        (&config_path, b'0', CONFIG, ""),
        (
            "manifest.json",
            b'0',
            &format!(r#"[{{"Config":"{config_path}","RepoTags":[],"Layers":[]}}]"#),
            "",
        ),
        ("oci-layout", b'0', r#"{"imageLayoutVersion":"1.0.0"}"#, ""),
        (
            "index.json",
            b'0',
            &format!(r#"{{"schemaVersion":2,"manifests":[{descriptors}]}}"#),
            "",
        ),
    ])
}

fn manifest_fixture(config_id: &str) -> String {
    format!(
        concat!(
            r#"{{"schemaVersion":2,"mediaType":"application/vnd.oci.image.manifest.v1+json","#,
            r#""config":{{"mediaType":"application/vnd.oci.image.config.v1+json","#,
            r#""digest":"sha256:{}","size":139}},"layers":[]}}"#,
        ),
        config_id,
    )
}

fn replay_image_save(
    name: &str,
    archive: &[u8],
    inspect_id: &str,
    manifest_hash: Option<(&str, &str)>,
) -> (Result<Observation, Failure>, String) {
    let mut run = FakeRun::strict();
    run.script("save fixture", ok(archive));
    run.script(
        "hash offline base config",
        ok(format!("{IMAGE_ID}  -\n").as_bytes()),
    );
    if let Some((_, digest)) = manifest_hash {
        run.script(
            "hash offline image manifest",
            ok(format!("{digest}  -\n").as_bytes()),
        );
    }
    let base = Base {
        id: format!("sha256:{inspect_id}"),
        cmd: r#"["bash"]"#.to_owned(),
        config: String::new(),
    };
    trace_evidence(name, Engine::Docker, run, |trace| {
        let outcome = image_save(trace, &base, Arch::Amd64, "fixture", "save fixture");
        if let Some(step) = trace
            .run
            .steps
            .iter()
            .find(|step| step.name == "hash offline base config")
        {
            assert_eq!(step.stdin.as_deref(), Some(CONFIG.as_bytes()));
        }
        if let Some(step) = trace
            .run
            .steps
            .iter()
            .find(|step| step.name == "hash offline image manifest")
        {
            assert_eq!(
                step.stdin.as_deref(),
                manifest_hash.map(|(manifest, _)| manifest.as_bytes())
            );
        }
        outcome
    })
}

#[test]
fn image_save_checks_the_oci_manifest_chain_when_platform_is_absent() {
    for (name, blob_name, manifest_id, config_id, size, copies, expected) in [
        (
            "valid",
            MANIFEST_ID,
            MANIFEST_ID,
            IMAGE_ID,
            ",\"size\":248",
            1,
            Observation::Pass,
        ),
        (
            "no-size",
            MANIFEST_ID,
            MANIFEST_ID,
            IMAGE_ID,
            "",
            1,
            Observation::Pass,
        ),
        (
            "blob-digest",
            OTHER_ID,
            MANIFEST_ID,
            IMAGE_ID,
            "",
            1,
            Observation::Missing,
        ),
        (
            "config-digest",
            OTHER_MANIFEST_ID,
            OTHER_MANIFEST_ID,
            OTHER_ID,
            "",
            1,
            Observation::Missing,
        ),
        (
            "size",
            MANIFEST_ID,
            MANIFEST_ID,
            IMAGE_ID,
            ",\"size\":247",
            1,
            Observation::Missing,
        ),
        (
            "two-descriptors",
            MANIFEST_ID,
            MANIFEST_ID,
            IMAGE_ID,
            "",
            2,
            Observation::Missing,
        ),
    ] {
        let manifest = manifest_fixture(config_id);
        let descriptor = format!(
            r#"{{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"sha256:{blob_name}"{size}}}"#
        );
        let descriptors = vec![descriptor; copies].join(",");
        let archive = save_fixture(&descriptors, blob_name, &manifest, IMAGE_ID);
        let (actual, evidence) =
            replay_image_save(name, &archive, IMAGE_ID, Some((&manifest, manifest_id)));
        assert_eq!(actual, Ok(expected), "{name}");
        let basis = if expected == Observation::Pass {
            "manifest-config"
        } else {
            "false"
        };
        assert_eq!(
            evidence
                .lines()
                .find_map(|line| line.strip_prefix("oci_index_platform_verified=")),
            Some(basis),
            "{name}"
        );
        assert_eq!(
            evidence
                .lines()
                .find_map(|line| line.strip_prefix("image_id_semantics=")),
            (expected == Observation::Pass).then_some("config"),
            "{name}"
        );
    }
}

#[test]
fn image_save_checks_both_platform_and_manifest_chain_when_the_descriptor_has_a_platform() {
    for (arch, manifest_id, config_id, expected, basis) in [
        (
            "amd64",
            MANIFEST_ID,
            IMAGE_ID,
            Observation::Pass,
            "descriptor",
        ),
        (
            "arm64",
            MANIFEST_ID,
            IMAGE_ID,
            Observation::Missing,
            "false",
        ),
        (
            "amd64",
            OTHER_MANIFEST_ID,
            OTHER_ID,
            Observation::Missing,
            "false",
        ),
    ] {
        let descriptor = format!(
            r#"{{"platform":{{"os":"linux","architecture":"{arch}"}},"digest":"sha256:{manifest_id}"}}"#
        );
        let manifest = manifest_fixture(config_id);
        let archive = save_fixture(&descriptor, manifest_id, &manifest, IMAGE_ID);
        let (actual, evidence) =
            replay_image_save(arch, &archive, IMAGE_ID, Some((&manifest, manifest_id)));
        assert_eq!(actual, Ok(expected), "{arch} {manifest_id}");
        assert_eq!(
            evidence
                .lines()
                .find_map(|line| line.strip_prefix("oci_index_platform_verified=")),
            Some(basis),
            "{arch}"
        );
    }
}

#[test]
fn image_save_accepts_a_manifest_id_with_a_matching_config() {
    let manifest = manifest_fixture(IMAGE_ID);
    for (index_digest, expected) in [
        (MANIFEST_ID, Observation::Pass),
        (IMAGE_ID, Observation::Missing),
    ] {
        let descriptor = format!(r#"{{"digest":"sha256:{index_digest}"}}"#);
        let archive = save_fixture(&descriptor, MANIFEST_ID, &manifest, IMAGE_ID);
        let (actual, evidence) = replay_image_save(
            "manifest-id",
            &archive,
            MANIFEST_ID,
            Some((&manifest, MANIFEST_ID)),
        );
        assert_eq!(actual, Ok(expected), "{index_digest}");
        assert_eq!(
            evidence
                .lines()
                .find_map(|line| line.strip_prefix("image_id_semantics=")),
            (expected == Observation::Pass).then_some("manifest"),
            "{index_digest}"
        );
    }
}

#[test]
fn image_save_refuses_a_manifest_id_with_a_mismatched_config_digest() {
    let manifest = manifest_fixture(OTHER_ID);
    let descriptor = format!(r#"{{"digest":"sha256:{OTHER_MANIFEST_ID}"}}"#);
    let archive = save_fixture(&descriptor, OTHER_MANIFEST_ID, &manifest, OTHER_ID);
    let (actual, evidence) = replay_image_save(
        "manifest-id-config-mismatch",
        &archive,
        OTHER_MANIFEST_ID,
        Some((&manifest, OTHER_MANIFEST_ID)),
    );
    assert_eq!(actual, Ok(Observation::Missing));
    assert!(
        evidence
            .lines()
            .any(|line| line.starts_with("command=\"hash offline base config\""))
    );
}

#[test]
fn export_refuses_a_hard_link_between_unselected_paths() {
    let keys = [
        ("unselected-source", b'1', "", "unselected-target"),
        ("unselected-target", b'0', "data", ""),
    ];
    assert_eq!(
        export_fixture(&keys).err().map(|err| err.kind()),
        Some(ErrorKind::InvalidData)
    );
}
