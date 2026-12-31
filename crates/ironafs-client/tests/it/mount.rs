// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The serial mount contract through actual owner calls and device settlements.

use std::{cell::Cell, sync::Arc, time::Duration};

use ironafs_client::{
    Cutoff, HandleKind, HeldReply, MountConfig, MountRequest, MountRunner, Owner, SettledReply,
};
use ironafs_config::CellName;
use ironafs_test_support::{Flag, SeededRng};
use ironafs_time::{BootInstant, Clock, Rng};
use ironafs_vfs::{
    AccessMask, AccessMode, Attestation, BindingId, ByteRange, CallerCap, Completion, ContextId,
    Cookie, CredentialGeneration, Displayed, Disposition, Envelope, Extensions, HandleCap, Ingress,
    Listing, ListingBudget, Mint, Name, NodeId, NodeKind, Open, OpenFlags, OpenTarget, Promise,
    Reply, RequestId, ShareAccess, VfsError,
};

use crate::{
    script::{Draw, LOCAL, Script, Time, cell, owner_with_budget, packet},
    vl_fs::{
        FILE, Frames, STATUS_START, VL, VOLUME, data_body, endpoint, patch, queue_body,
        requests_on_wire, status_body, suspect,
    },
};

mod crossings;
mod idle;
mod links;
mod listings;
mod location;
mod model;
mod verdicts;

const BINDING: BindingId = BindingId(5);
const NEXT_ADDRESS: std::net::Ipv4Addr = std::net::Ipv4Addr::new(192, 0, 2, 18);
const FILE_ADDRESSES: [std::net::Ipv4Addr; 2] = [FILE, NEXT_ADDRESS];
const ROOT: NodeId = NodeId(1);
const WHO: Attestation = Attestation::FuseUid { uid: 1000 };
const ACCEPTED: SettledReply = SettledReply::Accepted { entries: 0 };
const ZERO: Duration = Duration::ZERO;
const LIMITED_MARK: BootInstant = BootInstant::from_nanos(5_000_000_000);

type Runner<'a, 'owner> = MountRunner<'a, 'owner, Script>;

struct Rig {
    frames: Frames,
    script: Script,
    time: Arc<Time>,
    cell: CellName,
    wire_draw: Draw,
    cap_draw: SeededRng,
    vl_call: Cell<u32>,
    vl_connection: Cell<u32>,
    fs_call: Cell<u32>,
    fs_connection: Cell<u32>,
    request: Cell<u64>,
}

impl Rig {
    fn new() -> Self {
        let mut frames = Frames::new(0);
        patch(&mut frames.replies[0], 996, VOLUME + 1);
        let script = Script::default();
        script.allow_peer(endpoint(0).0);
        script.allow_peer(ironafs_rx::Peer((NEXT_ADDRESS, 7000).into()));
        Self {
            frames,
            script,
            time: Arc::new(Time::new()),
            cell: cell(),
            wire_draw: Draw::new(),
            cap_draw: SeededRng::new(42),
            vl_call: Cell::new(0),
            vl_connection: Cell::new(4),
            fs_call: Cell::new(0),
            fs_connection: Cell::new(8),
            request: Cell::new(0),
        }
    }

