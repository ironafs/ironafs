// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Model transport and fixture checks.

use ironafs_proto::{FileId, Uniquifier, Vnode, directory::Directory};
use ironafs_rx::{
    ConnId,
    machine::{
        AckResult, Bracket, CallId, Input, Machine, Notice, Open, Outcome, RequestResult,
        ResendResult, SendKind, SendResult, Start,
    },
    packet::{HEADER_SIZE, encode_request},
};
use ironafs_test_support::{SeededClock, SeededRng};
use ironafs_time::{Clock, ClockKind, Rng, Stamp};
use std::time::Duration;

use super::*;

impl ModelLink {
    /// Queued packets in receive order, for an independent test journal.
    pub(crate) fn queued_packets(&self) -> impl ExactSizeIterator<Item = &(Peer, Vec<u8>)> {
        self.replies.iter()
    }

    pub(crate) fn queue_input(&mut self, peer: Peer, bytes: Vec<u8>) {
        self.queued += bytes.len();
        self.replies.push_back((peer, bytes));
    }
}

impl Models {
    pub(crate) fn put_version_in_file(&mut self, vnode: u32) {
        let version = u8::try_from(self.data_version(VOLUME_ID, vnode).unwrap() + 1).unwrap();
        self.replace_file(vnode, vec![version]).unwrap();
    }

    pub(crate) fn data_version(&self, volume: VolumeId, vnode: u32) -> Option<u32> {
        self.object(volume, vnode).map(|object| object.version)
    }
}

#[test]
fn transport_guards_destination() {
    let mut link = ModelLink::new(Models::new().unwrap());
    let fixture = Listing::new(FILE).unwrap();
    let request = &fixture.requests[0];
    let mut bytes = [0; PACKET_MAX];
    let key = SendHeader {
        epoch: 1,
        connection: 4,
        call: 1,
        serial: 1,
        service: ServiceId(vl::SERVICE_ID),
    };
    let len = encode_request(key, request, &mut bytes).unwrap();
    let peer = Peer(SocketAddr::V4(SocketAddrV4::new(
        Ipv4Addr::new(192, 0, 2, 99),
        vl::PORT,
    )));
    assert_eq!(
        link.send(LINK_ENDPOINT, peer, &bytes[..len]),
        Io::Error(io::ErrorKind::InvalidInput)
    );
    assert!(matches!(link.receive(&mut bytes), Io::WouldBlock));

    let mut request_packet = [0; PACKET_MAX];
    let len = encode_request(key, request, &mut request_packet).unwrap();
    assert_eq!(
        link.send(LINK_ENDPOINT, ENDPOINTS[0], &request_packet[..len]),
        Io::Accepted(())
    );
    let Io::Accepted(received) = link.receive(&mut bytes) else {
        panic!("missing model location reply")
    };
    assert_eq!(received.peer, ENDPOINTS[0]);
    assert_eq!(
        &bytes[HEADER_SIZE..received.len],
        ironafs_test_support::wire::fixture(include_str!(
            "../../../ironafs-proto/tests/fixtures/vl/vl-entry-rw-only.reply.hex"
        ))
    );
}

fn fid(volume: VolumeId, vnode: u32) -> FileId {
    FileId {
        volume,
        vnode: Vnode(vnode),
        uniquifier: Uniquifier(1),
    }
}

