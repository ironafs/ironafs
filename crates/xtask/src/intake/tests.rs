// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent fixtures for the evidence boundary.

mod fuzz_invariants;

use std::cell::Cell;
use std::rc::Rc;

use super::*;

pub(crate) const ORIGIN: Origin<'static> = Origin {
    role: Role::HostedLog,
    source: "fixture",
    repo: "owner/repository",
    run: 1,
    attempt: 2,
    job: 3,
    step: "check",
};
pub(crate) fn digest(bytes: &[u8]) -> Digest {
    Digest::for_test(digest_bytes(bytes))
}

pub(crate) fn digest_bytes(bytes: &[u8]) -> [u8; 32] {
    // A deterministic provider double. The tests check the slice and its label.
    let mut output = [0; 32];
    output[..8].copy_from_slice(&(bytes.len() as u64).to_be_bytes());
    for (position, byte) in bytes.iter().enumerate() {
        output[8 + position % 24] ^= byte;
    }
    output
}

pub(super) fn attempt() -> Attempt<'static> {
    Attempt::with_elapsed(&|bytes, _| Ok(digest_bytes(bytes)), Rc::default())
}

#[test]
fn intake_refuses_mismatched_attempt_and_keeps_display_inert() {
    let body = "run command\r\n<a> [go](https://example.invalid) WWW.Example.invalid\r\t\x1b[31m\x7f\u{202e}\u{200b}\u{2028}\u{2029}";
    let actual = Origin {
        attempt: 1,
        ..ORIGIN
    };
    let refusal = attempt()
        .read(ORIGIN, actual, body.as_bytes(), || (), None)
        .err();
    assert_eq!(
        refusal.as_ref().map(|hold| hold.reason),
        Some(Reason::Identity)
    );
    let hold = refusal.unwrap();
    assert_eq!(hold.origin, actual);
    assert_eq!(
        hold.observed.unwrap().fingerprint,
        Fingerprint::Full(digest(body.as_bytes()))
    );

    let accepted = attempt()
        .read(ORIGIN, ORIGIN, body.as_bytes(), || (), None)
        .unwrap();
    assert_eq!(accepted.bytes, body.as_bytes());
    assert_eq!(
        accepted.excerpt().unwrap().as_plain_text(),
        r"run command
<a> [go](https[:]//example.invalid) WWW[.]Example.invalid
\u{0009}\u{001B}[31m\u{007F}\u{202E}\u{200B}\u{2028}\u{2029}"
    );
}

#[test]
fn evidence_binds_all_identity_fields_and_keeps_artifacts_opaque() {
    for actual in [
        Origin {
            source: "other",
            ..ORIGIN
        },
        Origin {
            repo: "other",
            ..ORIGIN
        },
        Origin { run: 2, ..ORIGIN },
        Origin { job: 4, ..ORIGIN },
        Origin {
            step: "other",
            ..ORIGIN
        },
        Origin {
            role: Role::A6Reader,
            ..ORIGIN
        },
    ] {
        let hold = attempt()
            .read(ORIGIN, actual, &b"x"[..], || (), None)
            .err()
            .unwrap();
        assert_eq!(hold.reason, Reason::Identity);
        assert_eq!(hold.origin, actual);
    }
    let artifact = Origin {
        role: Role::UnexpectedArtifact,
        source: "artifact-31",
        ..ORIGIN
    };
    let body = b"\xff<a>run command";
    let hold = attempt()
        .read(ORIGIN, artifact, &body[..], || (), None)
        .err()
        .unwrap();
    assert_eq!(hold.reason, Reason::Artifact);
    assert_eq!(hold.origin, artifact);
    assert_eq!(
        hold.observed.unwrap(),
        Observation {
            bytes: body.len(),
            fingerprint: Fingerprint::Full(digest(body)),
        }
    );
}

#[test]
fn evidence_byte_caps_preserve_complete_or_prefix_digest() {
    for (role, limit) in [
        (Role::HostedLog, 2 * 1024 * 1024),
        (Role::ReadBack, 2 * 1024 * 1024),
        (Role::A6Reader, 256 * 1024),
        (Role::HostManagement, 256 * 1024),
        (Role::Extent { offset: 0 }, 65_536),
    ] {
        let origin = Origin { role, ..ORIGIN };
        let mut body = vec![b' '; limit];
        body[0] = b'0';
        let got = attempt()
            .read(
                origin,
                origin,
                body.as_slice(),
                || (),
                Some(&mut ReadBackBudget::default()),
            )
            .unwrap();
        assert_eq!(got.record().0, origin);
        assert_eq!(got.record().1.bytes, limit);
        assert_eq!(
            got.excerpt().is_none(),
            role == (Role::Extent { offset: 0 })
        );
        if role == Role::ReadBack {
            assert_eq!(got.document(), Some(&json::Value::Number("0".into())));
        }

        body.extend(b"xy");
        let stopped = Cell::new(false);
        let hold = attempt()
            .read(
                origin,
                origin,
                body.as_slice(),
                || stopped.set(true),
                Some(&mut ReadBackBudget::default()),
            )
            .err()
            .unwrap();
        assert!(stopped.get());
        assert_eq!(hold.reason, Reason::ByteLimit);
        assert_eq!(
            hold.observed.unwrap(),
            Observation {
                bytes: limit + 1,
                fingerprint: Fingerprint::Prefix(digest(&body[..=limit])),
            }
        );
    }
    for (offset, length, reason) in [(1, 65_536, Reason::Extent), (0, 65_535, Reason::Extent)] {
        let origin = Origin {
            role: Role::Extent { offset },
            ..ORIGIN
        };
        assert_eq!(
            attempt()
                .read(origin, origin, vec![0; length].as_slice(), || (), None)
                .err()
                .unwrap()
                .reason,
            reason
        );
    }
}

#[test]
fn evidence_totals_and_attempt_deadline_hold() {
    for role in [Role::HostedLog, Role::ReadBack] {
        let origin = Origin { role, ..ORIGIN };
        let mut body = vec![b' '; 2 * 1024 * 1024];
        body[0] = b'0';
        let mut intake = attempt();
        let mut budget = ReadBackBudget::default();
        for _ in 0..4 {
            assert!(
                intake
                    .read(origin, origin, body.as_slice(), || (), Some(&mut budget))
                    .is_ok()
            );
        }
        let hold = intake
            .read(origin, origin, &b"x"[..], || (), Some(&mut budget))
            .err()
            .unwrap();
        assert_eq!(hold.reason, Reason::ByteLimit);
        assert_eq!(hold.observed.unwrap().bytes, 1);
    }
    let elapsed = Rc::new(Cell::new(Duration::from_secs(119)));
    let sha256 = |bytes: &[u8], _: Duration| {
        elapsed.set(Duration::from_secs(120));
        Ok(digest_bytes(bytes))
    };
    let hold = Attempt::with_elapsed(&sha256, Rc::clone(&elapsed))
        .read(ORIGIN, ORIGIN, &b"x"[..], || (), None)
        .err()
        .unwrap();
    assert_eq!(hold.reason, Reason::Deadline);
    assert_eq!(
        hold.observed.unwrap().fingerprint,
        Fingerprint::Full(digest(b"x"))
    );
}

#[test]
fn read_back_refuses_json_limits_and_malformed_documents() {
    json_limits(65_536, 16_384, 16, |wire, refused| {
        let origin = Origin {
            role: Role::ReadBack,
            ..ORIGIN
        };
        let result = attempt().read(
            origin,
            origin,
            wire.as_bytes(),
            || (),
            Some(&mut ReadBackBudget::default()),
        );
        if refused {
            let hold = result.err().expect("read-back JSON released");
            assert_eq!(hold.reason, Reason::Json);
            assert_eq!(
                hold.observed.unwrap().fingerprint,
                Fingerprint::Full(digest(wire.as_bytes()))
            );
        } else {
            assert!(result.unwrap().document().is_some());
        }
    });
}

pub(super) fn json_limits(nodes: usize, members: usize, depth: usize, check: impl Fn(&str, bool)) {
    for (at, over) in [
        (
            format!("[{}]", "0,".repeat(nodes - 2) + "0"),
            format!("[{}]", "0,".repeat(nodes - 1) + "0"),
        ),
        (
            format!("{{{}}}", "\"x\":0,".repeat(members - 1) + "\"z\":0"),
            format!("{{{}}}", "\"x\":0,".repeat(members) + "\"z\":0"),
        ),
        (
            "[".repeat(depth) + &"]".repeat(depth),
            "[".repeat(depth + 1) + &"]".repeat(depth + 1),
        ),
    ] {
        check(&at, false);
        check(&over, true);
    }
    check("{\"x\":", true);
}

#[test]
fn evidence_excerpts_stop_before_whole_token_and_line_boundaries() {
    for (tail, width) in [("\t", 7), ("é", 1), ("://", 4), ("WwW.", 5)] {
        let prefix = "x".repeat(65_536 - width);
        let wire = prefix.clone() + tail;
        let evidence = attempt()
            .read(ORIGIN, ORIGIN, wire.as_bytes(), || (), None)
            .unwrap();
        let got = evidence.excerpt().unwrap().as_plain_text();
        assert_eq!(got.len(), prefix.len(), "boundary for {tail:?}");
        assert_eq!(got, prefix);
    }
    let wire = "x\n".repeat(501);
    let evidence = attempt()
        .read(ORIGIN, ORIGIN, wire.as_bytes(), || (), None)
        .unwrap();
    assert_eq!(
        evidence.excerpt().unwrap().as_plain_text(),
        "x\n".repeat(500)
    );
}

#[test]
fn read_stops_midstream_at_attempt_deadline() {
    let elapsed = Rc::new(Cell::new(Duration::ZERO));
    let calls = Cell::new(0_u32);
    let mut reader = io::repeat(b'x').take(125);
    let step = ReaderFn(|out: &mut [u8]| {
        calls.set(calls.get() + 1);
        elapsed.set(Duration::from_secs(u64::from(calls.get())));
        reader.read(out.get_mut(..1).unwrap())
    });
    let stopped = Cell::new(false);
    let hold = Attempt::with_elapsed(&|bytes, _| Ok(digest_bytes(bytes)), Rc::clone(&elapsed))
        .read(ORIGIN, ORIGIN, step, || stopped.set(true), None)
        .err()
        .unwrap();
    assert_eq!(hold.reason, Reason::Deadline);
    assert_eq!(calls.get(), 120);
    assert!(stopped.get());
}

struct ReaderFn<F>(F);
impl<F: FnMut(&mut [u8]) -> io::Result<usize>> Read for ReaderFn<F> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        (self.0)(out)
    }
}

