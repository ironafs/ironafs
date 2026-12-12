// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt::Write as _;

use super::*;
use crate::cell::definition::Arch;
use crate::cell::measurement::first_push::inputs::tests::{
    PINS, PUBLISHED_MANIFEST, global_manifest, hash, missing_apt_inputs,
};

fn expected() -> Digest {
    hash(global_manifest().as_bytes())
}

const REVISION: &str = "abc123abc123abc123abc123abc123abc123abc1";
const VENUE: &str = "ubuntu-24.04";
const BASE_VENUE: &str = "ubuntu-26.04";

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
    check_at(bytes, VENUE, &global_manifest())
}

fn load(manifest: &str, pin: Digest) -> Result<inputs::Inputs, &'static str> {
    inputs::load(manifest.as_bytes(), pin, PINS, |bytes| Ok(hash(bytes)))
}

fn check_at(bytes: &[u8], venue: &str, manifest: &str) -> Result<Decision, &'static str> {
    let pin = hash(manifest.as_bytes());
    validate(bytes, REVISION, venue, pin, &Sanitizer::default(), || {
        load(manifest, pin)
    })
}

fn check_base(bytes: &[u8]) -> Result<Decision, &'static str> {
    check_at(bytes, BASE_VENUE, &global_manifest())
}

#[test]
fn refusal_cannot_publish_hardlink_observation() {
    let mut body = records();
    body.insert(0, "base_export_hardlink=measured-perl-pair".to_owned());
    assert!(check(frame(&body, REVISION, VENUE).as_bytes()).is_err());
}

#[test]
fn verifier_diagnostics_cannot_publish_on_base_or_save_only() {
    let base = qualifying_base(BASE_VENUE, Arch::Amd64);
    let mut save_only = identity(VENUE, Arch::Amd64);
    change(&mut save_only, "first_push_result", "save_only");
    save_only.extend(["image_launch=save_only", "decision=inconclusive"].map(str::to_owned));
    for (venue, body, expected) in [
        (BASE_VENUE, base, Decision::Qualify),
        (VENUE, save_only, Decision::Inconclusive),
    ] {
        let check = |body: &[String]| {
            check_at(
                frame(body, REVISION, venue).as_bytes(),
                venue,
                &global_manifest(),
            )
        };
        assert_eq!(check(&body), Ok(expected), "{venue}");
        for row in [
            "base_verifier_config_mismatch=stopped User",
            "base_verifier_stdin_once=false",
        ] {
            let mut changed = body.clone();
            changed.insert(0, row.to_owned());
            assert_eq!(
                check(&changed),
                Err("base verifier diagnostic"),
                "{venue}: {row}"
            );
        }
    }
}

fn verifier_refusal(rows: &[&str]) -> Vec<String> {
    let mut body = records();
    body.retain(|line| !line.starts_with("identity_refusal="));
    change(&mut body, "decision", "reject");
    body.splice(0..0, rows.iter().map(|row| (*row).to_owned()));
    body
}

