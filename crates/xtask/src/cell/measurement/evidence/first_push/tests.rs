// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt::Write as _;

use super::*;
use crate::cell::measurement::first_push::inputs::tests::hash;

fn expected() -> Digest {
    hash(b"synthetic manifest")
}

const REVISION: &str = "abc123abc123abc123abc123abc123abc123abc1";
const VENUE: &str = "ubuntu-24.04";

fn records() -> Vec<String> {
    let expected = expected();
    [
        "measurement_mode=first_push".to_owned(),
        format!("input_manifest_sha256={expected}"),
        "input_manifest_check=verified".to_owned(),
        "closure_packet_status=pending".to_owned(),
        "closure_packet_sha256=none".to_owned(),
        "first_push_result=refused".to_owned(),
        "identity_refusal=inconclusive approved venue selector".to_owned(),
        "decision=inconclusive".to_owned(),
    ]
    .to_vec()
}

fn frame(records: &[String], revision: &str, venue: &str) -> String {
    sign(&format!(
        "{}\n{}\n",
        header(revision, venue).unwrap(),
        records.join("\n")
    ))
}

fn sign(body: &str) -> String {
    format!("{body}evidence-sha256={}\n", hash(body.as_bytes()))
}

fn check(bytes: &[u8]) -> Result<Decision, &'static str> {
    validate(bytes, REVISION, VENUE, expected(), &Sanitizer::default())
}

fn change(records: &mut [String], key: &str, value: &str) {
    let prefix = format!("{key}=");
    let line = records
        .iter_mut()
        .find(|line| line.starts_with(&prefix))
        .unwrap();
    *line = format!("{prefix}{value}");
}

#[test]
fn publication_requires_exact_bounded_frame_bytes() {
    let baseline = frame(&records(), REVISION, VENUE);
    assert_eq!(check(baseline.as_bytes()), Ok(Decision::Inconclusive));
    let footer = baseline.lines().last().unwrap();
    let initial_header = baseline.lines().next().unwrap();
    let wrong_hash = baseline
        .trim_end_matches('\n')
        .replace(footer, &format!("evidence-sha256={}", "0".repeat(64)));
    let body = baseline.strip_suffix(&format!("{footer}\n")).unwrap();
    let mut timestamped = String::new();
    for line in baseline.lines() {
        writeln!(timestamped, "2026-12-08T00:00:00.0000000Z {line}").unwrap();
    }
    for (label, candidate, why) in [
        (
            "unterminated",
            baseline.trim_end_matches('\n').to_owned(),
            "incomplete frame",
        ),
        (
            "surrounding",
            format!("outside\n{baseline}"),
            "surrounding frame text",
        ),
        (
            "trailing",
            format!("{baseline}outside\n"),
            "surrounding frame text",
        ),
        (
            "two-footers",
            format!("{baseline}{footer}\n"),
            "surrounding frame text",
        ),
        (
            "two-headers",
            format!("{initial_header}\n{baseline}"),
            "multiple-headers",
        ),
        ("bad-hash", format!("{wrong_hash}\n"), "digest-mismatch"),
        (
            "masked",
            sign(
                &body
                    .replace("approval", "***")
                    .replace("approved venue", "*** venue"),
            ),
            "masked",
        ),
        (
            "interleaved",
            sign(&format!("{body}foreign output\n")),
            "interleaved",
        ),
        ("crlf", baseline.replace('\n', "\r\n"), "unexpected-header"),
        (
            "oversize",
            sign(&body.replace(
                "identity_refusal=",
                &format!("irrelevant={}\nidentity_refusal=", "x".repeat(LIMIT)),
            )),
            "frame limit",
        ),
        ("timestamp", timestamped, "surrounding frame text"),
    ] {
        assert_eq!(check(candidate.as_bytes()), Err(why), "{label}");
    }
    let mut non_utf = baseline.into_bytes();
    non_utf[0] = 0xff;
    assert_eq!(check(&non_utf), Err("frame encoding"));
}

