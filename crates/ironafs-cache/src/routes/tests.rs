// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Kept-route decisions under caller-supplied samples and checked replies.

mod qualification;

use super::*;
use crate::proof::TicketIdentity;
use ironafs_time::{AwakeInstant, Doubt, WallTime};

const SECOND: u64 = 1_000_000_000;
const ROOT: &str = "root";
const OTHER: &str = "Root.other";
const PEER: SocketAddr = SocketAddr::new(IpAddr::V4(core::net::Ipv4Addr::new(192, 0, 2, 1)), 7000);
const SITE: ServerUuid = ServerUuid([1; 16]);
const OTHER_SITE: ServerUuid = ServerUuid([2; 16]);

fn stamp(nanos: u64) -> Stamp {
    Stamp {
        boot: BootInstant::from_nanos(nanos),
        awake: AwakeInstant::from_nanos(nanos),
        wall: WallTime::UNIX_EPOCH,
        doubt: Doubt { boot: 0, awake: 0 },
        episodes: 0,
    }
}

fn deadline(nanos: u64) -> BootDeadline {
    BootDeadline::at(stamp(nanos).boot)
}

fn scope() -> RouteScope {
    RouteScope {
        context: ContextId(1),
        credential: CredentialGeneration(2),
        binding: BindingId(3),
        cell: CacheCell {
            cell: 4,
            protocol: 5,
            configuration: [6; 16],
        },
        security: 7,
    }
}

fn key(name: &str) -> RouteKey<'_> {
    RouteKey {
        scope: scope(),
        name,
    }
}

fn link(serial: u64) -> RouteLink {
    RouteLink {
        identity: LinkIdentity {
            connection: serial,
            permit: serial + 1,
            peer: serial + 2,
        },
        expires: deadline(20_000 * SECOND),
    }
}

fn file_link(link: RouteLink) -> FileRouteLink {
    FileRouteLink {
        link,
        server: SITE,
        peer: PEER,
    }
}

fn live(nanos: u64) -> LiveRoute {
    LiveRoute {
        sample: Some(stamp(nanos)),
        scope: scope(),
        owner: 10,
        endpoint: 11,
        network: 12,
        fence: Fence {
            count: 13,
            period: 14,
        },
        location: Some(link(20)),
        file: Some(file_link(link(30))),
    }
}

fn call(id: u64, nanos: u64) -> LocationCall {
    LocationCall {
        ticket: TicketIdentity {
            owner: 10,
            endpoint: 11,
            link: link(20).identity,
            call: id,
        },
        network: 12,
        first_sent: Some(stamp(nanos)),
    }
}

fn values(id: u32) -> RouteValues {
    RouteValues::checked(VolumeId(id), id + 100, Some(SITE))
}

fn replies(name: &str, id: u32, sent: u64) -> Replies<'_> {
    let id_call = sent / SECOND * 10 + u64::from(id);
    let entry_call = call(id_call, sent);
    let identity = SiteIdentity {
        key: key(name),
        volume: VolumeId(id),
        server: SITE,
    };
    Replies {
        entry: Entry {
            key: key(name),
            call: entry_call,
            values: values(id),
            site: Some(0),
            releasing: false,
        },
        address: Some(Address {
            call: call(id_call + 4, sent + SECOND),
            entry_call: id_call,
            site: identity,
            returned: SITE,
            peer: PEER,
        }),
        file: Some(file_link(link(30))),
        check: IdentityCheck {
            binding: (name == OTHER).then(|| values(1)),
            ..IdentityCheck::new(false)
        },
    }
}

fn routes(account: &Account, mark: u64) -> Routes<'_, 'static, 2> {
    const NAMES: &[&str] = &[ROOT, OTHER];
    Routes::new(account, scope(), NAMES, 10, PEER, deadline(mark)).unwrap()
}

#[track_caller]
fn install<const N: usize>(
    request: &mut Request<'_, '_, '_, N>,
    input: &Replies<'_>,
    now: &LiveRoute,
) -> Result<Option<RouteSerial>, RouteError> {
    assert!(request.stage());
    let serial = request
        .first_send(input.entry.key, &input.entry.call)
        .map_err(RouteError::Request)?;
    request
        .admit(input, now, deadline(u64::MAX))
        .map(|kept| if kept { serial } else { None })
}

#[test]
fn startup_empty_and_each_key_field_checked() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let now = live(5 * SECOND);
    let identity = IdentityCheck::new(false);
    let end = deadline(u64::MAX);
    assert_eq!(request.select(key(ROOT), identity, &now, end), Ok(None));
    assert_eq!(request.select(key(OTHER), identity, &now, end), Ok(None));
    let serial = install(&mut request, &replies(ROOT, 1, SECOND), &now)
        .unwrap()
        .unwrap();
    assert_eq!(request.select(key(OTHER), identity, &now, end), Ok(None));
    for wrong in [
        RouteScope {
            context: ContextId(11),
            ..scope()
        },
        RouteScope {
            credential: CredentialGeneration(12),
            ..scope()
        },
        RouteScope {
            binding: BindingId(13),
            ..scope()
        },
        RouteScope {
            cell: CacheCell {
                cell: 14,
                ..scope().cell
            },
            ..scope()
        },
        RouteScope {
            cell: CacheCell {
                protocol: 15,
                ..scope().cell
            },
            ..scope()
        },
        RouteScope {
            cell: CacheCell {
                configuration: [16; 16],
                ..scope().cell
            },
            ..scope()
        },
        RouteScope {
            security: 17,
            ..scope()
        },
    ] {
        assert_eq!(
            request.select(
                RouteKey {
                    scope: wrong,
                    name: ROOT
                },
                identity,
                &now,
                end
            ),
            Ok(None),
            "{wrong:?}"
        );
    }
    assert_eq!(request.select(key("Root"), identity, &now, end), Ok(None));
    assert_eq!(
        request.select(key(ROOT), identity, &now, end),
        Ok(Some(serial))
    );
}

#[test]
fn immutable_stamps_and_sending_mark() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 29 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let input = replies(ROOT, 1, SECOND);
    let now = live(5 * SECOND);
    let serial = install(&mut request, &input, &now).unwrap().unwrap();
    for time in [5 * SECOND, 26 * SECOND] {
        let now = live(time);
        assert_eq!(
            request.select(
                key(ROOT),
                IdentityCheck::new(false),
                &now,
                deadline(u64::MAX)
            ),
            Ok(Some(serial))
        );
        let pair = request
            .pair(key(ROOT), serial, &now, deadline(100 * SECOND))
            .unwrap();
        assert_eq!(pair.first_sends(), (stamp(SECOND), stamp(2 * SECOND)));
        assert_eq!(pair.end(), deadline(29 * SECOND));
    }
    assert_eq!(
        request.check(&live(29 * SECOND - 1), deadline(100 * SECOND)),
        Ok(deadline(29 * SECOND))
    );
    assert_eq!(
        request.check(&live(29 * SECOND), deadline(100 * SECOND)),
        Err(VfsError::Stale)
    );
    assert_eq!(
        request.check(&live(29 * SECOND + 1), deadline(29 * SECOND - 1)),
        Err(VfsError::TimedOut)
    );
}

#[test]
fn three_second_margin_and_no_hit_renewal() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let serial = {
        let mut request = routes.request(&fresh, RequestMode::Serving);
        install(&mut request, &replies(ROOT, 1, SECOND), &live(4 * SECOND))
            .unwrap()
            .unwrap()
    };
    assert_eq!(
        routes.request(&fresh, RequestMode::Serving).select(
            key(ROOT),
            IdentityCheck::new(false),
            &live(28 * SECOND - 1),
            deadline(u64::MAX)
        ),
        Ok(Some(serial))
    );
    assert_eq!(
        routes.request(&fresh, RequestMode::Serving).select(
            key(ROOT),
            IdentityCheck::new(false),
            &live(28 * SECOND),
            deadline(u64::MAX)
        ),
        Ok(Some(serial))
    );
    assert_eq!(
        routes.request(&fresh, RequestMode::Serving).select(
            key(ROOT),
            IdentityCheck::new(false),
            &live(28 * SECOND + 1),
            deadline(u64::MAX)
        ),
        Ok(None)
    );
    assert_eq!(
        routes.request(&fresh, RequestMode::Serving).select(
            key(ROOT),
            IdentityCheck::new(false),
            &live(31 * SECOND),
            deadline(u64::MAX)
        ),
        Ok(None)
    );
    assert_eq!(
        routes.request(&fresh, RequestMode::Serving).select(
            key(ROOT),
            IdentityCheck::new(false),
            &live(31 * SECOND + 1),
            deadline(u64::MAX)
        ),
        Ok(None)
    );
}

