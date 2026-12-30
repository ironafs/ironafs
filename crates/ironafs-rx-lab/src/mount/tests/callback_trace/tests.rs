// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synthetic packet traces for the idle-callback witness.

use super::*;

const FILE_PORT: u16 = 7000;

const UUID: [u8; 16] = [
    0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0x4d, 0xef, 0x80, 0x7f, 0xfe, 0xdc, 0xba, 0x98, 0x76, 0x54,
];

fn answer(question: SendHeader, payload: &[u8]) -> (u16, Header, usize, &[u8]) {
    let bytes = crate::model::packet(question, 1, 1, 4, payload);
    let header = Header::decode(bytes.first_chunk().unwrap()).unwrap();
    (FILE_PORT, header, bytes.len(), payload)
}

fn first_contact(identity: &[u8]) -> [(u16, Header, usize, &[u8]); 2] {
    [answer(FIRST_CONTACT, identity), answer(RESET_QUESTION, &[])]
}

#[test]
fn identity_allowance_uses_the_later_reset_receipt() {
    let identity = crate::Identity::new(UUID);
    let [first, reset] = first_contact(identity.procedures()[1].reply);
    let ready = identity_allowance_ready(
        [
            (
                first.0,
                first.1,
                first.2,
                BootInstant::from_nanos(1_000_000_000),
            ),
            (
                reset.0 + 1,
                reset.1,
                reset.2,
                BootInstant::from_nanos(1_010_000_000),
            ),
            (
                reset.0,
                reset.1,
                reset.2,
                BootInstant::from_nanos(1_200_000_000),
            ),
        ],
        FILE_PORT,
    );
    assert_eq!(ready.instant(), BootInstant::from_nanos(2_210_000_000));
}

#[test]
fn idle_callback_trace_requires_one_answer_before_cat_and_no_refused_answer() {
    let identity = crate::Identity::new(UUID);
    let payload = identity.procedures()[1].reply;
    let [first, reset] = first_contact(payload);
    let idle = answer(IDLE_QUESTION, payload);
    let outgoing = (
        FILE_PORT,
        Header {
            epoch: 7,
            flags: 5,
            ..idle.1
        },
        HEADER_SIZE + 4,
        &[0; 4][..],
    );
    let mut trace = vec![first, reset, outgoing, idle, outgoing];
    assert!(matches_callbacks(trace.iter().copied(), FILE_PORT, 3..4));
    assert!(
        !matches_callbacks([first, reset, outgoing], FILE_PORT, 3..3),
        "missing answer"
    );
    assert!(
        !matches_callbacks(trace.iter().copied(), FILE_PORT, 3..3),
        "late answer"
    );
    trace.push(idle);
    assert!(
        !matches_callbacks(trace.iter().copied(), FILE_PORT, 3..4),
        "double answer"
    );
    trace.pop();
    let refused = answer(UNANSWERED_QUESTION, &[]);
    trace.push(refused);
    assert!(
        !matches_callbacks(trace.iter().copied(), FILE_PORT, 3..4),
        "answer to the refused call"
    );
    trace.pop();
    trace.push((
        refused.0,
        Header {
            flags: 1,
            ..refused.1
        },
        refused.2,
        refused.3,
    ));
    assert!(
        !matches_callbacks(trace, FILE_PORT, 3..4),
        "packet with the refused identity"
    );
}

#[test]
fn idle_callback_trace_checks_answer_shape() {
    let identity = crate::Identity::new(UUID);
    let payload = identity.procedures()[1].reply;
    let [first, reset] = first_contact(payload);
    let (port, header, len, _) = answer(IDLE_QUESTION, payload);
    for malformed in [
        (port + 1, header, len),
        (port, Header { epoch: 0, ..header }, len),
        (
            port,
            Header {
                connection: 16,
                ..header
            },
            len,
        ),
        (port, Header { call: 2, ..header }, len),
        (
            port,
            Header {
                service: ServiceId(2),
                ..header
            },
            len,
        ),
        (
            port,
            Header {
                packet_type: 2,
                ..header
            },
            len,
        ),
        (
            port,
            Header {
                sequence: 2,
                ..header
            },
            len,
        ),
        (port, Header { flags: 5, ..header }, len),
        (port, header, len - 1),
    ] {
        assert!(
            !matches_callbacks(
                [
                    first,
                    reset,
                    (malformed.0, malformed.1, malformed.2, payload)
                ],
                port,
                2..3
            ),
            "{malformed:?}"
        );
    }
}

#[test]
fn callback_trace_checks_identity_payload_and_rejects_zero_bytes() {
    let identity = crate::Identity::new(UUID);
    let payload = identity.procedures()[1].reply;
    let [first, reset] = first_contact(payload);
    let zero = [0; IDENTITY_BYTES];
    assert!(
        !matches_callbacks(
            [first, reset, answer(IDLE_QUESTION, &zero)],
            FILE_PORT,
            2..3
        ),
        "zero idle payload"
    );
    assert!(
        !matches_callbacks(
            [
                answer(FIRST_CONTACT, &zero),
                reset,
                answer(IDLE_QUESTION, &zero)
            ],
            FILE_PORT,
            2..3
        ),
        "equal zero payloads have no capability count"
    );
    let mut other_uuid = UUID;
    other_uuid[15] = 0x55;
    let other = crate::Identity::new(other_uuid);
    assert!(
        !matches_callbacks(
            [
                first,
                reset,
                answer(IDLE_QUESTION, other.procedures()[1].reply)
            ],
            FILE_PORT,
            2..3
        ),
        "UUID changed within one run"
    );
}