#[test]
fn verifier_classification_requires_the_stopped_refusal_and_exact_label() {
    const CLASS: &str = "base_verifier_stdin_once=false";
    const MISMATCH: &str = "base_verifier_config_mismatch=stopped StdinOnce";
    const REFUSAL: &str = "identity_refusal=reject verifier configuration";
    let check =
        |rows: &[&str]| check_base(frame(&verifier_refusal(rows), REVISION, BASE_VENUE).as_bytes());
    assert_eq!(check(&[REFUSAL, MISMATCH, CLASS]), Ok(Decision::Reject));
    for (case, rows) in [
        ("duplicate-class", &[REFUSAL, MISMATCH, CLASS, CLASS][..]),
        (
            "conflicting-class",
            &[REFUSAL, MISMATCH, CLASS, "base_verifier_stdin_once=null"],
        ),
        (
            "unlisted-class",
            &[REFUSAL, MISMATCH, "base_verifier_stdin_once=true"],
        ),
        (
            "inexact-refusal",
            &[
                "identity_refusal=reject verifier configuration changed",
                MISMATCH,
                CLASS,
            ],
        ),
        ("missing-mismatch", &[REFUSAL, CLASS]),
        ("duplicate-mismatch", &[REFUSAL, MISMATCH, MISMATCH, CLASS]),
        (
            "running",
            &[
                REFUSAL,
                "base_verifier_config_mismatch=running StdinOnce",
                CLASS,
            ],
        ),
        (
            "near-match",
            &[
                REFUSAL,
                "base_verifier_config_mismatch=stopped NotStdinOnce",
                CLASS,
            ],
        ),
        (
            "also-verified",
            &[
                REFUSAL,
                MISMATCH,
                CLASS,
                "base_verifier=checked stopped then running",
            ],
        ),
        ("missing-class", &[REFUSAL, MISMATCH]),
        (
            "missing-class-among-fields",
            &[
                REFUSAL,
                "base_verifier_config_mismatch=stopped User,StdinOnce,Tty",
            ],
        ),
        (
            "missing-class-after-another-mismatch",
            &[
                REFUSAL,
                "base_verifier_config_mismatch=stopped User",
                MISMATCH,
            ],
        ),
    ] {
        assert_eq!(check(rows), Err("base verifier diagnostic"), "{case}");
    }
    for (case, rows) in [
        ("missing-refusal", &[MISMATCH, CLASS][..]),
        ("duplicate-refusal", &[REFUSAL, REFUSAL, MISMATCH, CLASS]),
    ] {
        assert_eq!(check(rows), Err("frame singleton"), "{case}");
    }

    let mut inconclusive = verifier_refusal(&[MISMATCH, CLASS]);
    inconclusive.insert(
        0,
        "identity_refusal=inconclusive verifier configuration".to_owned(),
    );
    change(&mut inconclusive, "decision", "inconclusive");
    assert_eq!(
        check_base(frame(&inconclusive, REVISION, BASE_VENUE).as_bytes()),
        Err("base verifier diagnostic")
    );

    let mut wrong_result = verifier_refusal(&[REFUSAL, MISMATCH, CLASS]);
    change(&mut wrong_result, "first_push_result", "base");
    assert_eq!(
        check_base(frame(&wrong_result, REVISION, BASE_VENUE).as_bytes()),
        Err("frame decision")
    );
}

#[test]
fn verifier_classification_requires_a_verified_manifest() {
    let mut body = verifier_refusal(&[
        "identity_refusal=reject verifier configuration",
        "base_verifier_config_mismatch=stopped StdinOnce",
        "base_verifier_stdin_once=false",
    ]);
    let check = |body: &[String]| check_base(frame(body, REVISION, BASE_VENUE).as_bytes());
    assert_eq!(check(&body), Ok(Decision::Reject));

    change(&mut body, "closure_packet_status", "not_checked");
    change(&mut body, "closure_packet_sha256", "not_checked");
    for input in ["mismatch", "unavailable", "invalid", "not_checked"] {
        change(&mut body, "input_manifest_check", input);
        assert_eq!(check(&body), Err("base verifier diagnostic"), "{input}");
    }
}

#[test]
fn publication_requires_one_fixed_mismatch_for_a_configuration_refusal() {
    let check =
        |rows: &[&str]| check_base(frame(&verifier_refusal(rows), REVISION, BASE_VENUE).as_bytes());
    let refusal = "identity_refusal=reject verifier configuration";
    let user = "base_verifier_config_mismatch=stopped User";
    for rows in [
        &[
            refusal,
            "base_verifier_config_mismatch=stopped NotStdinOnce",
        ][..],
        &[refusal, "base_verifier_config_mismatch=unknown User"],
        &[refusal, "base_verifier_config_mismatch=running User,"],
        &[refusal, "base_verifier_config_mismatch=stopped User,User"],
        &[refusal, user, user],
        &[refusal],
        &[refusal, user, "base_verifier=checked stopped then running"],
        &["identity_refusal=reject verifier identity", user],
        &[
            "identity_refusal=reject verifier isolation",
            "base_verifier_stdin_once=false",
        ],
        &[
            refusal,
            "base_verifier_config_mismatch=stopped StdinOnce,unknown",
            "base_verifier_stdin_once=false",
        ],
    ] {
        assert_eq!(check(rows), Err("base verifier diagnostic"), "{rows:?}");
    }
}