#[test]
fn publication_binds_lowercase_revision_venue_and_manifest() {
    let baseline = frame(&records(), REVISION, VENUE);
    let uppercase = REVISION.to_ascii_uppercase();
    let unknown_venue = "local";
    for (label, candidate, revision, venue, pin, why) in [
        (
            "revision",
            baseline.clone(),
            "0000000000000000000000000000000000000000",
            VENUE,
            expected(),
            "unexpected-header",
        ),
        (
            "uppercase",
            frame(&records(), &uppercase, VENUE),
            uppercase.as_str(),
            VENUE,
            expected(),
            "unexpected header",
        ),
        (
            "venue",
            baseline.clone(),
            REVISION,
            "ubuntu-24.04-arm",
            expected(),
            "unexpected-header",
        ),
        (
            "unknown-venue",
            frame(&records(), REVISION, unknown_venue),
            REVISION,
            unknown_venue,
            expected(),
            "unexpected header",
        ),
        (
            "manifest-pin",
            baseline,
            REVISION,
            VENUE,
            hash(b"other manifest"),
            "frame input identity",
        ),
    ] {
        assert_eq!(
            validate(
                candidate.as_bytes(),
                revision,
                venue,
                pin,
                &Sanitizer::default()
            ),
            Err(why),
            "{label}"
        );
    }
}

#[test]
fn publication_requires_singletons_and_the_final_decision() {
    for key in [
        "measurement_mode",
        "input_manifest_sha256",
        "input_manifest_check",
        "closure_packet_status",
        "closure_packet_sha256",
        "first_push_result",
        "decision",
    ] {
        let mut body = records();
        let position = body
            .iter()
            .position(|record| record.starts_with(&format!("{key}=")))
            .unwrap();
        let duplicate = body[position].clone();
        body.insert(position, duplicate);
        assert_eq!(
            check(frame(&body, REVISION, VENUE).as_bytes()),
            Err("frame singleton"),
            "duplicate {key}"
        );
        body.drain(position..position + 2);
        let error = if key == "decision" {
            "missing-decision"
        } else {
            "frame singleton"
        };
        assert_eq!(
            check(frame(&body, REVISION, VENUE).as_bytes()),
            Err(error),
            "missing {key}"
        );
    }
    let mut body = records();
    body.push("trailing=record".to_owned());
    assert_eq!(
        check(frame(&body, REVISION, VENUE).as_bytes()),
        Err("missing-decision")
    );
}

#[test]
fn publication_checks_packet_status_and_disposition() {
    for (label, changes, why) in [
        (
            "mode",
            vec![("measurement_mode", "other")],
            "frame input identity",
        ),
        (
            "input-check",
            vec![("input_manifest_check", "unknown")],
            "frame packet status",
        ),
        (
            "ready-without-digest",
            vec![("closure_packet_status", "ready")],
            "frame packet status",
        ),
        (
            "unverified-closure",
            vec![("input_manifest_check", "mismatch")],
            "frame packet status",
        ),
        (
            "verified-unchecked",
            vec![
                ("closure_packet_status", "not_checked"),
                ("closure_packet_sha256", "not_checked"),
            ],
            "frame packet status",
        ),
        (
            "wrong-refusal",
            vec![("decision", "reject")],
            "frame refusal",
        ),
        (
            "false-qualify",
            vec![("decision", "qualify")],
            "frame decision",
        ),
        (
            "wrong-result",
            vec![("first_push_result", "base")],
            "frame decision",
        ),
    ] {
        let mut body = records();
        for (key, value) in changes {
            change(&mut body, key, value);
        }
        assert_eq!(
            check(frame(&body, REVISION, VENUE).as_bytes()),
            Err(why),
            "{label}"
        );
    }
    for verdict in ["unavailable", "mismatch", "invalid", "not_checked"] {
        let mut body = records();
        change(&mut body, "input_manifest_check", verdict);
        change(&mut body, "closure_packet_status", "not_checked");
        change(&mut body, "closure_packet_sha256", "not_checked");
        assert_eq!(
            check(frame(&body, REVISION, VENUE).as_bytes()),
            Ok(Decision::Inconclusive)
        );
    }
}

