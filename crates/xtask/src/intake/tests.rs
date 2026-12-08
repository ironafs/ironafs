// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent fixtures for the evidence boundary.

use std::cell::Cell;

use super::*;

pub(super) const ORIGIN: Origin<'static> = Origin {
    role: Role::HostedLog,
    source: "fixture",
    repo: "owner/repository",
    run: 1,
    attempt: 2,
    job: 3,
    step: "check",
};
pub(super) fn digest(bytes: &[u8]) -> Digest {
    // A deterministic provider double. The tests check the slice and its label.
    let mut output = [0; 32];
    output[..8].copy_from_slice(&(bytes.len() as u64).to_be_bytes());
    for (position, byte) in bytes.iter().enumerate() {
        output[8 + position % 24] ^= byte;
    }
    Digest(output)
}

pub(super) fn attempt() -> Attempt<'static> {
    Attempt::new(&|bytes| Ok(digest(bytes)), &|| Duration::ZERO)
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
    let elapsed = Cell::new(Duration::from_secs(119));
    let clock = || elapsed.get();
    let sha256 = |bytes: &[u8]| {
        elapsed.set(Duration::from_secs(120));
        Ok(digest(bytes))
    };
    let hold = Attempt::new(&sha256, &clock)
        .read(ORIGIN, ORIGIN, &b"x"[..], || (), None)
        .err()
        .unwrap();
    assert_eq!(hold.reason, Reason::Deadline);
    assert_eq!(
        hold.observed.unwrap().fingerprint,
        Fingerprint::Full(digest(b"x"))
    );
}