#[test]
fn verifier_diagnostics_allow_valid_reject_frames() {
    for rows in [
        &[
            "base_verifier_config_mismatch=stopped User,StdinOnce,Tty",
            "base_verifier_stdin_once=false",
        ][..],
        &["base_verifier_config_mismatch=running StdinOnce"],
        &["base_verifier_config_mismatch=stopped User"],
    ] {
        let mut body = verifier_refusal(rows);
        body.insert(
            0,
            "identity_refusal=reject verifier configuration".to_owned(),
        );
        assert_eq!(
            check_base(frame(&body, REVISION, BASE_VENUE).as_bytes()),
            Ok(Decision::Reject),
            "{rows:?}"
        );
    }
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
                &Sanitizer::default(),
                || panic!("invalid header or pin loaded inputs"),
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

fn identity(venue: &str, arch: Arch) -> Vec<String> {
    identity_for(venue, arch, &load(&global_manifest(), expected()).unwrap())
}

fn identity_for(venue: &str, arch: Arch, packet: &inputs::Inputs) -> Vec<String> {
    let mut body = records();
    change(
        &mut body,
        "input_manifest_sha256",
        &packet.digest.to_string(),
    );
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
    let (selector, image) = packet.select(venue, arch).unwrap();
    let id = match selector.id_mode {
        inputs::IdMode::Config => image.config_digest,
        inputs::IdMode::Manifest => image.manifest,
    };
    for (key, value) in [
        ("client_version", selector.client.clone()),
        ("server_version", selector.server.clone()),
        ("engine_driver", selector.driver.clone()),
        (
            "engine_store_discriminator",
            selector
                .discriminator
                .as_ref()
                .map_or("absent".to_owned(), |v| format!("present {v}")),
        ),
        ("identity_platform", format!("linux/{}", arch.debian())),
    ] {
        change(&mut body, key, &value);
    }
    body.extend([
        format!("input_manifest={REPOSITORY}@sha256:{}", image.manifest),
        format!("original_pin_digest={}", packet.pins_digest),
        format!("pinned_index_digest={}", packet.image_index),
        format!("pinned_config_digest={}", image.config_digest),
        format!("cold_inspect_id=sha256:{id}"),
        format!("warm_inspect_id=sha256:{id}"),
        format!("cold_saved_descriptor_digest={}", image.manifest),
        format!("warm_saved_descriptor_digest={}", image.manifest),
    ]);
    body
}

fn qualifying_base(venue: &str, arch: Arch) -> Vec<String> {
    qualifying_base_for(venue, arch, &load(&global_manifest(), expected()).unwrap())
}

fn qualifying_base_for(venue: &str, arch: Arch, packet: &inputs::Inputs) -> Vec<String> {
    let mut body = identity_for(venue, arch, packet);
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
    let (_, image) = packet.select(venue, arch).unwrap();
    let base = &image.base;
    for (key, values) in base_inventory(&base.tools, &base.keyrings, &base.rows) {
        body.extend(values.into_iter().map(|value| format!("{key}={value}")));
    }
    body.push(format!(
        "base_status={} bytes {}",
        base.status.bytes,
        base.status.digest.unwrap()
    ));
    body.push("decision=qualify".to_owned());
    body
}

#[test]
fn qualification_refuses_missing_apt_inputs_with_complete_inventory() {
    let partial = missing_apt_inputs();
    let packet = load(&partial, hash(partial.as_bytes())).unwrap();
    let body = qualifying_base_for(BASE_VENUE, Arch::Amd64, &packet);
    assert_eq!(
        check_at(
            frame(&body, REVISION, BASE_VENUE).as_bytes(),
            BASE_VENUE,
            &partial
        ),
        Err("base evidence")
    );
}

#[test]
fn qualification_requires_completed_base_and_cleanup() {
    let body = qualifying_base(BASE_VENUE, Arch::Amd64);
    assert_eq!(
        check_base(frame(&body, REVISION, BASE_VENUE).as_bytes()),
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
            check_base(frame(&change_body, REVISION, BASE_VENUE).as_bytes()),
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
            check_base(frame(&changed, REVISION, BASE_VENUE).as_bytes()),
            Err("base evidence"),
            "{key}"
        );
    }
}