fn identity() -> Vec<String> {
    let mut body = records();
    body.retain(|line| !line.starts_with("identity_refusal=") && !line.starts_with("decision="));
    for key in [
        "identity_cleanup",
        "scratch_cleanup",
        "cold_pull",
        "cold_repository",
        "cold_save",
        "warm_repository",
        "warm_save",
        "warm_reuse",
    ] {
        body.push(format!("{key}=pass"));
    }
    body.extend(
        [
            "engine=docker",
            "client_version=28.0.4",
            "server_version=28.0.4",
            "engine_driver=overlay2",
            "engine_driver_status_shape=pairs",
            "engine_store_discriminator=absent",
            "identity_platform=linux/amd64",
            "cold_presence=absent",
            "host_sha256_known_bytes=pass",
            "host_sha256_changed_byte=pass",
            "host_sha256_inherited_environment=pass",
        ]
        .map(str::to_owned),
    );
    let digest = expected();
    body.extend([
        format!("input_manifest=docker.io/library/debian@sha256:{digest}"),
        format!("original_pin_digest={digest}"),
        format!("pinned_index_digest={digest}"),
        format!("pinned_config_digest={digest}"),
        format!("cold_inspect_id=sha256:{digest}"),
        format!("warm_inspect_id=sha256:{digest}"),
        format!("cold_saved_descriptor_digest={digest}"),
        format!("warm_saved_descriptor_digest={digest}"),
    ]);
    body
}

fn qualifying_base() -> Vec<String> {
    let mut body = identity();
    change(&mut body, "first_push_result", "base");
    body.extend(
        [
            "image_launch=verified_stopped",
            "base_export=verified",
            "base_verifier=checked stopped then running",
            "base_pending=verified 6 paths",
            "base_cp_selection=verified image PATH cp -P",
            "base_https_selection=verified apt-get and apt-helper methods",
        ]
        .map(str::to_owned),
    );
    for (key, count) in [
        ("base_tool", 17),
        ("base_keyring", 35),
        ("base_package", 78),
    ] {
        body.extend((0..count).map(|n| format!("{key}=fixture{n}")));
    }
    body.push(format!("base_status=69810 bytes {}", expected()));
    body.push("decision=qualify".to_owned());
    body
}

#[test]
fn qualification_requires_completed_base_and_cleanup() {
    let body = qualifying_base();
    assert_eq!(
        check(frame(&body, REVISION, VENUE).as_bytes()),
        Ok(Decision::Qualify)
    );
    for (label, index, error) in [
        ("identity-cleanup", "identity_cleanup", "identity evidence"),
        ("scratch-cleanup", "scratch_cleanup", "identity evidence"),
        ("warm-save", "warm_save", "identity evidence"),
        ("base-verifier", "base_verifier", "base evidence"),
        ("base-export", "base_export", "base evidence"),
        ("base-launch", "image_launch", "base evidence"),
    ] {
        let mut change_body = body.clone();
        change(&mut change_body, index, "missing");
        assert_eq!(
            check(frame(&change_body, REVISION, VENUE).as_bytes()),
            Err(error),
            "{label}"
        );
    }
    for key in ["base_tool=", "base_keyring=", "base_package="] {
        let mut changed = body.clone();
        changed.remove(
            changed
                .iter()
                .position(|line| line.starts_with(key))
                .unwrap(),
        );
        assert_eq!(
            check(frame(&changed, REVISION, VENUE).as_bytes()),
            Err("base evidence"),
            "{key}"
        );
    }
}

