// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! OCI image save readback through a synthetic archive and the engine seam.

use super::super::tests::trace_evidence;
use super::{Arch, Base, Engine, Failure, Observation, image_save};
use crate::cell::runtime::tests::{FakeRun, ok};

const CONFIG: &str = concat!(
    r#"{"os":"linux","architecture":"amd64","config":{"Env":["#,
    r#""PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"],"Cmd":["bash"]}}"#,
);
const IMAGE_ID: &str = "535c0aa0436d663693a4fa486aa5614da73973a4c63b2484fc9efc2d53bc8826";
const MANIFEST_ID: &str = "a65e17ff21d2e983825a0da17bd403e794522b21a1ae4d4d8e8f1331dbe226fd";
const OTHER_MANIFEST_ID: &str = "4a2af0928f0380e40cf40c9cf65f52f784cb53bc527576055cee64bc4453edc8";
const OTHER_ID: &str = "0000000000000000000000000000000000000000000000000000000000000000";

fn tar(files: &[(&str, &str)]) -> Vec<u8> {
    let mut tar = Vec::new();
    for (path, contents) in files {
        let mut header = [0; 512];
        header[..path.len()].copy_from_slice(path.as_bytes());
        header[100..108].copy_from_slice(b"0000644\0");
        header[124..136].copy_from_slice(format!("{:011o}\0", contents.len()).as_bytes());
        header[148..156].fill(b' ');
        header[156] = b'0';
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

fn save_fixture(descriptors: &str, blob_name: &str, manifest: &str) -> Vec<u8> {
    let config_path = format!("blobs/sha256/{IMAGE_ID}");
    tar(&[
        (&format!("blobs/sha256/{blob_name}"), manifest),
        (&config_path, CONFIG),
        (
            "manifest.json",
            &format!(r#"[{{"Config":"{config_path}","RepoTags":[],"Layers":[]}}]"#),
        ),
        ("oci-layout", r#"{"imageLayoutVersion":"1.0.0"}"#),
        (
            "index.json",
            &format!(r#"{{"schemaVersion":2,"manifests":[{descriptors}]}}"#),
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
        id: format!("sha256:{IMAGE_ID}"),
        cmd: r#"["bash"]"#.to_owned(),
        config: String::new(),
    };
    trace_evidence(name, Engine::Docker, run, |trace| {
        let outcome = image_save(trace, &base, Arch::Amd64, "fixture", "save fixture");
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
        let archive = save_fixture(&descriptors, blob_name, &manifest);
        let (actual, evidence) = replay_image_save(name, &archive, Some((&manifest, manifest_id)));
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
    }
}

#[test]
fn image_save_uses_the_platform_when_the_descriptor_carries_one() {
    for (arch, expected, basis) in [
        ("amd64", Observation::Pass, "descriptor"),
        ("arm64", Observation::Missing, "false"),
    ] {
        let descriptor = format!(
            r#"{{"platform":{{"os":"linux","architecture":"{arch}"}},"digest":"sha256:{MANIFEST_ID}"}}"#
        );
        let archive = save_fixture(&descriptor, MANIFEST_ID, &manifest_fixture(IMAGE_ID));
        let (actual, evidence) = replay_image_save(arch, &archive, None);
        assert_eq!(actual, Ok(expected), "{arch}");
        assert_eq!(
            evidence
                .lines()
                .find_map(|line| line.strip_prefix("oci_index_platform_verified=")),
            Some(basis),
            "{arch}"
        );
    }
}
