// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The measurement decision table, replayed through the engine seam.

use std::fs::{self, File};
use std::path::Path;

use super::host::{engine_info, host_acl_allowed};
use super::installer::{Listener, stop};
use super::{Decision, Observation, Probe, Trace, classify, probe_receipts};
use crate::cell::runtime::Engine;
use crate::cell::runtime::tests::{FakeRun, failed, ok};
use crate::rust_source::{self, Token, TokenKind, ident, punct};

#[test]
fn evidence_trace_starts_with_the_versioned_header() {
    let (result, evidence) =
        trace_evidence("frame-header", Engine::Docker, FakeRun::strict(), |run| {
            run.note("sample", "selected metadata")
        });
    assert_eq!(result, Ok(()));
    assert_eq!(
        evidence,
        format!("{FRAME_HEADER}\nsample=selected metadata\n")
    );
}

const FRAME_REVISION: &str = "0123456789abcdef0123456789abcdef01234567";
const FRAME_VENUE: &str = "ubuntu-24.04";
const FRAME_HEADER: &str = "evidence-begin format=1 harness_revision=0123456789abcdef0123456789abcdef01234567 venue=ubuntu-24.04";
const FRAME_FOOTER: &str =
    "evidence-sha256=8f591dda6a450c1100ab8125c06c7a693c8e81bc4dcc0c0d958eafe67607032c";

fn framed_fixture() -> String {
    format!("{FRAME_HEADER}\nsample=selected metadata\ndecision=inconclusive\n{FRAME_FOOTER}\n")
}

fn frame_with_evidence(lines: &str) -> String {
    let body = format!("{FRAME_HEADER}\n{lines}");
    let mut digest = super::sha256::Sha256::new();
    digest.update(body.as_bytes());
    format!("{body}evidence-sha256={}\n", digest.finish())
}

#[test]
fn evidence_verifies_a_timestamped_block_in_job_noise() {
    let block = framed_fixture();
    let mut log = String::new();
    for line in ["job setup"]
        .into_iter()
        .chain(block.lines())
        .chain(["frame=verified", "job teardown ***"])
    {
        log.push_str("2026-12-06T13:22:04.1234567Z ");
        log.push_str(line);
        log.push('\n');
    }
    assert_eq!(
        super::evidence::verify(&log, FRAME_REVISION, FRAME_VENUE),
        Ok(block.lines().collect())
    );
}

#[test]
fn evidence_verification_reports_each_capture_failure() {
    let good = framed_fixture();
    for (log, reason) in [
        ("unrelated job output\n".into(), "no-header"),
        (format!("{good}{good}"), "multiple-headers"),
        (good.replace("format=1", "format=2"), "unexpected-header"),
        (
            good.replace(FRAME_REVISION, &"a".repeat(40)),
            "unexpected-header",
        ),
        (good.replace(FRAME_VENUE, "local"), "unexpected-header"),
        (
            good.replace("sample=", "interleaved\nsample="),
            "interleaved",
        ),
        (good.replace("metadata", "***"), "masked"),
        (good.replace(FRAME_REVISION, "***"), "masked"),
        (good.replace(FRAME_FOOTER, "evidence-sha256=***"), "masked"),
        (
            good.replace(&format!("{FRAME_FOOTER}\n"), ""),
            "missing-footer",
        ),
        (good.trim_end().into(), "missing-footer"),
        (good.replace("metadata", "observations"), "digest-mismatch"),
    ] {
        assert_eq!(
            super::evidence::verify(&log, FRAME_REVISION, FRAME_VENUE),
            Err(reason)
        );
    }
    let decisions = [
        "sample=selected metadata\n",
        "sample=selected metadata\ndecision=unknown\n",
    ];
    assert_eq!(
        decisions.map(|lines| {
            let log = frame_with_evidence(lines);
            super::evidence::verify(&log, FRAME_REVISION, FRAME_VENUE).map(|_| ())
        }),
        [Err("missing-decision"); 2]
    );
}

#[test]
fn evidence_verifier_rejects_non_ascii_values() {
    for lines in [
        "sample=\u{85}\ndecision=inconclusive\n",
        "sample=café\ndecision=inconclusive\n",
    ] {
        let log = frame_with_evidence(lines);
        assert_eq!(
            super::evidence::verify(&log, FRAME_REVISION, FRAME_VENUE),
            Err("interleaved"),
            "{lines:?}"
        );
    }
}

