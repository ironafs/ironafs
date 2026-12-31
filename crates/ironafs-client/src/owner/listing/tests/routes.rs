// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The direct owner's live route evidence at the sampling boundary.

use ironafs_cache::{
    proof::{CacheCell, Fence, LinkIdentity},
    routes::{LiveRoute, RouteScope},
};
use ironafs_time::{BootDeadline, BootInstant, Clock};
use ironafs_vfs::{BindingId, ContextId, CredentialGeneration};

use super::*;
use crate::{
    OwnerStop, Policy, RouteSnapshotError, SendCutoff, SendLimit,
    owner::{
        tests::{Stop, StopOnRepeat},
        transport::tests::send_limit::{END, FILE, LOCATION, MARK, stopped},
    },
};

const UUID: ServerUuid = ServerUuid([7; 16]);

fn live(owner: &mut Owner<'_, impl Datagram>) -> LiveRoute {
    owner.live_route().unwrap()
}

fn limited(site: &TestSite) -> Owner<'_, Socket> {
    let mut owner = site.owner().with_send_limit(
        SendLimit::new(
            LOCATION,
            FILE,
            MARK,
            END,
            site.clock.sample().unwrap(),
            &Stop,
        )
        .unwrap(),
    );
    setup(&mut owner, 13);
    owner
}

fn setup(owner: &mut Owner<'_, impl Datagram>, id: u64) {
    owner.set_route_identity(id, 11, BindingId(5)).unwrap();
}

fn qualify(owner: &mut Owner<'_, impl Datagram>) -> (ConnId, ConnId) {
    let location = owner
        .listing_connection(Procedure::GetEntryByName, *LOCATION.ip(), None)
        .unwrap();
    let file = owner
        .listing_connection(Procedure::FetchStatus, *FILE.ip(), Some(UUID))
        .unwrap();
    (location, file)
}

#[test]
fn snapshot_takes_no_route_without_the_sending_mark() {
    let site = TestSite::new();
    let mut owner = site.owner();
    setup(&mut owner, 13);
    assert!(matches!(
        owner.live_route(),
        Err(RouteSnapshotError::Unavailable)
    ));
}

#[test]
fn snapshot_uses_live_generations_and_policy_scope() {
    let site = TestSite::new();
    let mut owner = limited(&site);
    let baseline = live(&mut owner);
    assert_eq!(baseline.owner, 13);
    assert_eq!(baseline.endpoint, 7);
    assert_eq!(baseline.network, 0);
    assert_eq!(
        baseline.fence,
        Fence {
            count: 0,
            period: 0
        }
    );
    assert_eq!(
        baseline.scope,
        RouteScope {
            context: ContextId(1),
            credential: CredentialGeneration(1),
            binding: BindingId(5),
            cell: CacheCell {
                cell: 11,
                protocol: 3,
                configuration: 1_u128.to_be_bytes(),
            },
            security: 0,
        }
    );
    assert_eq!(baseline.sample, Some(site.clock.sample().unwrap()));
    owner.network_changed();
    let changed = live(&mut owner);
    assert_eq!(changed.network, 1);
    assert_eq!(changed.fence, baseline.fence);
    assert_eq!(changed.scope, baseline.scope);
    assert_eq!(changed.endpoint, baseline.endpoint);
    assert_eq!(changed.sample, baseline.sample);

    owner.advance_count();
    let changed = live(&mut owner);
    assert_eq!(
        changed.fence,
        Fence {
            count: 1,
            period: 0
        }
    );
    assert_eq!(changed.network, 1);
    assert_eq!(changed.sample, baseline.sample);
    qualify(&mut owner);
    owner.enter_closing();
    let changed = live(&mut owner);
    assert_eq!(
        changed.fence,
        Fence {
            count: 1,
            period: 1
        }
    );
    assert_eq!(changed.network, 1);
    assert_eq!(changed.sample, baseline.sample);

    owner.finish_close();
    let mut context = owner.permit().unwrap();
    context.configuration[0] = 9;
    owner.close(crate::Close::Policy(Some(Policy::new(
        context, None, None, false, false,
    ))));
    let changed = live(&mut owner);
    assert_eq!(changed.scope.cell.configuration, context.configuration);
    assert_eq!(changed.scope.credential, baseline.scope.credential);
    context.credential = (2, 3);
    owner.close(crate::Close::Policy(Some(Policy::new(
        context, None, None, false, false,
    ))));
    let credentials_changed = live(&mut owner);
    assert_eq!(credentials_changed.scope.context, ContextId(2));
    assert_eq!(
        credentials_changed.scope.credential,
        CredentialGeneration(3)
    );
    assert_eq!(credentials_changed.scope.cell, changed.scope.cell);
    assert_eq!(changed.scope.cell.cell, baseline.scope.cell.cell);
    assert_eq!(changed.scope.cell.protocol, baseline.scope.cell.protocol);
    assert_eq!(changed.scope.security, baseline.scope.security);
    assert_eq!(changed.owner, baseline.owner);
    owner.local.1 = EndpointGeneration(8);
    let rebound = live(&mut owner);
    assert_eq!(rebound.endpoint, 8);
    assert_eq!(rebound.network, 1);
    assert_eq!(rebound.scope, credentials_changed.scope);
}

