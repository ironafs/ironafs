// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Retained proof identity and lifetime.

use super::*;
use ironafs_proto::{Uniquifier, Vnode, VolumeId};

pub(crate) fn key() -> CacheKey {
    CacheKey {
        context: ContextId(1),
        credential: CredentialGeneration(2),
        binding: BindingId(3),
        cell: 4,
        protocol: 5,
        configuration: [6; 16],
        file: FileId {
            volume: VolumeId(7),
            vnode: Vnode(8),
            uniquifier: Uniquifier(9),
        },
    }
}

pub(crate) fn seconds(value: u64) -> BootInstant {
    BootInstant::from_nanos(value * 1_000_000_000)
}

pub(crate) fn evidence() -> ProofInput {
    let observation = Observation {
        first_sent: seconds(1),
        fence: Fence {
            count: 2,
            period: 3,
        },
        ticket: TicketIdentity {
            owner: 1,
            connection: 2,
            call: 3,
            permit: 4,
            endpoint: 5,
            peer: 6,
        },
        permit_end: BootDeadline::at(seconds(60)),
    };
    let grant = GrantEvidence {
        observation: Observation {
            first_sent: seconds(3),
            ..observation
        },
        decision: Decision::Granted,
        promise: QualifiedPromise::new(&PromiseQualification(Duration::from_secs(28))).unwrap(),
        grant_end: BootDeadline::at(seconds(60)),
    };
    ProofInput {
        entry: observation,
        address: Observation {
            first_sent: seconds(2),
            ..observation
        },
        status: grant,
        data: None,
        lab_end: BootDeadline::at(seconds(60)),
    }
}

#[test]
fn proof_requires_every_key_field() {
    let key = key();
    let proof = RetainedProof::new(key, Operation::ReadDirectory, evidence(), seconds(3)).unwrap();
    let mut low = key.configuration;
    low[0] = 0;
    let mut high = key.configuration;
    high[15] = 0;
    for other in [
        CacheKey {
            context: ContextId(20),
            ..key
        },
        CacheKey {
            credential: CredentialGeneration(20),
            ..key
        },
        CacheKey {
            binding: BindingId(20),
            ..key
        },
        CacheKey { cell: 20, ..key },
        CacheKey {
            protocol: 20,
            ..key
        },
        CacheKey {
            configuration: low,
            ..key
        },
        CacheKey {
            configuration: high,
            ..key
        },
        CacheKey {
            file: FileId {
                vnode: Vnode(20),
                ..key.file
            },
            ..key
        },
    ] {
        assert!(
            !proof.matches(other, Operation::ReadDirectory, &proof.fence(), seconds(4)),
            "{other:?}"
        );
    }
    assert!(proof.matches(key, Operation::ReadDirectory, &proof.fence(), seconds(4)));
    assert!(!proof.matches(key, Operation::Lookup, &proof.fence(), seconds(4)));
}

#[test]
fn proof_expires_at_the_earliest_bound_without_renewal() {
    let key = key();
    for (input, expiry) in [
        (evidence(), 31),
        (
            ProofInput {
                lab_end: BootDeadline::at(seconds(9)),
                ..evidence()
            },
            9,
        ),
        (
            {
                let mut input = evidence();
                input.address.permit_end = BootDeadline::at(seconds(8));
                input
            },
            8,
        ),
        (
            {
                let mut input = evidence();
                input.status.grant_end = BootDeadline::at(seconds(7));
                input
            },
            7,
        ),
        (
            {
                let mut input = evidence();
                input.status.promise =
                    QualifiedPromise::new(&PromiseQualification(Duration::from_secs(3))).unwrap();
                input
            },
            6,
        ),
        (
            {
                let mut input = evidence();
                let mut data = input.status;
                data.observation.first_sent = seconds(4);
                data.grant_end = BootDeadline::at(seconds(5));
                input.data = Some(data);
                input
            },
            5,
        ),
    ] {
        let proof = RetainedProof::new(key, Operation::ReadDirectory, input, seconds(4)).unwrap();
        let fence = proof.fence();
        assert_eq!(proof.expires(), BootDeadline::at(seconds(expiry)));
        assert!(proof.matches(key, Operation::ReadDirectory, &fence, seconds(expiry - 1)));
        assert!(!proof.matches(key, Operation::ReadDirectory, &fence, seconds(expiry)));
        assert_eq!(proof.expires(), BootDeadline::at(seconds(expiry)));
        assert_eq!(
            RetainedProof::new(key, Operation::ReadDirectory, input, seconds(expiry)),
            None
        );
    }
}

#[test]
fn proof_rejects_zero_lifetime_overflow_and_non_grants() {
    assert_eq!(
        QualifiedPromise::new(&PromiseQualification(Duration::ZERO)),
        None
    );
    let end = BootInstant::from_nanos(u64::MAX);
    let sent = BootInstant::from_nanos(u64::MAX - 2_000_000_000);
    let observation = Observation {
        first_sent: sent,
        permit_end: BootDeadline::at(end),
        ..evidence().entry
    };
    let input = ProofInput {
        entry: observation,
        address: observation,
        status: GrantEvidence {
            observation,
            grant_end: BootDeadline::at(end),
            promise: QualifiedPromise::new(&PromiseQualification(Duration::from_secs(1))).unwrap(),
            ..evidence().status
        },
        data: None,
        lab_end: BootDeadline::at(end),
    };
    assert_eq!(
        RetainedProof::new(key(), Operation::ReadDirectory, input, sent),
        None
    );
    let mut input = evidence();
    input.status.promise = QualifiedPromise::new(&PromiseQualification(Duration::MAX)).unwrap();
    assert_eq!(
        RetainedProof::new(key(), Operation::ReadDirectory, input, seconds(4)),
        None
    );
    for decision in [Decision::Denied, Decision::Undecided] {
        let mut input = evidence();
        input.status.decision = decision;
        assert_eq!(
            RetainedProof::new(key(), Operation::ReadDirectory, input, seconds(4)),
            None
        );
        let mut data = evidence().status;
        data.decision = decision;
        input.status.decision = Decision::Granted;
        input.data = Some(data);
        assert_eq!(
            RetainedProof::new(key(), Operation::ReadDirectory, input, seconds(4)),
            None
        );
    }
}

#[test]
fn proof_checks_each_ticket_and_both_fence_values() {
    let key = key();
    let mut input = evidence();
    input.data = Some(input.status);
    let proof = RetainedProof::new(key, Operation::ReadDirectory, input, seconds(3)).unwrap();
    let fence = proof.fence();
    let changed = TicketIdentity {
        endpoint: 99,
        ..fence.entry
    };
    let permit = TicketIdentity {
        permit: 99,
        ..fence.address
    };
    for current in [
        ProofFence {
            fence: Fence {
                count: 1,
                ..fence.fence
            },
            ..fence
        },
        ProofFence {
            fence: Fence {
                period: 1,
                ..fence.fence
            },
            ..fence
        },
        ProofFence {
            entry: changed,
            ..fence
        },
        ProofFence {
            address: permit,
            ..fence
        },
        ProofFence {
            status: changed,
            ..fence
        },
        ProofFence {
            data: None,
            ..fence
        },
    ] {
        assert!(!proof.matches(key, Operation::ReadDirectory, &current, seconds(4)));
    }
    input.address.fence.period += 1;
    assert_eq!(
        RetainedProof::new(key, Operation::ReadDirectory, input, seconds(4)),
        None
    );
}
