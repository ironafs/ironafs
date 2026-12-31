// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Location qualification and verification of its deciding evidence.

use super::*;

#[test]
fn claim_defeats_a_changed_accepted_borrow() {
    let account = Account::new(4096);
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    let input = replies(OTHER, 2, SECOND);
    for (why, borrow_binding, changed) in [
        (
            "identity refusal",
            true,
            IdentityCheck {
                open: Some(values(3)),
                ..input.check
            },
        ),
        ("missing binding evidence", false, IdentityCheck::new(false)),
    ] {
        let mut routes = routes(&account, 100 * SECOND);
        let fresh = account.reserve(64).unwrap();
        let mut request = start_request(&mut routes, fresh, RequestMode::Serving);
        let binding = borrow_binding.then(|| install_and_borrow_root(&mut request, &now, end));
        let serial = install(&mut request, &input, &now).unwrap().unwrap();
        assert_eq!(
            request.select(key(OTHER), input.check, &now, end),
            Ok(Some(serial)),
            "{why}, initial borrow"
        );
        let mut request = routes.request().unwrap();
        if let Some(binding) = binding {
            borrow_root(&mut request, &now, end, binding);
        }
        assert_eq!(
            request.select(key(OTHER), input.check, &now, end),
            Ok(Some(serial)),
            "{why}, same decision"
        );
        assert_eq!(
            request.select(key(OTHER), changed, &now, end),
            Err(RouteError::Request(VfsError::Stale)),
            "{why}, changed decision"
        );
        assert_eq!(request.check(&now, end), Err(VfsError::Stale), "{why}");
        assert_eq!(
            request.pair(key(OTHER), serial, &now, end).unwrap_err(),
            VfsError::Stale,
            "{why}, borrow is unusable"
        );
        let mut next = restart_request(&mut routes, RequestMode::Serving);
        assert_eq!(
            next.select(key(OTHER), input.check, &now, end),
            Ok(Some(serial)),
            "{why}, kept pair remains"
        );
        drop(routes.finish_request().unwrap());
    }
}

#[test]
fn claim_rechecks_the_original_refusal() {
    let account = Account::new(4096);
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
    let open = IdentityCheck {
        open: Some(values(2)),
        ..IdentityCheck::new(false)
    };
    let strict_open = IdentityCheck {
        require_open_values: true,
        ..open
    };
    let earlier = IdentityCheck {
        earlier: &[values(2)],
        ..IdentityCheck::new(true)
    };
    for (why, name, id, initial, changed, reason, repeat) in [
        (
            "duplicate to unequal",
            OTHER,
            2,
            duplicate,
            unequal,
            IdentityRefusal::DuplicateBindingId,
            true,
        ),
        (
            "unequal to duplicate",
            OTHER,
            2,
            unequal,
            duplicate,
            IdentityRefusal::BindingUuid,
            true,
        ),
        (
            "open to none",
            ROOT,
            1,
            open,
            IdentityCheck::new(false),
            IdentityRefusal::Open,
            true,
        ),
        (
            "open to earlier",
            ROOT,
            1,
            strict_open,
            earlier,
            IdentityRefusal::Open,
            false,
        ),
    ] {
        let mut routes = routes(&account, 100 * SECOND);
        let fresh = account.reserve(64).unwrap();
        let mut request = start_request(&mut routes, fresh, RequestMode::Serving);
        let serial = install(&mut request, &replies(name, id, SECOND), &now)
            .unwrap()
            .unwrap();
        assert_eq!(
            request.select(key(name), initial, &now, end),
            Err(RouteError::Identity(reason)),
            "{why}, first refusal"
        );
        for (check, expected, step) in [
            repeat.then_some((initial, Err(RouteError::Identity(reason)), "same refusal")),
            Some((
                changed,
                Err(RouteError::Request(VfsError::Stale)),
                "changed decision",
            )),
        ]
        .into_iter()
        .flatten()
        {
            let mut request = routes.request().unwrap();
            assert_eq!(
                request.pair(key(name), serial, &now, end).map(|_| ()),
                Err(VfsError::Stale),
                "{why}, {step}, refused pair access"
            );
            assert_eq!(
                request.select(key(name), check, &now, end),
                expected,
                "{why}, {step}, {initial:?}"
            );
        }
        let mut request = routes.request().unwrap();
        assert_eq!(request.check(&now, end), Err(VfsError::Stale), "{why}");
        drop(routes.finish_request().unwrap());
    }
}