#[test]
fn qualification_requires_every_identity_and_base_record() {
    let body = qualifying_base();
    for key in [
        "engine",
        "client_version",
        "server_version",
        "engine_driver",
        "engine_driver_status_shape",
        "engine_store_discriminator",
        "identity_platform",
        "input_manifest",
        "pinned_config_digest",
        "original_pin_digest",
        "pinned_index_digest",
        "cold_presence",
        "cold_inspect_id",
        "warm_inspect_id",
        "cold_saved_descriptor_digest",
        "warm_saved_descriptor_digest",
        "host_sha256_known_bytes",
        "host_sha256_changed_byte",
        "host_sha256_inherited_environment",
        "base_status",
        "base_pending",
        "base_cp_selection",
        "base_https_selection",
    ] {
        let mut missing = body.clone();
        missing.retain(|line| line.split_once('=').unwrap().0 != key);
        assert_eq!(
            check(frame(&missing, REVISION, VENUE).as_bytes()),
            Err("frame singleton"),
            "{key}"
        );
    }
    for (key, value, error) in [
        ("base_status", "0 bytes wrong", "base evidence"),
        ("base_pending", "verified 5 paths", "base evidence"),
        ("base_cp_selection", "unchecked", "base evidence"),
        ("base_https_selection", "unchecked", "base evidence"),
        ("cold_inspect_id", "tag", "identity evidence"),
        (
            "warm_inspect_id",
            "sha256:0000000000000000000000000000000000000000000000000000000000000000",
            "identity evidence",
        ),
        (
            "warm_saved_descriptor_digest",
            "0000000000000000000000000000000000000000000000000000000000000000",
            "identity evidence",
        ),
        ("pinned_index_digest", "not-a-digest", "identity evidence"),
        ("original_pin_digest", "not-a-digest", "identity evidence"),
        ("pinned_config_digest", "not-a-digest", "identity evidence"),
        ("input_manifest", "some-tag", "identity evidence"),
        ("identity_platform", "linux/arm64", "identity evidence"),
        ("client_version", "bad version", "identity evidence"),
        ("server_version", "bad version", "identity evidence"),
        ("engine_driver", "bad driver", "identity evidence"),
        ("engine_store_discriminator", "garbage", "identity evidence"),
        ("engine_driver_status_shape", "unknown", "identity evidence"),
        ("engine", "podman", "identity evidence"),
        ("cold_presence", "present", "identity evidence"),
        ("host_sha256_known_bytes", "fail", "identity evidence"),
        ("host_sha256_changed_byte", "fail", "identity evidence"),
        (
            "host_sha256_inherited_environment",
            "fail",
            "identity evidence",
        ),
    ] {
        let mut changed = body.clone();
        change(&mut changed, key, value);
        assert_eq!(
            check(frame(&changed, REVISION, VENUE).as_bytes()),
            Err(error),
            "{key}"
        );
    }
    let mut contradictory = body.clone();
    contradictory.insert(1, "identity_refusal=reject synthetic".to_owned());
    assert_eq!(
        check(frame(&contradictory, REVISION, VENUE).as_bytes()),
        Err("frame refusal")
    );
}

#[test]
fn save_only_cannot_be_published_as_a_qualified_job() {
    let mut body = identity();
    change(&mut body, "first_push_result", "save_only");
    body.extend(["image_launch=save_only", "decision=inconclusive"].map(str::to_owned));
    assert_eq!(
        check(frame(&body, REVISION, VENUE).as_bytes()),
        Ok(Decision::Inconclusive)
    );
    let mut contradictory = body.clone();
    contradictory.insert(1, "identity_refusal=inconclusive synthetic".to_owned());
    assert_eq!(
        check(frame(&contradictory, REVISION, VENUE).as_bytes()),
        Err("frame refusal")
    );
    change(&mut body, "image_launch", "verified_stopped");
    assert_eq!(
        check(frame(&body, REVISION, VENUE).as_bytes()),
        Err("save-only evidence")
    );
    change(&mut body, "image_launch", "save_only");
    change(&mut body, "decision", "qualify");
    assert_eq!(
        check(frame(&body, REVISION, VENUE).as_bytes()),
        Err("frame decision")
    );
}

#[test]
fn publication_rejects_literal_and_escaped_private_paths() {
    let path = Path::new("/private-test/scratch \"with\\escapes\"/leaf");
    let mut paths = Sanitizer::default();
    paths.add_path(path, "<private>");
    let raw = path.to_str().unwrap();
    for value in [
        raw.to_owned(),
        format!("{raw:?}"),
        Sanitizer::default().single_line(raw),
        Sanitizer::default().single_line(&format!("{raw:?}")),
    ] {
        let mut body = records();
        body.insert(1, format!("command={value}"));
        assert_eq!(
            validate(
                frame(&body, REVISION, VENUE).as_bytes(),
                REVISION,
                VENUE,
                expected(),
                &paths
            ),
            Err("private path"),
            "{value}"
        );
    }
}