#[test]
fn model_tree_shapes_and_changes_decode() {
    let mut models = Models::new().unwrap();
    for (node, count) in [(1, 12), (3, 2), (5, 770)] {
        let object = &models.tree[&node];
        let bytes = object.fetch(0, 999_999_999).unwrap();
        let decoded = Directory::decode(&bytes, fid(VOLUME_ID, node), node == 1).unwrap();
        assert_eq!(decoded.entries().count(), count);
    }
    for (node, len) in [
        (2, 0),
        (4, 1),
        (6, 262_144),
        (8, 786_441),
        (10, 4_194_304),
        (12, 2_147_221_505),
        (16, 8_388_617),
    ] {
        let request = fs::FetchStatus::new(fid(VOLUME_ID, node)).unwrap();
        let status = models.file_reply(&request.encode().unwrap()).unwrap();
        assert_eq!(
            request.decode(&status).unwrap().status.extent().unwrap().0,
            len
        );
    }
    let plan = fs::FetchPlan::new(fid(VOLUME_ID, 8), ObjectKind::File, 786_441, 786_432).unwrap();
    let reply = models.file_reply(&plan.encode().unwrap()).unwrap();
    let reply = plan.decode(&reply).unwrap();
    assert_eq!(reply.data(), [50, 51, 52, 53, 54, 55, 56, 57, 58]);

    assert!(matches!(
        models.tree[&16].data,
        Contents::Pattern(8_388_617)
    ));
    for (offset, count) in [(4_194_304, 262_144), (8_388_608, 9)] {
        let plan =
            fs::FetchPlan::new(fid(VOLUME_ID, 16), ObjectKind::File, 8_388_617, offset).unwrap();
        let offset = usize::try_from(offset).unwrap();
        let reply = models.file_reply(&plan.encode().unwrap()).unwrap();
        let bytes = plan.decode(&reply).unwrap().data();
        assert_eq!(bytes.len(), count);
        assert!(
            bytes.iter().copied().eq((offset..offset + count)
                .map(|position| ironafs_test_support::pattern_byte(position as u64)))
        );
    }

    models.replace_file(4, b"changed".to_vec()).unwrap();
    let plan = fs::FetchPlan::new(fid(VOLUME_ID, 4), ObjectKind::File, 7, 0).unwrap();
    let reply = models.file_reply(&plan.encode().unwrap()).unwrap();
    assert_eq!(plan.decode(&reply).unwrap().data(), b"changed");
    models.replace_directory(3, &[("added", 4)]).unwrap();
    let object = &models.tree[&3];
    let bytes = object.fetch(0, 999_999_999).unwrap();
    let decoded = Directory::decode(&bytes, fid(VOLUME_ID, 3), false).unwrap();
    assert_eq!(decoded.lookup(b"added").unwrap().unwrap().name, b"added");
}

#[test]
fn model_transport_delivers_a_piece_and_silence_through_the_owner() {
    use ironafs_client::{Context, ListingRequest, Owner, Policy, Server, time::deadline_after};
    use ironafs_config::{CellName, Protocol};
    use ironafs_rx::{NotSentCause, NullClass, RpcError};
    use ironafs_test_support::{Flag, SeededClock, SeededRng};
    use ironafs_time::{Clock as _, ClockKind};
    use std::{sync::Arc, time::Duration};

    let clock = SeededClock::from_seed(4);
    let random = SeededRng::new(9);
    let identity = crate::Identity::draw(&random).unwrap();
    let procedures = identity.procedures();
    let cell = CellName::new(b"model.invalid").unwrap();
    let policy = Policy::new(
        Context {
            cell: &cell,
            protocol: Protocol::Afs3,
            configuration: 1_u128.to_be_bytes(),
            credential: (1, 1),
        },
        None,
        None,
        false,
        false,
    );
    let file = FileId {
        volume: VolumeId(0x2000_0009),
        vnode: Vnode(6),
        uniquifier: Uniquifier(1),
    };

    for silent in [false, true] {
        let mut models = Models::new().unwrap();
        if silent {
            models.set_silent(Some(ENDPOINTS[1]));
        }
        let link = ModelLink::new(models);
        let controls = link.models();
        let mut owner = Owner::new(
            link,
            &clock,
            &random,
            LINK_ENDPOINT,
            Some(policy),
            &procedures,
            (Duration::from_millis(50), 300_000),
        )
        .unwrap()
        .with_allowed_endpoints(&ENDPOINTS);
        let deadline = deadline_after(
            &clock,
            ClockKind::Boot,
            &clock.sample().unwrap(),
            Duration::from_secs(20),
        )
        .unwrap();
        let request = ListingRequest {
            volume: b"vol.only1",
            location: LOCATION,
            location_loopback_only: false,
            file_addresses: &[FILE],
            deadline,
            cancel: Arc::new(Flag::default()),
        };
        let response = owner.read_range_by_id(&request, file, 0, 262_144);
        if silent {
            assert!(matches!(
                response.unwrap_err().error,
                ironafs_client::ListingError::NoReply(
                    ironafs_proto::Procedure::FetchStatus,
                    ironafs_rx::NoReplyCause::Deadline
                )
            ));
        } else {
            let (bytes, _) = response.unwrap().value;
            assert_eq!(bytes.len(), 262_144);
            assert!(bytes.iter().zip((1_u8..=251).cycle()).all(|(&a, b)| a == b));
            controls
                .borrow_mut()
                .replace_file(6, b"changed".to_vec())
                .unwrap();
            let (updated, _) = owner
                .read_range_by_id(&request, file, 0, 262_144)
                .unwrap()
                .value;
            assert_eq!(updated, b"changed");
        }
        crate::mount::close_owner(&mut owner);
        assert_eq!(
            owner.open(
                Server::Location,
                ENDPOINTS[0],
                ServiceId(vl::SERVICE_ID),
                &NullClass
            ),
            Err(RpcError::NotSent(NotSentCause::Closed))
        );
    }
}