#[test]
fn checked_pair_admission_refusals() {
    let account = Account::new(4096);
    let mut routes = routes(&account, u64::MAX);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let input = replies(ROOT, 1, SECOND);
    let addr = input.address.unwrap();
    let entry = input.entry;
    let mut refuses = |broken: &Replies<'_>, expected, why| {
        let mut request = routes.request(&fresh, RequestMode::Serving);
        assert_eq!(install(&mut request, broken, &now), expected, "{why}");
    };
    let offline = Err(RouteError::Request(VfsError::Offline));
    let stale = Err(RouteError::Request(VfsError::Stale));
    let mut broken = input;
    broken.address = None;
    refuses(&broken, offline, "incomplete");
    let mut wrong_address = addr;
    wrong_address.entry_call = 100;
    broken.address = Some(wrong_address);
    refuses(&broken, stale, "swapped calls");
    wrong_address = addr;
    wrong_address.returned = OTHER_SITE;
    broken.address = Some(wrong_address);
    refuses(&broken, stale, "reply UUID");
    wrong_address = addr;
    wrong_address.site.server = OTHER_SITE;
    wrong_address.returned = OTHER_SITE;
    broken.address = Some(wrong_address);
    refuses(&broken, stale, "requested UUID");
    wrong_address = addr;
    wrong_address.peer.set_port(7001);
    broken.address = Some(wrong_address);
    refuses(&broken, offline, "peer");
    broken = input;
    broken.entry.site = None;
    refuses(&broken, offline, "layout");
    broken.entry = entry;
    broken.entry.releasing = true;
    refuses(&broken, Ok(None), "release");
    broken.entry = entry;
    broken.entry.values = RouteValues::default();
    refuses(&broken, offline, "open values");
    broken.entry = entry;
    broken.entry.call.first_sent = None;
    refuses(&broken, stale, "527 stamp");
    broken.entry = entry;
    wrong_address = addr;
    wrong_address.call.first_sent = None;
    broken.address = Some(wrong_address);
    refuses(&broken, stale, "533 stamp");
    wrong_address.call = call(22, 6 * SECOND);
    broken.address = Some(wrong_address);
    refuses(&broken, stale, "future stamp");
    broken = input;
    broken.check.open = Some(values(3));
    refuses(
        &broken,
        Err(RouteError::Identity(IdentityRefusal::Open)),
        "identity refusal",
    );
    broken = replies(OTHER, 2, SECOND);
    broken.check.binding = None;
    refuses(&broken, offline, "binding site");
    let mut request = routes.request(&fresh, RequestMode::Serving);
    assert_eq!(
        install(&mut request, &input, &LiveRoute { file: None, ..now }),
        Ok(None),
        "file link"
    );
    assert_eq!(
        install(&mut request, &input, &live(31 * SECOND)),
        Ok(None),
        "expired at admission"
    );
    let sent = u64::MAX - 10 * SECOND;
    let overflow = replies(ROOT, 1, sent);
    let long = RouteLink {
        expires: deadline(u64::MAX),
        ..link(20)
    };
    let now = LiveRoute {
        location: Some(long),
        file: Some(file_link(RouteLink {
            identity: link(30).identity,
            ..long
        })),
        ..live(sent + 2 * SECOND)
    };
    assert_eq!(install(&mut request, &overflow, &now), Ok(None), "overflow");
}

#[test]
fn first_send_order_and_borrow_prevent_wrong_replacement() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let now = live(6 * SECOND);
    let initial = replies(ROOT, 1, 3 * SECOND);
    let later = replies(ROOT, 2, 3 * SECOND);
    let serial = {
        let mut request = routes.request(&fresh, RequestMode::Serving);
        let first = install(&mut request, &initial, &now).unwrap().unwrap();
        let next = install(&mut request, &later, &now).unwrap().unwrap();
        assert_ne!(next, first);
        assert_eq!(
            install(&mut request, &replies(ROOT, 3, SECOND), &now),
            Ok(None),
            "earlier boot send"
        );
        assert_eq!(
            install(&mut request, &later, &now),
            Ok(None),
            "duplicate call"
        );
        assert_eq!(
            request.select(
                key(ROOT),
                IdentityCheck::new(false),
                &now,
                deadline(u64::MAX)
            ),
            Ok(Some(next))
        );
        next
    };
    let mut request = routes.request(&fresh, RequestMode::Serving);
    assert_eq!(
        request.select(
            key(ROOT),
            IdentityCheck::new(false),
            &now,
            deadline(u64::MAX)
        ),
        Ok(Some(serial))
    );
    assert_eq!(
        install(&mut request, &replies(ROOT, 1, 4 * SECOND), &now),
        Ok(None)
    );
    assert_eq!(
        request
            .pair(key(ROOT), serial, &now, deadline(120 * SECOND))
            .unwrap()
            .volume(),
        VolumeId(2)
    );
}

#[test]
fn checks_fence_each_changed_live_value() {
    let next = live(6 * SECOND);
    let mut boot_doubt = stamp(6 * SECOND);
    boot_doubt.doubt.boot = 1;
    let mut awake_doubt = stamp(6 * SECOND);
    awake_doubt.doubt.awake = 1;
    let mut new_location_permit = link(20);
    new_location_permit.identity.permit = 99;
    let mut new_file_permit = link(30);
    new_file_permit.identity.permit = 99;
    let mut new_period = next.fence;
    new_period.period = 99;
    let cases = [
        (
            LiveRoute {
                network: 99,
                ..next
            },
            "network",
        ),
        (
            LiveRoute {
                endpoint: 99,
                ..next
            },
            "endpoint",
        ),
        (
            LiveRoute {
                sample: None,
                ..next
            },
            "sample",
        ),
        (
            LiveRoute {
                sample: Some(boot_doubt),
                ..next
            },
            "boot doubt",
        ),
        (
            LiveRoute {
                sample: Some(awake_doubt),
                ..next
            },
            "awake doubt",
        ),
        (
            LiveRoute {
                location: None,
                ..next
            },
            "location link loss",
        ),
        (LiveRoute { file: None, ..next }, "file link loss"),
        (
            LiveRoute {
                location: Some(link(40)),
                ..next
            },
            "location replacement",
        ),
        (
            LiveRoute {
                file: Some(file_link(link(40))),
                ..next
            },
            "file replacement",
        ),
        (
            LiveRoute {
                location: Some(new_location_permit),
                ..next
            },
            "location permit",
        ),
        (
            LiveRoute {
                file: Some(file_link(new_file_permit)),
                ..next
            },
            "file permit",
        ),
        (
            LiveRoute {
                fence: new_period,
                ..next
            },
            "period",
        ),
    ];
    for (changed, why) in cases {
        assert_fence(&changed, why);
    }
}

#[track_caller]
fn assert_fence(changed: &LiveRoute, why: &str) {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let next = live(6 * SECOND);
    let mut routes = routes(&account, 100 * SECOND);
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let serial = install(&mut request, &replies(ROOT, 1, SECOND), &now)
        .unwrap()
        .unwrap();
    assert_eq!(
        request.select(
            key(ROOT),
            IdentityCheck::new(false),
            &now,
            deadline(u64::MAX)
        ),
        Ok(Some(serial))
    );
    let error = if changed.sample.is_none() {
        VfsError::TimedOut
    } else {
        VfsError::Stale
    };
    assert_eq!(
        request.check(changed, deadline(120 * SECOND)),
        Err(error),
        "{why}"
    );
    drop(request);
    assert_eq!(
        routes.request(&fresh, RequestMode::Serving).select(
            key(ROOT),
            IdentityCheck::new(false),
            &next,
            deadline(u64::MAX)
        ),
        Ok(None),
        "{why}"
    );
}

#[test]
fn two_names_use_the_earliest_borrow_without_count_fence() {
    for (root_sent, other_sent) in [(SECOND, 2 * SECOND), (2 * SECOND, SECOND)] {
        let account = Account::new(4096);
        let mut routes = routes(&account, 100 * SECOND);
        let fresh = account.reserve(64).unwrap();
        let now = live(5 * SECOND);
        let mut request = routes.request(&fresh, RequestMode::Serving);
        let first = install(&mut request, &replies(ROOT, 1, root_sent), &now)
            .unwrap()
            .unwrap();
        let second = install(&mut request, &replies(OTHER, 2, other_sent), &now)
            .unwrap()
            .unwrap();
        assert_eq!(
            request.select(
                key(ROOT),
                IdentityCheck::new(false),
                &now,
                deadline(u64::MAX)
            ),
            Ok(Some(first))
        );
        assert_eq!(
            request.select(
                key(OTHER),
                IdentityCheck {
                    binding: Some(values(1)),
                    ..IdentityCheck::new(false)
                },
                &now,
                deadline(u64::MAX)
            ),
            Ok(Some(second))
        );
        let now = LiveRoute {
            fence: Fence {
                count: 99,
                ..now.fence
            },
            ..now
        };
        assert_eq!(
            request.check(&now, deadline(120 * SECOND)),
            Ok(deadline(31 * SECOND))
        );
        assert_eq!(
            request
                .pair(key(ROOT), second, &now, deadline(120 * SECOND))
                .unwrap_err(),
            VfsError::Stale
        );
        assert_eq!(
            request.check(&live(31 * SECOND), deadline(120 * SECOND)),
            Err(VfsError::Stale)
        );
    }
}

#[test]
fn stop_closing_and_link_retirement_fence_before_freeing() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    for stop in [false, true] {
        let mut routes = routes(&account, 100 * SECOND);
        let base = account.reserved();
        let mut request = routes.request(&fresh, RequestMode::Serving);
        install(&mut request, &replies(ROOT, 1, SECOND), &now)
            .unwrap()
            .unwrap();
        install(&mut request, &replies(OTHER, 2, SECOND), &now)
            .unwrap()
            .unwrap();
        assert!(
            request
                .select(
                    key(ROOT),
                    IdentityCheck::new(false),
                    &now,
                    deadline(u64::MAX)
                )
                .unwrap()
                .is_some()
        );
        assert!(request.stage());
        assert_eq!(account.reserved(), base + 720);
        if stop {
            request.stop();
        } else {
            request.close();
        }
        assert_eq!(account.reserved(), base);
        assert_eq!(
            request.check(&now, deadline(120 * SECOND)),
            Err(VfsError::Interrupted)
        );
        assert!(!request.stage());
    }
    let mut routes = routes(&account, 100 * SECOND);
    let base = account.reserved();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    install(&mut request, &replies(ROOT, 1, SECOND), &now)
        .unwrap()
        .unwrap();
    install(&mut request, &replies(OTHER, 2, SECOND), &now)
        .unwrap()
        .unwrap();
    assert!(
        request
            .select(
                key(ROOT),
                IdentityCheck::new(false),
                &now,
                deadline(u64::MAX)
            )
            .unwrap()
            .is_some()
    );
    request.retire_link(30);
    assert_eq!(account.reserved(), base);
    assert_eq!(
        request.check(&now, deadline(120 * SECOND)),
        Err(VfsError::Stale)
    );
}