#[test]
fn qualification_matches_each_base_inventory_as_a_set() {
    let body = qualifying_base(BASE_VENUE, Arch::Amd64);
    let check = |body: &[String]| check_base(frame(body, REVISION, BASE_VENUE).as_bytes());
    for prefix in ["base_tool=", "base_keyring=", "base_package="] {
        let mut positions = body
            .iter()
            .enumerate()
            .filter_map(|(i, row)| row.starts_with(prefix).then_some(i));
        let first = positions.next().unwrap();
        let second = positions.next().unwrap();
        let mut changed = body.clone();
        changed.swap(first, second);
        assert_eq!(check(&changed), Ok(Decision::Qualify), "{prefix} reordered");
        changed[first] = changed[second].clone();
        assert_eq!(
            check(&changed),
            Err("base evidence"),
            "{prefix} duplicate replaces omission"
        );
        changed[first] = format!("{}0", body[first]);
        assert_eq!(
            check(&changed),
            Err("base evidence"),
            "{prefix} changed value"
        );
        let mut extra = body.clone();
        extra.insert(first, body[first].clone());
        assert_eq!(
            check(&extra),
            Err("base evidence"),
            "{prefix} extra duplicate"
        );
    }
}

#[test]
fn qualification_requires_the_selected_status_size_and_digest() {
    let body = qualifying_base(BASE_VENUE, Arch::Amd64);
    let status = body
        .iter()
        .find_map(|line| line.strip_prefix("base_status="))
        .unwrap();
    let (size, digest) = status.split_once(" bytes ").unwrap();
    let mut duplicate = body.clone();
    duplicate.insert(0, format!("base_status={status}"));
    assert_eq!(
        check_base(frame(&duplicate, REVISION, BASE_VENUE).as_bytes()),
        Err("frame singleton")
    );
    for value in [
        format!("1 bytes {digest}"),
        format!("{size} bytes {}", hash(b"wrong status")),
    ] {
        let mut changed = body.clone();
        change(&mut changed, "base_status", &value);
        assert_eq!(
            check_base(frame(&changed, REVISION, BASE_VENUE).as_bytes()),
            Err("base evidence"),
            "{value}"
        );
    }
}

#[test]
fn qualification_requires_every_identity_and_base_record() {
    let body = qualifying_base(BASE_VENUE, Arch::Amd64);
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
            check_base(frame(&missing, REVISION, BASE_VENUE).as_bytes()),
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
            check_base(frame(&changed, REVISION, BASE_VENUE).as_bytes()),
            Err(error),
            "{key}"
        );
    }
    let mut contradictory = body.clone();
    contradictory.insert(1, "identity_refusal=reject synthetic".to_owned());
    assert_eq!(
        check_base(frame(&contradictory, REVISION, BASE_VENUE).as_bytes()),
        Err("frame refusal")
    );
}

