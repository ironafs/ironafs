// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The measurement decision table, replayed through the engine seam.

use std::fs::{self, File};

use super::host::{engine_info, host_acl_allowed};
use super::installer::{Listener, stop};
use super::{Decision, Observation, Probe, Trace, classify, probe_receipts};
use crate::cell::runtime::Engine;
use crate::cell::runtime::tests::{FakeRun, failed, ok};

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
        output: File::create(&path).unwrap(),
        handoff: None,
        pulls: 0,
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