#[test]
fn file_requests_match_independent_wire_words() {
    let model = Models::new().unwrap();
    let status = [132_u32, 0x2000_0009, 8, 1];
    let fetch = [65_537_u32, 0x2000_0009, 8, 1, 0, 786_432, 0, 262_144];
    let bytes = |words: &[u32]| {
        words
            .iter()
            .flat_map(|word| word.to_be_bytes())
            .collect::<Vec<_>>()
    };
    assert_eq!(model.file_reply(&bytes(&status)).unwrap().len(), 120);
    let reply = model.file_reply(&bytes(&fetch)).unwrap();
    assert_eq!(
        &reply[..17],
        &[0, 0, 0, 0, 0, 0, 0, 9, 50, 51, 52, 53, 54, 55, 56, 57, 58]
    );
    assert_eq!(reply.len(), 137);
    for (node, wanted, count) in [(1, 999_999_999, 2048_u32), (2, 262_144, 0), (2, 1, 0)] {
        let fetch = [65_537, 0x2000_0009, node, 1, 0, 0, 0, wanted];
        let reply = model.file_reply(&bytes(&fetch)).unwrap();
        assert_eq!(word(&reply, 4), Some(count));
    }
    for (offset, wanted) in [(1, 262_144), (786_432, 9), (17, 8_193), (0, 1)] {
        let request = [65_537, 0x2000_0009, 8, 1, 0, offset, 0, wanted];
        let reply = model.file_reply(&bytes(&request)).unwrap();
        assert_eq!(word(&reply, 4), Some(wanted));
        assert_eq!(reply.len(), wanted as usize + 128);
        assert!(
            reply[8..8 + wanted as usize]
                .iter()
                .copied()
                .eq((offset..offset + wanted)
                    .map(|position| ironafs_test_support::pattern_byte(u64::from(position))))
        );
    }
    for (index, wrong) in [(0, 65_537), (1, 8), (2, 99), (3, 8)] {
        let mut request = status;
        request[index] = wrong;
        assert_eq!(model.file_reply(&bytes(&request)), None, "{request:?}");
    }
    for (index, wrong) in [
        (0, 132),
        (1, 1),
        (2, 99),
        (3, 8),
        (4, 1),
        (5, 786_441),
        (5, 1_048_576),
        (6, 1),
        (7, 0),
        (7, 262_145),
        (7, 999_999_999),
    ] {
        let mut request = fetch;
        request[index] = wrong;
        assert_eq!(model.file_reply(&bytes(&request)), None, "{request:?}");
    }
    for request in [
        [65_537, 0x2000_0009, 1, 1, 0, 0, 0, 262_144],
        [65_537, 0x2000_0009, 1, 1, 0, 262_144, 0, 999_999_999],
        [65_537, 0x2000_0009, 6, 1, 0, 262_144, 0, 262_144],
        [65_537, 0x2000_0009, 12, 1, 0, 0, 0, 262_144],
    ] {
        assert_eq!(model.file_reply(&bytes(&request)), None, "{request:?}");
    }
    for request in [bytes(&status), bytes(&fetch)] {
        for size in 0..request.len() {
            assert_eq!(model.file_reply(&request[..size]), None, "{size}");
        }
        let mut trailing = request;
        trailing.push(0);
        assert_eq!(model.file_reply(&trailing), None);
        trailing.extend([0; 3]);
        assert_eq!(model.file_reply(&trailing), None);
    }
}