#[test]
fn evidence_writer_escapes_non_ascii_values() {
    let (result, evidence) =
        trace_evidence("ascii-values", Engine::Docker, FakeRun::strict(), |run| {
            run.note("sample", "\u{85} café")?;
            run.output.finish(Decision::Inconclusive)
        });
    assert_eq!(result, Ok(()));
    assert!(evidence.contains("sample=\\u{85} caf\\u{e9}\n"));
    assert!(evidence.is_ascii());
    assert!(super::evidence::verify(&evidence, FRAME_REVISION, FRAME_VENUE).is_ok());
}

#[test]
fn evidence_writer_refuses_a_hyphenated_key_and_leaves_the_frame_truncated() {
    let ((refused, later_note, finish), evidence) =
        trace_evidence("bad-key", Engine::Docker, FakeRun::strict(), |run| {
            run.note("sample", "selected metadata").unwrap();
            let refused = run.note("bad-key", "Pass");
            let later_note = run.note("sample", "later metadata");
            (refused, later_note, run.output.finish(Decision::Qualify))
        });
    assert!(refused.is_err(), "writer accepted bad-key");
    assert!(later_note.is_err());
    assert!(finish.is_err());
    assert_eq!(
        evidence,
        format!("{FRAME_HEADER}\nsample=selected metadata\n")
    );
    assert_eq!(
        super::evidence::verify(&evidence, FRAME_REVISION, FRAME_VENUE),
        Err("missing-footer")
    );
}

fn literal(token: &Token) -> Option<&str> {
    match &token.kind {
        TokenKind::Str(value) => Some(value),
        _ => None,
    }
}

fn host_metadata_keys(tokens: &[Token]) -> Vec<&str> {
    let mut keys = Vec::new();
    for body in tokens.split(|token| ident(Some(token)) == Some("fn")) {
        match ident(body.first()) {
            // command_metadata forwards the keys in these borrowed arrays.
            Some("engine_info") => {
                for array in body.split(|token| punct(Some(token)) == Some('&')).skip(1) {
                    if punct(array.first()) == Some('[') {
                        keys.extend(
                            array
                                .iter()
                                .skip(1)
                                .take_while(|token| punct(Some(token)) != Some(']'))
                                .filter_map(literal),
                        );
                    }
                }
            }
            // venue_metadata forwards the first member of each literal pair.
            Some("venue_metadata") => {
                let open = body
                    .windows(2)
                    .position(|window| {
                        ident(window.first()) == Some("in") && punct(window.get(1)) == Some('[')
                    })
                    .unwrap()
                    + 1;
                let close = rust_source::matching(body, open, '[', ']').unwrap();
                keys.extend(body[open..close].windows(3).filter_map(|window| {
                    let [open, key, comma] = window else {
                        return None;
                    };
                    literal(key).filter(|_| {
                        punct(Some(open)) == Some('(') && punct(Some(comma)) == Some(',')
                    })
                }));
            }
            _ => {}
        }
    }
    keys
}

#[test]
fn evidence_keys_in_measurement_sources_match_the_record_grammar() {
    let cell = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/cell");
    let mut sources = vec![cell.join("measurement.rs")];
    rust_source::files(
        &cell.join("measurement"),
        &|path| path.file_name().is_some_and(|name| name == "tests.rs"),
        &mut sources,
    )
    .unwrap();

    let mut invalid = Vec::new();
    for source in sources {
        let (_, tokens) = rust_source::read_with_source(&source).unwrap().unwrap();
        let name = source.file_name().unwrap();
        let mut keys = if name == "host.rs" {
            host_metadata_keys(&tokens)
        } else {
            Vec::new()
        };
        keys.extend(tokens.windows(4).filter_map(|window| {
            let [first, second, third, fourth] = window else {
                return None;
            };
            if punct(Some(first)) == Some('.')
                && matches!(ident(Some(second)), Some("note" | "observe" | "result"))
                && punct(Some(third)) == Some('(')
            {
                literal(fourth)
            } else if name == "quota.rs"
                && ident(Some(first)) == Some("case")
                && punct(Some(second)) == Some(':')
            {
                // Quota forwards this field to run.result as the key.
                literal(third)
            } else {
                None
            }
        }));
        for key in keys {
            if !super::evidence::valid_record(key, "value") {
                invalid.push((name.to_owned(), key.to_owned()));
            }
        }
    }
    assert!(invalid.is_empty(), "invalid measurement keys: {invalid:?}");
}