    fn owner(&self) -> Owner<'_, Script> {
        owner_with_budget(
            &self.time,
            &self.wire_draw,
            &self.cell,
            self.script.clone(),
            300_000,
        )
    }

    fn limited_owner<'a>(&'a self, cutoff: &'a dyn Cutoff) -> Owner<'a, Script> {
        let limit = crate::vl_fs::crossing::send_limit(
            &self.time,
            cutoff,
            LIMITED_MARK,
            BootInstant::from_nanos(10_000_000_000),
        );
        self.owner().with_send_limit(limit)
    }

    fn mount_with_draw<'a, 'rig: 'a>(
        &'rig self,
        owner: &'a mut Owner<'rig, Script>,
        draw: &'a dyn Rng,
    ) -> Result<Runner<'a, 'rig>, VfsError> {
        MountRunner::start(
            owner,
            self.mount_config(&FILE_ADDRESSES),
            Mint::new(),
            draw,
            Arc::new(Flag::default()),
        )
    }

    fn mount_config<'a>(&'a self, file_addresses: &'a [std::net::Ipv4Addr]) -> MountConfig<'a> {
        MountConfig {
            volume: self.frames.name,
            location: VL,
            location_loopback_only: false,
            file_addresses,
            binding: BINDING,
            context: ContextId(6),
            generation: CredentialGeneration(7),
            permitted_uid: 1000,
        }
    }

    fn mount<'a, 'rig: 'a>(&'rig self, owner: &'a mut Owner<'rig, Script>) -> Runner<'a, 'rig> {
        self.queue(&[&self.frames.replies[2]]);
        let mount = self.mount_with_draw(owner, &self.cap_draw).unwrap();
        assert_eq!(mount.root(), ROOT);
        assert_eq!(self.calls(), [527, 533, 132]);
        mount
    }

    fn queue(&self, bodies: &[&[u8]]) {
        self.location(&self.frames.replies[0], Some(&self.frames.replies[1]));
        for body in bodies {
            self.fs(body);
        }
    }

    fn location(&self, entry: &[u8], address: Option<&[u8]>) {
        self.script.would_block();
        self.queue_location(entry, address);
    }

    fn queue_location(&self, entry: &[u8], address: Option<&[u8]>) {
        let call = self.vl_call.get() + 1;
        let (peer, service, _) = endpoint(0);
        let route = (peer, service, self.vl_connection.get());
        queue_body(&self.script, call, route, entry);
        self.vl_call.set(call);
        if let Some(address) = address {
            queue_body(&self.script, call + 1, route, address);
            self.vl_call.set(call + 1);
        }
    }

    fn fs(&self, body: &[u8]) {
        let call = self.fs_call.get() + 1;
        let (peer, service, _) = endpoint(2);
        queue_body(
            &self.script,
            call,
            (peer, service, self.fs_connection.get()),
            body,
        );
        self.fs_call.set(call);
    }

    fn abort(&self, code: i32) {
        self.queue_abort(2, &self.fs_call, code);
    }

    fn abort_location(&self) {
        self.queue_abort(0, &self.vl_call, -1);
    }

    fn queue_abort(&self, server_step: usize, calls: &Cell<u32>, code: i32) {
        let call = calls.get() + 1;
        let (peer, service, connection) = endpoint(server_step);
        self.script.read_at(
            peer,
            LOCAL,
            false,
            packet(
                [42, connection, call, 0, 1],
                4,
                0,
                service,
                &code.to_be_bytes(),
            ),
        );
        calls.set(call);
    }

    fn calls(&self) -> Vec<u32> {
        requests_on_wire(&self.script)
            .iter()
            .map(|(packet, _)| u32::from_be_bytes(packet[28..32].try_into().unwrap()))
            .collect()
    }

    fn arrive(&self, mount: &mut Runner<'_, '_>) -> Envelope {
        let id = self.request.get() + 1;
        self.request.set(id);
        Envelope {
            binding: BINDING,
            ingress: mount.arrive(RequestId(id)).unwrap(),
            extensions: Extensions::new(),
        }
    }

    fn caller(&self, mount: &mut Runner<'_, '_>) -> (Envelope, CallerCap) {
        let envelope = self.arrive(mount);
        let caller = mount.attest(WHO).unwrap();
        (envelope, caller)
    }

    fn file_status(&self, length: u32) -> Vec<u8> {
        status_body(&self.frames, 1, length, [0, 0])
    }

    fn directory(&self, version: u32) -> (Vec<u8>, Vec<u8>) {
        let mut status = status_body(&self.frames, 2, 2048, [8, 8]);
        patch(&mut status, 16, version);
        let mut data = self.frames.replies[3].clone();
        data[STATUS_START..].copy_from_slice(&status);
        (status, data)
    }

    fn lookup(&self, mount: &mut Runner<'_, '_>, name: &[u8], version: u32) -> Completion {
        self.lookup_with_status(mount, name, version, &self.file_status(4))
    }

    fn lookup_with_status(
        &self,
        mount: &mut Runner<'_, '_>,
        name: &[u8],
        version: u32,
        child: &[u8],
    ) -> Completion {
        let (env, caller) = self.caller(mount);
        let (parent, data) = self.directory(version);
        self.queue(&[&parent, &data, child]);
        mount.answer(
            &env,
            MountRequest::Lookup {
                caller: &caller,
                parent: ROOT,
                name: Name::new(name).unwrap(),
            },
        )
    }

    fn add_file(&self, mount: &mut Runner<'_, '_>) -> NodeId {
        let node = entry(self.lookup(mount, b"small.txt", 21));
        finish(mount, HeldReply::Answer, ACCEPTED);
        node
    }

    fn data_requests(&self, first: usize) -> Vec<(u32, u64, u64)> {
        requests_on_wire(&self.script)[first..]
            .iter()
            .filter(|(packet, _)| packet[28..32] == 65_537_u32.to_be_bytes())
            .map(|(packet, _)| {
                (
                    u32::from_be_bytes(packet[32..36].try_into().unwrap()),
                    u64::from_be_bytes(packet[44..52].try_into().unwrap()),
                    u64::from_be_bytes(packet[52..60].try_into().unwrap()),
                )
            })
            .collect()
    }

    fn open_file(&self, mount: &mut Runner<'_, '_>, node: NodeId) -> HandleCap {
        let status = self.file_status(4);
        self.open_file_with_status(mount, node, &status, b"d")
    }

    fn open_file_with_status(
        &self,
        mount: &mut Runner<'_, '_>,
        node: NodeId,
        status: &[u8],
        proof: &[u8],
    ) -> HandleCap {
        let before = self.calls().len();
        self.queue(&[status, &data_body(proof, status)]);
        let handle = self.open_prepared_file(mount, node);
        assert_eq!(&self.calls()[before..], &[527, 533, 132, 65_537]);
        assert_eq!(self.data_requests(before), [(VOLUME, 0, 1)]);
        handle
    }

    fn open_prepared_file(&self, mount: &mut Runner<'_, '_>, node: NodeId) -> HandleCap {
        let (env, caller) = self.caller(mount);
        let completion = mount.answer(
            &env,
            MountRequest::Open {
                caller: &caller,
                open: regular_open(node),
            },
        );
        let Reply::Opened {
            handle,
            entry,
            created: false,
        } = completion.outcome.unwrap()
        else {
            panic!("expected file open");
        };
        assert_eq!(entry.node, node);
        finish(mount, HeldReply::Answer, ACCEPTED);
        handle
    }

    fn open_directory(&self, mount: &mut Runner<'_, '_>) -> HandleCap {
        let (status, _) = self.directory(21);
        self.queue(&[&status]);
        self.open_prepared_directory(mount, ROOT)
    }

    fn open_prepared_directory(&self, mount: &mut Runner<'_, '_>, node: NodeId) -> HandleCap {
        let (env, caller) = self.caller(mount);
        let completion = mount.answer(
            &env,
            MountRequest::OpenDirectory {
                caller: &caller,
                node,
            },
        );
        let Reply::DirectoryOpened(handle) = completion.outcome.unwrap() else {
            panic!("expected directory open");
        };
        finish(mount, HeldReply::Answer, ACCEPTED);
        handle
    }

    fn information(
        &self,
        mount: &mut Runner<'_, '_>,
        handle: &HandleCap,
        node: NodeId,
    ) -> Completion {
        let env = self.arrive(mount);
        mount.answer(&env, MountRequest::GetInformation { handle, node })
    }

    fn read(
        &self,
        mount: &mut Runner<'_, '_>,
        handle: &HandleCap,
        node: NodeId,
        offset: u64,
        length: u32,
    ) -> Completion {
        let env = self.arrive(mount);
        mount.answer(
            &env,
            MountRequest::Read {
                handle,
                node,
                range: ByteRange::new(offset, u64::from(length)).unwrap(),
            },
        )
    }

    fn page(
        &self,
        mount: &mut Runner<'_, '_>,
        handle: &HandleCap,
        node: NodeId,
        cookie: Cookie,
    ) -> Completion {
        let env = self.arrive(mount);
        mount.answer(
            &env,
            MountRequest::ReadDirectory {
                handle,
                node,
                cookie,
                budget: ListingBudget::new(4096).unwrap(),
            },
        )
    }
}