#[test]
fn two_model_entries_use_one_identity_and_distinct_incarnations() {
    let model = Models::two_volumes().unwrap();
    let mut identities = Vec::new();
    for (name, rw, ro) in [
        (VOLUME, 0x2000_0009, 0x2000_000a),
        (SECOND_VOLUME, 0x2000_000c, 0x2000_000d),
    ] {
        let lookup =
            vl::Lookup::new(name.as_bytes(), name.as_bytes(), vl::Version::ReadWrite).unwrap();
        let request = lookup.encode().unwrap();
        let reply = model
            .location_reply(&request)
            .expect("missing exact-name entry");
        let entry = lookup
            .decode(reply, &mut vl::LookupDiagnostics::default())
            .unwrap();
        assert_eq!(entry.read_write_id, VolumeId(rw));
        assert_eq!(entry.read_only_id, ro);
        identities.push(entry.read_write_server.unwrap());
        assert!(entry.entry.is_ok());
    }
    assert_eq!(identities[0], identities[1]);
    let listing = Listing::new(FILE).unwrap();
    assert_eq!(
        model.location_reply(&listing.requests[1]),
        Some(listing.replies[1].as_slice())
    );
    assert_eq!(
        Models::new()
            .unwrap()
            .location_reply(&model.second.unwrap().lookup),
        None
    );
}

#[test]
fn crossing_texts_use_the_whole_text_word_and_full_file_id() {
    let model = Models::two_volumes().unwrap();
    for (volume, vnode, text) in [
        (VOLUME_ID, 32, b"%vol.only2.".as_slice()),
        (SECOND_ID, 32, b"%vol.only1."),
        (VOLUME_ID, 40, b"%vol.only1."),
    ] {
        let request = fs::FetchStatus::new(fid(volume, vnode)).unwrap();
        let response = model.file_reply(&request.encode().unwrap()).unwrap();
        let plan = fs::FetchPlan::for_mount_text(request.decode(&response).unwrap()).unwrap();
        let request = plan.encode().unwrap();
        assert_eq!(word(&request, 28), Some(999_999_999));
        let response = model
            .file_reply(&request)
            .expect("missing whole mount text");
        assert_eq!(plan.decode(&response).unwrap().data(), text);
        let mut wrong = request;
        write_word(&mut wrong, 28, 262_144).unwrap();
        assert_eq!(model.file_reply(&wrong), None);
    }
    for (volume, expected) in [
        (VOLUME_ID, b"\x01".as_slice()),
        (SECOND_ID, tree::TARGET_BYTES),
    ] {
        let plan =
            fs::FetchPlan::new(fid(volume, 4), ObjectKind::File, expected.len() as u64, 0).unwrap();
        let response = model.file_reply(&plan.encode().unwrap()).unwrap();
        assert_eq!(plan.decode(&response).unwrap().data(), expected);
    }
}

#[test]
fn deep_routes_have_full_directories_and_distinct_edges() {
    let mut model = Models::two_volumes().unwrap();
    let second = model.second.as_mut().unwrap();
    for (binding, volume, objects) in [
        (true, VOLUME_ID, &mut model.tree),
        (false, SECOND_ID, &mut second.tree),
    ] {
        tree::add_depth_edges(objects, binding).unwrap();
        let root = &objects[&1];
        let fid = FileId {
            volume,
            vnode: Vnode(1),
            uniquifier: Uniquifier(1),
        };
        let bytes = root.fetch(0, 999_999_999).unwrap();
        assert_eq!(
            bytes.len(),
            51_200,
            "holding directory did not use all pages"
        );
        let decoded = Directory::decode(&bytes, fid, true).unwrap();
        for edge in 0..33_u32 {
            let name = format!("edge{edge:02}");
            let found = decoded.lookup(name.as_bytes()).unwrap();
            if edge.is_multiple_of(2) == binding {
                assert_eq!(found.unwrap().id.vnode, Vnode(100 + edge), "{name}");
            } else {
                assert!(found.is_none(), "{name}");
            }
        }
    }
}

