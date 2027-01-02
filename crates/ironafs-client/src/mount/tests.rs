// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The runner's submission and state transitions.

use std::sync::Arc;

use ironafs_proto::{FileId, Uniquifier, Vnode, VolumeId};
use ironafs_test_support::{Flag, SeededRng};
use ironafs_vfs::Extensions;

use crate::{Close, owner::Site};

use super::*;

#[test]
fn object_answers_without_checks_fail_closed() {
    use ironafs_vfs::Reply;
    use operations::AnswerCheck;

    let fid = FileId {
        volume: VolumeId(4),
        vnode: Vnode(1),
        uniquifier: Uniquifier(1),
    };
    let mut tables = MountTables::attach(
        BindingId(5),
        ContextId(6),
        CredentialGeneration(7),
        fid,
        1000,
    );
    for error in [
        VfsError::Access,
        VfsError::NotFound,
        VfsError::IsADirectory,
        VfsError::NotADirectory,
        VfsError::NotSupported,
    ] {
        tables.prepare_lookup(fid).unwrap();
        let (answer, check) = AnswerCheck::from_read().hold(Err(error), &mut tables);
        assert_eq!(answer.unwrap_err(), VfsError::Protocol, "{error:?}");
        assert!(check.is_none());
        tables.prepare_lookup(fid).unwrap();
        tables.settle(None).unwrap();
        let (answer, check) = AnswerCheck::default().hold(Err(error), &mut tables);
        assert_eq!(answer.unwrap_err(), error);
        assert!(check.is_none());
    }
    for source in [AnswerCheck::default(), AnswerCheck::from_read()] {
        let (answer, check) = source.hold(Ok(Reply::Done), &mut tables);
        assert_eq!(answer.unwrap_err(), VfsError::Protocol);
        assert!(check.is_none());
    }
}

const ROOT: FileId = FileId {
    volume: VolumeId(4),
    vnode: Vnode(1),
    uniquifier: Uniquifier(1),
};
const LOCATION: crate::LocationEvidence = crate::LocationEvidence {
    read_write_id: Some(ROOT.volume),
    read_only_id: Some(VolumeId(8)),
    server: Some(ironafs_proto::ServerUuid([3; 16])),
};

fn runner<'a, 'owner, D: Datagram>(
    owner: &'a mut Owner<'owner, D>,
    random: &'a SeededRng,
) -> MountRunner<'a, 'owner, D> {
    let config = MountConfig {
        volume: b"vol.test",
        location: Ipv4Addr::LOCALHOST,
        location_loopback_only: true,
        file_addresses: &[Ipv4Addr::LOCALHOST],
        binding: BindingId(5),
        context: ContextId(6),
        generation: CredentialGeneration(7),
        permitted_uid: 1000,
    };
    let tables = MountTables::attach(
        config.binding,
        config.context,
        config.generation,
        ROOT,
        1000,
    );
    MountRunner {
        owner,
        config,
        second_volume: None,
        mint: Mint::new(),
        random,
        cancel: Arc::new(Flag::default()),
        tables,
        request: None,
        stop: false,
        settlement_failed: false,
        stopped: None,
    }
}

#[test]
fn policy_or_veto_ends_mount() {
    for closing in [Close::Policy(None), Close::ServiceLost, Close::Shutdown] {
        let site = Site::new();
        let mut owner = site.owner();
        let random = SeededRng::new(48);
        let mut mount = runner(&mut owner, &random);
        let ingress = mount.arrive(RequestId(1)).unwrap();
        let caller = mount.attest(Attestation::FuseUid { uid: 1000 }).unwrap();
        mount.owner.close(closing);
        let envelope = Envelope {
            binding: BindingId(5),
            ingress,
            extensions: Extensions::new(),
        };
        let operation = if matches!(closing, Close::Shutdown) {
            MountRequest::Open {
                caller: &caller,
                open: crate::owner::prepared::fixture::crossing::regular_open(mount.root()),
            }
        } else {
            MountRequest::GetAttributes {
                caller: &caller,
                node: mount.root(),
            }
        };
        let answer = mount.answer(&envelope, operation);
        assert_eq!(answer.outcome.unwrap_err(), VfsError::Stale, "{closing:?}");
        assert!(mount.stop, "answer did not latch {closing:?}");
        assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
        mount.settle(SettledReply::NotAccepted);
        // Exercise end's check as if the refusal had first arrived at settlement.
        mount.stop = false;
        assert!(mount.end(), "{closing:?}");
        assert_eq!(mount.arrive(RequestId(2)).unwrap_err(), VfsError::Stale);
    }
}