#[test]
fn evidence_sanitizer_keeps_argument_boundaries_and_prefers_nested_paths() {
    let ((), evidence) =
        trace_evidence("private-paths", Engine::Docker, FakeRun::strict(), |run| {
            for (prefix, placeholder) in [
                ("/fixture/home", "<private-home>"),
                ("/fixture/home/workspace", "<private-workspace>"),
                ("/fixture/home/workspace/target", "<private-target>"),
                (
                    "/fixture/home/workspace/target/scratch",
                    "<private-scratch>",
                ),
                (
                    "/fixture/home/workspace/target/scratch/run",
                    "<private-run>",
                ),
                (
                    "/fixture/home/workspace/target/scratch/handoff",
                    "<private-handoff>",
                ),
                ("/fixture/tmp", "<private-temp>"),
            ] {
                run.output
                    .sanitizer
                    .add_path(Path::new(prefix), placeholder);
            }
            let step = super::Step::new(
                "test boundaries",
                [
                    "source=/fixture/home/workspace/target/scratch/handoff/a b,ro",
                    "/fixture/home/workspace/target/scratch/run/engine",
                    "/fixture/home/workspace/target/scratch/item",
                    "/fixture/home/workspace/target/item",
                    "/fixture/home/workspace/item",
                    "/fixture/home/item",
                    "/fixture/tmp/item",
                    "",
                ],
            );
            run.command_result(&step, &Ok(ok(b"unselected command output")))
                .unwrap();
            run.note(
                "selected",
                "/fixture/home/workspace/target/item\nsecond line",
            )
            .unwrap();
        });
    assert!(evidence.contains(concat!(
        "argv=[\"source=<private-handoff>/a b,ro\", \"<private-run>/engine\", ",
        "\"<private-scratch>/item\", \"<private-target>/item\", \"<private-workspace>/item\", ",
        "\"<private-home>/item\", \"<private-temp>/item\", \"\"] exit=Some(0)\n",
    )));
    assert!(evidence.contains("selected=<private-target>/item\\nsecond line\n"));
    assert!(!evidence.contains("/fixture/"));
    assert!(!evidence.contains("unselected command output"));
}

#[test]
fn evidence_decision_seals_the_exact_file_and_rejects_invalid_revision() {
    let ((), evidence) = trace_evidence("seal", Engine::Docker, FakeRun::strict(), |run| {
        run.note("sample", "selected metadata").unwrap();
        run.output.finish(Decision::Inconclusive).unwrap();
        assert!(run.output.finish(Decision::Inconclusive).is_err());
    });
    assert_eq!(evidence, framed_fixture());
    assert!(super::evidence::header("not-a-revision", FRAME_VENUE).is_none());
}

#[test]
fn evidence_withholds_secret_step_arguments_and_streams() {
    let (result, evidence) =
        trace_evidence("secret-step", Engine::Docker, FakeRun::strict(), |run| {
            let mut step = super::Step::new("secret step", ["fixture-arg", "fixture-value"]);
            step.secret = true;
            step.stdin = Some(b"fixture-stdin".to_vec());
            run.command_result(&step, &Ok(failed(7, b"fixture-stderr")))
        });
    assert_eq!(result, Ok(()));
    assert!(evidence.contains("argv=[\"<withheld>\", \"<withheld>\"] exit=Some(7)"));
    assert!(!evidence.contains("fixture-"));
}

#[test]
fn evidence_sha256_matches_known_digests_across_padding_boundaries() {
    for (length, expected) in [
        (
            0,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            55,
            "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318",
        ),
        (
            56,
            "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a",
        ),
        (
            64,
            "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb",
        ),
    ] {
        let mut digest = super::sha256::Sha256::new();
        for chunk in vec![b'a'; length].chunks(5) {
            digest.update(chunk);
        }
        assert_eq!(digest.finish().to_string(), expected);
    }
}

