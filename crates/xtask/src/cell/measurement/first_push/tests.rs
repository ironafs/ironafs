// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::inputs::tests::{EXPECTED, MANIFEST, PINS, hash};
use super::*;
use crate::cell::measurement::{readback::tests::tar, tests::trace_evidence};
use crate::cell::runtime::tests::{FakeRun, failed, no_such_image, ok, os};

pub(super) const CONFIG: &str = r#"{"os":"linux","architecture":"amd64","config":{"Cmd":["bash"],"Env":["PATH=/usr/bin"],"WorkingDir":""}}"#;
pub(super) const PLATFORM: &str =
    "bfc36aecdece0387418759dba474aa856c026ca8087da3606b41b90ab0509c99";
const CONTAINER: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn config_id() -> Digest {
    hash(CONFIG.as_bytes())
}

fn archive(config: &str) -> (Digest, Vec<u8>) {
    archive_with_extra_manifest_member(config, "")
}

fn archive_with_extra_manifest_member(config: &str, extra: &str) -> (Digest, Vec<u8>) {
    archive_for_identity(config, CONFIG, extra)
}

fn archive_for_identity(config: &str, approved: &str, extra: &str) -> (Digest, Vec<u8>) {
    let cfg = hash(approved.as_bytes());
    let manifest = saved_manifest(cfg, approved.len(), extra);
    let saved = hash(manifest.as_bytes());
    (saved, save_fixture(config, cfg, saved, &manifest))
}

pub(super) fn saved_manifest(cfg: Digest, bytes: usize, extra: &str) -> String {
    format!(
        r#"{{"schemaVersion":2,{extra}"mediaType":"application/vnd.oci.image.manifest.v1+json","config":{{"mediaType":"application/vnd.oci.image.config.v1+json","digest":"sha256:{cfg}","size":{bytes}}},"layers":[]}}"#
    )
}