#[test]
fn snapshot_samples_once_and_applies_the_existing_clock_cutoff() {
    let (time, draw, cell) = (
        prepared::script::Time::new(),
        prepared::script::Draw::new(),
        prepared::script::cell(),
    );
    let mut owner =
        prepared::script::owner(&time, &draw, &cell, prepared::script::Script::default())
            .with_send_limit(
                SendLimit::new(LOCATION, FILE, MARK, END, time.sample().unwrap(), &Stop).unwrap(),
            );
    setup(&mut owner, 13);
    time.samples([
        Some(Duration::from_millis(28)),
        Some(Duration::from_millis(5)),
    ]);
    assert_eq!(
        live(&mut owner).sample.unwrap().boot,
        BootInstant::from_nanos(28_000_000)
    );
    assert_eq!(
        time.sample().unwrap().boot,
        BootInstant::from_nanos(33_000_000)
    );
    time.samples([None]);
    stopped(
        || {
            live(&mut owner);
        },
        SendCutoff::Clock,
    );
}

#[test]
fn snapshot_uses_both_live_links_and_sending_mark() {
    let site = TestSite::new();
    let mut owner = limited(&site);
    let (location, file) = qualify(&mut owner);
    let snapshot = live(&mut owner);
    let file_link = snapshot.file.unwrap();
    assert_eq!(file_link.server, UUID);
    assert_eq!(file_link.peer, FILE.into());
    assert_eq!(
        file_link.link.identity,
        LinkIdentity {
            connection: file.0,
            permit: file.0,
            peer: 0x7f00_0001_1b62
        }
    );
    assert_eq!(file_link.link.expires, BootDeadline::at(MARK));
    let location_link = snapshot.location.unwrap();
    assert_eq!(
        location_link.identity,
        LinkIdentity {
            connection: location.0,
            permit: location.0,
            peer: 0x7f00_0001_1b63
        }
    );
    assert_eq!(location_link.expires, BootDeadline::at(MARK));

    owner.close(crate::Close::Connection(file));
    let snapshot = live(&mut owner);
    assert!(snapshot.file.is_none());
    assert_eq!(snapshot.location.unwrap().identity, location_link.identity);
    let new_uuid = ServerUuid([9; 16]);
    let new_file = owner
        .listing_connection(Procedure::FetchStatus, *FILE.ip(), Some(new_uuid))
        .unwrap();
    let replacement = live(&mut owner).file.unwrap();
    assert_eq!(replacement.server, new_uuid);
    assert_eq!(replacement.link.identity.connection, new_file.0);
    assert_ne!(replacement.link.identity.connection, file.0);
    assert_eq!(replacement.link.identity.permit, new_file.0);
    assert_eq!(replacement.link.identity.peer, file_link.link.identity.peer);
    owner.close(crate::Close::Connection(location));
    let snapshot = live(&mut owner);
    assert!(snapshot.location.is_none());
    assert_eq!(
        snapshot.file.unwrap().link.identity,
        replacement.link.identity
    );
}

#[test]
fn snapshot_hides_closing_unpermitted_and_missing_links() {
    let site = TestSite::new();
    for guard in [
        "closing",
        "closed admission",
        "policy",
        "lost",
        "endpoint",
        "service",
    ] {
        let mut owner = limited(&site);
        let (location, file) = qualify(&mut owner);
        match guard {
            "closing" => owner.enter_closing(),
            "closed admission" => owner.admission = crate::owner::Admission::Closed,
            "service" => owner.service_lost = true,
            "policy" => {
                let mut context = owner.permit().unwrap();
                context.configuration[0] = 8;
                owner.policy = Some(Policy::new(context, None, None, false, false));
            }
            "lost" => owner.step(Input::Close(file), Some(site.clock.sample().unwrap())),
            "endpoint" => owner.local.1 = EndpointGeneration(8),
            _ => panic!("unknown snapshot guard {guard}"),
        }
        let snapshot = live(&mut owner);
        assert!(snapshot.file.is_none(), "{guard}");
        if matches!(guard, "lost" | "closed admission") {
            assert_eq!(
                snapshot.location.unwrap().identity.connection,
                location.0,
                "{guard}"
            );
        } else {
            assert!(snapshot.location.is_none(), "{guard}");
        }
    }
}