const CONTAINER_ID: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const HOST_ACL_WITH_DEFAULT: &str = "user::rwx\ngroup::r-x\nother::r-x\n\
default:user::rwx\ndefault:user:runner:rwx\ndefault:group::r-x\ndefault:mask::rwx\n\
default:other::r-x\n\n";

#[test]
fn host_acl_default_entries_on_strict_ancestor_are_allowed() {
    assert!(host_acl_allowed(HOST_ACL_WITH_DEFAULT, false));
}

#[test]
fn host_acl_default_entries_on_backing_directory_are_refused() {
    assert!(!host_acl_allowed(HOST_ACL_WITH_DEFAULT, true));
}

#[test]
fn host_acl_named_access_entry_and_mask_are_refused_on_any_component() {
    let acl = "user::rwx\nuser:nobody:r-x\ngroup::r-x\nmask::r-x\nother::r-x\n\n";
    assert!(!host_acl_allowed(acl, false));
    assert!(!host_acl_allowed(acl, true));
}

#[test]
fn listener_state_preserves_podman_started_at_exactly() {
    const START: &str = "2026-12-06 13:22:04.971538678 -0800 PST";
    let mut run = FakeRun::strict();
    run.respond("inspect listener identity", |step| {
        let output = step.args[3]
            .to_str()
            .unwrap()
            .replace("{{.Id}}", CONTAINER_ID)
            .replace("{{.State.Running}}", "true")
            .replace("{{.RestartCount}}", "0")
            .replace("{{.State.StartedAt}}", START)
            .replace("{{.State.Pid}}", "321");
        ok(format!("{output}\n").as_bytes())
    });
    assert_eq!(
        Listener::state(&mut run, CONTAINER_ID),
        Ok(format!("{CONTAINER_ID}|true|0|{START}|321"))
    );
}

#[track_caller]
pub(super) fn trace_evidence<T>(
    name: &str,
    engine: Engine,
    fake: FakeRun,
    test: impl FnOnce(&mut Trace<FakeRun>) -> T,
) -> (T, String) {
    let dir =
        crate::fixture::test_dir(&format!("cell-measure-{name}-{}", engine.program())).unwrap();
    let path = dir.join("evidence");
    let mut trace = Trace {
        run: fake,
        engine,
        output: super::Evidence::begin(
            File::create(&path).unwrap(),
            FRAME_REVISION,
            FRAME_VENUE,
            super::Sanitizer::default(),
        )
        .unwrap(),
        handoff: None,
        pulls: 0,
        image_measure: None,
        observations: Vec::new(),
    };
    let result = test(&mut trace);
    drop(trace);
    let evidence = fs::read_to_string(&path).unwrap();
    fs::remove_dir_all(dir).unwrap();
    (result, evidence)
}

#[track_caller]
fn stopped_top(engine: Engine, stderr: &str) -> Observation {
    let mut run = FakeRun::strict();
    run.script_ok(&["stop installer"]);
    run.script("inspect stopped installer", ok(b"exited false false 0\n"));
    run.script("top stopped installer", failed(1, stderr.as_bytes()));
    trace_evidence("stopped-top", engine, run, |trace| {
        stop(trace, CONTAINER_ID)
    })
    .0
    .unwrap()
}

#[test]
fn stopped_top_accepts_docker_message_only_on_docker() {
    let message = format!("Error response from daemon: container {CONTAINER_ID} is not running\n");
    assert_eq!(stopped_top(Engine::Docker, &message), Observation::Pass);
    assert_eq!(stopped_top(Engine::Podman, &message), Observation::Missing);
}

#[test]
fn stopped_top_accepts_podman_message_only_on_podman() {
    let message = "Error: top can only be used on running containers\n";
    assert_eq!(stopped_top(Engine::Docker, message), Observation::Missing);
    assert_eq!(stopped_top(Engine::Podman, message), Observation::Pass);
}

#[test]
fn stopped_top_requires_the_exact_engine_message() {
    let docker = format!(" Error response from daemon: container {CONTAINER_ID} is not running\n");
    assert_eq!(stopped_top(Engine::Docker, &docker), Observation::Missing);
    assert_eq!(
        stopped_top(
            Engine::Podman,
            "Error: top can only be used on running containers\nextra\n"
        ),
        Observation::Missing
    );
}