#[test]
fn expired_cap_witness_preserves_prefix_observation() {
    let elapsed = Rc::new(Cell::new(Duration::from_secs(119)));
    let stopped = Cell::new(false);
    let origin = Origin {
        role: Role::Extent { offset: 0 },
        ..ORIGIN
    };
    let wire = vec![b'x'; 65_537];
    let mut stream = wire.as_slice();
    let reader = ReaderFn(|out: &mut [u8]| {
        let n = stream.read(out)?;
        if stream.is_empty() {
            elapsed.set(Duration::from_secs(120));
        }
        Ok(n)
    });
    let hold = Attempt::with_elapsed(
        &|bytes, remaining| {
            assert_eq!(remaining, Duration::ZERO);
            Ok(digest_bytes(bytes))
        },
        Rc::clone(&elapsed),
    )
    .read(origin, origin, reader, || stopped.set(true), None)
    .err()
    .unwrap();
    assert!(stopped.get());
    assert_eq!(hold.reason, Reason::Deadline);
    assert_eq!(
        hold.observed,
        Some(Observation {
            bytes: 65_537,
            fingerprint: Fingerprint::Prefix(digest(&wire)),
        })
    );
}

#[test]
fn missing_read_back_budget_cancels_acquisition() {
    let origin = Origin {
        role: Role::ReadBack,
        ..ORIGIN
    };
    let stopped = Cell::new(false);
    let hold = attempt()
        .read(origin, origin, &b"0"[..], || stopped.set(true), None)
        .err()
        .unwrap();
    assert_eq!(hold.reason, Reason::ReadBackBudget);
    assert!(stopped.get());
}

