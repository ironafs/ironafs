// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Request and reply storage under the mount's byte account.

use ironafs_budget::{Account, PROCESS_BYTES, Reservation};
use ironafs_rx::{
    machine::{Failure, ResendResult},
    packet::PAYLOAD_MAX,
};

use super::receive::peer_ack;
use super::*;

fn with_room(account: &Account, bytes: usize) -> (Script<'_>, Reservation<'_>) {
    let machine = Machine::new().with_safety(account).unwrap();
    let script = Script::open_on(machine);
    let occupied = account
        .reserve(account.ceiling() - account.reserved() - bytes)
        .unwrap();
    (script, occupied)
}

fn begin(script: &mut Script<'_>, request: &[u8]) {
    script.at(
        0,
        Input::StartWithRequestResend(Start {
            request,
            request_cap: request.len(),
            ..start(HANDLE, CALL)
        }),
    );
}

#[test]
fn ack_returns_retained_charge_without_ending_call() {
    for (first, entries) in [(2, &[][..]), (1, &[1][..])] {
        let account = Account::new(PROCESS_BYTES);
        let (mut script, occupied) = with_room(&account, 1);
        begin(&mut script, b"x");
        let request = script.handed(0, 0);
        script.read(1, &peer_ack(&request, first, 8, entries));
        assert_eq!(script.notices, []);
        assert_eq!(account.reserved(), account.ceiling() - 1);
        drop((script, occupied));
        assert_eq!(account.reserved(), 0);
    }
}

#[test]
fn refused_request_charge_preserves_the_default_call() {
    for served in [false, true] {
        let account = Account::new(PROCESS_BYTES);
        let (mut script, _occupied) = with_room(&account, 0);
        let mut ordinary = Script::opened();
        ordinary.at(0, Input::Start(start(HANDLE, CALL)));
        begin(&mut script, b"request");
        let request = script.handed(0, 0);
        assert_eq!(request, ordinary.handed(0, 0));
        for machine in [&mut script, &mut ordinary] {
            machine.at(1_000, Input::Tick);
            assert!(machine.send().is_none());
            if served {
                machine.read(1_001, &data(&request, 1, 4, b"read"));
            } else {
                machine.at(60_000, Input::Tick);
                assert_eq!(
                    machine.notices,
                    [Notice::Call(CALL, Outcome::Failed(Failure::Timeout, true))]
                );
            }
        }
        assert_eq!(script.notices, ordinary.notices);
        if served {
            super::receive::completed(&mut script, b"read", 1_001);
        }
        assert_eq!(script.machine.counts().request_retransmits, 0);
        assert_eq!(account.reserved(), account.ceiling());
    }
}

#[test]
fn retained_request_is_funded_until_the_first_kept_reply_fragment() {
    for first in [1, 2] {
        let account = Account::new(PROCESS_BYTES);
        let (mut script, occupied) = with_room(&account, PAYLOAD_MAX);
        let base = account.reserved();
        let payload = [b'x'; PAYLOAD_MAX];
        begin(&mut script, &payload);
        assert_eq!(account.reserved(), account.ceiling());
        let request = script.handed(0, 0);
        script.at(1_000, Input::Tick);
        let copy = super::resend::resend(
            &mut script,
            ResendResult::Attempted(Some(stamp(1_000).awake)),
        );
        assert_eq!(&copy[28..], &payload);
        assert_eq!(account.reserved(), account.ceiling());

        script.read(1_001, &data(&request, first, 0, &payload));
        assert_eq!(script.notices, []);
        assert_eq!(account.reserved(), base, "first fragment {first}");
        assert_eq!(script.machine.resend_state(HANDLE), None);
        // The prefix, gaps, prefix growth and completed reply share the
        // caller's existing envelope, even with no remaining account room.
        let full = account.reserve(PAYLOAD_MAX).unwrap();
        script.read(1_002, &data(&copy, 3 - first, 0, b"other"));
        script.read(1_003, &data(&copy, 3, 4, &payload));
        let Some(Notice::Call(CALL, Outcome::Completed(reply))) = script.notices.pop() else {
            panic!("expected completion at the account ceiling");
        };
        assert_eq!(account.reserved(), account.ceiling());
        drop((script, occupied, full));
        assert_eq!(account.reserved(), 0, "reply is still held");
        assert_eq!(reply.bytes.len(), 2 * PAYLOAD_MAX + b"other".len());
    }
}
