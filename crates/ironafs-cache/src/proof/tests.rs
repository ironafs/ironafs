// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Retained proof identity and lifetime.

use super::*;
use core::sync::atomic::{AtomicU64, Ordering};
use ironafs_proto::{Uniquifier, Vnode, VolumeId};

use super::qualification::tests::test_promise;
pub(crate) use super::qualification::tests::{CAP, model_promise};

#[test]
fn model_promise_has_a_positive_bounded_span() {
    assert!(model_promise(Duration::ZERO).is_none());
    assert!(model_promise(Duration::from_nanos(1)).is_some());
    assert!(model_promise(CAP).is_some());
    assert!(model_promise(CAP + Duration::from_nanos(1)).is_none());
}

static NEXT_CALL: AtomicU64 = AtomicU64::new(1);

pub(crate) fn key() -> CacheKey {
    CacheKey {
        context: ContextId(1),
        credential: CredentialGeneration(2),
        binding: BindingId(3),
        cell: 4,
        protocol: 5,
        security: 10,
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

pub(crate) fn current_fence() -> LiveFence {
    LiveFence {
        fence: Fence {
            count: 2,
            period: 3,
        },
        owner: 1,
        endpoint: 5,
        location: LinkIdentity {
            connection: 2,
            permit: 4,
            peer: 6,
        },
        file: LinkIdentity {
            connection: 12,
            permit: 14,
            peer: 16,
        },
        route: None,
    }
}

pub(crate) fn evidence() -> ProofInput {
    let current = current_fence();
    // Calls are distinct even when two proofs use the same live links.
    let observation = |sent, link| Observation {
        first_sent: seconds(sent),
        fence: current.fence,
        ticket: TicketIdentity {
            owner: current.owner,
            endpoint: current.endpoint,
            call: NEXT_CALL.fetch_add(1, Ordering::Relaxed),
            link,
        },
        permit_end: BootDeadline::at(seconds(60)),
    };
    ProofInput {
        entry: observation(1, current.location),
        address: observation(2, current.location),
        status: GrantEvidence {
            observation: observation(3, current.file),
            incarnation: 1,
            version: DataVersion(1),
            decision: Decision::Granted,
            promise: test_promise(Duration::from_secs(40)).unwrap(),
            grant_end: BootDeadline::at(seconds(60)),
        },
        data: None,
        run_end: None,
    }
}

pub(crate) fn with_data(mut input: ProofInput) -> ProofInput {
    let mut data = input.status;
    data.observation.first_sent = seconds(4);
    data.observation.ticket.call = NEXT_CALL.fetch_add(1, Ordering::Relaxed);
    input.data = Some(data);
    input
}

pub(crate) fn bind_evidence(input: &mut ProofInput, live: &LiveFence, elapsed: Duration) {
    let bind = |observation: &mut Observation, link| {
        observation.first_sent = observation.first_sent.checked_add(elapsed).unwrap();
        observation.fence = live.fence;
        observation.ticket.owner = live.owner;
        observation.ticket.endpoint = live.endpoint;
        observation.ticket.link = link;
    };
    bind(&mut input.entry, live.location);
    bind(&mut input.address, live.location);
    bind(&mut input.status.observation, live.file);
    if let Some(data) = &mut input.data {
        bind(&mut data.observation, live.file);
    }
}

#[test]
fn proof_requires_every_key_field() {
    let key = key();
    let proof =
        RetainedProof::new(key, Operation::ReadDirectory, evidence(), CAP, seconds(3)).unwrap();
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
            security: 20,
            ..key
        },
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
            !proof.matches(
                other,
                Operation::ReadDirectory,
                &current_fence(),
                seconds(4)
            ),
            "{other:?}"
        );
    }
    assert!(proof.matches(key, Operation::ReadDirectory, &current_fence(), seconds(4)));
    assert!(!proof.matches(key, Operation::Lookup, &current_fence(), seconds(4)));
}