fn regular_open(node: NodeId) -> Open {
    Open {
        target: OpenTarget::Node(node),
        disposition: Disposition::Open,
        access: AccessMode::Read,
        share: ShareAccess::from_bits(ShareAccess::ALL).unwrap(),
        flags: OpenFlags::from_bits(0).unwrap(),
        mode: None,
        stream: None,
    }
}

#[track_caller]
fn entry(completion: Completion) -> NodeId {
    let Reply::Entry(attrs) = completion.outcome.unwrap() else {
        panic!("expected entry");
    };
    attrs.node
}

#[track_caller]
fn listing(completion: Completion) -> Listing {
    let Reply::Listing(listing) = completion.outcome.unwrap() else {
        panic!("expected listing");
    };
    listing
}

#[track_caller]
fn refused(completion: Completion, error: VfsError) {
    assert_eq!(completion.outcome.unwrap_err(), error);
}

#[track_caller]
fn finish(mount: &mut Runner<'_, '_>, held: HeldReply, settled: SettledReply) {
    assert_eq!(mount.check(held), Ok(()));
    mount.settle(settled);
    assert!(!mount.end());
}

#[test]
fn start_checks_root_before_attaching() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    rig.queue(&[&rig.file_status(4)]);
    assert_eq!(
        rig.mount_with_draw(&mut owner, &rig.cap_draw).unwrap_err(),
        VfsError::NotADirectory
    );
    assert_eq!(rig.calls(), [527, 533, 132]);
}