#[test]
fn differences_compare_known_values_even_with_missing_evidence() {
    let previous = values(1);
    let sparse = RouteValues::checked(VolumeId(2), 0, None);
    let missing = RouteValues::checked(VolumeId(0), 1 << 31, None);
    assert!(previous.differs(sparse));
    assert!(sparse.differs(previous));
    assert!(!previous.differs(missing));
    assert!(!missing.differs(previous));
    assert!(previous.differs(RouteValues::checked(VolumeId(1), 102, None)));
    assert!(previous.differs(RouteValues::checked(VolumeId(0), 0, Some(OTHER_SITE))));
    assert_eq!(
        IdentityCheck {
            earlier: &[previous],
            ..IdentityCheck::new(false)
        }
        .entry(sparse),
        Err(IdentityRefusal::Earlier)
    );
    assert_eq!(
        IdentityCheck {
            recorded: &[VolumeId(1)],
            ..IdentityCheck::new(false)
        }
        .entry(sparse),
        Err(IdentityRefusal::Recorded)
    );
    assert_eq!(
        IdentityCheck {
            binding: Some(values(2)),
            ..IdentityCheck::new(false)
        }
        .entry(sparse),
        Err(IdentityRefusal::DuplicateBindingId)
    );
    assert_eq!(
        IdentityCheck {
            binding: Some(previous),
            ..IdentityCheck::new(false)
        }
        .site(RouteValues::checked(VolumeId(2), 0, Some(OTHER_SITE))),
        Err(IdentityRefusal::BindingUuid)
    );
}

#[test]
fn byte_room_keeps_fresh_priority_and_releases_staging() {
    assert_eq!(size_of::<Pair>(), 240);
    let account = Account::new(1400);
    let safety = account.reserve(96).unwrap();
    let mut routes = routes(&account, 100 * SECOND);
    let base = account.reserved();
    let fresh = account.reserve(account.ceiling() - base - 239).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    assert!(!request.stage());
    drop(request);
    drop(fresh);
    let fresh = account.reserve(account.ceiling() - base - 240).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    assert!(request.stage());
    assert!(!request.stage());
    request.cancel_candidate();
    assert_eq!(account.reserved(), account.ceiling() - 240);
    let input = replies(ROOT, 1, SECOND);
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    assert!(request.stage());
    assert!(
        request
            .first_send(key(ROOT), &input.entry.call)
            .unwrap()
            .is_some()
    );
    assert_eq!(request.admit(&input, &now, end), Ok(false), "slot room");
    assert_eq!(request.check(&now, end), Ok(end));
    assert_eq!(account.reserved(), account.ceiling() - 240);
    drop(request);
    drop(fresh);
    drop(routes);
    drop(safety);
    assert_eq!(account.reserved(), 0);
    assert_eq!(account.faults(), 0);
}

#[test]
fn failed_sample_between_replies_defeats_staged_candidate() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let base = account.reserved();
    let now = live(5 * SECOND);
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let input = replies(ROOT, 1, SECOND);
    assert!(request.stage());
    let first = request
        .first_send(input.entry.key, &input.entry.call)
        .unwrap()
        .unwrap();
    assert_eq!(
        request.first_send(input.entry.key, &input.entry.call),
        Ok(Some(first))
    );
    assert_eq!(
        request.check(
            &LiveRoute {
                sample: None,
                ..now
            },
            deadline(100 * SECOND)
        ),
        Err(VfsError::TimedOut)
    );
    assert_eq!(
        request.check(&now, deadline(u64::MAX)),
        Err(VfsError::Stale)
    );
    assert_eq!(
        request.admit(&input, &now, deadline(u64::MAX)),
        Err(RouteError::Request(VfsError::Stale)),
        "failed sample must defeat the staged calls"
    );
    assert_eq!(account.reserved(), base);
}

#[test]
fn expiry_keeps_storage_until_selection() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let base = account.reserved();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    install(&mut request, &replies(ROOT, 1, SECOND), &live(4 * SECOND))
        .unwrap()
        .unwrap();
    assert!(
        request
            .select(
                key(ROOT),
                IdentityCheck::new(false),
                &live(4 * SECOND),
                deadline(u64::MAX)
            )
            .unwrap()
            .is_some()
    );
    assert_eq!(
        request.check(&live(31 * SECOND), deadline(120 * SECOND)),
        Err(VfsError::Stale)
    );
    assert_eq!(account.reserved(), base + 240);
    drop(request);
    assert_eq!(
        routes.request(&fresh, RequestMode::Serving).select(
            key(ROOT),
            IdentityCheck::new(false),
            &live(31 * SECOND),
            deadline(u64::MAX)
        ),
        Ok(None)
    );
    assert_eq!(account.reserved(), base);
}

#[test]
fn borrowed_pair_checks_file_identity_and_survives_handle_difference() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let serial = install(&mut request, &replies(ROOT, 1, SECOND), &now)
        .unwrap()
        .unwrap();
    assert_eq!(
        request.select(
            key(ROOT),
            IdentityCheck::new(false),
            &now,
            deadline(u64::MAX)
        ),
        Ok(Some(serial))
    );
    let pair = request
        .pair(key(ROOT), serial, &now, deadline(120 * SECOND))
        .unwrap();
    assert_eq!(pair.check_file(VolumeId(1), SITE, PEER), Ok(()));
    assert_eq!(
        pair.check_file(VolumeId(2), SITE, PEER),
        Err(VfsError::Stale)
    );
    assert_eq!(
        pair.check_file(VolumeId(1), OTHER_SITE, PEER),
        Err(VfsError::Stale)
    );
    assert_eq!(
        pair.check_file(VolumeId(1), SITE, SocketAddr::new(PEER.ip(), 7001)),
        Err(VfsError::Stale)
    );
    assert_eq!(
        IdentityCheck {
            open: Some(values(2)),
            ..IdentityCheck::new(false)
        }
        .entry(pair.values()),
        Err(IdentityRefusal::Open)
    );
    drop(request);
    assert_eq!(
        routes.request(&fresh, RequestMode::Serving).select(
            key(ROOT),
            IdentityCheck::new(false),
            &now,
            deadline(u64::MAX)
        ),
        Ok(Some(serial))
    );
}

#[test]
fn changing_mount_scope_stops_and_period_loss_requires_a_new_file_link() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let mut request = routes.request(&fresh, RequestMode::Serving);
    install(&mut request, &replies(ROOT, 1, SECOND), &now)
        .unwrap()
        .unwrap();
    assert!(
        request
            .select(
                key(ROOT),
                IdentityCheck::new(false),
                &now,
                deadline(u64::MAX)
            )
            .unwrap()
            .is_some()
    );
    let changed = LiveRoute {
        fence: Fence {
            period: 88,
            ..now.fence
        },
        ..now
    };
    assert_eq!(
        request.check(&changed, deadline(120 * SECOND)),
        Err(VfsError::Stale)
    );
    drop(request);
    let mut request = routes.request(&fresh, RequestMode::Serving);
    assert_eq!(
        install(&mut request, &replies(ROOT, 1, 2 * SECOND), &changed),
        Ok(None)
    );
    let new_file = LiveRoute {
        file: Some(file_link(link(40))),
        ..changed
    };
    let mut input = replies(ROOT, 1, 2 * SECOND);
    input.file = new_file.file;
    assert!(install(&mut request, &input, &new_file).unwrap().is_some());
    let rebound = LiveRoute {
        scope: RouteScope {
            binding: BindingId(44),
            ..scope()
        },
        ..new_file
    };
    assert_eq!(
        request.check(&rebound, deadline(120 * SECOND)),
        Err(VfsError::Interrupted)
    );
    assert_eq!(
        request.select(
            key(ROOT),
            IdentityCheck::new(false),
            &new_file,
            deadline(u64::MAX)
        ),
        Err(RouteError::Request(VfsError::Interrupted))
    );
}

#[test]
fn network_change_blocks_the_next_hand_off_even_without_a_borrow() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let now = live(5 * SECOND);
    let input = replies(ROOT, 1, SECOND);
    assert!(request.stage());
    assert!(
        request
            .first_send(key(ROOT), &input.entry.call)
            .unwrap()
            .is_some()
    );
    assert_eq!(
        request.check(&LiveRoute { network: 99, ..now }, deadline(100 * SECOND)),
        Err(VfsError::Stale)
    );
    assert_eq!(
        request.admit(&input, &now, deadline(u64::MAX)),
        Err(RouteError::Request(VfsError::Stale))
    );
}

#[test]
fn repeated_first_send_keeps_the_serial() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let input = replies(ROOT, 1, SECOND);
    assert!(request.stage());
    let first = request
        .first_send(key(ROOT), &input.entry.call)
        .unwrap()
        .unwrap();
    assert_eq!(
        request.first_send(key(ROOT), &input.entry.call),
        Ok(Some(first))
    );
    assert_eq!(
        request.admit(&input, &live(5 * SECOND), deadline(u64::MAX)),
        Ok(true)
    );
}

#[test]
fn boot_expiry_counts_sleep() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let now = live(5 * SECOND);
    install(&mut request, &replies(ROOT, 1, SECOND), &now)
        .unwrap()
        .unwrap();
    assert!(
        request
            .select(
                key(ROOT),
                IdentityCheck::new(false),
                &now,
                deadline(u64::MAX)
            )
            .unwrap()
            .is_some()
    );
    let mut suspended = stamp(31 * SECOND);
    suspended.awake = AwakeInstant::from_nanos(5 * SECOND);
    suspended.episodes = 1;
    let woke = LiveRoute {
        sample: Some(suspended),
        ..now
    };
    assert_eq!(
        request.check(&woke, deadline(100 * SECOND)),
        Err(VfsError::Stale)
    );
}

