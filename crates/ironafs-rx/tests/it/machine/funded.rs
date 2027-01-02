// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Request and reply storage under the mount's byte account.

use ironafs_budget::{Account, PROCESS_BYTES, Reservation};
use ironafs_rx::{machine::Failure, packet::PAYLOAD_MAX};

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
fn eligible_start_refuses_full_account_but_default_needs_no_charge() {
    let account = Account::new(PROCESS_BYTES);
    let (mut script, _occupied) = with_room(&account, 0);
    begin(&mut script, b"x");
    script.outcome(CALL, Outcome::Failed(Failure::Resource, false));
    assert!(script.send().is_none());

    script.at(1, Input::Start(start(HANDLE, CALL)));
    let request = script.handed(1, 1);
    script.read(2, &data(&request, 1, 4, b"read"));
    let Some(Notice::Call(CALL, Outcome::Completed(reply))) = script.notices.pop() else {
        panic!("expected an uncharged reply");
    };
    assert_eq!(&*reply.bytes, b"read");
    assert_eq!(account.reserved(), account.ceiling());
}

#[test]
fn request_receipt_returns_before_prefix_or_gap_can_allocate() {
    for sequence in [1, 2] {
        let account = Account::new(PROCESS_BYTES);
        let (mut script, occupied) = with_room(&account, PAYLOAD_MAX);
        let payload = [b'x'; PAYLOAD_MAX];
        begin(&mut script, &payload);
        assert_eq!(account.reserved(), account.ceiling());
        let request = script.handed(0, 0);
        assert_eq!(account.reserved(), account.ceiling());
        script.read(1, &data(&request, sequence, 0, &payload));
        assert_eq!(script.notices, [], "sequence {sequence}");
        assert_eq!(account.reserved(), account.ceiling());
        script.at(2, Input::Cancel(CALL));
        script.outcome(CALL, Outcome::Failed(Failure::Cancelled, true));
        assert_eq!(account.reserved(), account.ceiling() - PAYLOAD_MAX);
        drop((script, occupied));
        assert_eq!(account.reserved(), 0);
        assert_eq!(account.faults(), 0);
    }
}

#[test]
fn reply_allocation_refusal_is_local_and_returns_charges() {
    for sequence in [1, 2] {
        let account = Account::new(PROCESS_BYTES);
        let (mut script, occupied) = with_room(&account, 1);
        begin(&mut script, b"x");
        let request = script.handed(0, 0);
        script.read(1, &data(&request, sequence, 0, b"too large for account"));
        script.outcome(CALL, Outcome::Failed(Failure::Resource, true));
        assert!(script.send().is_none());
        assert_eq!(account.reserved(), account.ceiling() - 1);
        drop((script, occupied));
        assert_eq!(account.reserved(), 0);
    }
}

#[test]
fn prefix_replacement_requires_room_for_old_and_new() {
    for (room, completes) in [(8, false), (12, true)] {
        let account = Account::new(PROCESS_BYTES);
        let (mut script, occupied) = with_room(&account, room);
        begin(&mut script, b"x");
        let request = script.handed(0, 0);
        script.read(1, &data(&request, 1, 0, b"abcd"));
        assert_eq!(account.reserved(), account.ceiling() - room + 4);
        script.read(2, &data(&request, 2, 4, b"efgh"));
        if completes {
            let Some(Notice::Call(CALL, Outcome::Completed(reply))) = script.notices.pop() else {
                panic!("expected a funded reply");
            };
            assert_eq!(&*reply.bytes, b"abcdefgh");
            assert_eq!(account.reserved(), account.ceiling() - room + 8);
            drop((script, occupied));
            assert_eq!(
                account.reserved(),
                8,
                "completion owns the replacement receipt"
            );
            drop(reply);
        } else {
            script.outcome(CALL, Outcome::Failed(Failure::Resource, true));
            assert_eq!(account.reserved(), account.ceiling() - room);
            drop((script, occupied));
        }
        assert_eq!(account.reserved(), 0);
        assert_eq!(account.faults(), 0);
    }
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
fn closing_a_gap_keeps_it_funded_during_prefix_replacement() {
    for (room, completes) in [(6, false), (8, true)] {
        let account = Account::new(PROCESS_BYTES);
        let (mut script, occupied) = with_room(&account, room);
        begin(&mut script, b"x");
        let request = script.handed(0, 0);
        script.read(1, &data(&request, 2, 4, b"cd"));
        assert_eq!(account.reserved(), account.ceiling() - room + 2);
        script.read(2, &data(&request, 1, 0, b"ab"));
        if completes {
            let Some(Notice::Call(CALL, Outcome::Completed(reply))) = script.notices.pop() else {
                panic!("expected reassembled reply");
            };
            assert_eq!(&*reply.bytes, b"abcd");
            assert_eq!(account.reserved(), account.ceiling() - room + 4);
            drop(reply);
        } else {
            script.outcome(CALL, Outcome::Failed(Failure::Resource, true));
        }
        assert_eq!(account.reserved(), account.ceiling() - room);
        drop((script, occupied));
        assert_eq!(account.reserved(), 0);
        assert_eq!(account.faults(), 0);
    }
}

#[test]
fn closing_one_gap_returns_only_its_share_of_the_live_receipt() {
    let account = Account::new(PROCESS_BYTES);
    let (mut script, occupied) = with_room(&account, 10);
    begin(&mut script, b"x");
    let request = script.handed(0, 0);
    let fixed = account.ceiling() - 10;
    script.read(1, &data(&request, 2, 0, b"cd"));
    script.read(2, &data(&request, 4, 0, b"gh"));
    assert_eq!(account.reserved(), fixed + 4);
    script.read(3, &data(&request, 1, 0, b"ab"));
    assert_eq!(script.notices, []);
    assert_eq!(
        account.reserved(),
        fixed + 6,
        "a four-byte prefix and one two-byte gap stay funded"
    );
    drop((script, occupied));
    assert_eq!(account.reserved(), 0);
}