#[test]
fn snapshot_hides_links_at_the_current_endpoint_policy() {
    let site = TestSite::new();
    let location_only = [Peer(LOCATION.into())];
    let mut owner = limited(&site);
    qualify(&mut owner);
    owner.allowed_endpoints = Some(&location_only);
    let filtered = live(&mut owner);
    assert!(filtered.location.is_some());
    assert!(filtered.file.is_none());

    owner.allowed_endpoints = None;
    let wrong_peer = Peer((Ipv4Addr::LOCALHOST, FILE.port() + 1).into());
    let wrong = owner
        .open(
            Server::File,
            wrong_peer,
            ServiceId(fs::SERVICE_ID),
            &NullClass,
        )
        .unwrap();
    owner.file_connection = Some((wrong, UUID));
    assert!(live(&mut owner).file.is_none());
    let other_role = owner
        .open(
            Server::File,
            Peer(LOCATION.into()),
            ServiceId(fs::SERVICE_ID),
            &NullClass,
        )
        .unwrap();
    owner.location_connection = Some(other_role);
    assert!(live(&mut owner).location.is_none());
}

#[test]
fn snapshot_peer_preserves_ipv4_address_and_port() {
    let site = TestSite::new();
    let file = std::net::SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 2), FILE.port());
    let mut owner = site.owner().with_send_limit(
        SendLimit::new(
            LOCATION,
            file,
            MARK,
            END,
            site.clock.sample().unwrap(),
            &Stop,
        )
        .unwrap(),
    );
    owner
        .listing_connection(Procedure::FetchStatus, *file.ip(), Some(UUID))
        .unwrap();
    setup(&mut owner, 13);
    let file_link = live(&mut owner).file.unwrap();
    assert_eq!(file_link.peer, file.into());
    assert_eq!(file_link.link.identity.peer, 0x7f00_0002_1b62);
}

#[test]
fn snapshot_keeps_deferred_links_through_claim_but_refuses_sends() {
    use crate::{CallError, Io, owner::kinds::KindFailure};

    use prepared::{fixture, script};

    let (time, draw, cell, socket) = (
        script::Time::new(),
        script::Draw::new(),
        script::cell(),
        fixture::driver(),
    );
    let mut owner = script::idle_owner(&time, &draw, &cell, socket.clone())
        .with_send_limit(prepared::fixture_route_limit(&time));
    setup(&mut owner, 13);
    let location = owner
        .listing_connection(Procedure::GetEntryByName, fixture::VL, None)
        .unwrap();
    let connection = owner
        .listing_connection(Procedure::FetchStatus, fixture::FILE, Some(UUID))
        .unwrap();
    let mut request = script::call(location, time.deadline(), None);
    request.server = Server::Location;
    owner.begin(request).unwrap();
    let link = *owner.links.get(&connection).unwrap();
    owner.defer_kind_failure(link, KindFailure::Silence, Some(time.sample().unwrap()));
    assert_eq!(owner.receive(None), Ok(Io::WouldBlock));
    owner.drain_sends(&[]);
    assert_eq!(socket.writes(), [] as [Vec<u8>; 0]);
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NotSent(NotSentCause::Admission))
    );
    let snapshot = live(&mut owner);
    assert_eq!(snapshot.location.unwrap().identity.connection, location.0);
    assert_eq!(
        snapshot.file.unwrap().link.identity.connection,
        connection.0
    );
    owner.settle_crossing();
    assert!(live(&mut owner).file.is_none());
}

#[test]
fn live_facts_during_a_call_use_the_supplied_stamp_and_current_fence() {
    let site = TestSite::new();
    let mut owner = limited(&site);
    let (_, file) = qualify(&mut owner);
    owner
        .begin(site.read(file, Server::File, Duration::from_secs(1)))
        .unwrap();
    let now = site.clock.sample().unwrap();
    owner.advance_count();
    site.advance(Duration::from_millis(5));
    let facts = owner.route_facts(|_| Some(now)).unwrap();
    assert_eq!(facts.sample, Some(now));
    assert_eq!(facts.fence.count, 1);
    assert_eq!(facts.file.unwrap().link.identity.connection, file.0);
    assert_eq!(
        owner.live_route().unwrap_err(),
        RouteSnapshotError::Unsettled
    );
}

