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
        let answer = mount.answer(
            &envelope,
            MountRequest::GetAttributes {
                caller: &caller,
                node: mount.root(),
            },
        );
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

    pub(crate) fn test_deadline(&self) -> Deadline {
        self.request.as_ref().unwrap().deadline.unwrap()
    }

    pub(crate) fn test_last_ids(&self) -> (u64, u64, u64) {
        self.tables.test_last_ids()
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
    use crate::{LocationEvidence, PublishError};
    use operations::ClaimAuthority;
    let fid = FileId {
        volume: VolumeId(4),
        vnode: Vnode(1),
        uniquifier: Uniquifier(1),
    };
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
        ClaimAuthority::Caller(current.clone(), Some((root, identity, HandleKind::File)))
            .check(&tables, false),
        Err(PublishError::Stale)
    );
    assert_eq!(
        ClaimAuthority::Caller(current, Some((root, identity, HandleKind::Directory)))
            .check(&tables, false),
        Ok(())
    );
    let location = LocationEvidence {
        read_write_id: Some(fid.volume),
        read_only_id: Some(VolumeId(8)),
        server: Some(ironafs_proto::ServerUuid([3; 16])),
    };
    let cap = tables
        .prepare_handle(&mint, root, HandleKind::Directory, location, 3)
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
    assert_eq!(
        ClaimAuthority::Handle(claim).check(&tables, false),
        Err(PublishError::Stale)
    );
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
    pub(crate) fn test_stop_holds(&mut self, owed: bool) {
        use crate::LocationEvidence;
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
        let location = LocationEvidence {
            read_write_id: Some(file.volume),
            read_only_id: Some(VolumeId(8)),
            server: Some(ironafs_proto::ServerUuid([3; 16])),
        };
        let cap = mount
            .tables
            .prepare_handle(&mount.mint, node, HandleKind::File, location, 1)
            .unwrap();
        mount.tables.settle(Some(0)).unwrap();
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
