// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bare routes used by fresh combined requests.

use ironafs_cache::routes::Pair;

use super::*;
use fixture::{STATUS_START, data_body, requests_on_wire, status_body};

pub(super) const PAIR_BYTES: usize = size_of::<Pair>();

fn queue_hit(fixture: &TrialFixture, call: u32) {
    file_replies(fixture, call, &[&fixture.frames.replies[2]]);
}

pub(super) fn queue_abort(fixture: &TrialFixture, call: u32) {
    fixture::queue_abort(&fixture.io, call, endpoint(2), -1);
}

pub(super) fn warm(fixture: &TrialFixture, mount: &mut MountRunner<'_, '_, Script>) {
    let resting = fixture.account.reserved();
    queue_status(fixture, 3, 2);
    assert!(matches!(status(mount, 1), Ok(Reply::Attributes(_))));
    assert_eq!(procedures(fixture), [527, 533, 132, 527, 533, 132]);
    assert_eq!(fixture.account.reserved(), resting + FRESH + PAIR_BYTES);
    settle(mount, SettledReply::Accepted { entries: 0 });
    assert_eq!(fixture.account.reserved(), resting + PAIR_BYTES);
    assert!(mount.test_owner().test_combined_location(None));
}

pub(super) fn lookup_file(
    fixture: &TrialFixture,
    mount: &mut MountRunner<'_, '_, Script>,
    status: &[u8],
) -> ironafs_vfs::NodeId {
    let parent = status_body(&fixture.frames, 2, 2048, [8, 8]);
    let mut directory = fixture.frames.replies[3].clone();
    directory[STATUS_START..].copy_from_slice(&parent);
    file_replies(fixture, 3, &[&parent, &directory, status]);
    let Reply::Entry(entry) = fill::lookup(mount, 2, b"small.txt")
    .unwrap() else {
        panic!("expected a freshly looked up file");
    };
    let files = mount.test_crossing_check().test_files().collect::<Vec<_>>();
    assert_eq!(files.len(), 3);
    assert_eq!(files[0].0, files[1].0);
    assert_ne!(files[1].0, files[2].0);
    assert!(
        files
            .iter()
            .all(|(_, _, fence, observed)| fence.is_some() && observed.is_some())
    );
    settle(mount, SettledReply::Accepted { entries: 0 });
    entry.node
}

#[test]
fn a_bare_route_hits_at_three_seconds_and_never_renews() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    warm(&fixture, &mut mount);
    let resting = fixture.account.reserved();

    fixture.time.advance(Duration::from_secs(27));
    queue_hit(&fixture, 3);
    assert!(matches!(status(&mut mount, 2), Ok(Reply::Attributes(_))));
    assert_eq!(mount.test_crossing_tickets().len(), 1);
    assert_eq!(fixture.account.reserved(), resting + FRESH);
    fixture.time.advance(Duration::from_nanos(1));
    settle(&mut mount, SettledReply::Accepted { entries: 0 });

    queue_status(&fixture, 5, 4);
    assert!(matches!(status(&mut mount, 3), Ok(Reply::Attributes(_))));
    assert_eq!(&procedures(&fixture)[6..], [132, 527, 533, 132]);
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
    assert_eq!(fixture.account.reserved(), resting);
}

#[test]
fn a_refused_or_incomplete_entry_cannot_hold_a_slot() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    let resting = fixture.account.reserved();
    let [mut missing, _] = crossing_entries(&fixture.frames);
    patch(&mut missing, 992, 0);
    fixture.io.would_block();
    queue_body(&fixture.io, 3, endpoint(0), &missing);
    assert_eq!(status(&mut mount, 1).unwrap_err(), VfsError::Offline);
    assert_eq!(procedures(&fixture), [527, 533, 132, 527]);
    assert_eq!(fixture.account.reserved(), resting + FRESH);
    settle(&mut mount, SettledReply::Accepted { entries: 0 });

    patch(&mut missing, 992, VOLUME);
    patch(&mut missing, 996, 0);
    fixture.io.would_block();
    queue_location(&fixture.io, &fixture.frames, &missing, 4);
    fixture.frames.queue(&fixture.io, 2, 2);
    assert!(matches!(status(&mut mount, 2), Ok(Reply::Attributes(_))));
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
    assert_eq!(fixture.account.reserved(), resting);
    assert!(!mount.test_owner().test_combined_location(None));
}