#[test]
fn snapshot_refuses_unsettled_call_even_after_a_verdict() {
    use ironafs_rx::{NoReplyCause, machine::Outcome};
    use prepared::{fixture, script};

    let (time, draw, cell, socket) = (
        script::Time::new(),
        script::Draw::new(),
        script::cell(),
        fixture::driver(),
    );
    let mut owner = script::owner(&time, &draw, &cell, socket.clone())
        .with_send_limit(prepared::fixture_route_limit(&time));
    setup(&mut owner, 13);
    let location = owner
        .listing_connection(Procedure::GetEntryByName, fixture::VL, None)
        .unwrap();
    let timeout = Duration::from_secs(1);
    let mut request = script::call(location, time.deadline_in(timeout), None);
    request.server = Server::Location;
    owner.begin(request).unwrap();
    assert!(matches!(
        owner.live_route(),
        Err(RouteSnapshotError::Unsettled)
    ));

    owner.turn();
    assert_eq!(socket.writes().len(), 1);
    assert!(owner.active.as_ref().unwrap().handed);
    time.advance(timeout);
    owner.turn();
    assert!(matches!(
        owner.active.as_ref().unwrap().outcome,
        Some(Outcome::Failed(..))
    ));
    assert!(owner.machine.is_open(location));
    assert!(matches!(
        owner.live_route(),
        Err(RouteSnapshotError::Unsettled)
    ));

    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        crate::CallError::Rpc(RpcError::NoReply(NoReplyCause::Deadline))
    );
    assert!(!owner.machine.is_open(location));
    assert!(live(&mut owner).location.is_none());
}

#[test]
fn snapshot_reports_stop_during_link_comparison() {
    let site = TestSite::new();
    // The fourth clear probe lets the file check run before the stop is
    // observed. With three clear probes the file check sees the stop.
    for (clear_probes, count, expected, final_count) in [
        (3, 0, OwnerStop::Signal, 1),
        (4, 0, OwnerStop::Signal, 1),
        (4, u64::MAX, OwnerStop::CountExhausted, u64::MAX),
    ] {
        let watch = Arc::new(StopOnRepeat::default());
        let mut owner = limited(&site).with_idle_service(watch.clone()).unwrap();
        qualify(&mut owner);
        owner.count = count;
        watch.arm_after(clear_probes);
        assert_eq!(
            owner.live_route().unwrap_err(),
            RouteSnapshotError::Stopped(expected),
            "{clear_probes} clear probes, starting count {count}"
        );
        assert_eq!(owner.count, final_count);
    }
}

#[test]
fn snapshot_reports_stops_before_touching_the_clock() {
    for cause in [
        OwnerStop::ClockFailed,
        OwnerStop::CountExhausted,
        OwnerStop::PeriodExhausted,
        OwnerStop::NetworkExhausted,
        OwnerStop::Rebind,
        OwnerStop::Signal,
        OwnerStop::OwnerRefusal,
        OwnerStop::WaitFailure,
        OwnerStop::Shutdown,
    ] {
        let site = TestSite::new();
        let mut owner = limited(&site)
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        owner.latch(cause);
        owner.route_identity = None;
        site.clock.set_failing(ironafs_time::ClockKind::Boot, true);
        assert!(
            matches!(owner.live_route(), Err(RouteSnapshotError::Stopped(actual)) if actual == cause)
        );
    }
    let site = TestSite::new();
    let mut owner = limited(&site);
    owner.close(crate::Close::Shutdown);
    owner.route_identity = None;
    site.clock.set_failing(ironafs_time::ClockKind::Boot, true);
    assert!(matches!(
        owner.live_route(),
        Err(RouteSnapshotError::Stopped(OwnerStop::Shutdown))
    ));
}

#[test]
fn snapshot_requires_settings_and_a_permit_before_sampling() {
    let site = TestSite::new();
    let mut owner = site.owner().with_send_limit(
        SendLimit::new(
            LOCATION,
            FILE,
            MARK,
            END,
            site.clock.sample().unwrap(),
            &Stop,
        )
        .unwrap(),
    );
    site.clock.set_failing(ironafs_time::ClockKind::Boot, true);
    assert!(matches!(
        owner.live_route(),
        Err(RouteSnapshotError::Unavailable)
    ));
    setup(&mut owner, 13);
    owner.close(crate::Close::Policy(None));
    assert!(matches!(
        owner.live_route(),
        Err(RouteSnapshotError::Unavailable)
    ));
}