impl<'owner, D: Datagram> MountRunner<'_, 'owner, D> {
    pub(crate) fn test_owner(&mut self) -> &mut Owner<'owner, D> {
        self.owner
    }

    pub(crate) fn test_finish_with_receipt(
        &mut self,
    ) -> (Option<ironafs_budget::Reservation<'owner>>, bool)
    where
        D: crate::Datagram,
    {
        self.clear_request();
        self.owner.test_finish_with_receipt()
    }

    pub(crate) fn test_replace_request_id(&mut self, id: ironafs_vfs::RequestId) {
        self.request.as_mut().unwrap().id = id;
    }

    pub(crate) fn test_replace_crossing_component(&mut self, name: &[u8]) {
        let Some(ReadFence::Crossing(_, decision, ..)) =
            self.request.as_mut().unwrap().check.as_mut()
        else {
            panic!("expected a crossing check");
        };
        decision.component = Some(ironafs_vfs::Name::new(name).unwrap());
    }

    pub(crate) fn test_crossing_tickets(&self) -> &[crate::Ticket] {
        self.test_crossing_check().kind_tickets()
    }

    pub(crate) fn test_crossing_check(&self) -> &crate::owner::CrossingCheck {
        self.test_crossing_check_option()
            .expect("expected crossing check")
    }

    pub(crate) fn test_crossing_check_option(&self) -> Option<&crate::owner::CrossingCheck> {
        match self.request.as_ref()?.check.as_ref()? {
            ReadFence::Crossing(check, ..) => Some(check),
            ReadFence::Legacy(_) => None,
        }
    }

    pub(crate) fn test_deadline(&self) -> Deadline {
        self.request.as_ref().unwrap().deadline.unwrap()
    }

    pub(crate) fn test_last_ids(&self) -> (u64, u64, u64) {
        self.tables.test_last_ids()
    }

    pub(crate) fn test_change_page_file(&mut self) -> bool {
        if let Some(ReadFence::Crossing(_, decision, ..)) = self
            .request
            .as_mut()
            .and_then(|active| active.check.as_mut())
        {
            decision.file.vnode.0 += 2;
            true
        } else {
            false
        }
    }

    pub(crate) fn test_exhaust_page_marks(&mut self) {
        self.tables.test_set_last_mark((1 << 47) - 1);
    }

    pub(crate) fn test_page_snapshots(&self) -> Vec<(ironafs_vfs::HandleId, u64, usize, bool)> {
        self.tables.test_page_snapshots()
    }

    pub(crate) fn test_page_effect(&self) -> (u64, bool) {
        (
            self.tables.test_last_mark(),
            self.tables.test_reservation().is_some(),
        )
    }
}

impl<'a, 'owner, D: Datagram> MountRunner<'a, 'owner, D> {
    pub(crate) fn test_held_read(
        owner: &'a mut Owner<'owner, D>,
        random: &'a SeededRng,
        deadline: Deadline,
        check: crate::owner::ReadCheck,
    ) -> Self {
        let mut mount = runner(owner, random);
        mount.arrive(RequestId(1)).unwrap();
        let active = mount.request.as_mut().unwrap();
        active.deadline = Some(deadline);
        active.stage = Stage::Answered {
            local_refusal: false,
        };
        active.check = Some(ReadFence::Legacy(check));
        mount
    }
}