pub(super) fn save_fixture(config: &str, cfg: Digest, saved: Digest, manifest: &str) -> Vec<u8> {
    let index = format!(
        r#"{{"schemaVersion":2,"manifests":[{{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"sha256:{saved}","size":{}}}]}}"#,
        manifest.len()
    );
    let pointer = format!("blobs/sha256/{cfg}");
    tar(&[
        ("oci-layout", b'0', r#"{"imageLayoutVersion":"1.0.0"}"#, ""),
        ("index.json", b'0', &index, ""),
        (&format!("blobs/sha256/{saved}"), b'0', manifest, ""),
        (&pointer, b'0', config, ""),
        (
            "manifest.json",
            b'0',
            &format!(r#"[{{"Config":"{pointer}"}}]"#),
            "",
        ),
    ])
}

pub(super) fn manifest_for_base() -> String {
    manifest_with_saved(archive(CONFIG).0)
}

pub(super) fn manifest_with_saved(saved: Digest) -> String {
    MANIFEST.replacen(
        r#""mode":"save-only","saved_descriptor_digest":null"#,
        &format!(r#""mode":"base","saved_descriptor_digest":"{saved}""#),
        1,
    )
}

fn inspect_image(repo: &str) -> Ran {
    ok(format!(r#"{{"Id":"sha256:{}","Os":"linux","Architecture":"amd64","RepoDigests":["{repo}@sha256:{PLATFORM}"],"Config":{{"Cmd":["bash"],"Env":["PATH=/usr/bin"],"WorkingDir":""}}}}"#, config_id()).as_bytes())
}

pub(super) fn store() -> FakeRun {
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
        VerifiedImage<'_>,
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
    _: VerifiedImage<'_>,
) -> Result<(), Refusal> {
    panic!("unverified image reached its consumer")
}

pub(super) fn clean_saves(run: &mut FakeRun) {
    clean_saves_for_config(run, CONFIG);
}

#[test]
fn failed_stream_keeps_engine_diagnostics_when_reader_refuses() {
    let mut run = store();
    run.script("check cold presence", no_such_image());
    run.script_ok(&["pull image"]);
    run.script("inspect image for identity", inspect_image("debian"));
    let mut response = failed(3, b"engine save failed\n");
    response.stdout = b"truncated archive".to_vec();
    run.script("save cold image", response);
    run.script_ok(&["remove image"]);
    let (result, frame, _) = replay(
        "failed-save-diagnostic",
        run,
        MANIFEST,
        || Ok(hash(b"abc")),
        no_launch,
    );
    assert_eq!(result, Err(Refusal::Missing("save archive")));
    for record in [
        "exit=Some(3)",
        "stdout_bytes=17",
        "stderr_bytes=19",
        "stderr_lines=1",
        "stderr=engine save failed",
    ] {
        assert!(
            frame
                .lines()
                .any(|line| line == format!("engine_6_save_cold_image_{record}")),
            "missing {record}"
        );
    }
    assert!(!frame.contains("truncated archive"));
}

#[test]
fn diagnostics_separate_repeated_steps_and_withhold_secret_streams() {
    let name = "repeated-secret-engine-diagnostic";
    let mut run = FakeRun::strict();
    run.script("stage status", failed(7, b"public failure\n"));
    run.script("stage status", failed(8, b"fixture private stderr\n"));
    let (result, frame) = trace_evidence(name, Engine::Docker, run, |trace| {
        let (parent, dir) = scratch(name);
        let result = with_identity(trace, &dir, |trace, _| {
            let public = Step::new("stage status", ["public"]);
            assert!(!trace.run(&public).unwrap().success);
            let mut secret = Step::new("stage status", ["fixture private argv"]);
            secret.secret = true;
            assert!(!trace.run(&secret).unwrap().success);
            Err::<(), _>(Refusal::Missing("stage status"))
        });
        assert!(!dir.root.exists());
        fs::remove_dir_all(parent).unwrap();
        result
    });
    assert_eq!(result, Err(Refusal::Missing("stage status")));
    for expected in [
        "engine_1_stage_status_exit=Some(7)",
        "engine_1_stage_status_stderr=public failure",
        "engine_2_stage_status_exit=Some(8)",
        "engine_2_stage_status_stdout_bytes=withheld",
        "engine_2_stage_status_stderr_bytes=withheld",
        "engine_2_stage_status_stderr_lines=withheld",
        "engine_2_stage_status_stderr=<withheld>",
    ] {
        assert!(
            frame.lines().any(|line| line == expected),
            "missing {expected}"
        );
    }
    assert!(!frame.contains("fixture private"));
}

pub(super) fn clean_saves_for_config(run: &mut FakeRun, config: &str) -> Digest {
    let (saved, bytes) = archive_for_identity(config, config, "");
    let id = hash(config.as_bytes());
    let (_, settings) = config.split_once(r#""config":"#).unwrap();
    let settings = settings.strip_suffix('}').unwrap();
    let inspect = |repo| {
        ok(format!(r#"{{"Id":"sha256:{id}","Os":"linux","Architecture":"amd64","RepoDigests":["{repo}@sha256:{PLATFORM}"],"Config":{settings}}}"#).as_bytes())
    };
    run.script("check cold presence", no_such_image());
    run.script_ok(&["pull image"]);
    run.script("inspect image for identity", inspect("debian"));
    run.script("save cold image", ok(&bytes));
    run.script(
        "inspect image for identity",
        inspect("docker.io/library/debian"),
    );
    run.script("save warm image", ok(&bytes));
    saved
}

#[test]
fn identity_save_only_records_checks_and_cleans_without_creation() {
    let mut run = store();
    clean_saves(&mut run);
    run.script_ok(&["remove image"]);
    let (result, frame, steps) = replay("save-only", run, MANIFEST, || Ok(hash(b"abc")), no_launch);
    assert_eq!(result, Ok(None));
    assert!(
        frame
            .lines()
            .any(|line| line == "closure_packet_sha256=none")
    );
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
fn identity_records_ready_closure_and_exact_digest() {
    let digest = hash(b"synthetic ready closure");
    let manifest = MANIFEST.replacen(
        r#""closure_packet":{"status":"pending","sha256":null}"#,
        &format!(r#""closure_packet":{{"status":"ready","sha256":"{digest}"}}"#),
        1,
    );
    let mut run = store();
    clean_saves(&mut run);
    run.script_ok(&["remove image"]);
    let (result, frame, _) = replay(
        "ready-closure",
        run,
        &manifest,
        || Ok(hash(b"abc")),
        no_launch,
    );
    assert_eq!(result, Ok(None));
    assert!(
        frame
            .lines()
            .any(|line| line == "input_manifest_check=verified")
    );
    assert!(
        frame
            .lines()
            .any(|line| line == "closure_packet_status=ready")
    );
    let digest_line = format!("closure_packet_sha256={digest}");
    assert!(
        frame.lines().any(|line| line == digest_line),
        "{digest_line}"
    );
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
    for (name, answer, reason, exit, stderr) in [
        (
            "preloaded",
            ok(b"linux/amd64\n"),
            "preloaded image",
            "Some(0)",
            "",
        ),
        (
            "daemon-error",
            failed(1, b"context unavailable: no such image cache\n"),
            "cold image presence",
            "Some(1)",
            "context unavailable: no such image cache",
        ),
    ] {
        let mut run = store();
        run.script("check cold presence", answer);
        let (result, frame, steps) = replay(name, run, MANIFEST, || Ok(hash(b"abc")), no_launch);
        assert_eq!(result, Err(Refusal::Missing(reason)));
        assert_eq!(steps.last().unwrap().name, "check cold presence");
        assert!(
            frame
                .lines()
                .any(|line| line == format!("cold_presence_exit={exit}"))
        );
        assert!(
            frame
                .lines()
                .any(|line| line == format!("cold_presence_stderr={stderr}"))
        );
    }
}

fn replay_cold_presence(name: &str, reference: &str, response: Ran) -> (Checked<()>, String) {
    let mut run = FakeRun::strict();
    run.script("check cold presence", response);
    trace_evidence(name, Engine::Docker, run, |trace| {
        let result = require_cold(trace, reference);
        trace.output.finish(Decision::Inconclusive).unwrap();
        result
    })
}

#[test]
fn cold_presence_accepts_familiar_references_and_records_evidence() {
    let qualified = format!("docker.io/library/debian@sha256:{PLATFORM}");
    let named = format!("docker.io/example/debian@sha256:{PLATFORM}");
    for (name, reference, stderr) in [
        (
            "cold-familiar-daemon",
            qualified.as_str(),
            format!("Error response from daemon: No such image: debian@sha256:{PLATFORM}\n"),
        ),
        (
            "cold-familiar-cli",
            &qualified,
            format!("Error: No such image: debian@sha256:{PLATFORM}\n"),
        ),
        (
            "cold-familiar-namespace",
            &named,
            format!("Error: No such image: example/debian@sha256:{PLATFORM}\n"),
        ),
        (
            "cold-qualified",
            &qualified,
            format!("Error response from daemon: No such image: {qualified}"),
        ),
        (
            "cold-bare-cli",
            &qualified,
            "Error: No such image\n".to_owned(),
        ),
        (
            "cold-bare-daemon",
            &qualified,
            "Error response from daemon: No such image\n".to_owned(),
        ),
    ] {
        let (result, frame) = replay_cold_presence(name, reference, failed(1, stderr.as_bytes()));
        assert_eq!(result, Ok(()), "{name}");
        assert!(frame.lines().any(|line| line == "cold_presence=absent"));
        assert!(
            frame
                .lines()
                .any(|line| line == "cold_presence_exit=Some(1)")
        );
        let expected = format!("cold_presence_stderr={}", stderr.trim_end_matches('\n'));
        assert!(frame.lines().any(|line| line == expected), "{frame}");
    }
}

#[test]
fn cold_presence_accepts_single_lf_stdout_and_records_counts() {
    let reference = format!("docker.io/library/debian@sha256:{PLATFORM}");
    let stderr = format!("Error response from daemon: No such image: debian@sha256:{PLATFORM}\n");
    let response = Ran {
        stdout: b"\n".to_vec(),
        ..failed(1, stderr.as_bytes())
    };
    let (result, frame) = replay_cold_presence("cold-single-lf", &reference, response);
    assert_eq!(result, Ok(()));
    let stderr_bytes = format!("cold_presence_stderr_bytes={}", stderr.len());
    for line in [
        "cold_presence=absent",
        "cold_presence_stdout_bytes=1",
        &stderr_bytes,
        "cold_presence_stderr_lines=1",
    ] {
        assert!(frame.lines().any(|actual| actual == line), "{frame}");
    }
}

#[test]
fn cold_presence_derives_only_unambiguous_familiar_names() {
    for (label, repository, reported, absent) in [
        ("single-unscoped", "docker.io/debian", "debian", false),
        (
            "single-qualified",
            "docker.io/debian",
            "docker.io/debian",
            true,
        ),
        (
            "nested-library",
            "docker.io/library/team/debian",
            "team/debian",
            false,
        ),
        (
            "nested-hub",
            "docker.io/library/team/debian",
            "library/team/debian",
            true,
        ),
        (
            "localhost",
            "docker.io/localhost/debian",
            "localhost/debian",
            false,
        ),
        (
            "domain",
            "docker.io/example.com/debian",
            "example.com/debian",
            false,
        ),
        (
            "port",
            "docker.io/example:5000/debian",
            "example:5000/debian",
            false,
        ),
        ("other-registry", "ghcr.io/library/debian", "debian", false),
        (
            "other-repository",
            "docker.io/library/debian",
            "ubuntu",
            false,
        ),
    ] {
        let reference = format!("{repository}@sha256:{PLATFORM}");
        let stderr = format!("Error: No such image: {reported}@sha256:{PLATFORM}\n");
        let (result, _) = replay_cold_presence(label, &reference, failed(1, stderr.as_bytes()));
        let expected = if absent {
            Ok(())
        } else {
            Err(Refusal::Missing("cold image presence"))
        };
        assert_eq!(result, expected, "{label}");
    }
}

#[test]
fn cold_presence_refuses_non_exact_responses_and_records_evidence() {
    let reference = format!("docker.io/library/debian@sha256:{PLATFORM}");
    let absent = format!("Error: No such image: {reference}");
    for (name, response) in [
        (
            "cold-other-digest",
            failed(
                1,
                format!("Error: No such image: debian@sha256:{}\n", "0".repeat(64)).as_bytes(),
            ),
        ),
        (
            "cold-extra-suffix",
            failed(1, format!("{absent} extra\n").as_bytes()),
        ),
        (
            "cold-substring",
            failed(1, format!("context unavailable: {absent}\n").as_bytes()),
        ),
        (
            "cold-extra-line",
            failed(1, format!("{absent}\nsecond line\n").as_bytes()),
        ),
        (
            "cold-extra-newline",
            failed(1, format!("{absent}\n\n").as_bytes()),
        ),
        ("cold-other-exit", failed(2, absent.as_bytes())),
        ("cold-zero-exit", failed(0, absent.as_bytes())),
        (
            "cold-missing-exit",
            Ran {
                code: None,
                ..failed(1, absent.as_bytes())
            },
        ),
        (
            "cold-success",
            Ran {
                success: true,
                ..failed(1, absent.as_bytes())
            },
        ),
        (
            "cold-output",
            Ran {
                stdout: b"linux/amd64\n".to_vec(),
                ..failed(1, absent.as_bytes())
            },
        ),
        (
            "cold-two-lf-output",
            Ran {
                stdout: b"\n\n".to_vec(),
                ..failed(1, absent.as_bytes())
            },
        ),
        (
            "cold-space-lf-output",
            Ran {
                stdout: b" \n".to_vec(),
                ..failed(1, absent.as_bytes())
            },
        ),
    ] {
        let stderr = std::str::from_utf8(&response.stderr).unwrap();
        let expected = format!("cold_presence_stderr={}", stderr.lines().next().unwrap());
        let exit = format!("cold_presence_exit={:?}", response.code);
        let counts = [
            format!("cold_presence_stdout_bytes={}", response.stdout.len()),
            format!("cold_presence_stderr_bytes={}", stderr.len()),
            format!("cold_presence_stderr_lines={}", stderr.lines().count()),
        ];
        let (result, frame) = replay_cold_presence(name, &reference, response);
        assert_eq!(
            result,
            Err(Refusal::Missing("cold image presence")),
            "{name}"
        );
        assert!(!frame.lines().any(|line| line == "cold_presence=absent"));
        assert!(frame.lines().any(|line| line == exit), "{frame}");
        assert!(frame.lines().any(|line| line == expected), "{frame}");
        for count in counts {
            assert!(frame.lines().any(|line| line == count), "{frame}");
        }
        assert!(!frame.contains("second line"));
    }
}

#[test]
fn cold_presence_bounds_and_escapes_stderr() {
    let reference = format!("docker.io/library/debian@sha256:{PLATFORM}");
    let mut stderr = b"failed\t\r\x00\xff".to_vec();
    stderr.extend(b"x".repeat(300));
    stderr.extend(b"\nlater stderr\n");
    let (result, frame) = replay_cold_presence("cold-bounded", &reference, failed(1, &stderr));
    assert_eq!(result, Err(Refusal::Missing("cold image presence")));
    let expected = format!(
        r"cold_presence_stderr=failed\t\r\0\u{{fffd}}{}",
        "x".repeat(236)
    );
    assert!(frame.lines().any(|line| line == expected), "{frame}");
    assert!(!frame.contains("later stderr"));

    let prefix = "x".repeat(255);
    let stderr = format!("{prefix}\r\nlater stderr\n");
    let (result, frame) = replay_cold_presence(
        "cold-bounded-escape",
        &reference,
        failed(1, stderr.as_bytes()),
    );
    assert_eq!(result, Err(Refusal::Missing("cold image presence")));
    assert!(
        frame
            .lines()
            .any(|line| line == format!("cold_presence_stderr={prefix}"))
    );
}

#[test]
fn cold_presence_records_unavailable_when_the_runner_returns_no_result() {
    let mut run = FakeRun::strict();
    run.respond("check cold presence", |step| {
        failed(1, &vec![b'x'; step.limit + 1])
    });
    let reference = format!("docker.io/library/debian@sha256:{PLATFORM}");
    let (result, frame) = trace_evidence("cold-no-result", Engine::Docker, run, |trace| {
        let result = require_cold(trace, &reference);
        trace.output.finish(Decision::Inconclusive).unwrap();
        result
    });
    assert_eq!(result, Err(Refusal::Missing("cold image presence")));
    for record in [
        "cold_presence_exit=None",
        "cold_presence_stdout_bytes=unavailable",
        "cold_presence_stderr_bytes=unavailable",
        "cold_presence_stderr_lines=unavailable",
        "cold_presence_stderr=<unavailable>",
    ] {
        assert!(frame.lines().any(|line| line == record), "missing {record}");
    }
    assert!(!frame.contains("cold_presence=absent"));
}

#[test]
fn cold_presence_distinguishes_evidence_failure_from_engine_failure() {
    let mut run = FakeRun::strict();
    run.script("check cold presence", no_such_image());
    let reference = format!("docker.io/library/debian@sha256:{PLATFORM}");
    let (result, _) = trace_evidence("cold-evidence-failure", Engine::Docker, run, |trace| {
        assert!(trace.note("invalid-key", "close evidence").is_err());
        require_cold(trace, &reference)
    });
    assert_eq!(result, Err(Refusal::Missing("identity evidence")));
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
    for (name, image, mounts, tmpfs, expected) in [
        (
            "verified",
            config_id().to_string(),
            "[]",
            "",
            Ok(Some(CONTAINER.to_owned())),
        ),
        (
            "null-tmpfs",
            config_id().to_string(),
            "[]",
            r#","Tmpfs":null"#,
            Ok(Some(CONTAINER.to_owned())),
        ),
        (
            "empty-tmpfs",
            config_id().to_string(),
            "[]",
            r#","Tmpfs":{}"#,
            Ok(Some(CONTAINER.to_owned())),
        ),
        (
            "wrong-image",
            CONTAINER.to_owned(),
            "[]",
            "",
            Err(Refusal::Reject("container image")),
        ),
        (
            "bad-mount-type",
            config_id().to_string(),
            r#""""#,
            "",
            Err(Refusal::Reject("container isolation")),
        ),
        (
            "unexpected-mount",
            config_id().to_string(),
            "[{}]",
            "",
            Err(Refusal::Reject("container isolation")),
        ),
        (
            "duplicate-mount",
            config_id().to_string(),
            r#"[{"Source":"x","\u0053ource":"x"}]"#,
            "",
            Err(Refusal::Reject("inspect verified stopped view")),
        ),
    ] {
        let mut run = store();
        clean_saves(&mut run);
        run.script("create verified stopped view", ok(CONTAINER.as_bytes()));
        run.script(
            "inspect verified stopped view",
            ok(view_json(&image, mounts, tmpfs).as_bytes()),
        );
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

pub(super) fn scratch(name: &str) -> (PathBuf, RunDir) {
    let path =
        std::env::temp_dir().join(format!("ironafs-first-push-{name}-{}", std::process::id()));
    state::private_dir_builder().create(&path).unwrap();
    let dir = RunDir::create(&path, "replay".to_owned()).unwrap();
    (path, dir)
}

#[test]
fn identity_invalid_input_never_reaches_engine_and_records_its_verdict() {
    for (name, expected, pins, venue, native, error, status) in [
        (
            "bad-manifest",
            Digest([0; 32]),
            PINS,
            "ubuntu-24.04",
            Arch::Amd64,
            "manifest digest",
            "mismatch",
        ),
        (
            "bad-pins",
            hash(MANIFEST.as_bytes()),
            b"wrong".as_slice(),
            "ubuntu-24.04",
            Arch::Amd64,
            "pins digest",
            "mismatch",
        ),
        (
            "bad-venue",
            hash(MANIFEST.as_bytes()),
            PINS,
            "unapproved",
            Arch::Amd64,
            "venue name",
            "verified",
        ),
        (
            "bad-arch",
            hash(MANIFEST.as_bytes()),
            PINS,
            "ubuntu-24.04",
            Arch::Arm64,
            "venue platform",
            "verified",
        ),
    ] {
        let ((result, steps, removed), frame) =
            trace_evidence(name, Engine::Docker, FakeRun::default(), |trace| {
                let (path, dir) = scratch(name);
                let request = Request {
                    manifest: MANIFEST.as_bytes(),
                    expected,
                    pins,
                    venue,
                    native,
                };
                let result = measure(
                    trace,
                    &dir,
                    &request,
                    |b| Ok(hash(b)),
                    || Ok(hash(b"abc")),
                    no_launch,
                );
                let removed = !dir.root.exists();
                fs::remove_dir_all(path).unwrap();
                (result, trace.run.steps.clone(), removed)
            });
        assert_eq!(result, Err(Refusal::Reject(error)), "{name}");
        assert_eq!(steps, []);
        assert!(removed);
        assert!(
            frame.contains(&format!("input_manifest_check={status}\n")),
            "{name}\n{frame}"
        );
        let closure_status = if status == "verified" {
            "pending"
        } else {
            "not_checked"
        };
        assert!(frame.contains(&format!("closure_packet_status={closure_status}\n")));
    }
}

#[test]
fn identity_records_invalid_manifest_after_hash_match() {
    let manifest = MANIFEST.replacen(r#""format":1"#, r#""format":0"#, 1);
    let (result, frame, steps) = replay(
        "manifest-invalid",
        FakeRun::strict(),
        &manifest,
        || Ok(hash(b"abc")),
        no_launch,
    );
    assert_eq!(result, Err(Refusal::Reject("manifest format")));
    assert_eq!(steps, []);
    assert!(
        frame
            .lines()
            .any(|line| line == "input_manifest_check=invalid")
    );
}

#[test]
fn identity_records_unavailable_manifest_hash_after_host_controls_pass() {
    let name = "manifest-unavailable";
    let (result, frame) = trace_evidence(name, Engine::Docker, FakeRun::strict(), |trace| {
        let (path, dir) = scratch(name);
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
            |bytes| {
                if bytes == request.manifest {
                    Err("missing")
                } else {
                    Ok(hash(bytes))
                }
            },
            || Ok(hash(b"abc")),
            no_launch,
        );
        fs::remove_dir_all(path).unwrap();
        assert_eq!(trace.run.steps, []);
        result
    });
    assert_eq!(result, Err(Refusal::Missing("input hash unavailable")));
    assert!(
        frame
            .lines()
            .any(|line| line == "input_manifest_check=unavailable")
    );
}

#[test]
fn identity_malformed_host_control_rejects_before_manifest_or_engine() {
    let (result, frame, steps) = replay(
        "malformed-host",
        FakeRun::strict(),
        MANIFEST,
        || Err("malformed"),
        no_launch,
    );
    assert_eq!(result, Err(Refusal::Reject("host hash control")));
    assert_eq!(steps, []);
    assert!(frame.contains("input_manifest_check=not_checked\n"));
    assert!(frame.contains("closure_packet_status=not_checked\n"));
    assert!(frame.contains("closure_packet_sha256=not_checked\n"));
}

#[test]
fn identity_cleanup_failure_withholds_a_successful_verified_view() {
    let mut run = store();
    clean_saves(&mut run);
    run.script("create verified stopped view", ok(CONTAINER.as_bytes()));
    run.script(
        "inspect verified stopped view",
        ok(view_json(&config_id().to_string(), "[]", "").as_bytes()),
    );
    run.script("remove container", failed(1, b"failed to remove"));
    run.script_ok(&["remove image"]);
    let ((result, retained), frame) =
        trace_evidence("failed-cleanup", Engine::Docker, run, |trace| {
            let (path, dir) = scratch("failed-cleanup");
            let manifest = manifest_for_base();
            let request = Request {
                manifest: manifest.as_bytes(),
                expected: hash(manifest.as_bytes()),
                pins: PINS,
                venue: "ubuntu-24.04",
                native: Arch::Amd64,
            };
            let result = measure(
                trace,
                &dir,
                &request,
                |b| Ok(hash(b)),
                || Ok(hash(b"abc")),
                |run, dir, state, image| image.create_stopped(run, dir, state),
            );
            let retained = fs::read_to_string(dir.root.join("state.txt")).unwrap();
            fs::remove_dir_all(path).unwrap();
            (result, retained)
        });
    assert_eq!(result, Err(Refusal::Missing("identity cleanup")));
    assert!(retained.contains("first-base-view"));
    assert!(!retained.contains(PLATFORM));
    assert!(frame.contains("identity_cleanup=missing\n"));
}

fn view_json(image: &str, mounts: &str, tmpfs: &str) -> String {
    format!(
        r#"{{"Image":"sha256:{image}","Id":"{CONTAINER}","State":{{"Status":"created","Running":false}},"Mounts":{mounts},"HostConfig":{{"NetworkMode":"none","Binds":null{tmpfs}}}}}"#
    )
}

#[test]
fn identity_stopped_view_refuses_wrong_id_state_network_binds_and_tmpfs() {
    let valid = view_json(&config_id().to_string(), "[]", "");
    for (name, before, after, reason) in [
        ("view-id", CONTAINER, PLATFORM, "container ID"),
        (
            "view-status",
            r#""Status":"created""#,
            r#""Status":"running""#,
            "container isolation",
        ),
        (
            "view-running",
            r#""Running":false"#,
            r#""Running":true"#,
            "container isolation",
        ),
        (
            "view-network",
            r#""NetworkMode":"none""#,
            r#""NetworkMode":"bridge""#,
            "container isolation",
        ),
        (
            "view-binds",
            r#""Binds":null"#,
            r#""Binds":["/x:/x"]"#,
            "container isolation",
        ),
        (
            "view-missing-binds",
            r#","Binds":null"#,
            "",
            "container isolation",
        ),
        (
            "view-malformed-binds",
            r#""Binds":null"#,
            r#""Binds":{}"#,
            "container isolation",
        ),
        (
            "view-missing-host-config",
            r#","HostConfig":{"NetworkMode":"none","Binds":null}"#,
            "",
            "container isolation",
        ),
        (
            "view-malformed-host-config",
            r#""HostConfig":{"NetworkMode":"none","Binds":null}"#,
            r#""HostConfig":[]"#,
            "container isolation",
        ),
        (
            "view-tmpfs",
            r#""Binds":null"#,
            r#""Binds":null,"Tmpfs":{"/scratch":""}"#,
            "container isolation",
        ),
        (
            "view-tmpfs-list",
            r#""Binds":null"#,
            r#""Binds":null,"Tmpfs":[]"#,
            "container isolation",
        ),
        (
            "view-tmpfs-scalar",
            r#""Binds":null"#,
            r#""Binds":null,"Tmpfs":false"#,
            "container isolation",
        ),
    ] {
        let mut run = store();
        clean_saves(&mut run);
        run.script("create verified stopped view", ok(CONTAINER.as_bytes()));
        let changed = valid.replacen(before, after, 1);
        assert_ne!(valid, changed, "{name}");
        run.script("inspect verified stopped view", ok(changed.as_bytes()));
        run.script_ok(&["remove container", "remove image"]);
        let (result, _, steps) = replay(
            name,
            run,
            &manifest_for_base(),
            || Ok(hash(b"abc")),
            |run, dir, state, image| image.create_stopped(run, dir, state),
        );
        assert_eq!(result, Err(Refusal::Reject(reason)), "{name}");
        assert_eq!(steps.last().unwrap().name, "remove image");
    }
}

#[test]
fn identity_stopped_view_refuses_malformed_create_response() {
    let mut run = store();
    clean_saves(&mut run);
    run.script("create verified stopped view", ok(b"not a container ID"));
    run.script_ok(&["remove container", "remove image"]);
    let (result, _, steps) = replay(
        "view-create-output",
        run,
        &manifest_for_base(),
        || Ok(hash(b"abc")),
        |run, dir, state, image| image.create_stopped(run, dir, state),
    );
    assert_eq!(result, Err(Refusal::Reject("container ID")));
    assert!(
        steps
            .iter()
            .all(|step| step.name != "inspect verified stopped view")
    );
}

fn inspect_case(text: &str) -> Checked<()> {
    let inputs = inputs::load(MANIFEST.as_bytes(), hash(MANIFEST.as_bytes()), PINS, |b| {
        Ok(hash(b))
    })
    .unwrap();
    let (_, image) = inputs.select("ubuntu-24.04", Arch::Amd64).unwrap();
    let mut run = FakeRun::strict();
    run.script("inspect image for identity", ok(text.as_bytes()));
    super::inspect_image(
        &mut run,
        &format!("{REPOSITORY}@sha256:{PLATFORM}"),
        &format!("sha256:{}", config_id()),
        image,
    )
}

#[test]
fn identity_inspect_requires_platform_projected_config_and_matching_digest() {
    let valid = String::from_utf8(inspect_image("debian").stdout).unwrap();
    for (before, after, error) in [
        (r#""Os":"linux""#, r#""Os":"windows""#, "image platform"),
        (
            r#""Architecture":"amd64""#,
            r#""Architecture":"arm64""#,
            "image platform",
        ),
        (r#""Cmd":["bash"]"#, r#""Cmd":["dash"]"#, "inspect config"),
        (PLATFORM, CONTAINER, "repository association"),
    ] {
        assert_eq!(
            inspect_case(&valid.replacen(before, after, 1)),
            Err(Refusal::Reject(error)),
            "{after}"
        );
    }
}

#[test]
fn identity_inspect_parses_every_repository_and_digest() {
    let valid = String::from_utf8(inspect_image("debian").stdout).unwrap();
    let expected = format!("sha256:{PLATFORM}");
    let raw = [
        String::new(),
        "not-a-digest".to_owned(),
        format!("sha512:{PLATFORM}"),
        format!("sha256:{}", PLATFORM.to_uppercase()),
        format!("sha256:{PLATFORM}0"),
        format!("sha256:{}", PLATFORM.strip_suffix('9').unwrap()),
    ];
    for digest in raw {
        let fixture = valid.replacen(
            r#""RepoDigests":["#,
            &format!(r#""RepoDigests":["registry.invalid/team/image@{digest}","#),
            1,
        );
        assert_eq!(
            inspect_case(&fixture),
            Err(Refusal::Reject("repository digest list")),
            "{digest}"
        );
    }
    for repo in [
        "registry.invalid:0443/team/image",
        "registry_bad.invalid/team/image",
        "team/image___test",
        "team/image._-test",
    ] {
        let fixture = valid.replacen(
            r#""RepoDigests":["#,
            &format!(r#""RepoDigests":["{repo}@{expected}","#),
            1,
        );
        assert_eq!(
            inspect_case(&fixture),
            Err(Refusal::Reject("repository digest list")),
            "{repo}"
        );
    }
}

#[test]
fn identity_manifest_id_mode_uses_the_manifest_for_both_saves() {
    let (saved, bytes) = archive(CONFIG);
    let pins = std::str::from_utf8(PINS)
        .unwrap()
        .replace(PLATFORM, &saved.to_string());
    let manifest = MANIFEST
        .replace(PLATFORM, &saved.to_string())
        .replace(&hash(PINS).to_string(), &hash(pins.as_bytes()).to_string());
    let mut run = FakeRun::strict();
    run.script(
        "check engine versions",
        ok(br#"{"Client":"29.4.2","Server":"29.4.2"}"#),
    );
    run.script("check engine store", ok(br#"{"Driver":"overlayfs","DriverStatus":[["driver-type","io.containerd.snapshotter.v1"]]}"#));
    run.script("check cold presence", no_such_image());
    run.script_ok(&["pull image"]);
    let inspect = String::from_utf8(inspect_image("debian").stdout)
        .unwrap()
        .replace(PLATFORM, &saved.to_string())
        .replace(&config_id().to_string(), &saved.to_string());
    run.script("inspect image for identity", ok(inspect.as_bytes()));
    run.script("save cold image", ok(&bytes));
    run.script("inspect image for identity", ok(inspect.as_bytes()));
    run.script("save warm image", ok(&bytes));
    run.script_ok(&["remove image"]);
    let (result, frame) = trace_evidence("manifest-mode", Engine::Docker, run, |trace| {
        let (path, dir) = scratch("manifest-mode");
        let request = Request {
            manifest: manifest.as_bytes(),
            expected: hash(manifest.as_bytes()),
            pins: pins.as_bytes(),
            venue: "ubuntu-26.04",
            native: Arch::Amd64,
        };
        let result = measure(
            trace,
            &dir,
            &request,
            |b| Ok(hash(b)),
            || Ok(hash(b"abc")),
            |_, _, _, image| Ok(image.id),
        );
        fs::remove_dir_all(path).unwrap();
        result
    });
    let id = format!("sha256:{saved}");
    assert_eq!(result, Ok(Some(id.clone())));
    assert_eq!(
        frame
            .matches(&format!("\"image\", \"save\", \"{id}\""))
            .count(),
        2
    );
}

#[test]
fn identity_store_refuses_non_docker_and_mismatched_selector_fields() {
    let inputs = inputs::load(MANIFEST.as_bytes(), hash(MANIFEST.as_bytes()), PINS, |b| {
        Ok(hash(b))
    })
    .unwrap();
    let (venue, _) = inputs.select("ubuntu-24.04", Arch::Amd64).unwrap();
    let versions = r#"{"Client":"28.0.4","Server":"28.0.4"}"#;
    let info = r#"{"Driver":"overlay2","DriverStatus":[]}"#;
    let extra = r#"{"Driver":"overlay2","DriverStatus":[["driver-type","different"]]}"#;
    for (name, engine, version, details, expected) in [
        (
            "store-kind",
            Engine::Podman,
            versions.to_owned(),
            info,
            Refusal::Missing("store selector"),
        ),
        (
            "store-client",
            Engine::Docker,
            versions.replacen("28.0.4", "28.1.0", 1),
            info,
            Refusal::Missing("store selector"),
        ),
        (
            "store-server",
            Engine::Docker,
            r#"{"Client":"28.0.4","Server":"28.1.0"}"#.to_owned(),
            info,
            Refusal::Missing("store selector"),
        ),
        (
            "store-version-token",
            Engine::Docker,
            versions.replacen("28.0.4", ".", 1),
            info,
            Refusal::Reject("engine version"),
        ),
        (
            "store-driver-token",
            Engine::Docker,
            versions.to_owned(),
            r#"{"Driver":"overlay+2","DriverStatus":[]}"#,
            Refusal::Reject("engine driver"),
        ),
        (
            "store-driver",
            Engine::Docker,
            versions.to_owned(),
            r#"{"Driver":"different","DriverStatus":[]}"#,
            Refusal::Missing("store selector"),
        ),
        (
            "store-discriminator",
            Engine::Docker,
            versions.to_owned(),
            extra,
            Refusal::Missing("store selector"),
        ),
    ] {
        let mut run = FakeRun::strict();
        run.script("check engine versions", ok(version.as_bytes()));
        run.script("check engine store", ok(details.as_bytes()));
        let (result, _) = trace_evidence(name, engine, run, |trace| check_store(trace, venue));
        assert_eq!(result, Err(expected), "{name}");
    }
}

#[test]
fn identity_store_refuses_driver_status_outside_bounds() {
    let inputs = inputs::load(MANIFEST.as_bytes(), hash(MANIFEST.as_bytes()), PINS, |b| {
        Ok(hash(b))
    })
    .unwrap();
    let (venue, _) = inputs.select("ubuntu-24.04", Arch::Amd64).unwrap();
    let pairs = (0..65)
        .map(|n| format!(r#"["item{n}","value"]"#))
        .collect::<Vec<_>>()
        .join(",");
    for (name, pairs) in [
        ("store-too-many", pairs),
        (
            "store-key-length",
            format!(r#"["{}","value"]"#, "a".repeat(129)),
        ),
        (
            "store-value-length",
            format!(r#"["key","{}"]"#, "a".repeat(257)),
        ),
        ("store-key-control", r#"["bad\u0000","value"]"#.to_owned()),
        ("store-value-control", r#"["key","bad\u0000"]"#.to_owned()),
    ] {
        let mut run = FakeRun::strict();
        run.script(
            "check engine versions",
            ok(br#"{"Client":"28.0.4","Server":"28.0.4"}"#),
        );
        run.script(
            "check engine store",
            ok(format!(r#"{{"Driver":"overlay2","DriverStatus":[{pairs}]}}"#).as_bytes()),
        );
        let (result, _) =
            trace_evidence(name, Engine::Docker, run, |trace| check_store(trace, venue));
        assert_eq!(result, Err(Refusal::Reject("store status")), "{name}");
    }
}

#[test]
fn identity_store_records_present_absent_string_distinctly() {
    let fixture = MANIFEST.replacen(
        r#""key":"driver-type","value":null"#,
        r#""key":"driver-type","value":"absent""#,
        1,
    );
    let inputs = inputs::load(fixture.as_bytes(), hash(fixture.as_bytes()), PINS, |b| {
        Ok(hash(b))
    })
    .unwrap();
    let (venue, _) = inputs.select("ubuntu-24.04", Arch::Amd64).unwrap();
    let mut run = FakeRun::strict();
    run.script(
        "check engine versions",
        ok(br#"{"Client":"28.0.4","Server":"28.0.4"}"#),
    );
    run.script(
        "check engine store",
        ok(br#"{"Driver":"overlay2","DriverStatus":[["driver-type","absent"]]}"#),
    );
    let (result, frame) = trace_evidence("store-present-absent", Engine::Docker, run, |trace| {
        check_store(trace, venue)
    });
    assert_eq!(result, Ok(()));
    assert!(frame.contains("engine_store_discriminator=present absent\n"));
}