#[test]
fn proof_expires_at_the_earliest_bound_without_renewal() {
    let key = key();
    for (input, expiry) in [
        (evidence(), 31),
        (
            ProofInput {
                run_end: Some(BootDeadline::at(seconds(9))),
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
                input.status.promise = test_promise(Duration::from_secs(3)).unwrap();
                input
            },
            6,
        ),
        (
            {
                let mut input = with_data(evidence());
                input.data.as_mut().unwrap().grant_end = BootDeadline::at(seconds(5));
                input
            },
            5,
        ),
    ] {
        let proof =
            RetainedProof::new(key, Operation::ReadDirectory, input, CAP, seconds(4)).unwrap();
        let fence = current_fence();
        assert_eq!(proof.expires(), BootDeadline::at(seconds(expiry)));
        assert!(proof.matches(key, Operation::ReadDirectory, &fence, seconds(expiry - 1)));
        assert!(!proof.matches(key, Operation::ReadDirectory, &fence, seconds(expiry)));
        assert_eq!(proof.expires(), BootDeadline::at(seconds(expiry)));
        assert_eq!(
            RetainedProof::new(key, Operation::ReadDirectory, input, CAP, seconds(expiry)),
            None
        );
    }
}

#[test]
fn proof_rejects_zero_lifetime_overflow_and_non_grants() {
    assert_eq!(test_promise(Duration::ZERO), None);
    let end = BootInstant::from_nanos(u64::MAX);
    let sent = BootInstant::from_nanos(u64::MAX - 2_000_000_000);
    let observation = Observation {
        first_sent: sent,
        permit_end: BootDeadline::at(end),
        ..evidence().entry
    };
    let mut input = evidence();
    let at_end = |mut item: Observation| {
        item.first_sent = observation.first_sent;
        item.permit_end = observation.permit_end;
        item
    };
    input = ProofInput {
        entry: at_end(input.entry),
        address: at_end(input.address),
        status: GrantEvidence {
            observation: at_end(input.status.observation),
            grant_end: BootDeadline::at(end),
            promise: test_promise(Duration::from_secs(1)).unwrap(),
            ..evidence().status
        },
        data: None,
        run_end: Some(BootDeadline::at(end)),
    };
    assert_eq!(
        RetainedProof::new(key(), Operation::ReadDirectory, input, CAP, sent),
        None
    );
    let mut input = evidence();
    input.status.promise = test_promise(Duration::MAX).unwrap();
    assert_eq!(
        RetainedProof::new(key(), Operation::ReadDirectory, input, CAP, seconds(4)),
        None
    );
    for decision in [Decision::Denied, Decision::Undecided] {
        let mut input = evidence();
        input.status.decision = decision;
        assert_eq!(
            RetainedProof::new(key(), Operation::ReadDirectory, input, CAP, seconds(4)),
            None
        );
        input.status.decision = Decision::Granted;
        let mut input = with_data(input);
        input.data.as_mut().unwrap().decision = decision;
        assert_eq!(
            RetainedProof::new(key(), Operation::ReadDirectory, input, CAP, seconds(4)),
            None
        );
    }
}

#[test]
fn proof_checks_both_live_links_and_the_shared_fence() {
    let input = with_data(evidence());
    let proof =
        RetainedProof::new(key(), Operation::ReadDirectory, input, CAP, seconds(4)).unwrap();
    let live = current_fence();
    assert!(proof.matches(key(), Operation::ReadDirectory, &live, seconds(4)));
    for current in [
        LiveFence {
            fence: Fence {
                count: 1,
                ..live.fence
            },
            ..live
        },
        LiveFence {
            fence: Fence {
                period: 1,
                ..live.fence
            },
            ..live
        },
        LiveFence { owner: 99, ..live },
        LiveFence {
            endpoint: 99,
            ..live
        },
        LiveFence {
            location: LinkIdentity {
                connection: 99,
                ..live.location
            },
            ..live
        },
        LiveFence {
            location: LinkIdentity {
                permit: 99,
                ..live.location
            },
            ..live
        },
        LiveFence {
            location: LinkIdentity {
                peer: 99,
                ..live.location
            },
            ..live
        },
        LiveFence {
            file: LinkIdentity {
                connection: 99,
                ..live.file
            },
            ..live
        },
        LiveFence {
            file: LinkIdentity {
                permit: 99,
                ..live.file
            },
            ..live
        },
        LiveFence {
            file: LinkIdentity {
                peer: 99,
                ..live.file
            },
            ..live
        },
    ] {
        assert!(
            !proof.matches(key(), Operation::ReadDirectory, &current, seconds(4)),
            "{current:?}"
        );
    }
}