#[test]
fn crossing_claim_rechecks_caller_live_open_reference_and_handle() {
    use crate::PublishError;
    use operations::ClaimAuthority;
    let fid = ROOT;
    let mint = Mint::new();
    let mut tables = MountTables::attach(
        BindingId(5),
        ContextId(6),
        CredentialGeneration(7),
        fid,
        1000,
    );
    let who = Attestation::FuseUid { uid: 1000 };
    let caller = tables.attest(&mint, who, || Ok(1)).unwrap();
    assert_eq!(
        ClaimAuthority::Caller(caller.clone(), None).check(&tables, false),
        Ok(())
    );
    tables.end_request();
    let current = tables.attest(&mint, who, || Ok(2)).unwrap();
    assert_eq!(
        ClaimAuthority::Caller(caller, None).check(&tables, false),
        Err(PublishError::Stale)
    );
    // The binding root remains present at zero references, but cannot admit a file open.
    let root = MountTables::root();
    let identity = tables.identity(root).unwrap();
    assert_eq!(
        ClaimAuthority::Lookup(current.clone(), root, identity).check(&tables, false),
        Ok(())
    );
    let another_parent = tables
        .prepare_lookup(FileId {
            vnode: Vnode(2),
            ..fid
        })
        .unwrap();
    tables.settle(Some(0)).unwrap();
    assert_eq!(
        ClaimAuthority::Lookup(current.clone(), another_parent, identity).check(&tables, false),
        Err(PublishError::Stale)
    );
    assert_eq!(
        ClaimAuthority::Caller(current.clone(), Some((root, identity, HandleKind::File)))
            .check(&tables, false),
        Err(PublishError::Stale)
    );
    assert_eq!(
        ClaimAuthority::Caller(current, Some((root, identity, HandleKind::Directory)))
            .check(&tables, false),
        Ok(())
    );
    let cap = tables
        .prepare_handle(&mint, root, HandleKind::Directory, LOCATION, 3)
        .unwrap();
    tables.settle(Some(0)).unwrap();
    let claim = tables
        .check_handle(&cap)
        .unwrap()
        .for_node(root)
        .unwrap()
        .claim();
    assert_eq!(ClaimAuthority::Handle(claim).check(&tables, false), Ok(()));
    let claim = tables
        .check_handle(&cap)
        .unwrap()
        .for_node(root)
        .unwrap()
        .claim();
    tables.release(HandleKind::Directory, root, &cap).unwrap();
    let authority = ClaimAuthority::Handle(claim);
    assert_eq!(authority.checked_page_right(&tables), Err(VfsError::Stale));
    assert_eq!(authority.check(&tables, false), Err(PublishError::Stale));
}

#[test]
fn the_reserved_reply_must_survive_claim_and_settlement() {
    use ironafs_vfs::Reply;

    for replace_after_claim in [false, true] {
        let site = Site::new();
        let mut owner = site.owner();
        let random = SeededRng::new(48);
        let mut mount = runner(&mut owner, &random);
        mount.arrive(RequestId(1)).unwrap();
        let root = mount.root();
        let actual = mount
            .tables
            .prepare_handle(&mount.mint, root, HandleKind::Directory, LOCATION, 10)
            .unwrap();
        let reply = Ok(Reply::DirectoryOpened(actual));
        let active = mount.request.as_mut().unwrap();
        active.reservation = mount.tables.reserve_reply(&reply).unwrap();
        active.stage = Stage::Answered {
            local_refusal: false,
        };
        if replace_after_claim {
            assert_eq!(mount.check(HeldReply::Answer), Ok(()));
        }
        mount.tables.settle(None).unwrap();
        let replacement = mount
            .tables
            .prepare_handle(&mount.mint, root, HandleKind::Directory, LOCATION, 11)
            .unwrap();
        if replace_after_claim {
            mount.settle(SettledReply::Accepted { entries: 0 });
            assert!(mount.settlement_failed());
        } else {
            assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
            mount.settle(SettledReply::NotAccepted);
            assert!(!mount.settlement_failed());
        }
        assert!(mount.tables.check_handle(&replacement).is_err());
        assert_eq!(mount.tables.test_holds(), (0, 0));
    }
}

