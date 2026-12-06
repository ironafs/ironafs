// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The measurement decision table, replayed through the engine seam.

use super::{Decision, Observation, Probe, classify, probe_receipts};
use crate::cell::runtime::tests::{FakeRun, ok};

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