#[test]
fn a_route_hit_cannot_supply_the_open_file_proof() {
    for (length, changed_version, expected) in
        [(4, false, VfsError::Protocol), (0, true, VfsError::Stale)]
    {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        warm(&fixture, &mut mount);
        let file = status_body(&fixture.frames, 1, length, [0, 0]);
        let node = lookup_file(&fixture, &mut mount, &file);

        let held = fixture.account.reserved();
        let ids = mount.test_last_ids();
        let before = procedures(&fixture).len();
        let mut returned = file.clone();
        if changed_version {
            patch(&mut returned, 16, 22);
        }
        file_replies(&fixture, 6, &[&file, &data_body(b"", &returned)]);
        assert_eq!(
            open::open_file(&mut mount, 3, node)
            .unwrap_err(),
            expected
        );
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        assert_eq!(&procedures(&fixture)[before..], [132, 65537]);
        assert_eq!(
            fixture.account.reserved(),
            held - if changed_version { 0 } else { PAIR_BYTES }
        );
        assert_eq!(mount.test_last_ids(), ids);
    }
}

#[test]
fn claim_checks_the_borrow_and_its_own_fresh_file_ticket() {
    for event in ["control", "break", "repeat", "loss", "network", "expiry"] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        warm(&fixture, &mut mount);
        fixture.time.advance(Duration::from_secs(26));
        queue_hit(&fixture, 3);
        assert!(matches!(status(&mut mount, 2), Ok(Reply::Attributes(_))));
        let count = live_fence(&mut mount).map(|fence| fence.count)
            .unwrap();
        match event {
            "control" => fixture.io.read(callback(1)),
            "break" => fixture.io.read(fixture::suspect()),
            "repeat" => {
                fixture.io.read(fixture::suspect());
                fixture.io.read(fixture::suspect());
            }
            "loss" => fixture.io.receive_error(ErrorKind::ConnectionReset),
            "network" => mount.test_owner().network_changed(),
            _ => fixture.time.advance(Duration::from_secs(4)),
        }
        let accepted = event == "control";
        assert_eq!(
            mount.check(HeldReply::Answer),
            if accepted {
                Ok(())
            } else {
                Err(VfsError::Stale)
            },
            "{event}"
        );
        mount.settle(if accepted {
            SettledReply::Accepted { entries: 0 }
        } else {
            SettledReply::NotAccepted
        });
        assert!(!mount.end());
        if event == "repeat" {
            assert_eq!(
                live_fence(&mut mount).map(|fence| fence.count),
                Some(count + 2)
            );
        }
        let before = procedures(&fixture).len();
        if matches!(event, "network" | "expiry") {
            queue_status(&fixture, 5, 4);
        } else {
            queue_hit(&fixture, 4);
        }
        if event == "break" {
            assert!(open::opendir(&mut mount, 3).is_ok());
        } else {
            assert!(
                matches!(status(&mut mount, 3), Ok(Reply::Attributes(_))),
                "{event}"
            );
        }
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        let expected: &[u32] = if matches!(event, "network" | "expiry") {
            &[527, 533, 132]
        } else {
            &[132]
        };
        assert_eq!(&procedures(&fixture)[before..], expected, "{event}");
    }
}