#[test]
fn f85_kind_prefix_requires_one_valid_call_on_a_held_page() {
    use ironafs_time::Clock;
    let clock = ironafs_test_support::SeededClock::from_seed(48);
    let now = clock.sample().unwrap();
    let mut active = ActiveRequest {
        id: RequestId(5),
        deadline: Some(
            crate::time::deadline_after(&clock, ironafs_time::ClockKind::Boot, &now, REQUEST_TIME)
                .unwrap(),
        ),
        stage: Stage::Answered {
            local_refusal: false,
        },
        check: None,
        reservation: None,
        page: None,
        stop_deadline: None,
    };
    let file = |vnode, uniquifier| FileId {
        volume: VolumeId(8),
        vnode: Vnode(vnode),
        uniquifier: Uniquifier(uniquifier),
    };
    assert_eq!(active.take_kind_prefix(1), Err(VfsError::Protocol));
    active.page = Some(vec![file(4, 1), file(4, 1), file(4, 2), file(9, 3)]);
    assert_eq!(active.take_kind_prefix(0), Err(VfsError::Protocol));
    assert_eq!(active.take_kind_prefix(5), Err(VfsError::Protocol));
    assert_eq!(
        active.take_kind_prefix(3),
        Ok(vec![file(4, 1), file(4, 1), file(4, 2)])
    );
    assert_eq!(active.take_kind_prefix(1), Err(VfsError::Protocol));
}

#[test]
fn f97d_stop_after_passed_check_discards_the_reservation_without_end() {
    use crate::owner::StopOnRepeat;

    let site = Site::new();
    let watch = Arc::new(StopOnRepeat::default());
    let mut owner = site.owner().with_idle_service(watch.clone()).unwrap();
    let random = SeededRng::new(48);
    let mut mount = runner(&mut owner, &random);
    mount.arrive(RequestId(1)).unwrap();
    mount.request.as_mut().unwrap().stage = Stage::Answered {
        local_refusal: false,
    };
    mount.tables.prepare_lookup(ROOT).unwrap();
    mount.request.as_mut().unwrap().reservation = mount.tables.test_reservation();
    watch.arm();
    assert_eq!(mount.check_idle(HeldReply::Answer), Err(OwnerStop::Signal));
    assert_eq!(mount.request.as_ref().unwrap().stop_deadline, Some(Ok(())));
    mount.settle(SettledReply::NotAccepted);
    assert!(mount.tables.prepare_lookup(ROOT).is_ok());
}

#[test]
fn f97d_stop_keeps_holds_for_owed_release_or_runner_drop() {
    for owed in [true, false] {
        let site = Site::new();
        let mut owner = site
            .owner()
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        let random = SeededRng::new(48);
        let mut mount = runner(&mut owner, &random);
        mount.test_stop_holds(owed);
        let dropped = MountTables::observe_dropped_holds(|| drop(mount));
        assert_eq!(
            dropped,
            if owed { (0, 0) } else { (1, 1) },
            "runner drop must destroy every remaining node and handle hold"
        );
    }
}

impl<D: Datagram> MountRunner<'_, '_, D> {
    pub(crate) fn test_open_handle(
        &mut self,
        node: NodeId,
        kind: HandleKind,
        evidence: crate::LocationEvidence,
        nonce: u128,
    ) -> HandleCap {
        let cap = self
            .tables
            .prepare_handle(&self.mint, node, kind, evidence, nonce)
            .unwrap();
        self.tables.settle(Some(0)).unwrap();
        cap
    }

    pub(crate) fn test_binding_values(
        &self,
        node: NodeId,
    ) -> Vec<ironafs_cache::routes::RouteValues> {
        let file = self.tables.node(node).unwrap();
        self.tables.binding_values(file.volume).collect()
    }

    pub(crate) fn test_stop_holds(&mut self, owed: bool) {
        use crate::mount_tables::chains::{ChainId, Edge, VolumeSlot};
        let mount = self;
        let file = FileId {
            vnode: Vnode(2),
            ..ROOT
        };
        let edge = Edge::new(ROOT, b"point", file, VolumeSlot::Binding, ROOT).unwrap();
        let node = mount
            .tables
            .prepare_entry(ChainId::EMPTY, file, Some(&edge))
            .unwrap();
        mount.tables.settle(Some(0)).unwrap();
        let chain = mount.tables.identity(node).unwrap().chain;
        assert_eq!(mount.tables.replay(chain).unwrap(), [edge]);
        let cap = mount.test_open_handle(node, HandleKind::File, LOCATION, 1);
        assert_eq!(mount.test_binding_values(node).len(), 1);
        assert_eq!(mount.tables.test_holds(), (1, 1));

        let stopped = mount.stop(OwnerStop::Signal, |_| {});
        assert!(stopped.closing_clean, "{stopped:?}");
        assert_eq!(stopped.cause, Some(OwnerStop::Signal));
        assert_eq!(mount.tables.test_holds(), (1, 1));
        if owed {
            mount.release(HandleKind::File, node, &cap).unwrap();
            assert_eq!(
                mount.tables.test_holds(),
                (0, 1),
                "owed RELEASE drops the handle hold"
            );
            mount.forget(node, 1);
            assert_eq!(
                mount.tables.test_holds(),
                (0, 0),
                "owed FORGET drops the node hold"
            );
            assert_eq!(mount.tables.replay(chain), Err(VfsError::Stale));
        }
    }
}

