// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synthetic packet traces for the idle-callback witness.

use super::*;

const FILE_PORT: u16 = 7000;

fn answer(question: SendHeader, payload: usize) -> (u16, Header, usize) {
    let bytes = crate::model::packet(question, 1, 1, 4, &vec![0; payload]);
    let header = Header::decode(bytes.first_chunk().unwrap()).unwrap();
    (FILE_PORT, header, bytes.len())
}

fn first_contact() -> [(u16, Header, usize); 2] {
    [
        answer(FIRST_CONTACT, IDENTITY_BYTES),
        answer(
            SendHeader {
                call: 2,
                ..FIRST_CONTACT
            },
            0,
        ),
    ]
}

#[test]
fn idle_callback_trace_requires_one_answer_before_cat_and_no_refused_answer() {
    let [first, reset] = first_contact();
    let idle = answer(IDLE_QUESTION, IDENTITY_BYTES);
    let outgoing = (
        FILE_PORT,
        Header {
            epoch: 7,
            flags: 5,
            ..idle.1
        },
        HEADER_SIZE + 4,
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
    let refused = answer(UNANSWERED_QUESTION, 0);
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
    ));
    assert!(
        !matches_callbacks(trace, FILE_PORT, 3..4),
        "packet with the refused identity"
    );
}

#[test]
fn idle_callback_trace_checks_answer_shape() {
    let [first, reset] = first_contact();
    let (port, header, len) = answer(IDLE_QUESTION, IDENTITY_BYTES);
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
            !matches_callbacks([first, reset, malformed], port, 2..3),
            "{malformed:?}"
        );
    }
}
