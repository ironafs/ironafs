// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Request-local grant mismatches at the shared owner publication fence.

use std::{sync::Arc, time::Duration};

use ironafs_proto::{
    ServerUuid, VolumeId,
    fs::{Status, StatusReply},
};
use ironafs_rx::{EndpointGeneration, RpcError, machine::Input};
use ironafs_test_support::Flag;

use super::*;
use crate::{
    PublishError,
    owner::tests::{Site as TestSite, Socket, open},
};

pub(crate) mod prepared;
mod routes;

#[test]
fn link_reservation_refusal_is_listing_allocation_with_identities_left() {
    let site = TestSite::new();
    let mut owner = site.owner();
    owner.link_limit = 0;
    let procedure = Procedure::FetchStatus;
    assert_eq!(
        owner.listing_connection(procedure, Ipv4Addr::LOCALHOST, None),
        Err(ListingError::Allocation)
    );
    assert_eq!(owner.outgoing_counts().bound, 0);
    assert!(owner.links.is_empty());
    owner.link_limit = ironafs_rx::machine::IDENTITIES;
    assert!(
        owner
            .listing_connection(procedure, Ipv4Addr::LOCALHOST, None)
            .is_ok()
    );
}

fn accepted_ticket(owner: &mut Owner<'_, Socket>, call: Call<'_>) -> Ticket {
    owner.begin(call).unwrap();
    owner.turn();
    let mut reply = owner.io.0.last().unwrap().clone();
    reply[21] = 4; // Server DATA, last packet.
    let link = owner.active.as_ref().unwrap().link.wire;
    let now = owner.clock.sample().unwrap();
    owner.step(
        Input::Read {
            local: link.local,
            peer: link.peer,
            bytes: &reply,
        },
        Some(now),
    );
    owner.take().unwrap().unwrap().ticket.unwrap()
}

fn directory_status(fid: FileId, mask: u8) -> Status {
    directory_version(fid, mask, 22)
}

fn directory_version(fid: FileId, mask: u8, version: u8) -> Status {
    let mut bytes = [0; 120];
    bytes[3] = 1; // Status format.
    bytes[7] = 2; // Directory.
    bytes[14] = 8; // One 2048-byte page.
    bytes[19] = version; // Data version.
    bytes[31] = mask;
    bytes[35] = mask;
    FetchStatus::new(fid)
        .unwrap()
        .decode(&bytes)
        .unwrap()
        .status
}