#[test]
fn each_saved_ticket_has_to_match_its_live_link() {
    let live = current_fence();
    for index in 0..4 {
        let mut input = with_data(evidence());
        let tickets = [
            &mut input.entry.ticket,
            &mut input.address.ticket,
            &mut input.status.observation.ticket,
            &mut input.data.as_mut().unwrap().observation.ticket,
        ];
        tickets.into_iter().nth(index).unwrap().link.peer = 99;
        let proof =
            RetainedProof::new(key(), Operation::ReadDirectory, input, CAP, seconds(4)).unwrap();
        assert!(
            !proof.matches(key(), Operation::ReadDirectory, &live, seconds(4)),
            "ticket {index}"
        );
    }
}

#[test]
fn proof_rejects_future_first_send_on_each_observation() {
    for index in 0..4 {
        let mut input = with_data(evidence());
        let observations = [
            &mut input.entry,
            &mut input.address,
            &mut input.status.observation,
            &mut input.data.as_mut().unwrap().observation,
        ];
        observations.into_iter().nth(index).unwrap().first_sent = seconds(5);
        assert_eq!(
            RetainedProof::new(key(), Operation::ReadDirectory, input, CAP, seconds(4)),
            None,
            "observation {index}"
        );
    }
}

#[test]
fn proof_rejects_a_different_fence_on_each_supporting_observation() {
    for index in 0..3 {
        let mut input = with_data(evidence());
        let observations = [
            &mut input.address,
            &mut input.status.observation,
            &mut input.data.as_mut().unwrap().observation,
        ];
        observations.into_iter().nth(index).unwrap().fence.period += 1;
        assert_eq!(
            RetainedProof::new(key(), Operation::ReadDirectory, input, CAP, seconds(4)),
            None,
            "observation {index}"
        );
    }
}

#[test]
fn image_proof_takes_the_data_cap_permit_and_promise_bounds() {
    let cap = Duration::from_secs(10);
    let mut input = with_data(evidence());
    input.entry.first_sent = seconds(2);
    let data = input.data.as_mut().unwrap();
    data.observation.first_sent = seconds(1);
    let grant = *data;
    for (data, expiry) in [
        (grant, 11),
        (
            GrantEvidence {
                observation: Observation {
                    permit_end: BootDeadline::at(seconds(8)),
                    ..grant.observation
                },
                ..grant
            },
            8,
        ),
        (
            GrantEvidence {
                promise: test_promise(Duration::from_secs(6)).unwrap(),
                ..grant
            },
            7,
        ),
    ] {
        input.data = Some(data);
        let proof =
            RetainedProof::new(key(), Operation::ReadDirectory, input, cap, seconds(4)).unwrap();
        assert_eq!(proof.expires(), BootDeadline::at(seconds(expiry)));
    }
}

#[test]
fn image_proof_needs_matching_planning_and_data() {
    let input = with_data(evidence());
    let data = input.data.unwrap();
    for wrong in [
        GrantEvidence {
            incarnation: 2,
            ..data
        },
        GrantEvidence {
            version: DataVersion(2),
            ..data
        },
    ] {
        assert_eq!(
            RetainedProof::new(
                key(),
                Operation::ReadDirectory,
                ProofInput {
                    data: Some(wrong),
                    ..input
                },
                CAP,
                seconds(4),
            ),
            None,
            "{wrong:?}",
        );
    }
}