#[test]
fn live_link_to_a_nonconfigured_peer_cannot_admit() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let wrong_peer = SocketAddr::new(PEER.ip(), 7001);
    let now = LiveRoute {
        file: Some(FileRouteLink {
            peer: wrong_peer,
            ..file_link(link(30))
        }),
        ..live(5 * SECOND)
    };
    let mut input = replies(ROOT, 1, SECOND);
    input.address.as_mut().unwrap().peer = wrong_peer;
    input.file = now.file;
    assert_eq!(
        install(&mut request, &input, &now),
        Err(RouteError::Request(VfsError::Offline))
    );
}

#[test]
fn selection_at_maximum_boot_sample_times_out_at_the_request_deadline() {
    let account = Account::new(4096);
    let mut routes = routes(&account, u64::MAX);
    let fresh = account.reserve(64).unwrap();
    let old = u64::MAX - 30 * SECOND;
    let long = RouteLink {
        expires: deadline(u64::MAX),
        ..link(20)
    };
    let now = LiveRoute {
        location: Some(long),
        file: Some(file_link(RouteLink {
            identity: link(30).identity,
            ..long
        })),
        ..live(old + 2 * SECOND)
    };
    install(
        &mut routes.request(&fresh, RequestMode::Serving),
        &replies(ROOT, 1, old),
        &now,
    )
    .unwrap()
    .unwrap();
    let equality = LiveRoute {
        sample: Some(stamp(u64::MAX)),
        ..now
    };
    assert_eq!(
        routes.request(&fresh, RequestMode::Serving).select(
            key(ROOT),
            IdentityCheck::new(false),
            &equality,
            deadline(u64::MAX)
        ),
        Err(RouteError::Request(VfsError::TimedOut))
    );
}

#[test]
fn ipv6_peer_keeps_its_family_address_and_port() {
    let account = Account::new(4096);
    let peer = SocketAddr::new(
        IpAddr::from([0x20, 1, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3]),
        7002,
    );
    let mut routes =
        Routes::<1>::new(&account, scope(), &[ROOT], 10, peer, deadline(100 * SECOND)).unwrap();
    let fresh = account.reserve(64).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let mut input = replies(ROOT, 1, SECOND);
    input.address.as_mut().unwrap().peer = peer;
    let now = LiveRoute {
        file: Some(FileRouteLink {
            peer,
            ..file_link(link(30))
        }),
        ..live(5 * SECOND)
    };
    input.file = now.file;
    let serial = install(&mut request, &input, &now).unwrap().unwrap();
    assert_eq!(
        request.select(
            key(ROOT),
            IdentityCheck::new(false),
            &now,
            deadline(u64::MAX)
        ),
        Ok(Some(serial))
    );
    let pair = request
        .pair(key(ROOT), serial, &now, deadline(100 * SECOND))
        .unwrap();
    assert_eq!(pair.site(), (SITE, peer));
}

#[test]
fn short_location_permit_is_a_miss() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let now = live(5 * SECOND);
    install(&mut request, &replies(ROOT, 1, SECOND), &now)
        .unwrap()
        .unwrap();
    let mut short = now;
    short.location.as_mut().unwrap().expires = deadline(8 * SECOND - 1);
    assert_eq!(
        request.select(
            key(ROOT),
            IdentityCheck::new(false),
            &short,
            deadline(u64::MAX)
        ),
        Ok(None)
    );
}

#[test]
fn deadline_wins_after_route_end_and_close() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let now = live(5 * SECOND);
    install(&mut request, &replies(ROOT, 1, SECOND), &now)
        .unwrap()
        .unwrap();
    assert!(
        request
            .select(
                key(ROOT),
                IdentityCheck::new(false),
                &now,
                deadline(u64::MAX)
            )
            .unwrap()
            .is_some()
    );
    assert_eq!(
        request.check(&live(32 * SECOND), deadline(32 * SECOND)),
        Err(VfsError::TimedOut)
    );
    request.close();
    assert_eq!(
        request.check(&live(32 * SECOND), deadline(32 * SECOND)),
        Err(VfsError::TimedOut)
    );
}

#[test]
fn route_owner_starts_with_no_charge() {
    let account = Account::new(4096);
    let _routes = routes(&account, 100 * SECOND);
    assert_eq!(account.reserved(), 0);
}

#[test]
fn fresh_hand_off_is_fenced_without_candidate_room() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account
        .reserve(account.ceiling() - account.reserved())
        .unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    assert!(!request.stage());
    let input = replies(ROOT, 1, SECOND);
    assert_eq!(request.first_send(key(ROOT), &input.entry.call), Ok(None));
    let changed = LiveRoute {
        network: 99,
        ..live(5 * SECOND)
    };
    assert_eq!(
        request.check(&changed, deadline(20 * SECOND)),
        Err(VfsError::Stale)
    );
}

#[test]
fn each_permit_caps_selection_and_later_work_without_renewing() {
    for is_file in [false, true] {
        let account = Account::new(4096);
        let mut routes = routes(&account, 100 * SECOND);
        let fresh = account.reserve(64).unwrap();
        let now = live(5 * SECOND);
        let mut request = routes.request(&fresh, RequestMode::Serving);
        let serial = install(&mut request, &replies(ROOT, 1, SECOND), &now)
            .unwrap()
            .unwrap();
        let with_end = |end| {
            let mut live = now;
            if is_file {
                live.file.as_mut().unwrap().link.expires = deadline(end);
            } else {
                live.location.as_mut().unwrap().expires = deadline(end);
            }
            live
        };
        let original = deadline(20 * SECOND);
        let identity = IdentityCheck::new(false);
        assert_eq!(
            request.select(key(ROOT), identity, &with_end(8 * SECOND - 1), original),
            Ok(None),
            "file={is_file}, below margin"
        );
        let exact = with_end(8 * SECOND);
        assert_eq!(
            request.select(key(ROOT), identity, &exact, original),
            Ok(Some(serial)),
            "file={is_file}, at margin"
        );
        assert_eq!(
            request
                .pair(key(ROOT), serial, &exact, original)
                .unwrap()
                .end(),
            deadline(31 * SECOND)
        );
        assert_eq!(
            request.check(&exact, original),
            Ok(deadline(8 * SECOND)),
            "file={is_file}, initial cap"
        );
        assert_eq!(
            request.check(&now, original),
            Ok(deadline(8 * SECOND)),
            "file={is_file}, permit extended"
        );
        assert_eq!(
            request.check(&with_end(7 * SECOND), original),
            Ok(deadline(7 * SECOND)),
            "file={is_file}, permit shortened"
        );
        assert_eq!(
            request.check(&now, original),
            Ok(deadline(7 * SECOND)),
            "file={is_file}, shortened cap latched"
        );

        drop(request);
        let mut request = routes.request(&fresh, RequestMode::Serving);
        assert_eq!(
            request.select(key(ROOT), identity, &exact, original),
            Ok(Some(serial))
        );
        assert_eq!(
            request.check(&live(6 * SECOND), original),
            Ok(deadline(8 * SECOND))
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
        let at_cap = live(8 * SECOND);
        assert_eq!(
            request.check(&at_cap, original),
            Err(VfsError::Stale),
            "file={is_file}, latched cap reached with the permit extended"
        );
        assert_eq!(account.reserved(), 64 + 240);
        assert!(request.pending.is_none());
        assert!(matches!(
            request.pair(key(ROOT), serial, &at_cap, original),
            Err(VfsError::Stale)
        ));

        drop(request);
        let mut request = routes.request(&fresh, RequestMode::Serving);
        assert_eq!(
            request.select(key(ROOT), identity, &at_cap, original),
            Ok(Some(serial))
        );
    }
}

#[test]
fn each_permit_expiry_refuses_admission_selection_and_use() {
    for is_file in [false, true] {
        let account = Account::new(4096);
        let fresh = account.reserve(64).unwrap();
        let now = live(5 * SECOND);
        let mut expired = now;
        if is_file {
            expired.file.as_mut().unwrap().link.expires = deadline(5 * SECOND);
        } else {
            expired.location.as_mut().unwrap().expires = deadline(5 * SECOND);
        }
        let input = replies(ROOT, 1, SECOND);
        let end = deadline(20 * SECOND);
        let mut routes = routes(&account, 100 * SECOND);

        let mut request = routes.request(&fresh, RequestMode::Serving);
        assert!(request.stage());
        assert!(
            request
                .first_send(key(ROOT), &input.entry.call)
                .unwrap()
                .is_some()
        );
        let expected = if is_file {
            Ok(false)
        } else {
            Err(RouteError::Request(VfsError::Stale))
        };
        assert_eq!(
            request.admit(&input, &expired, end),
            expected,
            "file={is_file}, admit"
        );
        assert_eq!(account.reserved(), 64);
        drop(request);

        let mut request = routes.request(&fresh, RequestMode::Serving);
        install(&mut request, &input, &now).unwrap().unwrap();
        assert_eq!(
            request.select(key(ROOT), IdentityCheck::new(false), &expired, end),
            Ok(None),
            "file={is_file}, select"
        );
        assert_eq!(
            account.reserved(),
            64,
            "file={is_file}, select reclaimed the ended pair"
        );
        install(&mut request, &input, &now).unwrap().unwrap();
        assert!(
            request
                .select(key(ROOT), IdentityCheck::new(false), &now, end)
                .unwrap()
                .is_some()
        );
        assert_eq!(
            request.check(&expired, end),
            Err(VfsError::Stale),
            "file={is_file}, check"
        );
    }
}

#[test]
fn second_selection_and_claim_share_deadline_stop_and_stale_priority() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let now = live(5 * SECOND);
    install(&mut request, &replies(ROOT, 1, SECOND), &now)
        .unwrap()
        .unwrap();
    let end = deadline(32 * SECOND);
    request
        .select(key(ROOT), IdentityCheck::new(false), &now, end)
        .unwrap()
        .unwrap();
    let second = |request: &mut Request<'_, '_, '_, 2>, live: &LiveRoute| {
        request.select(key(OTHER), IdentityCheck::new(false), live, end)
    };
    assert_eq!(
        second(&mut request, &live(32 * SECOND)),
        Err(RouteError::Request(VfsError::TimedOut))
    );
    assert_eq!(
        second(&mut request, &live(31 * SECOND)),
        Err(RouteError::Request(VfsError::Stale))
    );
    request.stop();
    assert_eq!(
        second(&mut request, &live(31 * SECOND)),
        Err(RouteError::Request(VfsError::Interrupted))
    );
    assert_eq!(
        second(
            &mut request,
            &LiveRoute {
                sample: None,
                ..now
            }
        ),
        Err(RouteError::Request(VfsError::TimedOut))
    );
    assert_eq!(
        request.check(
            &LiveRoute {
                sample: None,
                ..now
            },
            end
        ),
        Err(VfsError::TimedOut)
    );
}