#[test]
fn no_arrival_no_call() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let handle = rig.open_file(&mut mount, node);
    let before = rig.calls();
    rig.time.samples([None]);
    assert_eq!(mount.arrive(RequestId(99)).unwrap_err(), VfsError::TimedOut);
    mount.forget(node, 1);
    assert_eq!(mount.release(HandleKind::File, node, &handle), Ok(()));
    assert_eq!(rig.calls(), before);
    assert!(!mount.end());
    refused(rig.read(&mut mount, &handle, node, 0, 1), VfsError::Stale);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.calls(), before);
}

#[test]
fn last_check_samples_again() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    for sample in [None, Some(Duration::from_secs(20))] {
        let node = entry(rig.lookup(&mut mount, b"small.txt", 21));
        rig.time.samples([Some(ZERO), Some(ZERO), sample]);
        assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::TimedOut));
        mount.settle(SettledReply::NotAccepted);
        assert!(!mount.end());
        let (env, caller) = rig.caller(&mut mount);
        refused(
            mount.answer(
                &env,
                MountRequest::GetAttributes {
                    caller: &caller,
                    node,
                },
            ),
            VfsError::Stale,
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    rig.time.advance(Duration::from_secs(2));
    let _node = entry(rig.lookup(&mut mount, b"small.txt", 21));
    rig.time.regress(Duration::from_secs(1));
    assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::TimedOut));
    mount.settle(SettledReply::NotAccepted);
    assert!(!mount.end());
    let _node = entry(rig.lookup(&mut mount, b"small.txt", 21));
    rig.script.read(suspect());
    assert_eq!(mount.check(HeldReply::Error), Ok(()));
    mount.settle(SettledReply::NotAccepted);
    assert!(!mount.end());
    let (env, caller) = rig.caller(&mut mount);
    refused(
        mount.answer(
            &env,
            MountRequest::Access {
                caller: &caller,
                node: ROOT,
                mask: AccessMask::from_bits(AccessMask::WRITE).unwrap(),
            },
        ),
        VfsError::ReadOnly,
    );
    rig.time.samples([None]);
    assert_eq!(mount.check(HeldReply::Error), Err(VfsError::TimedOut));
    mount.settle(SettledReply::NotAccepted);
    assert!(!mount.end());
}

#[test]
fn unchecked_answer_records_nothing() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = entry(rig.lookup(&mut mount, b"small.txt", 21));
    mount.settle(ACCEPTED);
    assert!(mount.end());
    // The runner terminates on a report for an answer it never checked.
    assert_eq!(mount.arrive(RequestId(99)).unwrap_err(), VfsError::Stale);
    assert_eq!(node, NodeId(2));
}

