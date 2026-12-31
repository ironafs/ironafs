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
    OwnerStop, Policy, SendCutoff, SendLimit,
    owner::{
        tests::Stop,
        transport::tests::send_limit::{END, FILE, LOCATION, MARK, stopped},
    },
};

const UUID: ServerUuid = ServerUuid([7; 16]);

fn live(owner: &mut Owner<'_, impl Datagram>) -> LiveRoute {
    owner
        .live_route(
            13,
            11,
            (ContextId(2), CredentialGeneration(3), BindingId(5)),
        )
        .unwrap()
}

fn limited(site: &TestSite) -> Owner<'_, Socket> {
    site.owner().with_send_limit(
        SendLimit::new(
            LOCATION,
            FILE,
            MARK,
            END,
            site.clock.sample().unwrap(),
            &Stop,
        )
        .unwrap(),
    )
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
    assert!(
        site.owner()
            .live_route(
                13,
                11,
                (ContextId(2), CredentialGeneration(3), BindingId(5))
            )
            .is_none()
    );
}

#[test]
fn snapshot_uses_live_generations_and_the_callers_scope_components() {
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
            context: ContextId(2),
            credential: CredentialGeneration(3),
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
    let other_reader = owner
        .live_route(
            14,
            12,
            (ContextId(3), CredentialGeneration(4), BindingId(6)),
        )
        .unwrap();
    assert_eq!(other_reader.owner, 14);
    assert_eq!(
        other_reader.scope,
        RouteScope {
            context: ContextId(3),
            credential: CredentialGeneration(4),
            binding: BindingId(6),
            cell: CacheCell {
                cell: 12,
                ..baseline.scope.cell
            },
            ..baseline.scope
        }
    );
    assert_eq!(other_reader.sample, baseline.sample);
    assert_eq!(other_reader.fence, baseline.fence);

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

    let mut owner = limited(&site);
    let mut context = owner.permit().unwrap();
    context.configuration[0] = 9;
    owner.close(crate::Close::Policy(Some(Policy::new(
        context, None, None, false, false,
    ))));
    let changed = live(&mut owner);
    assert_eq!(changed.scope.cell.configuration, context.configuration);
    assert_eq!(changed.scope.cell.cell, baseline.scope.cell.cell);
    assert_eq!(changed.scope.cell.protocol, baseline.scope.cell.protocol);
    assert_eq!(changed.scope.security, baseline.scope.security);
    assert_eq!(changed.owner, baseline.owner);
    owner.local.1 = EndpointGeneration(8);
    let rebound = live(&mut owner);
    assert_eq!(rebound.endpoint, 8);
    assert_eq!(rebound.network, 0);
    assert_eq!(rebound.scope, changed.scope);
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
fn snapshot_hides_closing_deferred_unpermitted_and_missing_links() {
    let site = TestSite::new();
    for guard in [
        "closing", "deferred", "policy", "lost", "endpoint", "stopped",
    ] {
        let mut owner = limited(&site);
        if guard == "stopped" {
            owner = owner.with_idle_service(Arc::new(Flag::default())).unwrap();
        }
        let (location, file) = qualify(&mut owner);
        match guard {
            "closing" => owner.enter_closing(),
            "deferred" => owner.deferred_file_retirement = Some(file),
            "policy" => {
                let mut context = owner.permit().unwrap();
                context.configuration[0] = 8;
                owner.policy = Some(Policy::new(context, None, None, false, false));
            }
            "lost" => owner.step(Input::Close(file), Some(site.clock.sample().unwrap())),
            "endpoint" => owner.local.1 = EndpointGeneration(8),
            "stopped" => owner.request_stop(OwnerStop::Signal),
            _ => panic!("unknown snapshot guard {guard}"),
        }
        let snapshot = live(&mut owner);
        assert!(snapshot.file.is_none(), "{guard}");
        assert_eq!(snapshot.sample.is_none(), guard == "stopped", "{guard}");
        if matches!(guard, "deferred" | "lost") {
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
    let file_link = live(&mut owner).file.unwrap();
    assert_eq!(file_link.peer, file.into());
    assert_eq!(file_link.link.identity.peer, 0x7f00_0002_1b62);
}

#[test]
fn snapshot_hides_both_links_during_idle_deferred_retirement() {
    let site = TestSite::new();
    let mut owner = limited(&site)
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let (_, connection) = qualify(&mut owner);
    owner.deferred_file_retirement = Some(connection);
    let snapshot = live(&mut owner);
    assert!(snapshot.file.is_none());
    assert!(snapshot.location.is_none());
}