#[test]
fn startup_settles_fresh_without_charging_or_exposing_pairs() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Startup);
    let input = replies(ROOT, 1, SECOND);
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    assert!(!request.stage());
    assert_eq!(request.first_send(key(ROOT), &input.entry.call), Ok(None));
    assert_eq!(request.admit(&input, &now, end), Ok(false));
    drop(request);
    assert_eq!(account.reserved(), 64);
    let serial = install(
        &mut routes.request(&fresh, RequestMode::Serving),
        &input,
        &now,
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        routes.request(&fresh, RequestMode::Startup).select(
            key(ROOT),
            IdentityCheck::new(false),
            &now,
            end
        ),
        Ok(None)
    );
    assert_eq!(
        routes.request(&fresh, RequestMode::Serving).select(
            key(ROOT),
            IdentityCheck::new(false),
            &now,
            end
        ),
        Ok(Some(serial))
    );
}

#[test]
fn constructor_checks_count_names_and_peer_without_charging() {
    let account = Account::new(4096);
    let mark = deadline(20 * SECOND);
    assert_eq!(
        Routes::<0>::new(&account, scope(), &[], 10, PEER, mark).map(|_| ()),
        Err(VfsError::OutOfRange),
        "zero configured names"
    );
    let create = |names, peer| Routes::<2>::new(&account, scope(), names, 10, peer, mark);
    for names in [
        &[][..],
        &[ROOT][..],
        &[ROOT, OTHER, "third"][..],
        &[ROOT, ROOT][..],
        &[ROOT, ""][..],
        &[ROOT, "bad/name"][..],
        &[ROOT, "bad\0name"][..],
        &[ROOT, "bad name"][..],
        &[ROOT, "cell:volume"][..],
        &[ROOT, "café"][..],
        &[
            ROOT,
            "12345678901234567890123456789012345678901234567890123456789012345",
        ][..],
    ] {
        assert_eq!(
            create(names, PEER).map(|_| ()),
            Err(VfsError::OutOfRange),
            "{names:?}"
        );
    }
    for (flow, scope_id) in [(1, 0), (0, 1)] {
        let peer =
            core::net::SocketAddrV6::new(core::net::Ipv6Addr::LOCALHOST, 7000, flow, scope_id)
                .into();
        assert_eq!(
            create(&[ROOT, OTHER], peer).unwrap_err(),
            VfsError::OutOfRange
        );
    }
    assert!(Routes::<1>::new(&account, scope(), &["wire name"], 10, PEER, mark).is_ok());
    assert!(Routes::<1>::new(&account, scope(), &["a/b"], 10, PEER, mark).is_err());
    assert!(create(&[ROOT, OTHER], PEER).is_ok());
    assert_eq!(account.reserved(), 0);
}

#[test]
fn serial_exhaustion_keeps_the_fresh_hand_off_fences() {
    for changed in [
        LiveRoute {
            network: 99,
            ..live(5 * SECOND)
        },
        LiveRoute {
            endpoint: 99,
            ..live(5 * SECOND)
        },
        LiveRoute {
            sample: None,
            ..live(5 * SECOND)
        },
        LiveRoute {
            sample: Some(Stamp {
                doubt: Doubt { boot: 1, awake: 0 },
                ..stamp(5 * SECOND)
            }),
            ..live(5 * SECOND)
        },
    ] {
        let account = Account::new(4096);
        let mut routes = routes(&account, 100 * SECOND);
        routes.serial = u64::MAX;
        let fresh = account.reserve(64).unwrap();
        let mut request = routes.request(&fresh, RequestMode::Serving);
        assert!(request.stage());
        let input = replies(ROOT, 1, SECOND);
        let now = live(5 * SECOND);
        let end = deadline(20 * SECOND);
        assert_eq!(request.first_send(key(ROOT), &input.entry.call), Ok(None));
        assert_eq!(request.check(&now, end), Ok(end));
        let error = if changed.sample.is_none() {
            VfsError::TimedOut
        } else {
            VfsError::Stale
        };
        assert_eq!(
            request.admit(&input, &changed, end),
            Err(RouteError::Request(error))
        );
        assert_eq!(account.reserved(), 64);
    }
}

#[test]
fn exhausted_serial_and_staging_refusal_settle_fresh_when_unchanged() {
    for exhausted in [false, true] {
        let account = Account::new(512);
        let mut routes = routes(&account, 100 * SECOND);
        if exhausted {
            routes.serial = u64::MAX;
        }
        let bytes = if exhausted { 64 } else { 273 };
        let fresh = account.reserve(bytes).unwrap();
        let mut request = routes.request(&fresh, RequestMode::Serving);
        let input = replies(ROOT, 1, SECOND);
        let now = live(5 * SECOND);
        let end = deadline(20 * SECOND);
        assert_eq!(request.stage(), exhausted);
        assert_eq!(request.first_send(key(ROOT), &input.entry.call), Ok(None));
        assert_eq!(request.admit(&input, &now, end), Ok(false));
        assert_eq!(request.check(&now, end), Ok(end));
        assert_eq!(account.reserved(), bytes);
        drop(request);
        if exhausted {
            assert_eq!(routes.serial, u64::MAX);
        }
    }
}

#[test]
fn altered_retransmission_does_not_replace_the_hand_off() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let input = replies(ROOT, 1, SECOND);
    let mut altered = input.entry.call;
    altered.first_sent = Some(stamp(SECOND + 1));
    assert!(request.stage());
    assert!(
        request
            .first_send(key(ROOT), &input.entry.call)
            .unwrap()
            .is_some()
    );
    assert_eq!(
        request.first_send(key(ROOT), &altered),
        Err(VfsError::Stale)
    );
    assert_eq!(
        request.first_send(key(ROOT), &input.entry.call),
        Err(VfsError::Stale)
    );
    assert_eq!(
        request.admit(&input, &live(5 * SECOND), deadline(20 * SECOND)),
        Err(RouteError::Request(VfsError::Stale))
    );
}

#[test]
fn equal_boot_stamp_with_reversed_serial_cannot_replace() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    routes.serial = 8;
    let fresh = account.reserve(64).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let now = live(5 * SECOND);
    let first = install(&mut request, &replies(ROOT, 1, SECOND), &now)
        .unwrap()
        .unwrap();
    let second = replies(ROOT, 2, SECOND);
    assert!(request.stage());
    assert!(
        request
            .first_send(key(ROOT), &second.entry.call)
            .unwrap()
            .is_some()
    );
    request.pending.as_mut().unwrap().serial = Some(RouteSerial(8));
    assert_eq!(
        request.admit(&second, &now, deadline(20 * SECOND)),
        Ok(false)
    );
    assert_eq!(
        request.select(
            key(ROOT),
            IdentityCheck::new(false),
            &now,
            deadline(20 * SECOND)
        ),
        Ok(Some(first))
    );
}

#[test]
fn ended_pair_from_old_doubt_epoch_does_not_block_newer_hand_off() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    install(
        &mut request,
        &replies(ROOT, 1, 30 * SECOND),
        &live(35 * SECOND),
    )
    .unwrap()
    .unwrap();
    let doubt = Doubt { boot: 1, awake: 0 };
    let mut input = replies(ROOT, 2, SECOND);
    input.entry.call.first_sent.as_mut().unwrap().doubt = doubt;
    input
        .address
        .as_mut()
        .unwrap()
        .call
        .first_sent
        .as_mut()
        .unwrap()
        .doubt = doubt;
    let now = LiveRoute {
        sample: Some(Stamp {
            doubt,
            ..stamp(5 * SECOND)
        }),
        ..live(5 * SECOND)
    };
    input.file = now.file;
    let serial = install(&mut request, &input, &now).unwrap().unwrap();
    assert_eq!(account.reserved(), 64 + 240);
    assert_eq!(
        request.select(
            key(ROOT),
            IdentityCheck::new(false),
            &now,
            deadline(20 * SECOND)
        ),
        Ok(Some(serial))
    );
}

#[test]
fn checked_entry_values_survive_site_offline_and_reject_malformed_ids() {
    let reply = ironafs_proto::vl::LookupReply {
        read_write_id: VolumeId(7),
        read_only_id: 19,
        read_write_server: Some(SITE),
        entry: Err(ironafs_proto::Error {
            kind: ironafs_proto::ErrorKind::Offline,
            procedure: ironafs_proto::Procedure::GetEntryByName,
            field: "site",
        }),
    };
    assert_eq!(
        RouteValues::from_entry(Some(&reply)).complete(),
        Some((VolumeId(7), VolumeId(19), SITE))
    );
    assert_eq!(RouteValues::from_entry(None), RouteValues::default());
    let malformed = ironafs_proto::vl::LookupReply {
        read_write_id: VolumeId(1 << 31),
        ..reply
    };
    assert_eq!(
        RouteValues::from_entry(Some(&malformed)),
        RouteValues::default()
    );
}

#[test]
fn each_unknown_open_value_alone_refuses_admission() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let now = live(5 * SECOND);
    for (field, observed) in [
        (
            "read/write",
            RouteValues::checked(VolumeId(0), 101, Some(SITE)),
        ),
        (
            "read-only",
            RouteValues::checked(VolumeId(1), 0, Some(SITE)),
        ),
        ("UUID", RouteValues::checked(VolumeId(1), 101, None)),
    ] {
        let mut input = replies(ROOT, 1, SECOND);
        input.entry.values = observed;
        input.check.require_open_values = true;
        assert_eq!(
            install(&mut request, &input, &now),
            Err(RouteError::Request(VfsError::Offline)),
            "{field}"
        );
        assert_eq!(account.reserved(), 64, "{field}");
    }
}

