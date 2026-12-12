// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt::Write as _;

use super::*;
use crate::cell::definition::Arch;
use crate::cell::measurement::first_push::REPOSITORY;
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

fn check_rows(body: &[String], venue: &str) -> Result<Decision, &'static str> {
    check_at(
        frame(body, REVISION, venue).as_bytes(),
        venue,
        &global_manifest(),
    )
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

fn completed() -> [(&'static str, Vec<String>, Decision); 2] {
    let packet = load(&global_manifest(), expected()).unwrap();
    let base = qualifying_base_for(BASE_VENUE, Arch::Amd64, &packet);
    let save_only = save_only_for(VENUE, Arch::Amd64, &packet);
    [
        (BASE_VENUE, base, Decision::Qualify),
        (VENUE, save_only, Decision::Inconclusive),
    ]
}

#[test]
fn verifier_diagnostics_cannot_publish_on_base_or_save_only() {
    for (venue, body, expected) in completed() {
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
            validate(
                frame(&body, REVISION, VENUE).as_bytes(),
                REVISION,
                VENUE,
                expected(),
                &Sanitizer::default(),
                || panic!("early {verdict} read inputs")
            ),
            Ok(Decision::Inconclusive)
        );
    }
}

fn save_only_for(venue: &str, arch: Arch, packet: &inputs::Inputs) -> Vec<String> {
    let mut body = identity_for(venue, arch, packet);
    change(&mut body, "first_push_result", "save_only");
    body.extend(["image_launch=save_only", "decision=inconclusive"].map(str::to_owned));
    body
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
            "cold_presence_exit=Some(1)",
            "cold_presence_stdout_bytes=0",
            "cold_presence_stderr_bytes=20",
            "cold_presence_stderr_lines=1",
            "cold_presence_stderr=<nonempty>",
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
    let packet = load(&global_manifest(), expected()).unwrap();
    let mut body = save_only_for(VENUE, Arch::Amd64, &packet);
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
    for (venue, mut body, expected) in completed() {
        let check =
            |body: &[String]| check_at(frame(body, REVISION, venue).as_bytes(), venue, &global);
        assert_eq!(check(&body), Ok(expected));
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
fn verified_results_bind_both_closure_fields_to_the_loaded_packet() {
    let digest = hash(b"closure").to_string();
    let other = hash(b"other closure").to_string();
    for (venue, body, decision) in
        completed()
            .into_iter()
            .chain([(VENUE, records(), Decision::Inconclusive)])
    {
        for (status, alternate) in [("pending", "ready"), ("ready", "pending")] {
            let manifest = global_manifest().replace(
                "\"status\": \"pending\",\n    \"sha256\": null",
                &format!("\"status\": \"{status}\",\n    \"sha256\": \"{digest}\""),
            );
            let mut exact = body.clone();
            change(
                &mut exact,
                "input_manifest_sha256",
                &hash(manifest.as_bytes()).to_string(),
            );
            change(&mut exact, "closure_packet_status", status);
            change(&mut exact, "closure_packet_sha256", &digest);
            let check = |rows: &[String]| {
                check_at(frame(rows, REVISION, venue).as_bytes(), venue, &manifest)
            };
            assert_eq!(check(&exact), Ok(decision), "{venue}: {status}");
            for (key, value) in [
                ("closure_packet_status", alternate),
                ("closure_packet_sha256", &other),
            ] {
                let mut changed = exact.clone();
                change(&mut changed, key, value);
                assert_eq!(
                    check(&changed),
                    Err("frame packet status"),
                    "{venue}: {decision:?} {key}"
                );
            }
        }
        let mut changed = body.clone();
        change(&mut changed, "closure_packet_sha256", &digest);
        assert_eq!(check_rows(&changed, venue), Err("frame packet status"));
    }
}

#[test]
fn verified_refusal_propagates_input_errors_and_checks_the_pin() {
    let bytes = frame(&records(), REVISION, VENUE);
    let paths = Sanitizer::default();
    for error in [
        "publication input files",
        "publication host hash",
        "manifest digest",
        "pins digest",
    ] {
        assert_eq!(
            validate(
                bytes.as_bytes(),
                REVISION,
                VENUE,
                expected(),
                &paths,
                || Err(error)
            ),
            Err(error)
        );
    }
    assert_eq!(
        validate(
            bytes.as_bytes(),
            REVISION,
            VENUE,
            expected(),
            &paths,
            || { load(PUBLISHED_MANIFEST, hash(PUBLISHED_MANIFEST.as_bytes())) }
        ),
        Err("publication manifest pin")
    );
}

fn verifier_stage_refusals() -> Vec<(String, Vec<String>, Decision)> {
    let mut cases = Vec::new();
    for reason in [
        "verifier ID",
        "verifier identity",
        "verifier isolation",
        "verifier journal",
        "create base verifier",
        "inspect stopped base verifier",
        "start base verifier",
        "inspect running base verifier",
    ] {
        for (verdict, decision) in [
            ("reject", Decision::Reject),
            ("inconclusive", Decision::Inconclusive),
        ] {
            let refusal = format!("{verdict} {reason}");
            let mut body = verifier_refusal(&[&format!("identity_refusal={refusal}")]);
            change(&mut body, "decision", verdict);
            cases.push((refusal, body, decision));
        }
    }
    for stage in ["stopped", "running"] {
        cases.push((
            format!("{stage} configuration"),
            verifier_refusal(&[
                "identity_refusal=reject verifier configuration",
                &format!("base_verifier_config_mismatch={stage} User"),
            ]),
            Decision::Reject,
        ));
    }
    cases
}

#[test]
fn verifier_stage_refusals_require_base_capability() {
    for (case, body, decision) in verifier_stage_refusals() {
        assert_eq!(check_rows(&body, BASE_VENUE), Ok(decision), "{case}");
        for venue in [VENUE, "ubuntu-24.04-arm"] {
            assert_eq!(
                check_rows(&body, venue),
                Err("frame venue mode"),
                "{case} on {venue}"
            );
        }
    }
}

#[test]
fn verifier_stage_refusals_require_verified_input() {
    for (case, mut body, _) in verifier_stage_refusals() {
        for key in [
            "input_manifest_check",
            "closure_packet_status",
            "closure_packet_sha256",
        ] {
            change(&mut body, key, "not_checked");
        }
        assert_eq!(
            check_rows(&body, BASE_VENUE),
            Err("base verifier diagnostic"),
            "{case}"
        );
    }
}

#[test]
fn verifier_refusals_require_a_selected_base_venue() {
    let manifest = inputs::tests::MANIFEST;
    let (head, selector) = manifest.split_once(r#""client_version":"28.0.4""#).unwrap();
    let (_, tail) = selector
        .split_once(r#""saved_descriptor_digest":null"#)
        .unwrap();
    let pending = format!(
        r#"{head}"client_version":"MISSING","server_version":"MISSING","driver":"MISSING","driver_status":"MISSING","id_mode":"MISSING","save_form":"oci-single-with-docker-manifest-ustar","descriptor_platform":"MISSING","repository_rule":"debian-docker-hub-v5","mode":"MISSING","saved_descriptor_digest":"MISSING"{tail}"#
    );
    for row in [
        "base_verifier_config_mismatch=stopped User",
        "base_verifier_config_mismatch=running User",
    ] {
        let mut body = verifier_refusal(&["identity_refusal=reject verifier configuration", row]);
        assert_eq!(
            check_base(frame(&body, REVISION, BASE_VENUE).as_bytes()),
            Ok(Decision::Reject)
        );
        let bytes = frame(&body, REVISION, VENUE);
        assert_eq!(check(bytes.as_bytes()), Err("frame venue mode"), "{row}");
        assert_eq!(
            validate(
                bytes.as_bytes(),
                REVISION,
                VENUE,
                expected(),
                &Sanitizer::default(),
                || { load(PUBLISHED_MANIFEST, hash(PUBLISHED_MANIFEST.as_bytes())) }
            ),
            Err("publication manifest pin")
        );
        change(
            &mut body,
            "input_manifest_sha256",
            &hash(pending.as_bytes()).to_string(),
        );
        assert_eq!(
            check_at(frame(&body, REVISION, VENUE).as_bytes(), VENUE, &pending),
            Err("approved venue selector")
        );
    }
}

#[test]
fn completed_frames_compare_the_published_image_reference() {
    let mut paths = Sanitizer::default();
    paths.add_path(Path::new("/library/debian"), "<private>");
    for (venue, mut body, decision) in completed() {
        let check = |body: &[String]| {
            validate(
                frame(body, REVISION, venue).as_bytes(),
                REVISION,
                venue,
                expected(),
                &paths,
                || load(&global_manifest(), expected()),
            )
        };
        for row in &mut body {
            *row = row.replace("/library/debian", "<private>");
        }
        assert_eq!(check(&body), Ok(decision), "{venue}");
        change(
            &mut body,
            "input_manifest",
            "docker.io<private>@sha256:other",
        );
        assert_eq!(check(&body), Err("identity evidence"), "{venue}");
    }
}

#[test]
fn qualification_compares_the_complete_published_discriminator() {
    for (value, path, published) in [
        (
            "store/private-name",
            "/private-name",
            "present store<private>",
        ),
        (
            "store/private-name",
            "present store/private-name",
            "<private>",
        ),
        ("store-é", "/private-name", r"present store-\u{e9}"),
    ] {
        let manifest = global_manifest().replace("io.containerd.snapshotter.v1", value);
        let pin = hash(manifest.as_bytes());
        let packet = load(&manifest, pin).unwrap();
        let mut body = qualifying_base_for(BASE_VENUE, Arch::Amd64, &packet);
        let mut paths = Sanitizer::default();
        paths.add_path(Path::new(path), "<private>");
        let check = |body: &[String]| {
            validate(
                frame(body, REVISION, BASE_VENUE).as_bytes(),
                REVISION,
                BASE_VENUE,
                pin,
                &paths,
                || load(&manifest, pin),
            )
        };
        change(&mut body, "engine_store_discriminator", published);
        assert_eq!(check(&body), Ok(Decision::Qualify), "{value}");
        change(&mut body, "engine_store_discriminator", "present other");
        assert_eq!(check(&body), Err("identity evidence"));
    }
}

#[test]
fn qualification_preserves_inventory_multiplicity_and_rejects_redaction_collisions() {
    let original = qualifying_base(BASE_VENUE, Arch::Amd64);
    let mut paths = Sanitizer::default();
    let first = "etc/apt/keyrings";
    let second = "usr/share/keyrings";
    paths.add_path(Path::new(first), "<private>");
    let check = |body: &[String], paths: &Sanitizer| {
        validate(
            frame(body, REVISION, BASE_VENUE).as_bytes(),
            REVISION,
            BASE_VENUE,
            expected(),
            paths,
            || load(&global_manifest(), expected()),
        )
    };
    assert_eq!(check(&original, &paths), Err("private path"));
    let mut body: Vec<_> = original
        .iter()
        .map(|row| row.replace(first, "<private>"))
        .collect();
    assert_eq!(check(&body, &paths), Ok(Decision::Qualify));
    let index = body
        .iter()
        .position(|row| row == "base_keyring=<private> directory")
        .unwrap();
    let mut changed = body.clone();
    changed[index].push('x');
    assert_eq!(check(&changed, &paths), Err("base evidence"));
    let mut duplicate = body.clone();
    duplicate.insert(index, body[index].clone());
    assert_eq!(check(&duplicate, &paths), Err("base evidence"));
    paths.add_path(Path::new(second), "<private>");
    for row in &mut body {
        *row = row.replace(second, "<private>");
    }
    assert_eq!(
        body.iter()
            .filter(|row| row.as_str() == "base_keyring=<private> directory")
            .count(),
        2
    );
    assert_eq!(check(&body, &paths), Err("base evidence"));
}

#[test]
fn engine_namespace_reserves_every_key_except_the_three_identity_fields() {
    let mut refusal = records();
    refusal.splice(
        0..0,
        [
            "engine_driver=overlay2".to_owned(),
            "engine_driver_status_shape=pairs".to_owned(),
            "engine_store_discriminator=absent".to_owned(),
        ],
    );
    for (venue, body, expected) in
        completed()
            .into_iter()
            .chain([(VENUE, refusal, Decision::Inconclusive)])
    {
        assert_eq!(check_rows(&body, venue), Ok(expected));
        for key in [
            "engine_1x_stderr",
            "engine_9",
            "engine_abc",
            "engine_",
            "engine_driverx",
        ] {
            let mut changed = body.clone();
            changed.insert(0, format!("{key}=untrusted text"));
            assert_eq!(
                check_rows(&changed, venue),
                Err("engine diagnostic"),
                "{venue} {key}"
            );
        }
    }
}

#[test]
fn refusal_diagnostics_accept_only_fixed_values_in_both_namespaces() {
    let mut body = records();
    for row in [
        "engine_0_step_exit=Some(-2147483648)",
        "engine_0001_multi_word_step_exit=Some(2147483647)",
        "engine_999999999999999999999999_step_exit=None",
        "engine_1_step_stdout_bytes=0002",
        "engine_1_step_stderr_bytes=withheld",
        "engine_1_step_stderr_lines=unavailable",
        "engine_1_step_stderr=<withheld>",
        "engine_2_step_stderr=<empty>",
        "engine_3_step_stderr=<unavailable>",
        "cold_presence_stderr=<nonempty>",
    ] {
        body.insert(0, row.to_owned());
    }
    assert_eq!(
        check(frame(&body, REVISION, VENUE).as_bytes()),
        Ok(Decision::Inconclusive)
    );
    for row in [
        "engine_1_step_exit=canary",
        "engine_1_step_exit=Some(01)",
        "engine_1_step_exit=Some(+1)",
        "engine_1_step_exit=Some(-0)",
        "engine_1_step_exit=Some(2147483648)",
        "engine_1_step_stdout_bytes=1canary",
        "engine_1_step_stderr_lines=-1",
        "engine_1_step_stderr_bytes=",
        "engine_1_step_stderr=canary",
        "engine_1_step_stderr_preview=<empty>",
        "engine_1__stderr=<empty>",
        "engine_1_exit=None",
        "engine_01_step_stderr=canary",
        "engine_999999999999999999999999_step_stderr=canary",
        "cold_presence_exit=canary",
        "cold_presence_note=canary",
        "cold_presence_step_stderr=<empty>",
        "cold_presence_stderr_bytes=canary",
        "cold_presence_stderr=<other>",
        "cold_presence_stderr=Error: No such image",
    ] {
        let mut changed = body.clone();
        changed.insert(0, row.to_owned());
        assert_eq!(
            check(frame(&changed, REVISION, VENUE).as_bytes()),
            Err("engine diagnostic"),
            "{row}"
        );
    }
}

#[test]
fn completed_frames_exclude_all_numbered_diagnostics() {
    for (venue, body, _) in completed() {
        for rows in [
            &["engine_1_step_exit=Some(1)"][..],
            &["engine_01_step_exit=None"],
            &["engine_1_step_exit=Some(0)"],
            &["engine_1_step_exit=Some(0)", "engine_1_step_exit=Some(2)"],
            &["engine_999999999999999999999999_step_stdout_bytes=1"],
            &["engine_1_step_stderr=<empty>"],
            &["cold_presence_note=canary"],
        ] {
            let mut changed = body.clone();
            changed.splice(0..0, rows.iter().map(|s| (*s).to_owned()));
            assert_eq!(
                check_rows(&changed, venue),
                Err("engine diagnostic"),
                "{venue}: {rows:?}"
            );
        }
    }
}

#[test]
fn completed_frames_require_each_cold_row_once() {
    for (venue, body, _) in completed() {
        for key in [
            "cold_presence",
            "cold_presence_exit",
            "cold_presence_stdout_bytes",
            "cold_presence_stderr_bytes",
            "cold_presence_stderr_lines",
            "cold_presence_stderr",
        ] {
            let mut changed = body.clone();
            let position = changed
                .iter()
                .position(|row| row.starts_with(&format!("{key}=")))
                .unwrap();
            let row = changed.remove(position);
            assert_eq!(
                check_rows(&changed, venue),
                Err("frame singleton"),
                "{venue}: missing {key}"
            );
            changed.splice(0..0, [row.clone(), row]);
            assert_eq!(
                check_rows(&changed, venue),
                Err("frame singleton"),
                "{venue}: duplicate {key}"
            );
        }
    }
}

#[test]
fn completion_requires_consistent_cold_counts_and_classification() {
    for (venue, body, _) in completed() {
        for (key, value) in [
            ("cold_presence_exit", "Some(0)"),
            ("cold_presence_exit", "None"),
            ("cold_presence_stdout_bytes", "2"),
            ("cold_presence_stdout_bytes", "withheld"),
            ("cold_presence_stderr_bytes", "0"),
            ("cold_presence_stderr_bytes", "1400"),
            ("cold_presence_stderr_bytes", "18446744073709551616"),
            ("cold_presence_stderr_lines", "2"),
            ("cold_presence_stderr", "<empty>"),
            ("cold_presence_stderr", "<unavailable>"),
            ("cold_presence_stderr", "<withheld>"),
            (
                "cold_presence_stderr",
                "Error response from daemon: No such image",
            ),
            ("cold_presence_stderr", "Error: No such other"),
        ] {
            let mut changed = body.clone();
            change(&mut changed, key, value);
            assert_eq!(
                check_rows(&changed, venue),
                Err("engine diagnostic"),
                "{venue}: {key}={value}"
            );
        }
    }
}

#[test]
fn completed_cold_absence_binds_legacy_spelling_and_length_to_the_selected_image() {
    let manifest = global_manifest();
    let packet = load(&manifest, expected()).unwrap();
    for (venue, arch) in inputs::VENUES {
        let (selector, image) = packet.select(venue, arch).unwrap();
        let (mut body, decision) = if selector.save_only {
            (save_only_for(venue, arch, &packet), Decision::Inconclusive)
        } else {
            (qualifying_base_for(venue, arch, &packet), Decision::Qualify)
        };
        let check =
            |rows: &[String]| check_at(frame(rows, REVISION, venue).as_bytes(), venue, &manifest);
        for prefix in [
            "Error: No such image",
            "Error response from daemon: No such image",
        ] {
            for suffix in [
                String::new(),
                format!(": debian@sha256:{}", image.manifest),
                format!(": docker.io/library/debian@sha256:{}", image.manifest),
            ] {
                let spelling = format!("{prefix}{suffix}");
                assert!(spelling.len() < 256);
                for lf in [0, 1] {
                    change(&mut body, "cold_presence_stdout_bytes", &lf.to_string());
                    change(
                        &mut body,
                        "cold_presence_stderr_bytes",
                        &(spelling.len() + lf).to_string(),
                    );
                    for value in [spelling.as_str(), "<nonempty>"] {
                        change(&mut body, "cold_presence_stderr", value);
                        assert_eq!(check(&body), Ok(decision), "{venue}: {value}, LF={lf}");
                    }
                }
                change(&mut body, "cold_presence_stderr", &spelling);
                let other_length = if spelling.len() == 20 { "41" } else { "20" };
                change(&mut body, "cold_presence_stderr_bytes", other_length);
                assert_eq!(
                    check(&body),
                    Err("engine diagnostic"),
                    "{venue}: {spelling}"
                );
                if !suffix.is_empty() {
                    change(
                        &mut body,
                        "cold_presence_stderr_bytes",
                        &spelling.len().to_string(),
                    );
                    let wrong =
                        spelling.replace(&image.manifest.to_string(), &hash(b"other").to_string());
                    change(&mut body, "cold_presence_stderr", &wrong);
                    assert_eq!(
                        check(&body),
                        Err("engine diagnostic"),
                        "{venue}: other digest"
                    );
                }
            }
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