#[test]
fn node_lifetimes() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let handle = rig.open_file(&mut mount, node);
    mount.forget(node, 1);
    let status = rig.file_status(4);
    let before = rig.calls().len();
    rig.queue(&[&status, &data_body(b"at", &status)]);
    let Reply::Data(bytes) = rig.read(&mut mount, &handle, node, 1, 2).outcome.unwrap() else {
        panic!("expected bytes through the forgotten node's handle");
    };
    assert_eq!(bytes.as_bytes(), b"at");
    assert_eq!(rig.data_requests(before), [(VOLUME, 1, 2)]);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    rig.queue(&[&status]);
    let env = rig.arrive(&mut mount);
    let Reply::Attributes(attrs) = mount
        .answer(
            &env,
            MountRequest::GetInformation {
                handle: &handle,
                node,
            },
        )
        .outcome
        .unwrap()
    else {
        panic!("expected attributes through the forgotten node's handle");
    };
    assert_eq!(attrs.node, node);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    let new_node = rig.add_file(&mut mount);
    assert_eq!((node, new_node), (NodeId(2), NodeId(3)));
    let (env, caller) = rig.caller(&mut mount);
    refused(
        mount.answer(
            &env,
            MountRequest::GetAttributes {
                caller: &caller,
                node,
            },
        ),
        VfsError::Stale,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
}

#[test]
fn handle_and_node_must_match() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let file = rig.open_file(&mut mount, node);
    let dir = rig.open_directory(&mut mount);
    let prior = rig.calls();
    refused(rig.read(&mut mount, &file, ROOT, 0, 1), VfsError::Stale);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    refused(
        rig.page(&mut mount, &dir, node, Cookie::START),
        VfsError::Stale,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    let env = rig.arrive(&mut mount);
    refused(
        mount.answer(&env, MountRequest::GetInformation { handle: &dir, node }),
        VfsError::Stale,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.calls(), prior);
    assert_eq!(
        mount.release(HandleKind::File, node, &dir),
        Err(VfsError::Stale)
    );
    assert_eq!(mount.release(HandleKind::Directory, ROOT, &dir), Ok(()));
}

#[test]
fn records_are_compared() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let (_env, old) = rig.caller(&mut mount);
    assert_eq!(mount.check(HeldReply::Error), Ok(()));
    assert!(!mount.end());
    let (mut env, fresh) = rig.caller(&mut mount);
    let mut extensions = Extensions::new();
    extensions.push(1, true, b"").unwrap();
    env.extensions = extensions;
    assert_eq!(env.binding, BINDING);
    assert_ne!(env.ingress.request, RequestId(0));
    refused(
        mount.answer(
            &env,
            MountRequest::GetAttributes {
                caller: &old,
                node: ROOT,
            },
        ),
        VfsError::Stale,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    let (mut env, fresh2) = rig.caller(&mut mount);
    env.binding = BindingId(99);
    refused(
        mount.answer(
            &env,
            MountRequest::GetAttributes {
                caller: &fresh2,
                node: ROOT,
            },
        ),
        VfsError::Stale,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_ne!(fresh.nonce(), fresh2.nonce());
    assert_eq!(rig.calls(), [527, 533, 132]);
    let dir = rig.open_directory(&mut mount);
    let mint = Mint::new();
    let bad_handle = mint.handle(BindingId(8), dir.handle(), dir.nonce());
    let before = rig.calls();
    refused(
        rig.page(&mut mount, &bad_handle, ROOT, Cookie::START),
        VfsError::Stale,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.calls(), before);
}

#[test]
fn one_caller_record() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    rig.queue(&[&rig.frames.replies[2]]);
    let fail = Draw::failing();
    let mut mount = rig.mount_with_draw(&mut owner, &fail).unwrap();
    for uid in [0, 1001, 1000] {
        let _env = rig.arrive(&mut mount);
        let error = if uid == 1000 {
            VfsError::Protocol
        } else {
            VfsError::Access
        };
        assert_eq!(
            mount.attest(Attestation::FuseUid { uid }).unwrap_err(),
            error
        );
        assert_eq!(mount.check(HeldReply::Error), Ok(()));
        assert!(!mount.end());
    }
    assert_eq!(rig.calls(), [527, 533, 132]);

    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let search: fn(&CallerCap) -> MountRequest<'_> = |caller| MountRequest::Access {
        caller,
        node: ROOT,
        mask: AccessMask::from_bits(AccessMask::EXECUTE).unwrap(),
    };
    for rights in [8, 0, 8] {
        let (env, caller) = rig.caller(&mut mount);
        let status = status_body(&rig.frames, 2, 2048, [rights, rights]);
        let before = rig.calls().len();
        rig.queue(&[&status]);
        let answer = mount.answer(&env, search(&caller));
        if rights == 8 {
            assert!(matches!(answer.outcome, Ok(Reply::Done)));
        } else {
            refused(answer, VfsError::Access);
        }
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(&rig.calls()[before..], &[527, 533, 132]);
        for uid in [0, 1001] {
            let _env = rig.arrive(&mut mount);
            assert_eq!(
                mount.attest(Attestation::FuseUid { uid }).unwrap_err(),
                VfsError::Access
            );
            finish(&mut mount, HeldReply::Error, SettledReply::NotAccepted);
        }
        let env = rig.arrive(&mut mount);
        refused(mount.answer(&env, search(&caller)), VfsError::Stale);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(&rig.calls()[before..], &[527, 533, 132]);
    }
}