#[test]
fn address_ticket_fields_are_checked_independently() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let input = replies(ROOT, 1, SECOND);
    for field in [
        "call",
        "name",
        "volume",
        "boot order",
        "awake order",
        "doubt",
        "address endpoint",
    ] {
        let mut broken = input;
        let address = broken.address.as_mut().unwrap();
        match field {
            "call" => address.call.ticket.call = input.entry.call.ticket.call,
            "name" => address.site.key.name = OTHER,
            "volume" => address.site.volume = VolumeId(2),
            "boot order" => {
                address.call.first_sent.as_mut().unwrap().boot =
                    BootInstant::from_nanos(SECOND - 1);
            }
            "awake order" => {
                address.call.first_sent.as_mut().unwrap().awake =
                    AwakeInstant::from_nanos(SECOND - 1);
            }
            "doubt" => address.call.first_sent.as_mut().unwrap().doubt.awake = 1,
            "address endpoint" => address.call.ticket.endpoint += 1,
            _ => panic!("unknown test field {field}"),
        }
        let mut request = routes.request(&fresh, RequestMode::Serving);
        assert_eq!(
            install(&mut request, &broken, &now),
            Err(RouteError::Request(VfsError::Stale)),
            "{field}"
        );
        assert_eq!(account.reserved(), 64, "{field}");
    }
}

#[test]
fn live_file_site_and_peer_each_refuse_otherwise_valid_candidate() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    for field in ["qualified UUID", "live peer"] {
        let mut changed = now;
        let file = changed.file.as_mut().unwrap();
        match field {
            "qualified UUID" => file.server = OTHER_SITE,
            "live peer" => file.peer.set_port(7001),
            _ => panic!("unknown test field {field}"),
        }
        let mut routes = routes(&account, 100 * SECOND);
        assert_eq!(
            install(
                &mut routes.request(&fresh, RequestMode::Serving),
                &replies(ROOT, 1, SECOND),
                &changed
            ),
            Ok(None),
            "{field}"
        );
        assert_eq!(account.reserved(), 64, "{field}");
    }
}

#[test]
fn each_live_identity_field_and_awake_sample_fences_the_first_selection() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    for field in [
        "location connection",
        "location permit",
        "location peer",
        "file connection",
        "file permit",
        "file peer id",
        "file UUID",
        "file address",
        "awake",
        "endpoint",
        "network",
    ] {
        let mut changed = now;
        let loc = &mut changed.location.as_mut().unwrap().identity;
        let file = changed.file.as_mut().unwrap();
        match field {
            "location connection" => loc.connection += 1,
            "location permit" => loc.permit += 1,
            "location peer" => loc.peer += 1,
            "file connection" => file.link.identity.connection += 1,
            "file permit" => file.link.identity.permit += 1,
            "file peer id" => file.link.identity.peer += 1,
            "file UUID" => file.server = OTHER_SITE,
            "file address" => file.peer.set_port(7001),
            "awake" => changed.sample.as_mut().unwrap().awake = AwakeInstant::from_nanos(SECOND),
            "endpoint" => changed.endpoint += 1,
            "network" => changed.network += 1,
            _ => panic!("unknown test field {field}"),
        }
        let mut routes = routes(&account, 100 * SECOND);
        install(
            &mut routes.request(&fresh, RequestMode::Serving),
            &replies(ROOT, 1, SECOND),
            &now,
        )
        .unwrap()
        .unwrap();
        let mut request = routes.request(&fresh, RequestMode::Serving);
        assert_eq!(
            request.select(
                key(ROOT),
                IdentityCheck::new(false),
                &changed,
                deadline(20 * SECOND)
            ),
            Ok(None),
            "{field}"
        );
        assert_eq!(account.reserved(), 64, "{field}");
    }
}

#[test]
fn wrong_first_owner_stops_the_store() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let end = deadline(20 * SECOND);
    let now = live(5 * SECOND);
    assert_eq!(
        request.check(&LiveRoute { owner: 99, ..now }, end),
        Err(VfsError::Interrupted)
    );
    assert_eq!(request.check(&now, end), Err(VfsError::Interrupted));
}

#[test]
fn matching_serial_needs_a_borrow_from_this_request() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let serial = install(
        &mut routes.request(&fresh, RequestMode::Serving),
        &replies(ROOT, 1, SECOND),
        &now,
    )
    .unwrap()
    .unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    assert_eq!(
        request
            .pair(key(ROOT), serial, &now, deadline(20 * SECOND))
            .unwrap_err(),
        VfsError::Stale
    );
}

#[test]
fn hit_identity_refusal_preserves_the_deciding_pair_without_exposing_it() {
    for (open, field) in [
        (
            RouteValues::checked(VolumeId(2), 101, Some(SITE)),
            "read/write",
        ),
        (
            RouteValues::checked(VolumeId(1), 102, Some(SITE)),
            "read-only",
        ),
        (
            RouteValues::checked(VolumeId(1), 101, Some(OTHER_SITE)),
            "UUID",
        ),
    ] {
        let account = Account::new(4096);
        let mut routes = routes(&account, 100 * SECOND);
        let fresh = account.reserve(64).unwrap();
        let now = live(5 * SECOND);
        let end = deadline(50 * SECOND);
        let mut request = routes.request(&fresh, RequestMode::Serving);
        let serial = install(&mut request, &replies(ROOT, 1, SECOND), &now)
            .unwrap()
            .unwrap();
        assert_eq!(
            request.select(
                key(ROOT),
                IdentityCheck {
                    open: Some(open),
                    ..IdentityCheck::new(false)
                },
                &now,
                end
            ),
            Err(RouteError::Identity(IdentityRefusal::Open)),
            "{field}"
        );
        assert_eq!(
            request.pair(key(ROOT), serial, &now, end).unwrap_err(),
            VfsError::Stale
        );
        assert_eq!(request.check(&now, end), Ok(deadline(31 * SECOND)));
        drop(request);
        let mut next = routes.request(&fresh, RequestMode::Serving);
        assert_eq!(
            next.select(key(ROOT), IdentityCheck::new(false), &now, end),
            Ok(Some(serial))
        );
        assert_eq!(
            next.pair(key(ROOT), serial, &now, end)
                .unwrap()
                .values()
                .complete(),
            Some((VolumeId(1), VolumeId(101), SITE))
        );
    }
}

#[test]
fn second_hit_and_admission_compare_the_current_binding_borrow() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    let stale_binding = IdentityCheck {
        binding: Some(values(1)),
        ..IdentityCheck::new(false)
    };
    let mut request = routes.request(&fresh, RequestMode::Serving);
    install(&mut request, &replies(OTHER, 2, SECOND), &now)
        .unwrap()
        .unwrap();
    let binding = install(&mut request, &replies(ROOT, 2, 2 * SECOND), &now)
        .unwrap()
        .unwrap();
    assert_eq!(
        request.select(key(ROOT), IdentityCheck::new(false), &now, end),
        Ok(Some(binding))
    );
    let second = replies(OTHER, 2, 2 * SECOND);
    assert!(request.stage());
    assert!(
        request
            .first_send(key(OTHER), &second.entry.call)
            .unwrap()
            .is_some()
    );
    assert_eq!(
        request.admit(&second, &now, end),
        Err(RouteError::Identity(IdentityRefusal::DuplicateBindingId))
    );
    assert_eq!(
        request.select(key(OTHER), stale_binding, &now, end),
        Err(RouteError::Identity(IdentityRefusal::DuplicateBindingId))
    );
    assert_eq!(account.reserved(), 64 + 480);
}

#[test]
fn admission_reports_earlier_recorded_and_binding_refusals() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    let earlier = [values(3)];
    let recorded = [VolumeId(3)];
    let binding = RouteValues::checked(VolumeId(1), 101, Some(OTHER_SITE));
    let mut request = routes.request(&fresh, RequestMode::Serving);
    for (check, reason) in [
        (
            IdentityCheck {
                earlier: &earlier,
                ..IdentityCheck::new(false)
            },
            IdentityRefusal::Earlier,
        ),
        (
            IdentityCheck {
                recorded: &recorded,
                ..IdentityCheck::new(false)
            },
            IdentityRefusal::Recorded,
        ),
        (
            IdentityCheck {
                binding: Some(values(2)),
                ..IdentityCheck::new(false)
            },
            IdentityRefusal::DuplicateBindingId,
        ),
        (
            IdentityCheck {
                binding: Some(binding),
                ..IdentityCheck::new(false)
            },
            IdentityRefusal::BindingUuid,
        ),
    ] {
        let mut input = replies(OTHER, 2, SECOND);
        input.check = check;
        assert!(request.stage());
        assert!(
            request
                .first_send(key(OTHER), &input.entry.call)
                .unwrap()
                .is_some()
        );
        assert_eq!(
            request.admit(&input, &now, end),
            Err(RouteError::Identity(reason)),
            "{check:?}"
        );
        assert_eq!(
            request.select(
                key(OTHER),
                IdentityCheck {
                    binding: Some(values(1)),
                    ..IdentityCheck::new(false)
                },
                &now,
                end
            ),
            Ok(None)
        );
        assert_eq!(account.reserved(), 64);
    }
}