#[test]
fn f73_f75_f79_f81_model_bulk_uses_ordered_ids_from_each_volume() {
    let models = Models::two_volumes().unwrap();
    for (volume, directory, link) in [(VOLUME_ID, 31, 24), (SECOND_ID, 31, 32)] {
        let ids = [
            fid(volume, 4),
            fid(volume, directory),
            fid(volume, link),
            fid(volume, 4),
        ];
        let request = fs::InlineBulkStatus::new(&ids).unwrap();
        let wire = request.encode().unwrap();
        let bytes = models.file_reply(&wire).expect("model bulk reply");
        assert_eq!(
            request.decode(&bytes).unwrap().unwrap(),
            [
                Some(ObjectKind::File),
                Some(ObjectKind::Directory),
                None,
                Some(ObjectKind::File),
            ]
        );
        let mut wrong = wire;
        write_word(&mut wrong, 16, 2).unwrap();
        assert_eq!(models.file_reply(&wrong), None);
    }
}

#[test]
fn f79_complete_permutation_changes_hints_and_leaves_fresh_status_independent() {
    let models = Models::new().unwrap();
    let ids = [fid(VOLUME_ID, 4), fid(VOLUME_ID, 3)];
    let bulk = fs::InlineBulkStatus::new(&ids).unwrap();
    let mut reply = models.file_reply(&bulk.encode().unwrap()).unwrap();
    reply[4..172].rotate_left(84);
    assert_eq!(
        bulk.decode(&reply).unwrap().unwrap(),
        [Some(ObjectKind::Directory), Some(ObjectKind::File)]
    );
    for (id, expected) in ids
        .into_iter()
        .zip([ObjectKind::File, ObjectKind::Directory])
    {
        let status = fs::FetchStatus::new(id).unwrap();
        let fresh = models.file_reply(&status.encode().unwrap()).unwrap();
        assert_eq!(status.decode(&fresh).unwrap().status.kind(), expected);
    }
}

#[test]
fn model_link_keeps_clock_only_read_wait_defaults() {
    let mut link = ModelLink::new(Models::new().unwrap());
    assert!(!link.can_wait_read());
    assert_eq!(link.wait_read(), Ok(ironafs_client::WaitRead::Unsupported));
}

#[test]
fn only_the_latest_model_call_replays_without_dispatch() {
    let mut models = Models::new().unwrap();
    let file = ENDPOINTS[1];
    let request = fs::FetchStatus::new(FileId {
        volume: VOLUME_ID,
        vnode: Vnode(4),
        uniquifier: Uniquifier(1),
    })
    .unwrap()
    .encode()
    .unwrap();
    let key = SendHeader {
        epoch: 1,
        connection: 4,
        call: 7,
        serial: 1,
        service: ServiceId(fs::SERVICE_ID),
    };
    let first = packet(key, 1, 1, 0x05, &request);
    let second = packet(SendHeader { serial: 2, ..key }, 1, 1, 0x07, &request);
    let replies = models.exchange(file, &first).unwrap();
    models.replace_file(4, b"updated".to_vec()).unwrap();
    assert_eq!(models.exchange(file, &second).unwrap(), replies);
    assert_eq!(models.dispatches.get(), 1);

    for next in [
        SendHeader {
            connection: 8,
            ..key
        },
        SendHeader {
            connection: 8,
            call: 8,
            ..key
        },
        SendHeader {
            connection: 8,
            call: 8,
            epoch: 2,
            ..key
        },
        key,
    ] {
        let fresh = packet(next, 1, 1, 0x05, &request);
        assert_ne!(models.exchange(file, &fresh).unwrap(), replies);
    }
    assert_eq!(models.dispatches.get(), 5);
}