#[test]
fn save_only_cannot_be_published_as_a_qualified_job() {
    let mut body = identity(VENUE, Arch::Amd64);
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
fn publication_binds_the_observation_to_both_native_base_rows() {
    let global = global_manifest();
    let global_pin = hash(global.as_bytes());
    let pin = hash(PUBLISHED_MANIFEST.as_bytes());
    for (venue, arch) in [(BASE_VENUE, Arch::Amd64), ("ubuntu-26.04-arm", Arch::Arm64)] {
        let mut body = qualifying_base(venue, arch);
        change(&mut body, "input_manifest_sha256", &pin.to_string());
        let check = |body: &[String]| {
            check_at(
                frame(body, REVISION, venue).as_bytes(),
                venue,
                PUBLISHED_MANIFEST,
            )
        };
        assert_eq!(check(&body), Err("base hard-link observation"));
        body.insert(0, format!("{HARDLINK_KEY}={HARDLINK_VALUE}"));
        assert_eq!(check(&body), Ok(Decision::Qualify));
        let bytes = frame(&body, REVISION, venue);
        assert_eq!(
            validate(
                bytes.as_bytes(),
                REVISION,
                venue,
                pin,
                &Sanitizer::default(),
                || load(&global, global_pin)
            ),
            Err("publication manifest pin")
        );
        change(&mut body, HARDLINK_KEY, "other");
        assert_eq!(check(&body), Err("base hard-link observation"));
        change(&mut body, HARDLINK_KEY, HARDLINK_VALUE);
        body.insert(0, format!("{HARDLINK_KEY}={HARDLINK_VALUE}"));
        assert_eq!(check(&body), Err("base hard-link observation"));
        body.remove(0);
        change(&mut body, "input_manifest_sha256", &global_pin.to_string());
        assert_eq!(
            check_at(frame(&body, REVISION, venue).as_bytes(), venue, &global),
            Err("base hard-link observation")
        );
    }
}

#[test]
fn publication_checks_approved_identity_on_base_and_save_only() {
    let global = global_manifest();
    for (venue, mut body) in [
        (BASE_VENUE, qualifying_base(BASE_VENUE, Arch::Amd64)),
        (VENUE, {
            let mut rows = identity(VENUE, Arch::Amd64);
            change(&mut rows, "first_push_result", "save_only");
            rows.extend(["image_launch=save_only", "decision=inconclusive"].map(str::to_owned));
            rows
        }),
    ] {
        let check =
            |body: &[String]| check_at(frame(body, REVISION, venue).as_bytes(), venue, &global);
        assert!(check(&body).is_ok());
        for (key, wrong) in [
            ("client_version", "29.4.3".to_owned()),
            ("server_version", "29.4.3".to_owned()),
            ("engine_driver", "other".to_owned()),
            ("engine_store_discriminator", "present other".to_owned()),
            ("identity_platform", "linux/arm64".to_owned()),
            (
                "input_manifest",
                format!("{REPOSITORY}@sha256:{}", hash(b"wrong image")),
            ),
            (
                "original_pin_digest",
                hash(b"wrong original pin").to_string(),
            ),
            (
                "pinned_index_digest",
                hash(b"wrong image index").to_string(),
            ),
            ("pinned_config_digest", hash(b"wrong config").to_string()),
            ("cold_inspect_id", format!("sha256:{}", hash(b"wrong ID"))),
            ("warm_inspect_id", format!("sha256:{}", hash(b"wrong ID"))),
        ] {
            let mut changed = body.clone();
            change(&mut changed, key, &wrong);
            assert_eq!(check(&changed), Err("identity evidence"), "{venue}: {key}");
        }
        let mut matching_saves = body.clone();
        let other_descriptor = hash(b"different observed descriptor").to_string();
        for key in [
            "cold_saved_descriptor_digest",
            "warm_saved_descriptor_digest",
        ] {
            change(&mut matching_saves, key, &other_descriptor);
        }
        assert_eq!(
            check(&matching_saves),
            if venue == VENUE {
                Ok(Decision::Inconclusive)
            } else {
                Err("identity evidence")
            },
            "{venue}: matching alternate saved descriptors"
        );
        if venue == VENUE {
            change(
                &mut body,
                "input_manifest_sha256",
                &hash(PUBLISHED_MANIFEST.as_bytes()).to_string(),
            );
            let check = |body: &[String]| {
                check_at(
                    frame(body, REVISION, venue).as_bytes(),
                    venue,
                    PUBLISHED_MANIFEST,
                )
            };
            assert_eq!(check(&body), Ok(Decision::Inconclusive));
            body.insert(0, format!("{HARDLINK_KEY}={HARDLINK_VALUE}"));
            assert_eq!(check(&body), Err("base hard-link observation"));
            body.remove(0);
            change(&mut body, "decision", "qualify");
            change(&mut body, "first_push_result", "base");
            assert_eq!(check(&body), Err("frame venue mode"));
        }
    }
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
                &paths,
                || panic!("private frame loaded inputs"),
            ),
            Err("private path"),
            "{value}"
        );
    }
}