fn with_grant_check(
    end: PublicationEnd,
    assert: impl FnOnce(&mut Owner<'_, Socket>, ReadCheck, Deadline),
) {
    let site = TestSite::new();
    let mut owner = site.owner();
    let length = Duration::from_secs(120);
    let volume = VolumeId(900);
    let vl = open(&mut owner, Server::Location);
    let mut entry = accepted_ticket(&mut owner, site.read(vl, Server::Location, length));
    entry.volume = Some(volume);
    let mut call = site.read(vl, Server::Location, length);
    call.planning = Some(&entry);
    let mut address = accepted_ticket(&mut owner, call);
    let fs = open(&mut owner, Server::File);
    address
        .record_resolution(Some(owner.links.get(&fs).unwrap().wire.peer))
        .unwrap();
    let plan = accepted_ticket(&mut owner, site.read(fs, Server::File, length));
    let mut call = site.read(fs, Server::File, length);
    call.planning = Some(&plan);
    let result = accepted_ticket(&mut owner, call);
    let deadline = result.deadline;
    let mut tickets = vec![entry, address, plan, result];
    if end == PublicationEnd::Status {
        tickets.push(accepted_ticket(
            &mut owner,
            site.read(fs, Server::File, length),
        ));
    }
    for ticket in &mut tickets[2..] {
        ticket.volume = Some(volume);
    }
    let link = owner.links.get(&fs).copied().unwrap();
    let location = Location {
        root: FileId {
            volume,
            vnode: Vnode(1),
            uniquifier: Uniquifier(1),
        },
        flags: 0x1000,
        site: Site {
            row: 0,
            server: ServerUuid([1; 16]),
            flags: 0x14,
        },
        address: Ipv4Addr::LOCALHOST,
    };
    let status = directory_status(location.root, 9);
    let grant = ListingGrant::new(
        link,
        location,
        StatusReply {
            fid: location.root,
            status,
            callback: [0; 12],
            volume_sync: [0; 24],
        },
        Operation::ReadDirectory,
        deadline,
    );
    let other_expiry = site
        .read(fs, Server::File, Duration::from_secs(60))
        .deadline;
    owner.pending_read = Some(owner.sequence);
    let check = ReadCheck {
        owner: Arc::clone(&owner.identity),
        sequence: owner.sequence,
        cancel: Arc::new(Flag::default()),
        tickets,
        evidence: LocationEvidence {
            read_write_id: Some(volume),
            read_only_id: None,
            server: Some(location.site.server),
        },
        location,
        publication: ReadPublication {
            end,
            access: None,
            authority: Some((grant, (location.root, status), Decision::Granted)),
        },
    };
    assert(&mut owner, check, other_expiry);
}

#[track_caller]
fn refuses_grant(end: PublicationEnd, change: impl FnOnce(&mut ListingGrant, Deadline)) {
    with_grant_check(end, |owner, mut check, other_expiry| {
        change(
            &mut check.publication.authority.as_mut().unwrap().0,
            other_expiry,
        );
        let evidence = Some(check.evidence);
        assert_eq!(
            owner.check_read(check),
            Err(LocatedError {
                error: ListingError::Publish(PublishError::Rights),
                evidence,
            }),
        );
    });
}

#[test]
fn publication_binds_whole_status_without_comparing_separate_observations() {
    for end in [PublicationEnd::Status, PublicationEnd::Data] {
        with_grant_check(end, |owner, check, _| {
            assert_eq!(owner.check_read(check), Ok(()));
        });
        refuses_grant(end, |grant, _| {
            let mut bytes = [0; 120];
            bytes[3] = 1;
            bytes[7] = 2;
            bytes[14] = 8;
            bytes[19] = 22;
            bytes[31] = 9;
            bytes[35] = 9;
            bytes[39] = 1; // Only mode differs; extent and grant are unchanged.
            grant.status = FetchStatus::new(grant.fid)
                .unwrap()
                .decode(&bytes)
                .unwrap()
                .status;
        });
    }
}

#[test]
fn publication_binds_one_volume_search_ticket_verdict_and_grant() {
    use prepared::{fixture, script};

    for substitution in [None, Some("ticket"), Some("verdict"), Some("grant")] {
        let frames = fixture::Frames::new(0);
        let (time, draw, cell, transport) = (
            script::Time::new(),
            script::Draw::new(),
            script::cell(),
            fixture::driver(),
        );
        let mut owner = script::owner_with_budget(&time, &draw, &cell, transport.clone(), 65_536);
        for (step, call) in [(0, 1), (1, 2), (2, 1)] {
            frames.queue(&transport, step, call);
        }
        let request = fixture::inputs(&time, &frames, Arc::new(Flag::default()));
        let fid = volume_root(VolumeId(fixture::VOLUME));
        let (answer, mut check) = owner
            .prepare_mount_status(
                &request,
                Some(fid),
                crossing::CrossingOperation::Search,
                |_| Ok(()),
            )
            .unwrap()
            .into_unchecked_parts();
        assert!(answer.is_ok());
        match substitution {
            None => (),
            Some("ticket") => {
                check.publication.access.as_mut().unwrap().ticket = check.tickets[0].clone();
            }
            Some("verdict") => {
                check.publication.access.as_mut().unwrap().verdict = Err(ListingError::Undecided);
            }
            Some("grant") => {
                check.publication.authority.as_mut().unwrap().0.status = directory_status(fid, 1);
            }
            _ => panic!("unexpected substitution"),
        }
        let expected = substitution.map_or(Ok(()), |_| {
            Err(LocatedError {
                error: ListingError::Publish(PublishError::Rights),
                evidence: Some(check.evidence),
            })
        });
        assert_eq!(owner.check_read(check), expected, "{substitution:?}");
    }
}

#[test]
fn root_refuses_grant_for_another_permit() {
    refuses_grant(PublicationEnd::Data, |grant, _| {
        grant.permit += 1;
    });
}

#[test]
fn held_read_checks_the_current_permit_of_each_server() {
    for server in [Server::Location, Server::File] {
        with_grant_check(PublicationEnd::Data, |owner, check, _| {
            // A different effective context on exactly one of the links.
            // Public policy replacement retires these links before returning.
            let link = owner
                .links
                .values_mut()
                .find(|link| link.kind == server)
                .unwrap();
            link.context.credential.1 += 1;
            let evidence = Some(check.evidence);
            assert_eq!(
                owner.check_read(check),
                Err(LocatedError {
                    error: ListingError::Publish(PublishError::Refused(NotSentCause::Closed)),
                    evidence,
                }),
                "{server:?}",
            );
        });
    }
}

#[test]
fn root_refuses_grant_for_another_endpoint_generation() {
    refuses_grant(PublicationEnd::Data, |grant, _| {
        grant.local.1 = EndpointGeneration(8);
    });
}

#[test]
fn root_refuses_grant_from_another_peer() {
    refuses_grant(PublicationEnd::Data, |grant, _| {
        grant.peer = Peer((Ipv4Addr::new(127, 0, 0, 2), 7000).into());
    });
}

#[test]
fn root_refuses_grant_for_another_file_id() {
    refuses_grant(PublicationEnd::Data, |grant, _| {
        grant.fid.uniquifier = Uniquifier(2);
    });
}

#[test]
fn root_refuses_grant_for_another_entry_shape() {
    refuses_grant(PublicationEnd::Data, |grant, _| {
        grant.location.flags = 0x3000;
    });
}

#[test]
fn root_refuses_grant_for_another_site_identity() {
    refuses_grant(PublicationEnd::Data, |grant, _| {
        grant.location.site.server = ServerUuid([2; 16]);
    });
}

#[test]
fn root_refuses_grant_for_other_site_flags() {
    refuses_grant(PublicationEnd::Data, |grant, _| {
        grant.location.site.flags = 0x12;
    });
}

#[test]
fn root_refuses_grant_for_another_location_address() {
    refuses_grant(PublicationEnd::Data, |grant, _| {
        grant.location.address = Ipv4Addr::new(127, 0, 0, 2);
    });
}

#[test]
fn root_refuses_grant_for_another_location_volume() {
    refuses_grant(PublicationEnd::Data, |grant, _| {
        grant.location.root.volume = VolumeId(901);
    });
}

#[test]
fn root_refuses_grant_for_another_data_version() {
    refuses_grant(PublicationEnd::Data, |grant, _| {
        grant.status = directory_version(grant.fid, 8, 21);
    });
}

#[test]
fn root_refuses_grant_without_listing_rights() {
    refuses_grant(PublicationEnd::Data, |grant, _| {
        grant.status = directory_status(grant.fid, 1);
    });
}

#[test]
fn root_refuses_grant_for_an_ungranted_operation() {
    refuses_grant(PublicationEnd::Data, |grant, _| {
        grant.operation = Operation::Execute;
    });
}

#[test]
fn status_publication_refuses_grant_without_listing_rights() {
    refuses_grant(PublicationEnd::Status, |grant, _| {
        grant.status = directory_status(grant.fid, 1);
    });
}

#[test]
fn root_refuses_grant_with_a_different_expiry() {
    refuses_grant(PublicationEnd::Data, |grant, other_expiry| {
        grant.expiry = other_expiry;
    });
}

#[test]
fn full_ticket_store_refuses_another_call() {
    let site = TestSite::new();
    let mut owner = site.owner();
    let fs = open(&mut owner, Server::File);
    let ticket = accepted_ticket(
        &mut owner,
        site.read(fs, Server::File, Duration::from_secs(120)),
    );
    let location = Location {
        root: FileId {
            volume: VolumeId(900),
            vnode: Vnode(1),
            uniquifier: Uniquifier(1),
        },
        flags: 0x1000,
        site: Site {
            row: 0,
            server: ServerUuid([1; 16]),
            flags: 0x14,
        },
        address: Ipv4Addr::LOCALHOST,
    };
    let request = ListingRequest {
        volume: b"root",
        location: location.address,
        location_loopback_only: true,
        file_addresses: &[location.address],
        deadline: ticket.deadline,
        cancel: Arc::new(Flag::default()),
    };
    // The legal maximum path and file size fill this store at the last
    // fetch. Seed it directly to exercise an attempted extra call.
    let mut read = VolumeRead::new(
        &request,
        ReadMode::Standalone,
        location,
        fs,
        vec![ticket; 83],
    );
    assert_eq!(read.reserve_ticket(), Err(ListingError::CallLimit));
}

#[test]
fn read_failures_identify_the_failed_step() {
    let plan = Error {
        procedure: Procedure::FetchData64,
        kind: ErrorKind::RangeNotSupported,
        field: "object length",
    };
    for (error, expected) in [
        (
            ListingError::Plan(plan),
            format!("cannot plan fetch ({plan})"),
        ),
        (
            ListingError::Denied(Procedure::FetchStatus),
            "fs.fetch_status denied directory access".to_owned(),
        ),
        (
            ListingError::Undecided,
            "fs.fetch_data64 left directory access undecided".to_owned(),
        ),
        (
            ListingError::Allocation,
            "could not allocate read storage".to_owned(),
        ),
        (
            ListingError::Publish(PublishError::Stale),
            format!("could not publish read result ({})", PublishError::Stale),
        ),
    ] {
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn unusable_identity_draws_report_identity_exhaustion() {
    struct ZeroDraw;

    impl ironafs_time::Rng for ZeroDraw {
        fn fill(&self, bytes: &mut [u8]) -> Result<(), ironafs_time::RngError> {
            bytes.fill(0);
            Ok(())
        }
    }

    let site = TestSite::new();
    let mut owner = site.owner();
    owner.random = &ZeroDraw;
    let request = ListingRequest {
        volume: b"root",
        location: Ipv4Addr::LOCALHOST,
        location_loopback_only: true,
        file_addresses: &[],
        deadline: site
            .read(ConnId(1), Server::Location, Duration::from_secs(1))
            .deadline,
        cancel: Arc::new(Flag::default()),
    };
    assert_eq!(
        owner.list_root(&request),
        Err(ListingError::IdentityExhausted(Procedure::GetEntryByName))
    );
    // The direct entry point has no name of its own for it.
    assert_eq!(
        owner.open(
            Server::Location,
            Peer((Ipv4Addr::LOCALHOST, 7003).into()),
            ServiceId(52),
            &NullClass,
        ),
        Err(RpcError::NotSent(NotSentCause::Admission))
    );
    assert_eq!(owner.io.0, [] as [Vec<u8>; 0]);
}

/// The protocol machine can end a connection that the owner still keeps.
#[test]
fn a_connection_that_the_machine_ended_is_replaced() {
    let site = TestSite::new();
    let mut owner = site.owner();
    let connect = |owner: &mut Owner<'_, Socket>| {
        owner
            .listing_connection(Procedure::GetEntryByName, Ipv4Addr::LOCALHOST, None)
            .unwrap()
    };
    let first = connect(&mut owner);
    assert_eq!(connect(&mut owner), first);
    owner.step(Input::Close(first), None);
    let second = connect(&mut owner);
    assert_ne!(second, first);
    assert!(owner.machine.is_open(second));
    assert!(!owner.links.contains_key(&first));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DirectoryEvent {
    Decoded,
    Dropped,
}

pub(super) struct SelectedDirectory(pub(super) Directory);

impl std::ops::Deref for SelectedDirectory {
    type Target = Directory;

    fn deref(&self) -> &Directory {
        &self.0
    }
}

impl Drop for SelectedDirectory {
    fn drop(&mut self) {
        directory_event(DirectoryEvent::Dropped);
    }
}

type DirectoryObserver = Box<dyn FnMut(DirectoryEvent)>;

thread_local! {
    static DIRECTORY_EVENTS: std::cell::RefCell<Option<DirectoryObserver>> =
        const { std::cell::RefCell::new(None) };
}

pub(super) fn directory_event(event: DirectoryEvent) {
    DIRECTORY_EVENTS.with_borrow_mut(|observer| {
        if let Some(observer) = observer {
            observer(event);
        }
    });
}

pub(crate) fn during_directory_decodes<T>(
    observer: impl FnMut(DirectoryEvent) + 'static,
    run: impl FnOnce() -> T,
) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            DIRECTORY_EVENTS.with_borrow_mut(|observer| *observer = None);
        }
    }
    DIRECTORY_EVENTS.with_borrow_mut(|current| *current = Some(Box::new(observer)));
    let _reset = Reset;
    run()
}

#[test]
fn directory_decode_observer_reports_one_attempt() {
    let count = std::rc::Rc::new(std::cell::Cell::new(0));
    let observed = count.clone();
    crate::owner::during_directory_decodes(
        move |event| {
            assert_eq!(event, crate::owner::DirectoryEvent::Decoded);
            observed.set(observed.get() + 1);
        },
        || {
            assert!(
                super::decode_directory(&[], super::volume_root(ironafs_proto::VolumeId(1)), true)
                    .is_err()
            );
        },
    );
    assert_eq!(count.get(), 1);
}