struct ModelCall {
    clock: SeededClock,
    link: ModelLink,
    machine: Machine<'static>,
    fixture: Listing,
}

impl ModelCall {
    fn open(seed: u64) -> Self {
        let clock = SeededClock::from_seed(seed);
        let random = SeededRng::new(seed);
        let mut machine = Machine::new();
        let fixture = Listing::new(FILE).unwrap();
        let request = &fixture.requests[0];
        let at = clock.sample().unwrap();
        let mut notices = Vec::new();
        machine
            .step(
                Some(at),
                Input::Open(
                    Open {
                        handle: ConnId(1),
                        local: LINK_ENDPOINT,
                        peer: ENDPOINTS[0],
                        service: ServiceId(vl::SERVICE_ID),
                        permit: 1,
                    },
                    &mut |bytes| random.fill(bytes).is_ok(),
                ),
                &mut |notice| notices.push(notice),
            )
            .unwrap();
        assert_eq!(notices.pop(), Some(Notice::Opened(ConnId(1), Ok(()))));
        machine
            .step(
                Some(at),
                Input::StartWithRequestResend(Start {
                    handle: ConnId(1),
                    call: CallId(1),
                    request,
                    request_cap: request.len(),
                    reply_cap: fixture.replies[0].len(),
                    deadline: ironafs_client::time::deadline_after(
                        &clock,
                        ClockKind::Boot,
                        &at,
                        Duration::from_secs(20),
                    )
                    .unwrap(),
                    timeout: None,
                    keepalive: false,
                }),
                &mut |_| panic!("unexpected verdict"),
            )
            .unwrap();
        Self {
            clock,
            link: ModelLink::new(Models::new().unwrap()),
            machine,
            fixture,
        }
    }

    fn advance(&mut self, duration: Duration) {
        self.clock.advance(duration).unwrap();
        self.machine
            .step(Some(self.clock.sample().unwrap()), Input::Tick, &mut |_| {
                panic!("unexpected verdict")
            })
            .unwrap();
    }

    fn hand_off(&mut self, deliver: bool) -> Vec<u8> {
        let mut output = [0; PACKET_MAX];
        let send = self
            .machine
            .next_send(&mut output, &mut |_| panic!("unexpected verdict"))
            .unwrap();
        let packet = &output[..send.len];
        let at = self.clock.sample().unwrap();
        if deliver {
            assert_eq!(
                self.link.send(send.local, send.peer, packet),
                Io::Accepted(())
            );
        }
        self.resolve_request(send, at);
        packet.to_vec()
    }

    fn resolve_request(&mut self, send: ironafs_rx::machine::Send, at: Stamp) {
        let result = if send.retransmission {
            SendResult::RequestResend(ResendResult::Attempted(Some(at.awake)))
        } else {
            SendResult::Request(RequestResult::Accepted(Bracket {
                pre: Some(at),
                post: Some(at),
            }))
        };
        assert!(
            self.machine
                .sent(send.id, result, &mut |_| panic!("unexpected verdict"))
        );
    }

    fn complete(&mut self, expected_resends: u64) {
        let mut input = [0; PACKET_MAX + 1];
        let Io::Accepted(read) = self.link.receive(&mut input) else {
            panic!("model reply missing");
        };
        let mut notices = Vec::new();
        self.machine
            .step(
                Some(self.clock.sample().unwrap()),
                Input::Read {
                    local: read.local,
                    peer: read.peer,
                    bytes: &input[..read.len],
                },
                &mut |notice| notices.push(notice),
            )
            .unwrap();
        let [Notice::Call(CallId(1), Outcome::Completed(reply))] = notices.as_slice() else {
            panic!("expected one successful call");
        };
        assert_eq!(&*reply.bytes, &self.fixture.replies[0]);
        assert_eq!(self.link.models.borrow().dispatches.get(), 1);
        self.advance(Duration::from_secs(2));
        let mut output = [0; PACKET_MAX];
        while let Some(send) = self
            .machine
            .next_send(&mut output, &mut |_| panic!("second verdict"))
        {
            assert_eq!(send.kind, SendKind::Ack);
            assert!(self.machine.sent(
                send.id,
                SendResult::Ack(AckResult::Accepted),
                &mut |_| panic!("second verdict")
            ));
        }
        assert_eq!(self.machine.counts().request_retransmits, expected_resends);
    }
}