#[test]
fn evidence_refusal_reasons_do_not_release_payload() {
    let broken = ReaderFn(|_: &mut [u8]| Err(io::ErrorKind::BrokenPipe.into()));
    let stopped = Cell::new(false);
    let hold = attempt()
        .read(ORIGIN, ORIGIN, broken, || stopped.set(true), None)
        .err()
        .unwrap();
    assert_eq!(hold.reason, Reason::Read(io::ErrorKind::BrokenPipe));
    assert!(stopped.get());

    for (role, bytes, reason) in [
        (Role::HostedLog, b"\xff".as_slice(), Reason::Utf8),
        (Role::Handoff, b"x".as_slice(), Reason::Identity),
    ] {
        let origin = Origin { role, ..ORIGIN };
        let hold = attempt()
            .read(origin, origin, bytes, || (), None)
            .err()
            .unwrap();
        assert_eq!(hold.reason, reason);
        assert_eq!(
            hold.observed.unwrap().fingerprint,
            Fingerprint::Full(digest(bytes))
        );
    }
    let hold = Attempt::with_elapsed(&|_, _| Err(io::ErrorKind::Other.into()), Rc::default())
        .read(ORIGIN, ORIGIN, &b"x"[..], || (), None)
        .err()
        .unwrap();
    assert_eq!(hold.reason, Reason::Hash(io::ErrorKind::Other));
}

