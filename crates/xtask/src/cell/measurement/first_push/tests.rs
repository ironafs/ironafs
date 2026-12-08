// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::inputs::tests::{EXPECTED, MANIFEST, PINS, hash};
use super::*;
use crate::cell::measurement::{readback::tests::tar, tests::trace_evidence};
use crate::cell::runtime::tests::{FakeRun, failed, no_such_image, ok, os};

const CONFIG: &str = r#"{"os":"linux","architecture":"amd64","config":{"Cmd":["bash"],"Env":["PATH=/usr/bin"],"WorkingDir":""}}"#;
const PLATFORM: &str = "bfc36aecdece0387418759dba474aa856c026ca8087da3606b41b90ab0509c99";
const CONTAINER: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn config_id() -> Digest {
    hash(CONFIG.as_bytes())
}

fn archive(config: &str) -> (Digest, Vec<u8>) {
    archive_with_extra_manifest_member(config, "")
}

fn archive_with_extra_manifest_member(config: &str, extra: &str) -> (Digest, Vec<u8>) {
    let cfg = config_id();
    let manifest = format!(
        r#"{{"schemaVersion":2,{extra}"mediaType":"application/vnd.oci.image.manifest.v1+json","config":{{"mediaType":"application/vnd.oci.image.config.v1+json","digest":"sha256:{cfg}","size":{}}},"layers":[]}}"#,
        CONFIG.len()
    );
    let saved = hash(manifest.as_bytes());
    let index = format!(
        r#"{{"schemaVersion":2,"manifests":[{{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"sha256:{saved}","size":{}}}]}}"#,
        manifest.len()
    );
    let pointer = format!("blobs/sha256/{cfg}");
    (
        saved,
        tar(&[
            ("oci-layout", b'0', r#"{"imageLayoutVersion":"1.0.0"}"#, ""),
            ("index.json", b'0', &index, ""),
            (&format!("blobs/sha256/{saved}"), b'0', &manifest, ""),
            (&pointer, b'0', config, ""),
            (
                "manifest.json",
                b'0',
                &format!(r#"[{{"Config":"{pointer}"}}]"#),
                "",
            ),
        ]),
    )
}

fn manifest_for_base() -> String {
    let (saved, _) = archive(CONFIG);
    MANIFEST.replacen(
        r#""mode":"save-only","saved_descriptor_digest":null"#,
        &format!(r#""mode":"base","saved_descriptor_digest":"{saved}""#),
        1,
    )
}

fn inspect_image(repo: &str) -> Ran {
    ok(format!(r#"{{"Id":"sha256:{}","Os":"linux","Architecture":"amd64","RepoDigests":["{repo}@sha256:{PLATFORM}"],"Config":{{"Cmd":["bash"],"Env":["PATH=/usr/bin"],"WorkingDir":""}}}}"#, config_id()).as_bytes())
}

fn store() -> FakeRun {
    let mut run = FakeRun::strict();
    run.script(
        "check engine versions",
        ok(br#"{"Client":"28.0.4","Server":"28.0.4"}"#),
    );
    run.script(
        "check engine store",
        ok(br#"{"Driver":"overlay2","DriverStatus":[["Backing Filesystem","extfs"]]}"#),
    );
    run
}

fn replay<T>(
    name: &str,
    run: FakeRun,
    manifest: &str,
    inherited: impl FnOnce() -> identity::Field<Digest>,
    use_image: impl FnOnce(
        &mut Trace<FakeRun>,
        &RunDir,
        &mut State<files::Disk>,
        VerifiedImage,
    ) -> Result<T, Refusal>,
) -> (Result<Option<T>, Refusal>, String, Vec<Step>) {
    let ((result, steps), frame) = trace_evidence(name, Engine::Docker, run, |trace| {
        let parent =
            std::env::temp_dir().join(format!("ironafs-first-push-{name}-{}", std::process::id()));
        state::private_dir_builder().create(&parent).unwrap();
        let dir = RunDir::create(&parent, "replay".to_owned()).unwrap();
        let expected = if manifest == MANIFEST {
            Digest::parse_hex(EXPECTED).unwrap()
        } else {
            hash(manifest.as_bytes())
        };
        let request = Request {
            manifest: manifest.as_bytes(),
            expected,
            pins: PINS,
            venue: "ubuntu-24.04",
            native: Arch::Amd64,
        };
        let result = measure(
            trace,
            &dir,
            &request,
            |bytes| Ok(hash(bytes)),
            inherited,
            use_image,
        );
        assert!(!dir.root.exists(), "run directory survived");
        fs::remove_dir_all(parent).unwrap();
        assert!(trace.run.unused().is_empty(), "{:?}", trace.run.unused());
        (result, trace.run.steps.clone())
    });
    (result, frame, steps)
}

fn no_launch(
    _: &mut Trace<FakeRun>,
    _: &RunDir,
    _: &mut State<files::Disk>,
    _: VerifiedImage,
) -> Result<(), Refusal> {
    panic!("unverified image reached its consumer")
}

fn clean_saves(run: &mut FakeRun) {
    run.script("check cold presence", no_such_image());
    run.script_ok(&["pull image"]);
    run.script("inspect image for identity", inspect_image("debian"));
    run.script("save cold image", ok(&archive(CONFIG).1));
    run.script(
        "inspect image for identity",
        inspect_image("docker.io/library/debian"),
    );
    run.script("save warm image", ok(&archive(CONFIG).1));
}

#[test]
fn identity_save_only_records_checks_and_cleans_without_creation() {
    let mut run = store();
    clean_saves(&mut run);
    run.script_ok(&["remove image"]);
    let (result, frame, steps) = replay("save-only", run, MANIFEST, || Ok(hash(b"abc")), no_launch);
    assert_eq!(result, Ok(None));
    assert!(frame.contains("cold_repository=pass\n") && frame.contains("warm_save=pass\n"));
    assert!(frame.contains("image_launch=save_only\n"));
    let target = format!("sha256:{}", config_id());
    for name in ["save cold image", "save warm image"] {
        assert_eq!(
            steps.iter().find(|s| s.name == name).unwrap().args,
            os(&["image", "save", &target])
        );
    }
    assert_eq!(steps.iter().filter(|s| s.name == "pull image").count(), 1);
    assert_eq!(steps.last().unwrap().name, "remove image");
}

#[test]
fn identity_refuses_before_engine_when_host_control_fails() {
    let (result, frame, steps) = replay(
        "hash-control",
        FakeRun::strict(),
        MANIFEST,
        || Ok(hash(b"abd")),
        no_launch,
    );
    assert_eq!(result, Err(Refusal::Reject("host hash control")));
    assert_eq!(steps, []);
    assert!(frame.contains("host_sha256_inherited_environment=fail\n"));
}

#[test]
fn identity_missing_or_unknown_store_never_pulls() {
    for (name, result, reason) in [
        (
            "upgraded",
            ok(br#"{"Driver":"overlayfs","DriverStatus":[]}"#),
            Refusal::Missing("store selector"),
        ),
        (
            "null-store",
            ok(br#"{"Driver":"overlay2","DriverStatus":null}"#),
            Refusal::Missing("store selector"),
        ),
        (
            "invalid-store",
            ok(br#"{"Driver":"overlay2","DriverStatus":[["x","a"],["x","b"]]}"#),
            Refusal::Reject("store status"),
        ),
    ] {
        let mut run = FakeRun::strict();
        run.script(
            "check engine versions",
            ok(br#"{"Client":"28.0.4","Server":"28.0.4"}"#),
        );
        run.script("check engine store", result);
        let (got, _, steps) = replay(name, run, MANIFEST, || Ok(hash(b"abc")), no_launch);
        assert_eq!(got, Err(reason));
        assert_eq!(steps.len(), 2);
    }
}

#[test]
fn identity_preloaded_or_ambiguous_cold_never_takes_ownership() {
    for (name, answer, reason) in [
        ("preloaded", ok(b"linux/amd64\n"), "preloaded image"),
        (
            "daemon-error",
            failed(1, b"context unavailable: no such image cache\n"),
            "cold image presence",
        ),
    ] {
        let mut run = store();
        run.script("check cold presence", answer);
        let (result, _, steps) = replay(name, run, MANIFEST, || Ok(hash(b"abc")), no_launch);
        assert_eq!(result, Err(Refusal::Missing(reason)));
        assert_eq!(steps.last().unwrap().name, "check cold presence");
    }
}

#[test]
fn identity_refuses_invalid_repo_and_save_and_removes_owned_image() {
    for (name, repo, config, reason) in [
        (
            "wrong-repo",
            "index.docker.io/library/debian",
            CONFIG,
            "repository association",
        ),
        (
            "wrong-save-config",
            "debian",
            &CONFIG.replace("bash", "dash"),
            "saved config digest",
        ),
    ] {
        let mut run = store();
        run.script("check cold presence", no_such_image());
        run.script_ok(&["pull image"]);
        run.script("inspect image for identity", inspect_image(repo));
        if repo == "debian" {
            run.script("save cold image", ok(&archive(config).1));
        }
        run.script_ok(&["remove image"]);
        let (result, _, steps) = replay(name, run, MANIFEST, || Ok(hash(b"abc")), no_launch);
        assert_eq!(result, Err(Refusal::Reject(reason)));
        assert_eq!(steps.last().unwrap().name, "remove image");
    }
}

#[test]
fn identity_consumer_creates_by_verified_id_and_cleans_after_wrong_image() {
    for (name, image, mounts, expected) in [
        (
            "verified",
            config_id().to_string(),
            "[]",
            Ok(Some(CONTAINER.to_owned())),
        ),
        (
            "wrong-image",
            CONTAINER.to_owned(),
            "[]",
            Err(Refusal::Reject("container image")),
        ),
        (
            "bad-mount-type",
            config_id().to_string(),
            r#""""#,
            Err(Refusal::Reject("container isolation")),
        ),
        (
            "unexpected-mount",
            config_id().to_string(),
            "[{}]",
            Err(Refusal::Reject("container isolation")),
        ),
        (
            "duplicate-mount",
            config_id().to_string(),
            r#"[{"Source":"x","\u0053ource":"x"}]"#,
            Err(Refusal::Reject("inspect verified stopped view")),
        ),
    ] {
        let mut run = store();
        clean_saves(&mut run);
        run.script("create verified stopped view", ok(CONTAINER.as_bytes()));
        run.script("inspect verified stopped view", ok(format!(r#"{{"Image":"sha256:{image}","Id":"{CONTAINER}","State":{{"Status":"created","Running":false}},"NetworkMode":"none","Mounts":{mounts},"Binds":null,"Tmpfs":{{}}}}"#).as_bytes()));
        run.script_ok(&["remove container", "remove image"]);
        let (result, _, steps) = replay(
            name,
            run,
            &manifest_for_base(),
            || Ok(hash(b"abc")),
            |trace, dir, state, image| image.create_stopped(trace, dir, state),
        );
        assert_eq!(result, expected);
        let ops = steps.iter().map(|s| s.name).collect::<Vec<_>>();
        assert!(ops.ends_with(&[
            "save warm image",
            "create verified stopped view",
            "inspect verified stopped view",
            "remove container",
            "remove image"
        ]));
        let target = format!("sha256:{}", config_id());
        let create = steps
            .iter()
            .find(|step| step.name == "create verified stopped view")
            .unwrap();
        assert_eq!(create.args.last(), Some(&target.into()));
        assert!(
            create.args.contains(&"--pull=never".into())
                && create.args.contains(&"--network=none".into())
        );
    }
}

#[test]
fn identity_refuses_warm_disappearance_drift_and_duplicate_inspect_keys() {
    let id = format!("sha256:{}", config_id());
    let good = inspect_image("debian");
    let bad_id = String::from_utf8(good.stdout.clone()).unwrap().replacen(
        &id,
        &format!("sha256:{PLATFORM}"),
        1,
    );
    let duplicate = String::from_utf8(good.stdout).unwrap().replacen(
        r#""Cmd":["bash"]"#,
        r#""Cmd":["bash"],"\u0043md":["bash"]"#,
        1,
    );
    for (name, warm, expected) in [
        (
            "warm-absent",
            no_such_image(),
            Refusal::Missing("inspect image for identity"),
        ),
        (
            "warm-id-drift",
            ok(bad_id.as_bytes()),
            Refusal::Reject("image ID"),
        ),
        (
            "warm-duplicate",
            ok(duplicate.as_bytes()),
            Refusal::Reject("inspect image for identity"),
        ),
        (
            "warm-ref-drift",
            inspect_image("library/debian"),
            Refusal::Reject("repository association"),
        ),
    ] {
        let mut run = store();
        run.script("check cold presence", no_such_image());
        run.script_ok(&["pull image"]);
        run.script("inspect image for identity", inspect_image("debian"));
        run.script("save cold image", ok(&archive(CONFIG).1));
        run.script("inspect image for identity", warm);
        run.script_ok(&["remove image"]);
        let (result, _, steps) = replay(name, run, MANIFEST, || Ok(hash(b"abc")), no_launch);
        assert_eq!(result, Err(expected));
        assert_eq!(steps.iter().filter(|s| s.name == "pull image").count(), 1);
        assert_eq!(steps.last().unwrap().name, "remove image");
    }
}

#[test]
fn identity_journals_even_a_failed_pull_before_cleaning() {
    let mut run = store();
    run.script("check cold presence", no_such_image());
    run.script("pull image", failed(1, b"transport failed"));
    run.script_ok(&["remove image"]);
    let (result, _, steps) = replay("failed-pull", run, MANIFEST, || Ok(hash(b"abc")), no_launch);
    assert_eq!(result, Err(Refusal::Missing("image pull")));
    assert_eq!(steps.last().unwrap().name, "remove image");
}

#[test]
fn identity_never_reads_inputs_after_known_or_changed_control_failure() {
    for (name, known, changed, expected) in [
        (
            "bad-known",
            Ok(Digest([0; 32])),
            Ok(hash(b"abd")),
            Refusal::Reject("host hash control"),
        ),
        (
            "bad-changed",
            Ok(hash(b"abc")),
            Ok(hash(b"abc")),
            Refusal::Reject("host hash control"),
        ),
        (
            "no-hash",
            Err("missing"),
            Err("missing"),
            Refusal::Missing("host hash control"),
        ),
    ] {
        let (result, _) = trace_evidence(name, Engine::Docker, FakeRun::strict(), |trace| {
            let parent = std::env::temp_dir()
                .join(format!("ironafs-first-push-{name}-{}", std::process::id()));
            state::private_dir_builder().create(&parent).unwrap();
            let dir = RunDir::create(&parent, "replay".to_owned()).unwrap();
            let request = Request {
                manifest: MANIFEST.as_bytes(),
                expected: Digest::parse_hex(EXPECTED).unwrap(),
                pins: PINS,
                venue: "ubuntu-24.04",
                native: Arch::Amd64,
            };
            let result = measure(
                trace,
                &dir,
                &request,
                |bytes| match bytes {
                    b"abc" => known,
                    b"abd" => changed,
                    _ => panic!("hashed input after a failed control"),
                },
                || Ok(hash(b"abc")),
                no_launch,
            );
            assert_eq!(trace.run.steps, []);
            assert!(!dir.root.exists());
            fs::remove_dir_all(parent).unwrap();
            result
        });
        assert_eq!(result, Err(expected));
    }
}

#[test]
fn identity_refuses_malformed_extra_repo_but_allows_valid_unrelated_repo() {
    for (name, repo, expected) in [
        ("valid-extra", "registry.invalid:443/team/image", Ok(None)),
        (
            "malformed-extra",
            "registry.invalid//image",
            Err(Refusal::Reject("repository digest list")),
        ),
    ] {
        let mut run = store();
        run.script("check cold presence", no_such_image());
        run.script_ok(&["pull image"]);
        let good = String::from_utf8(inspect_image("debian").stdout).unwrap();
        let combined = good.replacen(
            r#""RepoDigests":["#,
            &format!(r#""RepoDigests":["{repo}@sha256:{PLATFORM}","#),
            1,
        );
        run.script("inspect image for identity", ok(combined.as_bytes()));
        if expected.is_ok() {
            run.script("save cold image", ok(&archive(CONFIG).1));
            run.script("inspect image for identity", inspect_image("debian"));
            run.script("save warm image", ok(&archive(CONFIG).1));
        }
        run.script_ok(&["remove image"]);
        let (result, _, _) = replay(name, run, MANIFEST, || Ok(hash(b"abc")), no_launch);
        assert_eq!(result, expected);
    }
}

#[test]
fn identity_refuses_save_only_descriptor_drift_and_cleans() {
    let mut run = store();
    run.script("check cold presence", no_such_image());
    run.script_ok(&["pull image"]);
    run.script("inspect image for identity", inspect_image("debian"));
    run.script("save cold image", ok(&archive(CONFIG).1));
    run.script("inspect image for identity", inspect_image("debian"));
    run.script(
        "save warm image",
        ok(&archive_with_extra_manifest_member(CONFIG, r#""annotations":{},"#).1),
    );
    run.script_ok(&["remove image"]);
    let (result, _, steps) = replay(
        "save-only-drift",
        run,
        MANIFEST,
        || Ok(hash(b"abc")),
        no_launch,
    );
    assert_eq!(
        result,
        Err(Refusal::Reject("cold and warm saved descriptors"))
    );
    assert_eq!(steps.last().unwrap().name, "remove image");
}