#[test]
fn a_bare_borrow_does_not_require_freshness_on_a_same_hold_repeat() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    warm(&fixture, &mut mount);
    fixture.io.would_block();
    queue_abort(&fixture, 3);
    fixture
        .io
        .send_result(crate::Io::Error(ErrorKind::Interrupted));
    let time = fixture.time.clone();
    fixture
        .io
        .after_next_send(move || time.advance(Duration::from_secs(1)));
    assert_eq!(status(&mut mount, 2).unwrap_err(), VfsError::Protocol);
    assert_eq!(&procedures(&fixture)[6..], [132, 132]);
    let wire = requests_on_wire(&fixture.io);
    assert_eq!(wire[6].0[8..12], wire[7].0[8..12]);
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
    queue_hit(&fixture, 4);
    assert!(matches!(status(&mut mount, 3), Ok(Reply::Attributes(_))));
    assert_eq!(&procedures(&fixture)[8..], [132]);
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
}

#[test]
fn a_blocked_bare_borrow_waits_for_new_socket_evidence() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    warm(&fixture, &mut mount);
    fixture.io.would_block();
    fixture.io.send_result(crate::Io::WouldBlock);
    let time = fixture.time.clone();
    let io = fixture.io.clone();
    let body = fixture.frames.replies[2].clone();
    fixture.io.after_next_send(move || {
        time.advance(Duration::from_secs(1));
        io.would_block();
        let after = io.clone();
        io.after_next_send(move || queue_body(&after, 3, endpoint(2), &body));
    });
    assert!(matches!(status(&mut mount, 2), Ok(Reply::Attributes(_))));
    assert_eq!(&procedures(&fixture)[6..], [132, 132]);
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
}

#[test]
fn a_matched_abort_preserves_the_pair_and_a_malformed_reply_retires_it() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    warm(&fixture, &mut mount);
    let resting = fixture.account.reserved();
    let (peer, service, connection) = endpoint(2);
    fixture.io.would_block();
    queue_abort(&fixture, 3);
    assert_eq!(status(&mut mount, 2).unwrap_err(), VfsError::Protocol);
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
    assert_eq!(fixture.account.reserved(), resting);

    file_replies(&fixture, 4, &[&[0; 4]]);
    assert_eq!(status(&mut mount, 3).unwrap_err(), VfsError::Protocol);
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
    assert_eq!(fixture.account.reserved(), resting - PAIR_BYTES);
    assert!(!mount.test_owner().test_combined_location(None));
    assert_eq!(&procedures(&fixture)[6..], [132, 132]);

    queue_plain_location(&fixture, 5);
    queue_body(
        &fixture.io,
        1,
        (peer, service, connection + 4),
        &fixture.frames.replies[2],
    );
    assert!(matches!(status(&mut mount, 4), Ok(Reply::Attributes(_))));
    assert_eq!(&procedures(&fixture)[8..], [527, 533, 132]);
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
}

#[test]
fn a_borrowed_identity_refusal_ends_all_handles_and_claims_without_rpc() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    let pressure = reserve_optional_room(&fixture);
    let first = open_directory(&fixture, &mut mount, 1, 3, 2);
    let second = open_directory(&fixture, &mut mount, 2, 5, 3);
    drop(pressure);
    let [mut entry, _] = crossing_entries(&fixture.frames);
    patch(&mut entry, 996, VOLUME + 2);
    let decoded = decode_entry(&fixture, &entry);
    seed_pair(&mut mount, &decoded, Duration::from_secs(10));
    let resting = fixture.account.reserved();
    let sent = procedures(&fixture);
    assert_eq!(
        information(&mut mount, 3, &first).unwrap_err(),
        VfsError::Stale
    );
    assert!(mount.test_crossing_tickets().is_empty());
    assert!(!mount.test_owner().test_combined_location(None));
    assert_eq!(fixture.account.reserved(), resting + FRESH);
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
    assert_eq!(fixture.account.reserved(), resting - PAIR_BYTES);
    assert_eq!(
        information(&mut mount, 4, &second).unwrap_err(),
        VfsError::Stale
    );
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
    assert_eq!(procedures(&fixture), sent);
    for handle in [first, second] {
        mount
            .release(HandleKind::Directory, mount.root(), &handle)
            .unwrap();
    }
}