#[test]
fn pre_read_deadline_cancels_without_reading() {
    let stopped = Cell::new(false);
    let reader = ReaderFn(|_: &mut [u8]| panic!("expired intake read any bytes"));
    let hold = Attempt::with_elapsed(
        &|bytes, _| Ok(digest_bytes(bytes)),
        Rc::new(Cell::new(Duration::from_secs(120))),
    )
    .read(ORIGIN, ORIGIN, reader, || stopped.set(true), None)
    .err()
    .unwrap();
    assert_eq!(hold.reason, Reason::Deadline);
    assert!(stopped.get());
    assert!(hold.observed.is_none());
}

#[test]
fn artifact_after_hosted_budget_exhaustion_has_full_observation() {
    let mut intake = attempt();
    let log = vec![b'x'; 2 * 1024 * 1024];
    for _ in 0..4 {
        intake
            .read(ORIGIN, ORIGIN, log.as_slice(), || (), None)
            .unwrap();
    }
    let artifact = Origin {
        role: Role::UnexpectedArtifact,
        ..ORIGIN
    };
    let hold = intake
        .read(ORIGIN, artifact, &b"x"[..], || (), None)
        .err()
        .unwrap();
    assert_eq!(hold.reason, Reason::Artifact);
    assert_eq!(
        hold.observed.unwrap().fingerprint,
        Fingerprint::Full(digest(b"x"))
    );
}

#[test]
fn oversized_artifact_retains_prefix_and_leaves_hosted_budget_available() {
    let mut intake = attempt();
    let artifact = Origin {
        role: Role::UnexpectedArtifact,
        ..ORIGIN
    };
    let wire = vec![b'x'; 2 * 1024 * 1024 + 1];
    let stopped = Cell::new(false);
    let hold = intake
        .read(
            ORIGIN,
            artifact,
            wire.as_slice(),
            || stopped.set(true),
            None,
        )
        .err()
        .unwrap();
    assert_eq!(hold.reason, Reason::Artifact);
    assert_eq!(
        hold.observed.unwrap(),
        Observation {
            bytes: wire.len(),
            fingerprint: Fingerprint::Prefix(digest(&wire))
        }
    );
    assert!(stopped.get());
    let log = &wire[..wire.len() - 1];
    for _ in 0..4 {
        intake.read(ORIGIN, ORIGIN, log, || (), None).unwrap();
    }
}

#[test]
fn sha256_provider_receives_remaining_attempt_budget() {
    let elapsed = Rc::new(Cell::new(Duration::from_secs(119)));
    let supplied = Cell::new(Duration::ZERO);
    let provider = |bytes: &[u8], remaining: Duration| {
        supplied.set(remaining);
        Ok(digest_bytes(bytes))
    };
    let accepted = Attempt::with_elapsed(&provider, elapsed)
        .read(ORIGIN, ORIGIN, &b"x"[..], || (), None)
        .unwrap();
    assert_eq!(supplied.get(), Duration::from_secs(1));
    assert_eq!(
        accepted.record().1.fingerprint,
        Fingerprint::Full(digest(b"x"))
    );
}