#[test]
fn engine_info_records_only_observed_network_backends() {
    for (engine, output, expected) in [
        (
            Engine::Docker,
            &b"runc overlay2 6.17.0 x86_64 rootful\n"[..],
            "unobserved",
        ),
        (
            Engine::Podman,
            &b"crun overlay 6.17.0 amd64 netavark rootless\n"[..],
            "netavark",
        ),
    ] {
        let mut run = FakeRun::strict();
        run.script("engine versions", ok(b"1.2.3 1.2.3\n"));
        run.script("engine venue fields", ok(output));
        let (result, evidence) = trace_evidence("network-backend", engine, run, |trace| {
            engine_info(trace, false)
        });
        assert_eq!(result, Ok(()), "{engine:?}");
        assert_eq!(
            evidence
                .lines()
                .filter_map(|line| line.strip_prefix("network_backend="))
                .collect::<Vec<_>>(),
            [expected],
            "{engine:?}"
        );
    }
}

fn receipts(log: &[u8], probe: [Probe; 3]) -> Observation {
    let mut run = FakeRun::strict();
    run.script("read listener receipts", ok(log));
    probe_receipts(&mut run, "listener", "net:[100]", probe)
        .unwrap()
        .0
}

#[test]
fn paired_controls_and_complete_enforcement_qualify() {
    let observation = receipts(
        b"net:[100]\npre\npost\n",
        [Probe::Connected, Probe::Refused, Probe::Connected],
    );
    assert_eq!(
        classify(&[observation, Observation::Pass]),
        Decision::Qualify
    );
}

#[test]
fn connected_isolated_probe_or_listener_receipt_rejects() {
    for observation in [
        receipts(
            b"net:[100]\npre\npost\n",
            [Probe::Connected, Probe::Connected, Probe::Connected],
        ),
        receipts(
            b"net:[100]\npre\nisolated\npost\n",
            [Probe::Connected, Probe::Refused, Probe::Connected],
        ),
    ] {
        assert_eq!(
            classify(&[Observation::Missing, observation]),
            Decision::Reject
        );
    }
}

#[test]
fn missing_control_probe_or_listener_continuity_is_inconclusive() {
    for observation in [
        receipts(
            b"net:[100]\npre\n",
            [Probe::Connected, Probe::Refused, Probe::Connected],
        ),
        receipts(
            b"net:[100]\npre\npost\n",
            [Probe::Connected, Probe::Missing, Probe::Connected],
        ),
        receipts(
            b"net:[101]\npre\npost\n",
            [Probe::Connected, Probe::Refused, Probe::Connected],
        ),
    ] {
        assert_eq!(classify(&[observation]), Decision::Inconclusive);
    }
}

#[test]
fn unobserved_enforcement_is_inconclusive_and_observed_violation_rejects() {
    assert_eq!(classify(&[]), Decision::Inconclusive);
    assert_eq!(
        classify(&[Observation::Pass, Observation::Missing]),
        Decision::Inconclusive
    );
    assert_eq!(classify(&[Observation::Reject]), Decision::Reject);
}

#[test]
fn quota_decisions_require_a_real_failure_and_no_spill() {
    use super::quota::quota_result;
    use crate::cell::runtime::{Run, Step};

    let mut run = FakeRun::strict();
    for (code, spill, error, exhausted, expected) in [
        (0, "no", "", false, Observation::Pass),
        (
            100,
            "no",
            "No space left on device",
            true,
            Observation::Pass,
        ),
        (0, "no", "", true, Observation::Reject),
        (
            100,
            "yes",
            "No space left on device",
            true,
            Observation::Reject,
        ),
        (
            100,
            "no",
            "unknown fetch failure",
            true,
            Observation::Missing,
        ),
    ] {
        let boundary = if exhausted { "bytes" } else { "none" };
        let mut reply = ok(format!(
            "100\n110\nboundary={boundary}\napt={code}\nspill={spill}\nfree_blocks=1 free_inodes=0\n"
        )
        .as_bytes());
        reply.code = Some(code);
        reply.success = code == 0;
        reply.stderr = error.as_bytes().to_vec();
        run.script("measure real apt update", reply);
        let observed = run
            .run(&Step::new("measure real apt update", ["exec", "fixture"]))
            .unwrap();
        assert_eq!(quota_result(&observed, boundary).0, expected);
    }
}

const IDENTITY_MANIFEST: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const IDENTITY_INDEX: &str = "2222222222222222222222222222222222222222222222222222222222222222";