#[test]
fn period_loss_releases_old_pair_and_only_defeated_staging() {
    for borrow in [false, true] {
        let account = Account::new(4096);
        let mut routes = routes(&account, 100 * SECOND);
        let fresh = account.reserve(64).unwrap();
        let now = live(5 * SECOND);
        let end = deadline(20 * SECOND);
        let mut request = routes.request(&fresh, RequestMode::Serving);
        install(&mut request, &replies(ROOT, 1, SECOND), &now)
            .unwrap()
            .unwrap();
        if borrow {
            assert!(
                request
                    .select(key(ROOT), IdentityCheck::new(false), &now, end)
                    .unwrap()
                    .is_some()
            );
        }
        let second = replies(OTHER, 2, SECOND);
        assert!(request.stage());
        assert!(
            request
                .first_send(key(OTHER), &second.entry.call)
                .unwrap()
                .is_some()
        );
        assert_eq!(account.reserved(), 64 + 480);
        let changed = LiveRoute {
            fence: Fence {
                period: 88,
                ..now.fence
            },
            ..now
        };
        let expected = if borrow {
            Err(VfsError::Stale)
        } else {
            Ok(end)
        };
        assert_eq!(request.check(&changed, end), expected);
        assert_eq!(account.reserved(), if borrow { 64 } else { 64 + 240 });
        let result = expected.map(|_| false).map_err(RouteError::Request);
        assert_eq!(request.admit(&second, &changed, end), result);
        drop(request);
        assert_eq!(
            routes.request(&fresh, RequestMode::Serving).select(
                key(ROOT),
                IdentityCheck::new(false),
                &changed,
                end
            ),
            Ok(None)
        );
    }
}

#[test]
fn location_retirement_defeats_staged_entry_and_reclaims_idle_pairs() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    let mut request = routes.request(&fresh, RequestMode::Serving);
    install(&mut request, &replies(ROOT, 1, SECOND), &now)
        .unwrap()
        .unwrap();
    assert!(request.stage());
    let input = replies(OTHER, 2, SECOND);
    assert!(
        request
            .first_send(key(OTHER), &input.entry.call)
            .unwrap()
            .is_some()
    );
    request.retire_link(20);
    assert_eq!(account.reserved(), 64);
    assert_eq!(request.check(&now, end), Err(VfsError::Stale));
    drop(request);
    assert_eq!(
        routes.request(&fresh, RequestMode::Serving).select(
            key(ROOT),
            IdentityCheck::new(false),
            &now,
            end
        ),
        Ok(None)
    );
    install(
        &mut routes.request(&fresh, RequestMode::Serving),
        &replies(ROOT, 1, SECOND),
        &now,
    )
    .unwrap()
    .unwrap();
    routes.retire_link(20);
    assert_eq!(account.reserved(), 64);
    assert_eq!(
        routes.request(&fresh, RequestMode::Serving).select(
            key(ROOT),
            IdentityCheck::new(false),
            &now,
            end
        ),
        Ok(None)
    );
    install(
        &mut routes.request(&fresh, RequestMode::Serving),
        &replies(ROOT, 1, SECOND),
        &now,
    )
    .unwrap()
    .unwrap();
    routes.close();
    assert_eq!(account.reserved(), 64);
    assert_eq!(
        routes
            .request(&fresh, RequestMode::Serving)
            .check(&now, end),
        Err(VfsError::Interrupted)
    );
}

#[test]
fn slot_constructor_failures_leave_only_fresh_charge() {
    for excess in [false, true] {
        let account = Account::new(4096);
        let mut routes = routes(&account, 100 * SECOND);
        let fresh = account.reserve(64).unwrap();
        let mut request = routes.request(&fresh, RequestMode::Serving);
        let input = replies(ROOT, 1, SECOND);
        let now = live(5 * SECOND);
        let end = deadline(20 * SECOND);
        assert!(request.stage());
        assert!(
            request
                .first_send(key(ROOT), &input.entry.call)
                .unwrap()
                .is_some()
        );
        let attempted = core::cell::Cell::new(false);
        assert_eq!(
            request.admit_with(&input, &now, end, |account, slots| {
                attempted.set(true);
                assert_eq!(account.reserved(), 64 + 240);
                if excess {
                    account.fixed_vec(slots + 1)
                } else {
                    Err(ReserveError::Busy)
                }
            }),
            Ok(false),
            "excess={excess}"
        );
        assert!(attempted.get());
        assert_eq!(account.reserved(), 64, "excess={excess}");
        assert_eq!(
            request.select(key(ROOT), IdentityCheck::new(false), &now, end),
            Ok(None)
        );
    }
}

#[test]
fn total_route_charge_includes_two_pairs_and_only_one_stage() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    assert_eq!(account.reserved(), 0);
    let fresh = account.reserve(0).unwrap();
    let now = live(5 * SECOND);
    let mut request = routes.request(&fresh, RequestMode::Serving);
    install(&mut request, &replies(ROOT, 1, SECOND), &now)
        .unwrap()
        .unwrap();
    assert_eq!(account.reserved(), 240);
    install(&mut request, &replies(OTHER, 2, SECOND), &now)
        .unwrap()
        .unwrap();
    assert_eq!(account.reserved(), 480);
    assert!(request.stage());
    assert_eq!(account.reserved(), 720);
    assert!(!request.stage());
    drop(request);
    assert_eq!(account.reserved(), 480);
    routes.close();
    assert_eq!(account.reserved(), 0);
    assert_eq!(account.faults(), 0);
}

#[test]
fn admission_rejects_each_changed_file_link_identity() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    for field in ["connection", "permit", "peer id"] {
        let mut changed = now;
        let identity = &mut changed.file.as_mut().unwrap().link.identity;
        match field {
            "connection" => identity.connection += 1,
            "permit" => identity.permit += 1,
            "peer id" => identity.peer += 1,
            _ => panic!("unknown test field {field}"),
        }
        let mut routes = routes(&account, 100 * SECOND);
        let mut request = routes.request(&fresh, RequestMode::Serving);
        assert_eq!(
            install(&mut request, &replies(ROOT, 1, SECOND), &changed),
            Ok(None),
            "{field}"
        );
        assert_eq!(account.reserved(), 64);
    }
}

#[test]
fn different_settled_entry_defeats_the_recorded_hand_off() {
    let account = Account::new(4096);
    let mut routes = routes(&account, 100 * SECOND);
    let fresh = account.reserve(64).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let input = replies(ROOT, 1, SECOND);
    let mut settled = input;
    let mut wrong_call = input.entry.call;
    wrong_call.ticket.call += 1;
    settled.entry.call = wrong_call;
    settled.address.as_mut().unwrap().entry_call = wrong_call.ticket.call;
    assert!(request.stage());
    assert!(
        request
            .first_send(key(ROOT), &input.entry.call)
            .unwrap()
            .is_some()
    );
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    assert_eq!(
        request.admit(&settled, &now, end),
        Err(RouteError::Request(VfsError::Stale))
    );
    assert_eq!(request.check(&now, end), Err(VfsError::Stale));
    assert_eq!(account.reserved(), 64);
}

#[test]
fn admission_requires_the_recorded_hand_off() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    for kind in [
        "missing",
        "foreign name",
        "foreign scope",
        "other configured name",
    ] {
        let mut routes = routes(&account, 100 * SECOND);
        let mut request = routes.request(&fresh, RequestMode::Serving);
        let mut input = replies(ROOT, 1, SECOND);
        input.check.open = Some(values(3));
        if kind != "missing" {
            assert!(request.first_send(key(ROOT), &input.entry.call).is_ok());
        }
        match kind {
            "foreign name" => input.entry.key.name = "unconfigured",
            "foreign scope" => input.entry.key.scope.security += 1,
            "other configured name" => input.entry.key.name = OTHER,
            _ => {}
        }
        assert_eq!(
            request.admit(&input, &now, end),
            Err(RouteError::Request(VfsError::Stale)),
            "{kind}"
        );
        assert_eq!(request.check(&now, end), Err(VfsError::Stale), "{kind}");
    }
}

#[test]
fn refused_hit_is_rechecked_at_claim() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    let mut routes = routes(&account, 100 * SECOND);
    let mut request = routes.request(&fresh, RequestMode::Serving);
    install(&mut request, &replies(ROOT, 1, SECOND), &now)
        .unwrap()
        .unwrap();
    let changed = IdentityCheck {
        open: Some(values(2)),
        ..IdentityCheck::new(false)
    };
    assert_eq!(
        request.select(key(ROOT), changed, &now, end),
        Err(RouteError::Identity(IdentityRefusal::Open))
    );
    assert_eq!(
        request.select(key(ROOT), changed, &now, end),
        Err(RouteError::Identity(IdentityRefusal::Open))
    );
    assert_eq!(
        request.select(key(ROOT), IdentityCheck::new(false), &now, end),
        Err(RouteError::Request(VfsError::Stale))
    );
    assert_eq!(request.check(&now, end), Err(VfsError::Stale));
}

#[test]
fn period_change_without_file_retires_old_pair_before_admission() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    let mut routes = routes(&account, 100 * SECOND);
    install(
        &mut routes.request(&fresh, RequestMode::Serving),
        &replies(ROOT, 1, SECOND),
        &now,
    )
    .unwrap()
    .unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    assert!(request.stage());
    let mut input = replies(ROOT, 1, 2 * SECOND);
    assert!(request.first_send(key(ROOT), &input.entry.call).is_ok());
    let without_file = LiveRoute {
        fence: Fence {
            period: 88,
            ..now.fence
        },
        file: None,
        ..now
    };
    assert_eq!(request.check(&without_file, end), Ok(end));
    assert_eq!(
        account.reserved(),
        64 + 240,
        "only the new candidate remains charged"
    );
    let new_file = LiveRoute {
        file: Some(file_link(link(40))),
        ..without_file
    };
    input.file = new_file.file;
    assert_eq!(request.admit(&input, &new_file, end), Ok(true));
    assert_eq!(account.reserved(), 64 + 240);
}

#[test]
fn forgotten_request_cannot_lend_its_borrow_to_the_next_request() {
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
    core::mem::forget(request);
    let mut next = routes.request(&fresh, RequestMode::Serving);
    assert_eq!(
        next.pair(key(ROOT), serial, &now, end).unwrap_err(),
        VfsError::Stale
    );
    assert_eq!(
        next.select(
            key(ROOT),
            IdentityCheck::new(false),
            &live(29 * SECOND),
            end
        ),
        Ok(None)
    );
}