#[test]
fn capture_uses_one_sample_for_stop_and_pre_hash_deadline() {
    let elapsed = Rc::new(Cell::new(Duration::ZERO));
    let clock = Clock::Sampled(Rc::new({
        let elapsed = Rc::clone(&elapsed);
        move || {
            let sampled = elapsed.get();
            if sampled == Duration::from_secs(119) {
                elapsed.set(ATTEMPT_LIMIT);
            }
            sampled
        }
    }));
    let mut wire = b"x".as_slice();
    let reader = ReaderFn(|out: &mut [u8]| {
        let n = wire.read(out)?;
        if n == 0 {
            elapsed.set(Duration::from_secs(119));
        }
        Ok(n)
    });
    let stopped = Cell::new(false);
    let hold = Attempt::with_clock(
        &|bytes, remaining| {
            assert_eq!(remaining, Duration::from_secs(1));
            Ok(digest_bytes(bytes))
        },
        clock,
    )
    .read(ORIGIN, ORIGIN, reader, || stopped.set(true), None)
    .err()
    .expect("the post-hash sample must hold the evidence");
    assert_eq!(hold.reason, Reason::Deadline);
    assert!(!stopped.get());
    assert_eq!(
        hold.observed,
        Some(Observation {
            bytes: 1,
            fingerprint: Fingerprint::Full(digest(b"x")),
        })
    );
}

#[test]
fn review_policy_measure_uses_one_pre_provider_sample() {
    let samples = Rc::new(Cell::new(0));
    let observed = Cell::new(None);
    let provider = |bytes: &[u8], remaining| {
        observed.set(Some(remaining));
        Ok(digest_bytes(bytes))
    };
    let clock = Clock::Sampled(Rc::new({
        let samples = Rc::clone(&samples);
        move || {
            let count = samples.get();
            samples.set(count + 1);
            Duration::from_secs(if count == 0 { 119 } else { 120 })
        }
    }));
    let attempt = Attempt::with_clock(&provider, clock);
    assert_eq!(attempt.measure(b"policy"), Err(Reason::Deadline));
    assert_eq!(observed.get(), Some(Duration::from_secs(1)));
    assert_eq!(samples.get(), 2);
}

#[test]
fn replay_tracked_fuzz_seeds() {
    crate::fuzz::replay_seeds("xtask_handoff_frame", fuzz_invariants::check_input);
}

#[test]
fn handoff_fuzz_accounting_refuses_undercharged_node() {
    let value = json::Value::Array(vec![json::Value::Null]);
    let usage = json::Usage {
        nodes: 1,
        members: 0,
        depth: 1,
    };
    assert!(
        std::panic::catch_unwind(|| fuzz_invariants::check_document(6, &value, &usage)).is_err(),
        "the invariant check accepted an undercharged node"
    );
}

#[test]
fn handoff_fuzz_accounting_refuses_undercharged_member() {
    let value = json::Value::Object(vec![("key".to_owned(), json::Value::Null)]);
    let usage = json::Usage {
        nodes: 2,
        members: 0,
        depth: 1,
    };
    assert!(
        std::panic::catch_unwind(|| fuzz_invariants::check_document(12, &value, &usage)).is_err(),
        "the invariant check accepted an undercharged member"
    );
}

#[test]
fn handoff_fuzz_accounting_checks_byte_limit_on_json_success() {
    let value = json::Value::Null;
    let usage = json::Usage {
        nodes: 1,
        members: 0,
        depth: 0,
    };
    let limit = json::Role::Handoff.byte_cap();
    fuzz_invariants::check_document(limit, &value, &usage);
    assert!(
        std::panic::catch_unwind(|| fuzz_invariants::check_document(limit + 1, &value, &usage))
            .is_err(),
        "the invariant check accepted JSON over the byte limit"
    );
}