#[test]
fn discarding_an_arrival_without_a_route_request_returns_no_receipt() {
    let site = Site::new();
    let mut owner = site.owner();
    let random = SeededRng::new(42);
    let mut mount = runner(&mut owner, &random);
    mount.arrive(RequestId(1)).unwrap();
    mount.test_owner().test_claim_open_right(None);
    assert!(!mount.test_change_page_file());
    assert!(!mount.test_owner().test_replace_start_serial(None));
    assert!(!mount.test_owner().test_replace_page_cookie(Cookie::START));
    assert_eq!(
        mount.test_owner().test_begin_start_error(|_, _| {}),
        Err(crate::ListingError::Publish(crate::PublishError::Stale))
    );
    assert_eq!(mount.test_page_effect(), (0, false));
    assert_eq!(mount.test_page_snapshots(), []);
    mount.test_replace_request_id(RequestId(2));
    assert_eq!(mount.request.as_ref().unwrap().id, RequestId(2));
    let (receipt, kept) = mount.test_finish_with_receipt();
    assert!(receipt.is_none());
    assert!(!kept);
    assert!(mount.request.is_none());
    mount.test_exhaust_page_marks();
}

thread_local! {
    static BEFORE_ROUTE_RECEIPT: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
}

pub(super) fn before_route_receipt() {
    if let Some(observe) = BEFORE_ROUTE_RECEIPT.take() {
        observe();
    }
}

#[test]
fn an_invalid_claim_drops_the_taken_proof_before_returning_room() {
    use crate::owner::prepared::{TrialFixture, fixture, queue_plain_location, queue_start};

    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let config = fixture::crossing::trial_config(fixture.frames.name, BindingId(5));
    queue_start(&fixture.io, &fixture.frames, 1, &fixture.frames.replies[2]);
    let mut mount = MountRunner::start_trial::<false>(
        &mut owner,
        config,
        &fixture::crossing::NAMES[..1],
        (17, 11),
        Mint::new(),
        &random,
        Arc::new(Flag::default()),
    )
    .unwrap();
    let resting = fixture.account.reserved();
    let ingress = mount.arrive(RequestId(1)).unwrap();
    let caller = mount.attest(Attestation::FuseUid { uid: 1000 }).unwrap();
    queue_plain_location(&fixture, 3);
    fixture.frames.queue(&fixture.io, 2, 2);
    mount
        .answer(
            &Envelope {
                binding: BindingId(5),
                ingress,
                extensions: Extensions::new(),
            },
            MountRequest::GetAttributes {
                caller: &caller,
                node: mount.root(),
            },
        )
        .outcome
        .unwrap();
    let funded = fixture.account.reserved();
    assert!(funded >= resting + fixture::crossing::FRESH);
    mount.test_replace_crossing_component(b"other");
    let disposed = mount.test_crossing_check().disposed.0.clone();
    BEFORE_ROUTE_RECEIPT.set(Some(Box::new(move || {
        assert!(
            disposed.load(std::sync::atomic::Ordering::Relaxed),
            "proof still held at receipt return"
        );
    })));
    mount.request.as_mut().unwrap().stage = Stage::CheckedReplacement;
    assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
    assert!(fixture.account.reserved() <= funded - fixture::crossing::FRESH);
    BEFORE_ROUTE_RECEIPT.with_borrow(|observe| assert!(observe.is_none()));
}