#[test]
fn seeded_model_recovers_request_or_reply_loss_and_passes_bc8() {
    for seed in 1..=4 {
        for loss in [None, Some("request"), Some("reply")] {
            let mut run = ModelCall::open(seed);
            let first = run.hand_off(loss != Some("request"));
            assert_eq!(first[21], 0x05);
            if loss == Some("reply") {
                let mut input = [0; PACKET_MAX + 1];
                assert!(matches!(run.link.receive(&mut input), Io::Accepted(_)));
                assert!(matches!(run.link.receive(&mut input), Io::WouldBlock));
            }
            if loss.is_some() {
                run.advance(Duration::from_secs(1));
                let copy = run.hand_off(true);
                assert_eq!(copy[21], 0x07);
                assert_eq!(&copy[..16], &first[..16]);
                assert_ne!(&copy[16..20], &first[16..20]);
                assert_eq!(&copy[HEADER_SIZE..], &first[HEADER_SIZE..]);
            } else {
                run.advance(Duration::from_millis(53 * seed));
            }
            run.complete(u64::from(loss.is_some()));
        }
    }
}

#[test]
fn terminal_model_keeps_one_logical_call_when_every_reply_is_lost_or_acked_then_silent() {
    use ironafs_rx::{
        machine::Failure,
        packet::{OutgoingAck, encode_ack},
    };

    for seed in 1..=4 {
        for receipt in [false, true] {
            let mut run = ModelCall::open(seed);
            let first = run.hand_off(true);
            let head = Header::decode(first.first_chunk().unwrap()).unwrap();
            let mut discarded = [0; PACKET_MAX];
            assert!(matches!(run.link.receive(&mut discarded), Io::Accepted(_)));
            if receipt {
                let mut ack = [0; PACKET_MAX];
                let len = encode_ack(
                    SendHeader {
                        epoch: head.epoch,
                        connection: head.connection,
                        call: head.call,
                        serial: 1,
                        service: head.service,
                    },
                    OutgoingAck::Delay { first_packet: 2 },
                    &mut ack,
                )
                .unwrap();
                ack[21] &= !1;
                run.machine
                    .step(
                        Some(run.clock.sample().unwrap()),
                        Input::Read {
                            local: LINK_ENDPOINT,
                            peer: ENDPOINTS[0],
                            bytes: &ack[..len],
                        },
                        &mut |_| panic!("receipt is not a reply"),
                    )
                    .unwrap();
                assert!(
                    run.machine
                        .next_send(&mut discarded, &mut |_| panic!("early verdict"))
                        .is_none()
                );
            } else {
                for delay in [1, 2, 4, 8] {
                    run.advance(Duration::from_secs(delay));
                    let copy = run.hand_off(true);
                    assert_eq!(copy[21], 0x07);
                    assert_eq!(&copy[..16], &first[..16]);
                    assert!(matches!(run.link.receive(&mut discarded), Io::Accepted(_)));
                }
            }
            run.clock
                .advance(Duration::from_secs(if receipt { 20 } else { 5 }))
                .unwrap();
            let mut notices = Vec::new();
            run.machine
                .step(Some(run.clock.sample().unwrap()), Input::Tick, &mut |n| {
                    notices.push(n);
                })
                .unwrap();
            assert_eq!(
                notices,
                [Notice::Call(
                    CallId(1),
                    Outcome::Failed(
                        Failure::DeadlineExceeded {
                            clock_failed: false
                        },
                        true
                    )
                )]
            );
            assert!(
                run.machine
                    .next_send(&mut discarded, &mut |_| panic!("second verdict"))
                    .is_none()
            );
            assert_eq!(
                run.machine.counts().request_retransmits,
                if receipt { 0 } else { 4 }
            );
            assert_eq!(run.link.models.borrow().dispatches.get(), 1);
        }
    }
}