#[test]
fn entry_refusal_releases_staging_and_keeps_the_claim_ticket() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    let mut routes = routes(&account, 100 * SECOND);
    let mut request = start_request(&mut routes, fresh, RequestMode::Serving);
    let input = replies(ROOT, 1, SECOND);
    let identity = IdentityCheck {
        open: Some(values(2)),
        ..input.check
    };
    let serial = stage_first_send(&mut request, &input.entry)
        .unwrap()
        .unwrap();
    assert_eq!(account.reserved(), 64 + 240);
    let refused = Err(RouteError::Identity(IdentityRefusal::Open));
    assert_eq!(
        request.check_entry(&input.entry, identity, &now, end),
        refused
    );
    let after_refusal = account.reserved();

    let mut request = routes.request().unwrap();
    assert_eq!(
        request.first_send(input.entry.key, &input.entry.call),
        Ok(Some(serial)),
        "the pending hand-off keeps its serial"
    );
    assert_eq!(
        request.check_entry(&input.entry, identity, &now, end),
        refused,
        "claim recheck"
    );
    assert_eq!(
        request.admit(&input, &now, end),
        Ok(false),
        "dropping the evidence cannot keep the pair"
    );
    assert_eq!(
        after_refusal, 64,
        "entry refusal releases staging immediately"
    );
    assert_eq!(account.reserved(), 64);
    assert_eq!(
        request.select(input.entry.key, input.check, &now, end),
        Ok(None)
    );
    drop(routes.finish_request().unwrap());
}

#[test]
fn ended_borrow_defeats_and_cancels_the_staged_entry() {
    let account = Account::new(4096);
    let now = live(5 * SECOND);
    let short_file = with_permit_end(now, true, deadline(8 * SECOND));
    for (selected, cap, check_at, request_end, expected, observe_first) in [
        (now, 31, 31, 31, VfsError::TimedOut, true),
        (now, 31, 31, 31, VfsError::TimedOut, false),
        (now, 31, 31, 50, VfsError::Stale, false),
        (short_file, 8, 10, 10, VfsError::TimedOut, false),
    ] {
        let end = deadline(request_end * SECOND);
        let mut routes = routes(&account, 100 * SECOND);
        let fresh = account.reserve(64).unwrap();
        let mut request = start_request(&mut routes, fresh, RequestMode::Serving);
        let serial = install(&mut request, &replies(ROOT, 1, SECOND), &now)
            .unwrap()
            .unwrap();
        borrow_root(&mut request, &selected, end, serial);
        assert_ended_borrow_cancels_staged_entry(
            &mut request,
            deadline(cap * SECOND),
            end,
            &live(check_at * SECOND),
            expected,
            observe_first,
            format_args!("sample at {check_at}s, borrow cap at {cap}s"),
        );
    }
}

#[test]
fn entry_decision_checks_deadline_and_closing_first() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let mut routes = routes(&account, 100 * SECOND);
    let mut request = start_request(&mut routes, fresh, RequestMode::Serving);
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
    routes.close();
    let mut request = routes.request().unwrap();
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
    let mut request = start_request(&mut routes, fresh, RequestMode::Serving);
    install_and_borrow_root(&mut request, &now, end);
    let input = replies(OTHER, 2, 6 * SECOND);
    let identity = IdentityCheck {
        open: Some(values(3)),
        ..IdentityCheck::new(true)
    };
    stage_first_send(&mut request, &input.entry)
        .unwrap()
        .unwrap();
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
    let mut request = start_request(&mut routes, fresh, RequestMode::Serving);
    install_and_borrow_root(&mut request, &now, end);
    request.routes.places.first_mut().unwrap().ended = true;
    assert_eq!(
        request.compare_entry(1, IdentityCheck::new(false), values(2), true),
        Err(RouteError::Request(VfsError::Offline))
    );
}

#[test]
fn each_location_ticket_identity_field_matches_the_unchanged_live_link() {
    let account = Account::new(4096);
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
            let fresh = account.reserve(64).unwrap();
            let mut request = start_request(&mut routes, fresh, RequestMode::Serving);
            assert_admission(
                &mut request,
                &input,
                &now,
                Err(RouteError::Request(VfsError::Stale)),
                format_args!("entry={entry}, {field}"),
            );
            drop(routes.finish_request());
        }
    }
}