#[test]
fn gate_i_driver_status_with_discriminator() {
    let (status, evidence) = trace_evidence(
        "driver-containerd",
        Engine::Docker,
        FakeRun::strict(),
        |run| {
            super::identity::note_store(
                &mut run.output,
                Ok(
                    r#"{"Driver":"overlayfs","DriverStatus":[["driver-type","io.containerd.snapshotter.v1"],["Other","a b"]]}"#,
                ),
            )
        },
    );
    status.unwrap();
    assert!(evidence.contains("engine_driver=overlayfs\n"));
    assert!(evidence.contains(r#"engine_driver_status=[["driver-type", "io.containerd.snapshotter.v1"], ["Other", "a b"]]"#));
    assert!(
        evidence.contains("engine_store_discriminator=driver-type=io.containerd.snapshotter.v1\n")
    );
}

#[test]
fn gate_i_driver_status_without_discriminator() {
    let (status, evidence) =
        trace_evidence("driver-classic", Engine::Docker, FakeRun::strict(), |run| {
            super::identity::note_store(
                &mut run.output,
                Ok(r#"{"Driver":"overlay2","DriverStatus":[["Backing Filesystem","extfs"]]}"#),
            )
        });
    status.unwrap();
    assert!(evidence.contains(r#"engine_driver_status=[["Backing Filesystem", "extfs"]]"#));
    assert!(evidence.contains("engine_store_discriminator=missing\n"));
}

#[test]
fn gate_i_driver_status_malformed_and_duplicate_keys() {
    for text in [
        "{",
        r#"{"Driver":"overlay2","Driver":"overlayfs"}"#,
        r#"{"Driver":"overlayfs","DriverStatus":[["driver-type","first"],["driver-type","second"]]}"#,
    ] {
        let (status, evidence) =
            trace_evidence("driver-invalid", Engine::Docker, FakeRun::strict(), |run| {
                super::identity::note_store(&mut run.output, Ok(text))
            });
        status.unwrap();
        assert!(
            evidence.contains("engine_driver_status=malformed\n"),
            "{text}"
        );
        assert!(
            evidence.contains("engine_store_discriminator=malformed\n"),
            "{text}"
        );
    }
}

#[test]
fn gate_i_repo_digests_empty_one_and_several() {
    let first = format!("debian@sha256:{IDENTITY_MANIFEST}");
    let second = format!("example.org/debian@sha256:{IDENTITY_INDEX}");
    for list in [vec![], vec![&first], vec![&first, &second]] {
        let text = format!(r#"{{"RepoDigests":{list:?}}}"#);
        let parsed = super::identity::unique_json(&text).unwrap();
        assert_eq!(
            super::identity::repo_digests(&parsed).unwrap(),
            list.into_iter().map(String::as_str).collect::<Vec<_>>()
        );
    }
    let parsed = super::identity::unique_json(r#"{"RepoDigests":["wrong"]}"#).unwrap();
    assert_eq!(super::identity::repo_digests(&parsed), Err("malformed"));
}

#[test]
fn gate_i_id_matches_manifest_index_or_neither() {
    let manifest = super::Digest::parse_hex(IDENTITY_MANIFEST).unwrap();
    let index = super::Digest::parse_hex(IDENTITY_INDEX).unwrap();
    for (id, expected) in [
        (manifest, "manifest"),
        (index, "index"),
        (super::Digest([3; 32]), "neither"),
    ] {
        assert_eq!(
            super::identity::id_mode(&format!("sha256:{id}"), manifest, index),
            Ok(expected)
        );
    }
}

#[test]
fn gate_i_saved_descriptor_with_and_without_platform() {
    let descriptor = r#"{"manifests":[{"digest":"sha256:1111111111111111111111111111111111111111111111111111111111111111","size":123,"platform":{"os":"linux","architecture":"arm64","variant":"v8"}}]}"#;
    let indexed = super::identity::unique_json(descriptor).unwrap();
    let found = super::identity::saved_descriptor(&indexed).unwrap();
    assert_eq!(
        found.get("size"),
        Some(&super::json::Value::Number("123".into()))
    );
    assert_eq!(
        super::identity::descriptor_platform(found),
        Ok("linux/arm64/v8".to_owned())
    );
    let without = descriptor.replace(
        r#","platform":{"os":"linux","architecture":"arm64","variant":"v8"}"#,
        "",
    );
    let indexed = super::identity::unique_json(&without).unwrap();
    let found = super::identity::saved_descriptor(&indexed).unwrap();
    assert_eq!(super::identity::descriptor_platform(found), Err("missing"));
}

#[test]
fn gate_i_docker_config_disagrees_with_saved_manifest() {
    let manifest = super::Digest::parse_hex(IDENTITY_MANIFEST).unwrap();
    for (path, expected) in [
        (format!("blobs/sha256/{IDENTITY_INDEX}"), false),
        (format!("{IDENTITY_MANIFEST}.json"), true),
        (format!("blobs/sha256/{IDENTITY_MANIFEST}"), true),
    ] {
        assert_eq!(super::identity::config_matches(&path, manifest), expected);
    }
}

#[test]
fn gate_i_launched_image_mismatch() {
    let expected = format!("sha256:{IDENTITY_MANIFEST}");
    let actual = format!("sha256:{IDENTITY_INDEX}");
    assert_eq!(super::identity::launch_match(&actual, &expected), Ok(false));
    assert_eq!(
        super::identity::launch_match(&expected, &expected),
        Ok(true)
    );
    assert_eq!(
        super::identity::launch_match("wrong", &expected),
        Err("malformed")
    );
}

#[test]
fn gate_i_hash_known_bytes() {
    let mut in_tree = super::sha256::Sha256::new();
    in_tree.update(b"abc");
    assert_eq!(
        in_tree.finish().to_string(),
        super::host_tools::KNOWN_DIGEST
    );
    if std::env::consts::OS == "windows" {
        return;
    }
    let tool = super::host_tools::HostHash::resolve().unwrap();
    assert_eq!(
        tool.hash(b"abc").unwrap().to_string(),
        super::host_tools::KNOWN_DIGEST
    );
}

#[test]
fn gate_i_hash_changed_byte() {
    if std::env::consts::OS == "windows" {
        return;
    }
    let tool = super::host_tools::HostHash::resolve().unwrap();
    assert_ne!(
        tool.hash(b"abd").unwrap().to_string(),
        super::host_tools::KNOWN_DIGEST
    );
}

#[test]
fn gate_i_hash_inherited_environment() {
    let dir = crate::fixture::test_dir("cell-measure-hash-inherited").unwrap();
    if std::env::consts::OS == "windows" {
        return;
    }
    let tool = super::host_tools::HostHash::resolve().unwrap();
    assert_eq!(
        tool.inherited_control(&dir).unwrap().to_string(),
        super::host_tools::KNOWN_DIGEST
    );
}

#[test]
fn gate_i_redirect_without_location() {
    let reply = super::redirects::parse_headers("HTTP/2 302\r\ncontent-length: 0\r\n\r\n").unwrap();
    assert_eq!(reply.status, 302);
    assert_eq!(reply.location, None);
    assert_eq!(reply.length, Some(0));
}

#[test]
fn gate_i_redirect_relative_location() {
    let reply =
        super::redirects::parse_headers("HTTP/1.1 302 Found\r\nLocation: ../blob\r\n\r\n").unwrap();
    assert_eq!(reply.location, Some("../blob"));
    let next = "https://snapshot.debian.org/blob";
    assert_eq!(
        super::redirects::redirect_action("snapshot.debian.org", next, 0),
        Ok("follow"),
    );
}

#[test]
fn gate_i_redirect_scheme_downgrade() {
    assert_eq!(
        super::redirects::redirect_action(
            "snapshot.debian.org",
            "http://snapshot.debian.org/blob",
            0
        ),
        Ok("scheme_change"),
    );
}

#[test]
fn gate_i_redirect_host_change() {
    assert_eq!(
        super::redirects::redirect_action("snapshot.debian.org", "https://other.example/blob", 0),
        Ok("host_change"),
    );
}

#[test]
fn gate_i_redirect_more_than_five_hops() {
    let next = "https://snapshot.debian.org/blob";
    assert_eq!(
        super::redirects::redirect_action("snapshot.debian.org", next, 4),
        Ok("follow")
    );
    assert_eq!(
        super::redirects::redirect_action("snapshot.debian.org", next, 5),
        Ok("hop_limit")
    );
}