#[test]
fn snapshot_owner_identity_is_fixed_even_when_link_numbers_match() {
    let sites = [TestSite::new(), TestSite::new()];
    let mut first = limited(&sites[0]);
    let mut second = sites[1].owner().with_send_limit(
        SendLimit::new(
            LOCATION,
            FILE,
            MARK,
            END,
            sites[1].clock.sample().unwrap(),
            &Stop,
        )
        .unwrap(),
    );
    setup(&mut second, 14);
    assert_eq!(
        first.set_route_identity(14, 12, BindingId(6)),
        Err(NotSentCause::Admission)
    );
    assert_eq!(qualify(&mut first), qualify(&mut second));
    let (old, new) = (live(&mut first), live(&mut second));
    assert_eq!(old.scope, new.scope);
    assert_eq!(
        old.location.unwrap().identity,
        new.location.unwrap().identity
    );
    assert_eq!(
        old.file.unwrap().link.identity,
        new.file.unwrap().link.identity
    );
    assert_eq!((old.owner, new.owner), (13, 14));
}

#[test]
fn snapshot_fence_includes_the_gap_detected_by_its_own_sample() {
    let site = TestSite::new();
    let mut owner = limited(&site)
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    qualify(&mut owner);
    site.advance(Duration::from_secs(1));
    assert_eq!(owner.suspect_count(), 0);
    let result = live(&mut owner);
    assert_eq!(result.fence.count, 1);
    assert!(result.location.is_some() && result.file.is_some());
    assert_eq!(live(&mut owner).fence, result.fence);
}

#[test]
fn snapshot_keeps_the_location_link_before_file_admission_and_after_closing() {
    use prepared::{fixture, script};
    for volumes in [1_u8, 2] {
        let (time, draw, cell) = (script::Time::new(), script::Draw::new(), script::cell());
        let socket = fixture::driver();
        let mut owner = script::owner(&time, &draw, &cell, socket.clone())
            .with_send_limit(prepared::fixture_route_limit(&time));
        setup(&mut owner, 12 + u64::from(volumes));
        let mut previous = None;
        for (number, shape) in [(0, 0), (1, 3)].into_iter().take(usize::from(volumes)) {
            let frames = fixture::Frames::new(shape);
            let request = fixture::inputs(&time, &frames, Arc::new(Flag::default()));
            let entry_number = 2 * number + 1;
            let location = owner
                .listing_connection(Procedure::GetEntryByName, request.location, None)
                .unwrap();
            frames.queue(&socket, 0, entry_number);
            let lookup =
                Lookup::new(request.volume, request.volume, vl::Version::ReadWrite).unwrap();
            let entry = owner
                .entry_reply(&request, location, lookup, ListingFence::Legacy(&[]))
                .unwrap();
            let mut ticket = entry.ticket.unwrap();
            let decoded = decode_entry(lookup, &entry.reply.bytes)
                .unwrap()
                .entry
                .unwrap();
            ticket.volume = Some(decoded.volume);
            let before_address = live(&mut owner);
            assert!(before_address.file.is_none());
            assert_eq!(
                before_address.location.unwrap().identity.connection,
                location.0
            );
            frames.queue(&socket, 1, entry_number + 1);
            owner
                .resolve_site(&request, location, decoded.sites().next().unwrap(), &ticket)
                .unwrap();
            let after_address = live(&mut owner);
            assert!(after_address.file.is_none());
            assert_eq!(
                after_address.location.unwrap().identity.connection,
                location.0
            );
            assert!(previous.is_none_or(|id| id == location));
            previous = Some(location);
        }
        owner
            .listing_connection(Procedure::FetchStatus, fixture::FILE, Some(fixture::SERVER))
            .unwrap();
        owner.enter_closing();
        assert!(live(&mut owner).location.is_none());
        owner.finish_close();
        let snapshot = live(&mut owner);
        assert!(snapshot.file.is_none());
        assert_eq!(
            snapshot.location.unwrap().identity.connection,
            previous.unwrap().0
        );
    }
}

#[test]
fn snapshot_refuses_a_different_policy_cell() {
    let cell = ironafs_config::CellName::new(b"replacement.example").unwrap();
    let site = TestSite::new();
    let mut owner = limited(&site);
    let mut context = owner.permit().unwrap();
    context.cell = &cell;
    owner.close(crate::Close::Policy(Some(Policy::new(
        context, None, None, false, false,
    ))));
    assert!(matches!(
        owner.live_route(),
        Err(RouteSnapshotError::Unavailable)
    ));
}