#[test]
fn invalid_first_send_defeats_the_request_even_without_staging() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    for (name, stamp) in [("unconfigured", Some(stamp(SECOND))), (ROOT, None)] {
        let mut routes = routes(&account, 100 * SECOND);
        let mut request = routes.request(&fresh, RequestMode::Serving);
        let mut input = replies(ROOT, 1, SECOND);
        input.entry.call.first_sent = stamp;
        assert_eq!(
            request.first_send(key(name), &input.entry.call),
            Err(VfsError::Stale),
            "{name}"
        );
        assert_eq!(
            request.check(&now, deadline(20 * SECOND)),
            Err(VfsError::Stale),
            "{name}"
        );
    }
}

#[test]
fn entry_decision_orders_known_differences_completeness_and_site_identity() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    let offline = Err(RouteError::Request(VfsError::Offline));
    let refused = |reason| Err(RouteError::Identity(reason));
    let distinct = RouteValues::checked(VolumeId(2), 102, Some(OTHER_SITE));
    let partial = RouteValues::checked(VolumeId(2), 0, Some(OTHER_SITE));
    let no_rw = RouteValues::checked(VolumeId(0), 102, Some(OTHER_SITE));
    let cases = [
        (
            "open difference before missing site or address",
            partial,
            false,
            true,
            Some(values(2)),
            refused(IdentityRefusal::Open),
        ),
        (
            "duplicate id before missing values",
            RouteValues::checked(VolumeId(1), 0, Some(OTHER_SITE)),
            false,
            true,
            None,
            refused(IdentityRefusal::DuplicateBindingId),
        ),
        (
            "missing read/write id before UUID",
            no_rw,
            true,
            false,
            None,
            offline,
        ),
        (
            "missing open value before UUID",
            partial,
            true,
            true,
            None,
            offline,
        ),
        (
            "missing server before address",
            RouteValues::checked(VolumeId(2), 102, None),
            true,
            false,
            None,
            offline,
        ),
        (
            "missing site before UUID",
            distinct,
            false,
            false,
            None,
            offline,
        ),
        (
            "UUID after required values",
            distinct,
            true,
            true,
            None,
            refused(IdentityRefusal::BindingUuid),
        ),
        (
            "UUID with optional read-only missing",
            partial,
            true,
            false,
            None,
            refused(IdentityRefusal::BindingUuid),
        ),
    ];
    for (label, observed, site, require_open_values, open, expected) in cases {
        let mut routes = routes(&account, 100 * SECOND);
        let mut request = routes.request(&fresh, RequestMode::Serving);
        let mut input = replies(OTHER, 2, SECOND);
        input.entry.values = observed;
        input.entry.site = site.then_some(0);
        input.address = None;
        input.check.open = open;
        input.check.require_open_values = require_open_values;
        assert_eq!(request.first_send(key(OTHER), &input.entry.call), Ok(None));
        assert_eq!(
            request.check_entry(&input.entry, input.check, &now, deadline(20 * SECOND)),
            expected,
            "{label}, before 533"
        );
        assert_eq!(
            request.admit(&input, &now, end),
            expected.map(|()| false),
            "{label}, admission"
        );
    }
}

#[test]
fn optional_read_only_does_not_prevent_qualified_fresh_use() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let mut routes = routes(&account, 100 * SECOND);
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let mut input = replies(OTHER, 2, SECOND);
    input.entry.values = RouteValues::checked(VolumeId(2), 0, Some(SITE));
    assert!(request.stage());
    assert!(
        request
            .first_send(key(OTHER), &input.entry.call)
            .unwrap()
            .is_some()
    );
    assert_eq!(
        request.check_entry(&input.entry, input.check, &now, deadline(20 * SECOND)),
        Ok(())
    );
    assert_eq!(
        request.admit(&input, &now, deadline(20 * SECOND)),
        Ok(false)
    );
    assert_eq!(account.reserved(), 64);
}

#[test]
fn borrowed_serial_must_still_match_the_stored_pair_at_check() {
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
    request
        .routes
        .places
        .first_mut()
        .unwrap()
        .kept
        .as_mut()
        .unwrap()
        .slot
        .storage
        .first_mut()
        .unwrap()
        .serial = RouteSerial(99);
    assert_eq!(request.check(&now, end), Err(VfsError::Stale));
}

#[test]
fn one_volume_hit_checks_the_handles_read_write_id() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    let mut routes = Routes::<1>::new(&account, scope(), &[ROOT], 10, PEER, end).unwrap();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    install(&mut request, &replies(ROOT, 1, SECOND), &now)
        .unwrap()
        .unwrap();
    let check = IdentityCheck {
        open: Some(RouteValues::checked(VolumeId(2), 101, Some(SITE))),
        ..IdentityCheck::new(true)
    };
    assert_eq!(
        request.select(key(ROOT), check, &now, end),
        Err(RouteError::Identity(IdentityRefusal::Open))
    );
}

#[test]
fn second_name_hit_checks_handle_and_binding_identities() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    let mut routes = routes(&account, 100 * SECOND);
    let input = replies(OTHER, 2, SECOND);
    install(
        &mut routes.request(&fresh, RequestMode::Serving),
        &input,
        &now,
    )
    .unwrap()
    .unwrap();
    let wrong_site = RouteValues::checked(VolumeId(1), 101, Some(OTHER_SITE));
    let wrong_open = RouteValues::checked(VolumeId(2), 102, Some(OTHER_SITE));
    for (check, expected) in [
        (IdentityCheck::new(false), Ok(None)),
        (
            IdentityCheck {
                binding: Some(wrong_site),
                ..IdentityCheck::new(false)
            },
            Err(RouteError::Identity(IdentityRefusal::BindingUuid)),
        ),
        (
            IdentityCheck {
                open: Some(wrong_open),
                require_open_values: true,
                ..input.check
            },
            Err(RouteError::Identity(IdentityRefusal::Open)),
        ),
    ] {
        let mut request = routes.request(&fresh, RequestMode::Serving);
        assert_eq!(
            request.select(key(OTHER), check, &now, end),
            expected,
            "{check:?}"
        );
    }
}

#[test]
fn claim_rejects_a_different_identity_reason() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    let mut routes = routes(&account, 100 * SECOND);
    let mut request = routes.request(&fresh, RequestMode::Serving);
    install(&mut request, &replies(ROOT, 1, SECOND), &now)
        .unwrap()
        .unwrap();
    let changed = values(2);
    let open = IdentityCheck {
        open: Some(changed),
        ..IdentityCheck::new(true)
    };
    let earlier = IdentityCheck {
        earlier: &[changed],
        ..IdentityCheck::new(true)
    };
    assert_eq!(
        request.select(key(ROOT), open, &now, end),
        Err(RouteError::Identity(IdentityRefusal::Open))
    );
    assert_eq!(
        request.select(key(ROOT), earlier, &now, end),
        Err(RouteError::Request(VfsError::Stale))
    );
    assert_eq!(request.check(&now, end), Err(VfsError::Stale));
}

#[test]
fn idle_retirement_clears_the_old_file_period_association() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    let mut routes = routes(&account, 100 * SECOND);
    install(
        &mut routes.request(&fresh, RequestMode::Serving),
        &replies(ROOT, 1, SECOND),
        &now,
    )
    .unwrap()
    .unwrap();
    routes.retire_link(30);
    assert_eq!(routes.file_period, None);
    assert_eq!(account.reserved(), 64);
    let mut request = routes.request(&fresh, RequestMode::Serving);
    let mut input = replies(ROOT, 1, 2 * SECOND);
    assert!(request.stage());
    assert!(
        request
            .first_send(key(ROOT), &input.entry.call)
            .unwrap()
            .is_some()
    );
    let next = LiveRoute {
        file: None,
        fence: Fence {
            period: 88,
            ..now.fence
        },
        ..now
    };
    assert_eq!(request.check(&next, end), Ok(end));
    let next = LiveRoute {
        file: Some(file_link(link(40))),
        ..next
    };
    input.file = next.file;
    assert_eq!(request.admit(&input, &next, end), Ok(true));
    assert_eq!(account.reserved(), 64 + 240);
}

#[test]
fn fresh_only_settlement_still_needs_the_address_and_binding() {
    let account = Account::new(64);
    let fresh = account.reserve(64).unwrap();
    let now = live(5 * SECOND);
    let end = deadline(20 * SECOND);
    for no_address in [true, false] {
        let mut routes = routes(&account, 100 * SECOND);
        let mut request = routes.request(&fresh, RequestMode::Serving);
        let mut input = replies(OTHER, 2, SECOND);
        assert!(!request.stage());
        assert_eq!(request.first_send(key(OTHER), &input.entry.call), Ok(None));
        if no_address {
            input.address = None;
        } else {
            input.check.binding = None;
        }
        assert_eq!(
            request.admit(&input, &now, end),
            Err(RouteError::Request(VfsError::Offline)),
            "no_address={no_address}"
        );
    }
}

#[test]
fn first_send_refuses_after_store_closing() {
    let account = Account::new(4096);
    let fresh = account.reserve(64).unwrap();
    let mut routes = routes(&account, 100 * SECOND);
    routes.close();
    let mut request = routes.request(&fresh, RequestMode::Serving);
    assert_eq!(
        request.first_send(key(ROOT), &replies(ROOT, 1, SECOND).entry.call),
        Err(VfsError::Interrupted)
    );
}

#[test]
fn constructor_refuses_three_names() {
    let account = Account::new(4096);
    assert_eq!(
        Routes::<3>::new(
            &account,
            scope(),
            &[ROOT, OTHER, "third"],
            10,
            PEER,
            deadline(100 * SECOND)
        )
        .unwrap_err(),
        VfsError::OutOfRange
    );
}