#[test]
fn extensions_are_walked() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    for critical in [true, false] {
        let (mut env, caller) = rig.caller(&mut mount);
        env.extensions.push(98, false, b"abc").unwrap();
        if critical {
            env.extensions.push(99, true, b"").unwrap();
        } else {
            rig.queue(&[&rig.frames.replies[2]]);
        }
        let result = mount.answer(
            &env,
            MountRequest::GetAttributes {
                caller: &caller,
                node: ROOT,
            },
        );
        assert_eq!(result.ignored_extensions.tags(), &[98]);
        if critical {
            refused(result, VfsError::NotSupported);
            assert_eq!(rig.calls(), [527, 533, 132]);
        } else {
            let Reply::Attributes(attrs) = result.outcome.unwrap() else {
                panic!("expected attributes");
            };
            assert_eq!(
                (attrs.node, attrs.kind, attrs.size.bytes()),
                (ROOT, NodeKind::Directory, 2048)
            );
            assert_eq!(
                (attrs.owner, attrs.group),
                (Displayed::Unmapped, Displayed::Unmapped)
            );
            assert_eq!(
                (attrs.accessed, attrs.changed, attrs.created),
                (None, None, None)
            );
            assert_eq!(attrs.promise, Promise::none());
        }
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    let (mut env, caller) = rig.caller(&mut mount);
    env.extensions.push(5, false, b"").unwrap();
    let result = mount.answer(
        &env,
        MountRequest::GetAttributes {
            caller: &caller,
            node: NodeId(99),
        },
    );
    assert_eq!(result.ignored_extensions.tags(), &[5]);
    refused(result, VfsError::Stale);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);

    // A request through a handle has its extensions walked in the same way.
    let handle = rig.open_directory(&mut mount);
    for critical in [true, false] {
        let mut env = rig.arrive(&mut mount);
        env.extensions.push(98, critical, b"").unwrap();
        let before = rig.calls().len();
        if !critical {
            rig.queue(&[&rig.frames.replies[2]]);
        }
        let result = mount.answer(
            &env,
            MountRequest::GetInformation {
                handle: &handle,
                node: ROOT,
            },
        );
        if critical {
            refused(result, VfsError::NotSupported);
            assert_eq!(rig.calls().len(), before);
        } else {
            assert_eq!(result.ignored_extensions.tags(), &[98]);
            assert!(matches!(result.outcome, Ok(Reply::Attributes(_))));
        }
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
}

#[test]
fn full_tables() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let handles: Vec<_> = (0..1024).map(|_| rig.open_directory(&mut mount)).collect();
    let before = rig.calls();
    for sample in [None, Some(Duration::from_secs(20))] {
        let (env, caller) = rig.caller(&mut mount);
        refused(
            mount.answer(
                &env,
                MountRequest::OpenDirectory {
                    caller: &caller,
                    node: ROOT,
                },
            ),
            VfsError::Busy,
        );
        rig.time.samples([sample]);
        assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::TimedOut));
        mount.settle(SettledReply::NotAccepted);
        assert!(!mount.end());
    }
    assert_eq!(rig.calls(), before);
    assert_eq!(
        mount.release(HandleKind::Directory, ROOT, handles.last().unwrap()),
        Ok(())
    );
    let _reopened = rig.open_directory(&mut mount);
}

