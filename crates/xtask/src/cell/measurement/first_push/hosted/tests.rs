// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use super::fresh::tests::{
    ReplayFault as Fault, VERIFIER, VIEW, approved_replay, assert_verifier_rows,
};
use super::*;
use crate::cell::{
    measurement::first_push::inputs::tests::{
        EXPECTED, MANIFEST as FIXTURE, PINS as FIXTURE_PINS, hash, missing_apt_inputs,
    },
    runtime::tests::FakeRun,
};

const REV: &str = "1234567890abcdef1234567890abcdef12345678";
const VENUE: &str = "ubuntu-24.04";

fn job(root: &Path, expected: Digest) -> Job<'_> {
    let stage = root.join("host-stage");
    state::private_dir_builder().create(&stage).unwrap();
    Job {
        root,
        stage,
        revision: REV.to_owned(),
        venue: VENUE.to_owned(),
        expected,
    }
}

fn output(job: &Job<'_>, file: &Path) -> Evidence {
    let mut output = Evidence::begin(
        private_file(file).unwrap(),
        &job.revision,
        &job.venue,
        job.paths(),
    )
    .unwrap();
    announce(&mut output, job.expected).unwrap();
    output
}

fn put_inputs(root: &Path, manifest: &[u8], pins: &[u8]) {
    for (name, bytes) in [(MANIFEST, manifest), (PINS, pins)] {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
}

fn check_capture(job: &Job<'_>, bytes: &[u8]) -> Result<Decision, &'static str> {
    evidence::first_push::validate(bytes, REV, &job.venue, job.expected, &job.paths(), || {
        let (manifest, pins) = read_inputs(job.root).map_err(|_| "publication input files")?;
        inputs::load(&manifest, job.expected, &pins, |b| Ok(hash(b)))
    })
}

#[test]
fn hosted_measured_pair_is_published_only_after_all_following_checks() {
    use inputs::tests::{PUBLISHED_MANIFEST, global_manifest};

    let global = global_manifest();
    for (label, fault, expected) in [
        ("qualified", Fault::None, Decision::Qualify),
        ("strict", Fault::None, Decision::Reject),
        ("base", Fault::Base, Decision::Reject),
        ("verifier", Fault::Verifier, Decision::Inconclusive),
        ("apt-exec", Fault::AptExec, Decision::Reject),
        ("query-row", Fault::QueryRow, Decision::Reject),
        (
            "stopped-config",
            Fault::VerifierConfig(false),
            Decision::Reject,
        ),
        (
            "running-config",
            Fault::VerifierConfig(true),
            Decision::Reject,
        ),
        ("ownership", Fault::IdentityCleanup, Decision::Inconclusive),
        ("scratch", Fault::None, Decision::Inconclusive),
    ]
    .into_iter()
    .chain(stdin_once_replay_faults().map(|(label, fault)| (label, fault, Decision::Reject)))
    {
        let manifest = if label == "strict" {
            &global
        } else {
            PUBLISHED_MANIFEST
        };
        replay_pair(label, manifest, fault, expected);
    }
}

#[test]
fn hosted_commands_publish_roles_for_engine_supplied_ids() {
    let frame = replay_pair(
        "object-roles",
        inputs::tests::PUBLISHED_MANIFEST,
        Fault::None,
        Decision::Qualify,
    );
    assert_command_roles(&frame, 5);
}

#[test]
fn hosted_commands_hide_ids_even_when_the_inspection_refuses_identity() {
    for (label, fault, reason, steps) in [
        ("view-identity", Fault::ViewIdentity, "container ID", 1),
        (
            "verifier-identity",
            Fault::VerifierIdentity,
            "verifier identity",
            3,
        ),
    ] {
        let frame = replay_pair(
            label,
            inputs::tests::PUBLISHED_MANIFEST,
            fault,
            Decision::Reject,
        );
        assert!(
            frame
                .lines()
                .any(|row| row == format!("identity_refusal=reject {reason}"))
        );
        assert_command_roles(&frame, steps);
    }
}

#[track_caller]
fn assert_command_roles(frame: &str, steps: usize) {
    assert!(!frame.contains(VIEW));
    assert!(!frame.contains(VERIFIER));
    for (name, role) in [
        ("inspect verified stopped view", "<stopped-view-id>"),
        ("export checked stopped base", "<stopped-view-id>"),
        ("inspect stopped base verifier", "<verifier-id>"),
        ("start base verifier", "<verifier-id>"),
        ("inspect running base verifier", "<verifier-id>"),
    ]
    .into_iter()
    .take(steps)
    {
        let prefix = format!("command={name:?} argv=");
        assert!(
            frame
                .lines()
                .any(|row| row.starts_with(&prefix) && row.contains(role)),
            "{name}"
        );
    }
}

#[test]
fn hosted_named_absence_discharges_ownership_but_refuses_completion() {
    let frame = replay_pair(
        "gone",
        inputs::tests::PUBLISHED_MANIFEST,
        Fault::ImageAbsent,
        Decision::Inconclusive,
    );
    for row in [
        "identity_cleanup=pass",
        "scratch_cleanup=pass",
        "identity_refusal=inconclusive engine step",
        "first_push_result=refused",
        "decision=inconclusive",
        "engine_21_remove_image_exit=Some(1)",
        "engine_21_remove_image_stderr=<nonempty>",
    ] {
        assert_eq!(
            frame.lines().filter(|line| *line == row).count(),
            1,
            "{row}"
        );
    }
    assert!(!frame.contains("base_export_hardlink="));
    assert!(!frame.contains("No such image"));
}

#[test]
fn hosted_inventory_redacted_by_job_paths_still_qualifies() {
    let frame = replay_pair(
        "redacted",
        inputs::tests::PUBLISHED_MANIFEST,
        Fault::None,
        Decision::Qualify,
    );
    assert!(
        frame
            .lines()
            .any(|line| line == "base_keyring=etc<private-workspace> directory")
    );
    assert!(!frame.contains("/apt/keyrings"));
}

#[test]
fn hosted_start_and_inspect_and_removal_withhold_engine_text() {
    for (label, fault, key, code, canary) in [
        (
            "start",
            Fault::Start,
            "engine_14_start_base_verifier",
            7,
            "fixture start error",
        ),
        (
            "inspect",
            Fault::Verifier,
            "engine_13_inspect_stopped_base_verifier",
            1,
            "fixture verifier error",
        ),
        (
            "removal",
            Fault::IdentityCleanup,
            "engine_19_remove_container",
            1,
            "fixture removal error",
        ),
    ] {
        let frame = replay_pair(
            label,
            inputs::tests::PUBLISHED_MANIFEST,
            fault,
            Decision::Inconclusive,
        );
        assert_public_failure(&frame, key, code, 0, canary.len(), 1);
        assert!(!frame.contains(canary));
    }
}

#[track_caller]
fn replay_pair(label: &str, manifest: &str, fault: Fault, expected: Decision) -> String {
    let root = crate::fixture::test_dir(&format!("hosted-pair-{label}")).unwrap();
    let pin = hash(manifest.as_bytes());
    let mut job = job(&root, pin);
    job.venue = "ubuntu-26.04".to_owned();
    if label == "redacted" {
        job.root = Path::new("/apt/keyrings");
    }
    let scratch = job.stage.join("measurement");
    state::private_dir_builder().create(&scratch).unwrap();
    let packet = || inputs::load(manifest.as_bytes(), pin, FIXTURE_PINS, |b| Ok(hash(b)));
    let inputs = packet().unwrap();
    let (venue, image) = inputs.select(&job.venue, Arch::Amd64).unwrap();
    let (run, fake_hash) = approved_replay(venue, image, fault);
    let capture = root.join(CAPTURE);
    let (output, result, preserve) = run_packet(
        output(&job, &capture),
        &job,
        &scratch,
        &fake_hash,
        || Ok(hash(b"abc")),
        (Some(Arch::Amd64), || {
            Ok((manifest.as_bytes(), FIXTURE_PINS))
        }),
        || Ok(run),
    );
    assert_eq!(
        preserve,
        fault == Fault::IdentityCleanup,
        "{label}: {result:?}"
    );
    if preserve {
        assert!(
            RunDir::latest(&scratch)
                .unwrap()
                .unwrap()
                .root
                .join("state.txt")
                .is_file()
        );
    }
    if label == "gone" {
        assert_eq!(
            result.as_ref().err(),
            Some(&Refusal::Missing("engine step"))
        );
        assert_eq!(RunDir::latest(&scratch).unwrap(), None);
    }
    if label == "scratch" {
        // Plant a filesystem failure at the cleanup seam.
        fs::remove_dir_all(&scratch).unwrap();
    }
    let decision = finish(output, result, clean_scratch(&scratch, preserve));
    assert_eq!(decision, Ok(expected), "{label}");
    let frame = fs::read_to_string(capture).unwrap();
    assert_hosted_pair_frame(label, &frame, expected);
    assert_eq!(
        evidence::first_push::validate(
            frame.as_bytes(),
            REV,
            &job.venue,
            pin,
            &job.paths(),
            packet
        ),
        Ok(expected),
        "{label}"
    );
    fs::remove_dir_all(root).unwrap();
    frame
}

fn stdin_once_replay_faults() -> [(&'static str, Fault); 6] {
    [
        ("stdin-false", false, r#""StdinOnce":false,"#, false),
        ("stdin-absent", false, "", false),
        ("stdin-null", false, r#""StdinOnce":null,"#, false),
        (
            "stdin-other",
            false,
            r#""StdinOnce":{"fixture-untrusted":"fixture-untrusted"},"#,
            false,
        ),
        ("stdin-among-fields", false, r#""StdinOnce":false,"#, true),
        ("stdin-running", true, r#""StdinOnce":false,"#, false),
    ]
    .map(|(label, running, replacement, other_fields)| {
        (
            label,
            Fault::VerifierStdinOnce {
                running,
                replacement,
                other_fields,
            },
        )
    })
}

#[track_caller]
fn assert_hosted_pair_frame(label: &str, frame: &str, decision: Decision) {
    let (expected_config, expected_classification) = match label {
        "stopped-config" => (Some("stopped User"), None),
        "running-config" => (Some("running User"), None),
        "stdin-false" => (Some("stopped StdinOnce"), Some("false")),
        "stdin-absent" => (Some("stopped StdinOnce"), Some("absent")),
        "stdin-null" => (Some("stopped StdinOnce"), Some("null")),
        "stdin-other" => (Some("stopped StdinOnce"), Some("other-type")),
        "stdin-among-fields" => (Some("stopped User,StdinOnce,Tty"), Some("false")),
        "stdin-running" => (Some("running StdinOnce"), None),
        _ => (None, None),
    };
    assert_verifier_rows(label, frame, expected_config, expected_classification);
    if label == "qualified" || expected_config.is_some() {
        assert_eq!(
            frame.contains("command=\"read effective APT selectors\""),
            label == "qualified",
            "{label}"
        );
    }
    if let Some(mismatch) = expected_config {
        assert_eq!(
            frame.contains("command=\"start base verifier\""),
            mismatch.starts_with("running "),
            "{label}"
        );
        assert!(
            frame.lines().any(|line| line == "identity_cleanup=pass"),
            "{label}"
        );
        assert!(
            frame.lines().any(|line| line == "scratch_cleanup=pass"),
            "{label}"
        );
    }
    assert!(!frame.contains("fixture-untrusted"), "{label}");
    assert_eq!(
        frame
            .lines()
            .filter(|line| *line == "base_export_hardlink=measured-perl-pair")
            .count(),
        usize::from(decision == Decision::Qualify),
        "{label}"
    );
    let reason = match label {
        "strict" => "reject base export",
        "base" => "reject base tool digest",
        "verifier" => "inconclusive inspect stopped base verifier",
        "apt-exec" => {
            assert_secret_exec(frame, "engine_16_read_effective_apt_selectors", 1);
            "reject read effective APT selectors"
        }
        "query-row" => {
            assert_secret_exec(frame, "engine_18_query_verified_base_packages", 0);
            "reject base package rows"
        }
        _ if expected_config.is_some() => "reject verifier configuration",
        "ownership" => "inconclusive identity cleanup",
        "scratch" => "inconclusive measurement scratch cleanup",
        _ => return,
    };
    assert_eq!(
        frame
            .lines()
            .filter_map(|line| line.strip_prefix("identity_refusal="))
            .collect::<Vec<_>>(),
        [reason],
        "{label}: {frame}",
    );
}

#[track_caller]
fn assert_secret_exec(frame: &str, key: &str, exit: i32) {
    assert!(
        frame
            .lines()
            .any(|line| line == "base_verifier=checked stopped then running")
    );
    for expected in [
        format!("{key}_exit=Some({exit})"),
        format!("{key}_stdout_bytes=withheld"),
        format!("{key}_stderr_bytes=withheld"),
        format!("{key}_stderr_lines=withheld"),
        format!("{key}_stderr=<withheld>"),
    ] {
        assert!(
            frame.lines().any(|line| line == expected),
            "missing {expected}"
        );
    }
}

fn public_inputs() -> (Vec<u8>, Vec<u8>) {
    read_inputs(checkout_root().unwrap()).unwrap()
}

#[test]
fn public_packet_is_pinned_and_selects_every_approved_venue() {
    let (manifest, pins) = public_inputs();
    assert!(!std::str::from_utf8(&manifest).unwrap().contains("MISSING"));
    let pin = Digest::parse_hex(PIN).unwrap();
    let packet = inputs::load(&manifest, pin, &pins, |bytes| Ok(hash(bytes))).unwrap();
    for (name, arch, version, driver, discriminator, id_mode, save_only) in [
        (
            "ubuntu-24.04",
            Arch::Amd64,
            "28.0.4",
            "overlay2",
            None,
            IdMode::Config,
            true,
        ),
        (
            "ubuntu-24.04-arm",
            Arch::Arm64,
            "28.0.4",
            "overlay2",
            None,
            IdMode::Config,
            true,
        ),
        (
            "ubuntu-26.04",
            Arch::Amd64,
            "29.4.2",
            "overlayfs",
            Some("io.containerd.snapshotter.v1"),
            IdMode::Manifest,
            false,
        ),
        (
            "ubuntu-26.04-arm",
            Arch::Arm64,
            "29.4.2",
            "overlayfs",
            Some("io.containerd.snapshotter.v1"),
            IdMode::Manifest,
            false,
        ),
    ] {
        let (selector, image) = packet.select(name, arch).unwrap();
        assert_eq!(image.arch, arch, "{name}");
        assert_eq!(
            (
                selector.client.as_str(),
                selector.server.as_str(),
                selector.driver.as_str(),
                selector.discriminator.as_deref()
            ),
            (version, version, driver, discriminator),
            "{name}"
        );
        assert!(selector.allow_omitted_platform, "{name}");
        assert_eq!(
            (
                selector.id_mode,
                selector.save_only,
                selector.saved_descriptor
            ),
            (id_mode, save_only, None),
            "{name}"
        );
        if !save_only {
            assert_eq!(fresh::preflight(image), Ok(()), "{name}");
        }
    }
}

#[test]
fn public_packet_refuses_stale_pin_before_engine_selection() {
    let (manifest, pins) = public_inputs();
    let stale_pin =
        Digest::parse_hex("ddd4b92c095fa92935e4a62ffbd52e5ee288e018caf19ce0837f9de6f4c35e64")
            .unwrap();
    let root = crate::fixture::test_dir("first-push-public-stale-pin").unwrap();
    put_inputs(&root, &manifest, &pins);
    let job = job(&root, stale_pin);
    let capture = root.join("frame");
    let (output, result, preserve) = run_packet(
        output(&job, &capture),
        &job,
        &job.stage,
        &|bytes| Ok(hash(bytes)),
        || Ok(hash(b"abc")),
        (Some(Arch::Amd64), || read_inputs(job.root)),
        || -> Checked<FakeRun> { panic!("stale pin reached engine selection") },
    );
    assert!(matches!(result, Err(Refusal::Reject("manifest digest"))));
    assert!(!preserve);
    assert_eq!(finish(output, result, "pass"), Ok(Decision::Reject));
    let bytes = fs::read(capture).unwrap();
    let text = std::str::from_utf8(&bytes).unwrap();
    assert!(text.contains("input_manifest_check=mismatch\n"));
    assert_eq!(check_capture(&job, &bytes), Ok(Decision::Reject));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn hosted_packet_refuses_missing_base_fields_only_when_base_is_requested() {
    let root = crate::fixture::test_dir("first-push-missing-base").unwrap();
    let fixture = FIXTURE.replacen("PATH=/usr/bin", &format!("PATH={}", readback::fresh::REVIEWED_PATH), 1)
        .replacen(
            r#"{"path":"etc/apt/apt.conf","kind":"absent"}"#,
            r#"{"path":"etc/apt/apt.conf","kind":"absent"},{"path":"etc/apt/apt.conf.d","kind":"absent"}"#,
            1,
        );
    let approved = inputs::load(
        fixture.as_bytes(),
        hash(fixture.as_bytes()),
        FIXTURE_PINS,
        |b| Ok(hash(b)),
    )
    .unwrap();
    let (_, image) = approved.select("ubuntu-26.04", Arch::Amd64).unwrap();
    assert_eq!(fresh::preflight(image), Ok(()));
    for (label, end, start, replacement) in [
        (
            "helpers",
            "helpers",
            "lookups",
            r#""helpers":"MISSING","lookups":"#,
        ),
        (
            "lookups",
            "lookups",
            "apt_inputs",
            r#""lookups":[{"path":"usr","kind":"directory"},"MISSING"],"apt_inputs":"#,
        ),
        (
            "apt",
            "apt_inputs",
            "keyrings",
            r#""apt_inputs":"MISSING","keyrings":"#,
        ),
    ] {
        let (_, tail) = fixture.split_once(&format!(r#""{end}":"#)).unwrap();
        let (old, _) = tail.split_once(&format!(r#""{start}":"#)).unwrap();
        let changed = fixture.replacen(&format!(r#""{end}":{old}"{start}":"#), replacement, 1);
        let case_root = root.join(label);
        fs::create_dir(&case_root).unwrap();
        put_inputs(&case_root, changed.as_bytes(), FIXTURE_PINS);
        let mut job = job(&case_root, hash(changed.as_bytes()));
        job.venue = "ubuntu-26.04".to_owned();
        let (output, result, _) = run_packet(
            output(&job, &case_root.join("frame")),
            &job,
            &job.stage,
            &|b| Ok(hash(b)),
            || Ok(hash(b"abc")),
            (Some(Arch::Amd64), || read_inputs(job.root)),
            || -> Checked<FakeRun> { panic!("incomplete base reached engine selection") },
        );
        assert!(
            matches!(result, Err(Refusal::Missing("approved fresh-base inputs"))),
            "{label}"
        );
        assert_eq!(finish(output, result, "pass"), Ok(Decision::Inconclusive));
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn hosted_packet_reads_only_after_controls_and_refuses_changed_bytes() {
    let root = crate::fixture::test_dir("first-push-packet-order").unwrap();
    let job = job(&root, Digest::parse_hex(EXPECTED).unwrap());
    let capture = root.join("controls");
    let mut output = output(&job, &capture);
    let result = check_packet(
        &mut output,
        job.expected,
        &|_| Ok(hash(b"wrong")),
        || Ok(hash(b"abc")),
        || -> Checked<(&[u8], &[u8])> { panic!("packet read before qualified hasher") },
    );
    assert_eq!(result, Err(Refusal::Reject("host hash control")));
    assert_eq!(
        finish(output, result.map(|_| None), "pass"),
        Ok(Decision::Reject)
    );
    let mut changed = FIXTURE.as_bytes().to_vec();
    changed.extend(b"\n");
    for (name, manifest, pins, why) in [
        (
            "manifest-byte",
            changed.as_slice(),
            FIXTURE_PINS,
            "manifest digest",
        ),
        (
            "pins-byte",
            FIXTURE.as_bytes(),
            b"changed pins".as_slice(),
            "pins digest",
        ),
    ] {
        let capture = root.join(name);
        let mut output =
            Evidence::begin(private_file(&capture).unwrap(), REV, VENUE, job.paths()).unwrap();
        announce(&mut output, job.expected).unwrap();
        let result = check_packet(
            &mut output,
            job.expected,
            &|b| Ok(hash(b)),
            || Ok(hash(b"abc")),
            || Ok((manifest, pins)),
        );
        assert_eq!(result, Err(Refusal::Reject(why)), "{name}");
        let data = fs::read_to_string(capture).unwrap();
        assert!(data.contains("input_manifest_check=mismatch\n"), "{name}");
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn read_bounds_and_explicit_absence_are_refused() {
    let root = crate::fixture::test_dir("first-push-file-bounds").unwrap();
    let file = root.join("raw");
    assert_eq!(
        bounded_file(&file, 8),
        Err(Refusal::Missing("bounded input file"))
    );
    assert_eq!(
        bounded_file(&root, 8),
        Err(Refusal::Missing("bounded input file"))
    );
    fs::write(&file, b"line\r\nxx").unwrap();
    assert_eq!(bounded_file(&file, 8), Ok(b"line\r\nxx".to_vec()));
    assert_eq!(bounded_file(&file, usize::MAX), Ok(b"line\r\nxx".to_vec()));
    assert_eq!(
        bounded_file(&file, 7),
        Err(Refusal::Reject("bounded input length"))
    );
    #[cfg(unix)]
    {
        let link = root.join("link");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert_eq!(
            bounded_file(&link, 8),
            Err(Refusal::Missing("bounded input file"))
        );
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn unavailable_or_wrong_native_platform_stops_before_the_engine() {
    let root = crate::fixture::test_dir("first-push-native-platform").unwrap();
    let job = job(&root, Digest::parse_hex(EXPECTED).unwrap());
    put_inputs(&root, FIXTURE.as_bytes(), FIXTURE_PINS);
    for (name, native, expected) in [
        (
            "unavailable",
            None,
            Refusal::Missing("native pinned platform"),
        ),
        (
            "wrong",
            Some(Arch::Arm64),
            Refusal::Reject("venue platform"),
        ),
    ] {
        let capture = root.join(name);
        let (_, result, preserve) = run_packet(
            output(&job, &capture),
            &job,
            &job.stage,
            &|b| Ok(hash(b)),
            || Ok(hash(b"abc")),
            (native, || read_inputs(job.root)),
            || -> Checked<FakeRun> { panic!("unmatched platform reached the engine") },
        );
        assert_eq!(result.map(|_| ()), Err(expected));
        assert!(!preserve);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn replay_missing_frame_cannot_satisfy_an_error_expectation() {
    assert_eq!(replay_frame(None, "error:frame file"), Err("frame file"));
}

#[test]
fn publication_gate_copies_only_the_validated_exact_frame() {
    let root = crate::fixture::test_dir("first-push-publish").unwrap();
    let job = job(&root, hash(b"frame input"));
    let capture = root.join(CAPTURE);
    let verified = job.stage.join(VERIFIED);
    let mut evidence = output(&job, &capture);
    record_packet(&mut evidence, "not_checked", None).unwrap();
    finish(evidence, Err(Refusal::Missing("synthetic control")), "pass").unwrap();
    assert_eq!(
        publish(&job, &hash(b"wrong workflow pin").to_string()),
        Err("publication manifest pin")
    );
    assert!(!verified.exists());
    let exact = fs::read(&capture).unwrap();
    let mut trailing = exact.clone();
    trailing.extend(b"unverified text\n");
    fs::write(&capture, &trailing).unwrap();
    assert_eq!(
        publish(&job, &job.expected.to_string()),
        Err("surrounding frame text")
    );
    assert!(!verified.exists());
    fs::write(&capture, &exact).unwrap();
    publish(&job, &job.expected.to_string()).unwrap();
    assert_eq!(fs::read(&verified).unwrap(), exact);
    assert_eq!(
        publish(&job, &job.expected.to_string()),
        Err("verified frame file")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn hosted_save_only_replay_cleans_scratch_and_finishes_inconclusive() {
    let root = crate::fixture::test_dir("first-push-save-only-hosted").unwrap();
    let partial = missing_apt_inputs();
    let job = job(&root, hash(partial.as_bytes()));
    put_inputs(&root, partial.as_bytes(), FIXTURE_PINS);
    let scratch = job.stage.join("measurement");
    state::private_dir_builder().create(&scratch).unwrap();
    let capture = root.join(CAPTURE);
    let (output, result, preserve) = run_packet(
        output(&job, &capture),
        &job,
        &scratch,
        &|b| Ok(hash(b)),
        || Ok(hash(b"abc")),
        (Some(Arch::Amd64), || read_inputs(job.root)),
        || {
            let mut run = super::super::tests::store();
            super::super::tests::clean_saves(&mut run);
            run.script_ok(&["remove image"]);
            Ok(run)
        },
    );
    assert!(matches!(result, Ok(None)));
    assert!(!preserve);
    let cleanup = clean_scratch(&scratch, preserve);
    assert_eq!(cleanup, "pass");
    assert!(!scratch.exists());
    assert_eq!(finish(output, result, cleanup), Ok(Decision::Inconclusive));
    let bytes = fs::read(capture).unwrap();
    let frame = std::str::from_utf8(&bytes).unwrap();
    assert!(frame.contains("first_push_result=save_only\n"));
    assert_verifier_rows("save-only", frame, None, None);
    assert!(!frame.lines().any(|line| line.starts_with("engine_1_")));
    assert_eq!(check_capture(&job, &bytes), Ok(Decision::Inconclusive));
    fs::remove_dir_all(root).unwrap();
}

#[track_caller]
fn assert_public_failure(
    frame: &str,
    key: &str,
    exit: i32,
    stdout: usize,
    stderr: usize,
    lines: usize,
) {
    for row in [
        format!("{key}_exit=Some({exit})"),
        format!("{key}_stdout_bytes={stdout}"),
        format!("{key}_stderr_bytes={stderr}"),
        format!("{key}_stderr_lines={lines}"),
        format!("{key}_stderr=<nonempty>"),
    ] {
        assert_eq!(
            frame.lines().filter(|line| *line == row).count(),
            1,
            "{row}"
        );
    }
}

#[test]
fn hosted_engine_failure_records_classifications_and_counts_only() {
    let root = crate::fixture::test_dir("first-push-engine-diagnostic").unwrap();
    let job = job(&root, Digest::parse_hex(EXPECTED).unwrap());
    put_inputs(&root, FIXTURE.as_bytes(), FIXTURE_PINS);
    let diagnostic = b"fixture-pull-canary\ndecision=qualify\n";
    let capture = root.join(CAPTURE);
    let (output, result, preserve) = run_packet(
        output(&job, &capture),
        &job,
        &job.stage,
        &|bytes| Ok(hash(bytes)),
        || Ok(hash(b"abc")),
        (Some(Arch::Amd64), || read_inputs(job.root)),
        || {
            use crate::cell::runtime::tests::{failed, no_such_image};

            let mut run = super::super::tests::store();
            run.script("check cold presence", no_such_image());
            let mut response = failed(7, diagnostic);
            response.stdout = b"private fixture stdout".to_vec();
            run.script("pull image", response);
            let mut removal = crate::cell::runtime::tests::ok(b"");
            removal.stderr = b"fixture-deferred-canary".to_vec();
            run.script("remove image", removal);
            Ok(run)
        },
    );
    assert!(matches!(result, Err(Refusal::Missing("image pull"))));
    assert!(!preserve);
    assert_eq!(finish(output, result, "pass"), Ok(Decision::Inconclusive));
    let bytes = fs::read(capture).unwrap();
    let frame = std::str::from_utf8(&bytes).unwrap();
    assert_public_failure(frame, "engine_4_pull_image", 7, 22, diagnostic.len(), 2);
    assert!(frame.contains("\nengine_1_check_engine_versions_exit=Some(0)\n"));
    assert!(frame.contains("\nengine_2_check_engine_store_exit=Some(0)\n"));
    assert!(frame.contains("\nengine_5_remove_image_exit=Some(0)\n"));
    assert!(frame.contains("\nengine_5_remove_image_stderr=<nonempty>\n"));
    assert!(frame.contains("\nengine_5_remove_image_stderr_bytes=23\n"));
    assert!(!frame.contains("fixture-deferred-canary"));
    assert!(!frame.contains("fixture-pull-canary"));
    assert!(!frame.contains("No such image"));
    assert!(!frame.contains("private fixture stdout"));
    assert!(!frame.contains("decision=qualify"));
    assert_eq!(check_capture(&job, &bytes), Ok(Decision::Inconclusive));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn hosted_engine_success_records_evidence_when_its_output_is_refused() {
    let root = crate::fixture::test_dir("first-push-engine-refused-output").unwrap();
    let job = job(&root, Digest::parse_hex(EXPECTED).unwrap());
    put_inputs(&root, FIXTURE.as_bytes(), FIXTURE_PINS);
    let capture = root.join(CAPTURE);
    let (output, result, preserve) = run_packet(
        output(&job, &capture),
        &job,
        &job.stage,
        &|bytes| Ok(hash(bytes)),
        || Ok(hash(b"abc")),
        (Some(Arch::Amd64), || read_inputs(job.root)),
        || {
            use crate::cell::runtime::tests::ok;

            let mut run = FakeRun::strict();
            run.script("check engine versions", ok(b"invalid JSON"));
            Ok(run)
        },
    );
    assert!(matches!(
        result,
        Err(Refusal::Reject("check engine versions"))
    ));
    assert!(!preserve);
    assert_eq!(finish(output, result, "pass"), Ok(Decision::Reject));
    let bytes = fs::read(capture).unwrap();
    let frame = std::str::from_utf8(&bytes).unwrap();
    for record in [
        "exit=Some(0)",
        "stdout_bytes=12",
        "stderr_bytes=0",
        "stderr_lines=0",
        "stderr=<empty>",
    ] {
        assert!(
            frame
                .lines()
                .any(|line| line == format!("engine_1_check_engine_versions_{record}")),
            "missing {record}"
        );
    }
    assert!(!frame.contains("invalid JSON"));
    assert_eq!(check_capture(&job, &bytes), Ok(Decision::Reject));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn hosted_cleanup_withholds_qualification_and_preserves_a_failed_ledger() {
    let root = crate::fixture::test_dir("first-push-retained-ownership").unwrap();
    let job = job(&root, hash(b"synthetic packet"));
    let scratch = job.stage.join("measurement");
    state::private_dir_builder().create(&scratch).unwrap();
    let ledger = scratch.join("ownership");
    fs::write(&ledger, b"retained record").unwrap();
    let cleanup = clean_scratch(&scratch, true);
    assert_eq!(cleanup, "missing");
    assert_eq!(fs::read(&ledger).unwrap(), b"retained record");
    let capture = root.join(CAPTURE);
    let mut output = output(&job, &capture);
    record_packet(&mut output, "not_checked", None).unwrap();
    let base = fresh::CheckedBase {
        tools: BTreeMap::new(),
        keyrings: BTreeMap::new(),
        rows: BTreeMap::new(),
        measured_pair: true,
    };
    assert_eq!(
        finish(output, Ok(Some(base)), cleanup),
        Ok(Decision::Inconclusive)
    );
    let text = fs::read_to_string(capture).unwrap();
    assert!(!text.contains("base_export_hardlink="));
    assert!(text.contains("scratch_cleanup=missing\n"));
    assert!(text.contains("identity_refusal=inconclusive measurement scratch cleanup\n"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn stage_requires_an_absolute_home() {
    assert_eq!(stage_path(Path::new("")), Err("job home"));
    assert_eq!(stage_path(Path::new("relative/home")), Err("job home"));
    let absolute = std::env::temp_dir();
    assert_eq!(stage_path(&absolute), Ok(absolute.join(STAGE)));
}

#[cfg(unix)]
#[test]
fn bounded_file_refuses_a_fifo_without_waiting_for_a_writer() {
    let root = crate::fixture::test_dir("first-push-fifo").unwrap();
    let fifo = root.join("fifo");
    assert!(
        crate::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    let (send, receive) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || send.send(bounded_file(&fifo, 8)));
    assert_eq!(
        receive.recv_timeout(std::time::Duration::from_secs(3)),
        Ok(Err(Refusal::Missing("bounded input file")))
    );
    reader.join().unwrap().unwrap();
    fs::remove_dir_all(root).unwrap();
}
