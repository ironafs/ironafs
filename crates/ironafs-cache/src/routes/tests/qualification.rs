// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Location qualification and verification of its deciding evidence.

use super::*;

#[test]
fn claim_rejects_switching_the_binding_comparison() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    let duplicate = IdentityCheck {
        binding: Some(values(2)),
        ..IdentityCheck::new(false)
    };
    let unequal = IdentityCheck {
        binding: Some(RouteValues::checked(VolumeId(1), 101, Some(OTHER_SITE))),
        ..IdentityCheck::new(false)
    };
    for (initial, changed, reason) in [
        (duplicate, unequal, IdentityRefusal::DuplicateBindingId),
        (unequal, duplicate, IdentityRefusal::BindingUuid),
    ] {
        let mut routes = routes(&account, 100 * SECOND);
        let mut request = routes.request(&fresh, RequestMode::Serving);
        install(&mut request, &replies(OTHER, 2, SECOND), &now)
            .unwrap()
            .unwrap();
        assert_eq!(
            request.select(key(OTHER), initial, &now, end),
            Err(RouteError::Identity(reason))
        );
        assert_eq!(
            request.select(key(OTHER), initial, &now, end),
            Err(RouteError::Identity(reason))
        );
        assert_eq!(
            request.select(key(OTHER), changed, &now, end),
            Err(RouteError::Request(VfsError::Stale)),
            "{initial:?}"
        );
        assert_eq!(request.check(&now, end), Err(VfsError::Stale));
    }
}

#[test]
fn ended_borrow_defeats_and_cancels_the_staged_entry() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let mut short_file = now;
    short_file.file.as_mut().unwrap().link.expires = deadline(8 * SECOND);
    for (selected, cap, check_at, request_end, expected) in [
        (now, 31, 31, 31, VfsError::TimedOut),
        (now, 31, 31, 50, VfsError::Stale),
        (short_file, 8, 10, 10, VfsError::TimedOut),
    ] {
        let end = deadline(request_end * SECOND);
        let mut routes = routes(&account, 100 * SECOND);
        let mut request = routes.request(&fresh, RequestMode::Serving);
        let serial = install(&mut request, &replies(ROOT, 1, SECOND), &now)
            .unwrap()
            .unwrap();
        assert_eq!(
            request.select(key(ROOT), IdentityCheck::new(false), &selected, end),
            Ok(Some(serial))
        );
        assert_eq!(
            request.check(&live(6 * SECOND), end),
            Ok(deadline(cap * SECOND))
        );
        let entry = replies(OTHER, 2, 6 * SECOND).entry;
        assert!(request.stage());
        assert!(
            request
                .first_send(entry.key, &entry.call)
                .unwrap()
                .is_some()
        );
        assert_eq!(account.reserved(), 64 + 480);
        assert_eq!(request.check(&live(check_at * SECOND), end), Err(expected));
        assert_eq!(
            account.reserved(),
            64 + 240,
            "sample at {check_at}s, borrow cap at {cap}s"
        );
        assert!(request.pending.is_none());
    }
}

#[test]
fn entry_decision_checks_deadline_and_closing_first() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let mut routes = routes(&account, 100 * SECOND);
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let input = replies(ROOT, 1, SECOND);
    let identity = IdentityCheck {
        open: Some(values(2)),
        ..IdentityCheck::new(true)
    };
    let end = deadline(20 * SECOND);
    assert_eq!(
        request.first_send(input.entry.key, &input.entry.call),
        Ok(None)
    );
    assert_eq!(
        request.check_entry(&input.entry, identity, &now, deadline(5 * SECOND)),
        Err(RouteError::Request(VfsError::TimedOut)),
        "deadline reached before identity comparison"
    );
    request.close();
    assert_eq!(
        request.check_entry(
            &input.entry,
            identity,
            &LiveRoute {
                sample: None,
                ..now
            },
            end
        ),
        Err(RouteError::Request(VfsError::TimedOut)),
        "failed sample before Closing"
    );
    assert_eq!(
        request.check_entry(&input.entry, identity, &now, end),
        Err(RouteError::Request(VfsError::Interrupted)),
        "Closing before missing settlement"
    );
}

#[test]
fn entry_decision_checks_ended_binding_before_an_open_difference() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let end = deadline(50 * SECOND);
    let mut routes = routes(&account, 100 * SECOND);
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let serial = install(&mut request, &replies(ROOT, 1, SECOND), &now)
        .unwrap()
        .unwrap();
    assert_eq!(
        request.select(key(ROOT), IdentityCheck::new(false), &now, end),
        Ok(Some(serial))
    );
    let input = replies(OTHER, 2, 6 * SECOND);
    let identity = IdentityCheck {
        open: Some(values(3)),
        ..IdentityCheck::new(true)
    };
    assert!(request.stage());
    assert!(
        request
            .first_send(input.entry.key, &input.entry.call)
            .unwrap()
            .is_some()
    );
    assert_eq!(
        request.check_entry(&input.entry, identity, &live(31 * SECOND), end),
        Err(RouteError::Request(VfsError::Stale))
    );
    assert_eq!(account.reserved(), 64 + 240);
}

#[test]
fn ended_binding_cannot_supply_the_entry_comparison() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    let mut routes = routes(&account, 100 * SECOND);
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let serial = install(&mut request, &replies(ROOT, 1, SECOND), &now)
        .unwrap()
        .unwrap();
    assert_eq!(
        request.select(key(ROOT), IdentityCheck::new(false), &now, end),
        Ok(Some(serial))
    );
    request.routes.places.first_mut().unwrap().ended = true;
    assert_eq!(
        request.compare_entry(1, IdentityCheck::new(false), values(2), true),
        Err(RouteError::Request(VfsError::Offline))
    );
}

#[test]
fn each_location_ticket_identity_field_matches_the_unchanged_live_link() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let mut routes = routes(&account, 100 * SECOND);
    for entry in [true, false] {
        for field in ["owner", "connection", "permit", "peer"] {
            let mut input = replies(ROOT, 1, SECOND);
            let ticket = if entry {
                &mut input.entry.call.ticket
            } else {
                &mut input.address.as_mut().unwrap().call.ticket
            };
            match field {
                "owner" => ticket.owner += 1,
                "connection" => ticket.link.connection += 1,
                "permit" => ticket.link.permit += 1,
                "peer" => ticket.link.peer += 1,
                _ => panic!("unknown test field {field}"),
            }
            let mut request = routes.request(&fresh, RequestMode::Serving);
            assert_eq!(
                install(&mut request, &input, &now),
                Err(RouteError::Request(VfsError::Stale)),
                "entry={entry}, {field}"
            );
            assert_eq!(account.reserved(), 64);
        }
    }
}

#[test]
fn changed_file_qualification_snapshot_is_not_kept() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let mut routes = routes(&account, 100 * SECOND);
    for field in ["server", "peer"] {
        let mut input = replies(ROOT, 1, SECOND);
        let file = input.file.as_mut().unwrap();
        match field {
            "server" => file.server = OTHER_SITE,
            "peer" => file.peer.set_port(7001),
            _ => panic!("unknown test field {field}"),
        }
        let mut request = routes.request(&fresh, RequestMode::Serving);
        assert_eq!(install(&mut request, &input, &now), Ok(None), "{field}");
        assert_eq!(account.reserved(), 64);
    }
}