#[test]
fn failed_open_draw_does_not_reserve_a_handle() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let (status, _) = rig.directory(21);
    rig.queue(&[&status]);
    let (env, caller) = rig.caller(&mut mount);
    rig.cap_draw.set_failing(true);
    refused(
        mount.answer(
            &env,
            MountRequest::OpenDirectory {
                caller: &caller,
                node: ROOT,
            },
        ),
        VfsError::Protocol,
    );
    rig.script.read(suspect());
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    rig.cap_draw.set_failing(false);
    let handle = rig.open_directory(&mut mount);
    assert_eq!(handle.handle().0, 1);
}

#[test]
fn misordered_steps_discard_the_request() {
    for action in [
        "arrive", "attest", "answer", "check", "settle", "forget", "release", "end",
    ] {
        for checked in [false, true] {
            let rig = Rig::new();
            let mut owner = rig.owner();
            let mut mount = rig.mount(&mut owner);
            let dir = rig.open_directory(&mut mount);
            let reserved = entry(rig.lookup(&mut mount, b"small.txt", 21));
            if checked {
                assert_eq!(mount.check(HeldReply::Answer), Ok(()));
            }
            match action {
                "arrive" => assert_eq!(mount.arrive(RequestId(99)).unwrap_err(), VfsError::Busy),
                "attest" => assert_eq!(mount.attest(WHO).unwrap_err(), VfsError::Stale),
                "answer" => {
                    let bogus =
                        Mint::new().caller(BINDING, ContextId(6), CredentialGeneration(7), 0);
                    // The envelope is unusable once the previous answer occupies the slot.
                    let env = Envelope {
                        binding: BINDING,
                        ingress: Ingress {
                            request: RequestId(99),
                            arrival: rig.time.sample().unwrap(),
                            cancel: Arc::new(Flag::default()),
                        },
                        extensions: Extensions::new(),
                    };
                    refused(
                        mount.answer(
                            &env,
                            MountRequest::ReadLink {
                                caller: &bogus,
                                node: ROOT,
                            },
                        ),
                        VfsError::Stale,
                    );
                }
                "check" if checked => {
                    assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
                }
                "settle" if !checked => {
                    mount.settle(ACCEPTED);
                    assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::TimedOut));
                    assert!(mount.end());
                    continue;
                }
                "check" | "settle" => continue,
                "forget" => mount.forget(ROOT, 0),
                "release" => assert_eq!(
                    mount.release(HandleKind::File, ROOT, &dir),
                    Err(VfsError::Stale)
                ),
                "end" => assert!(!mount.end()),
                _ => panic!("unknown phase test case {action}"),
            }
            // Try an accepted settlement immediately. An earlier checked
            // reservation must be irrecoverable, even without another check.
            mount.settle(ACCEPTED);
            assert_eq!(
                mount.check(HeldReply::Answer),
                Err(VfsError::TimedOut),
                "{action} checked={checked}"
            );
            let (env, caller) = rig.caller(&mut mount);
            refused(
                mount.answer(
                    &env,
                    MountRequest::GetAttributes {
                        caller: &caller,
                        node: reserved,
                    },
                ),
                VfsError::Stale,
            );
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
        }
    }
}

#[test]
fn duplicate_attestation_leaves_no_caller_or_deadline() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let (env, caller) = rig.caller(&mut mount);
    assert_eq!(mount.attest(WHO).unwrap_err(), VfsError::Stale);
    refused(
        mount.answer(
            &env,
            MountRequest::GetAttributes {
                caller: &caller,
                node: ROOT,
            },
        ),
        VfsError::TimedOut,
    );
    assert_eq!(mount.check(HeldReply::Error), Err(VfsError::TimedOut));
    assert_eq!(rig.calls(), [527, 533, 132]);
    assert!(!mount.end());
}
