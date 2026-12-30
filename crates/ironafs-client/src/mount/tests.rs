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

#[test]
fn policy_or_veto_ends_mount() {
    for closing in [Close::Policy(None), Close::ServiceLost, Close::Shutdown] {
        let site = Site::new();
        let mut owner = site.owner();
        let random = SeededRng::new(48);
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
        let root = FileId {
            volume: VolumeId(4),
            vnode: Vnode(1),
            uniquifier: Uniquifier(1),
        };
        let tables = MountTables::attach(
            config.binding,
            config.context,
            config.generation,
            root,
            1000,
        );
        let mut mount = MountRunner {
            owner: &mut owner,
            config,
            second_volume: None,
            mint: Mint::new(),
            random: &random,
            cancel: Arc::new(Flag::default()),
            tables,
            request: None,
            stop: false,
            settlement_failed: false,
            stopped: None,
        };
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
        assert_eq!(mount.check(HeldReply::Answer), Ok(()));
        mount.settle(SettledReply::Accepted { entries: 0 });
        // Exercise end's check as if the refusal had first arrived at settlement.
        mount.stop = false;
        assert!(mount.end(), "{closing:?}");
        assert_eq!(mount.arrive(RequestId(2)).unwrap_err(), VfsError::Stale);
    }
}

impl<'owner, D> MountRunner<'_, 'owner, D> {
    pub(crate) fn test_owner(&mut self) -> &mut Owner<'owner, D> {
        self.owner
    }

    pub(crate) fn test_last_ids(&self) -> (u64, u64, u64) {
        self.tables.test_last_ids()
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
        deadline: crate::time::deadline_after(
            &clock,
            ironafs_time::ClockKind::Boot,
            &now,
            REQUEST_TIME,
        )
        .unwrap(),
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
    let fid = FileId {
        volume: VolumeId(4),
        vnode: Vnode(1),
        uniquifier: Uniquifier(1),
    };
    let mut mount = MountRunner {
        owner: &mut owner,
        config,
        second_volume: None,
        mint: Mint::new(),
        random: &random,
        cancel: Arc::new(Flag::default()),
        tables: MountTables::attach(
            BindingId(5),
            ContextId(6),
            CredentialGeneration(7),
            fid,
            1000,
        ),
        request: None,
        stop: false,
        settlement_failed: false,
        stopped: None,
    };
    mount.arrive(RequestId(1)).unwrap();
    mount.request.as_mut().unwrap().stage = Stage::Answered {
        local_refusal: false,
    };
    mount.tables.prepare_lookup(fid).unwrap();
    watch.arm();
    assert_eq!(mount.check_idle(HeldReply::Answer), Err(OwnerStop::Signal));
    assert_eq!(mount.request.as_ref().unwrap().stop_deadline, Some(Ok(())));
    mount.settle(SettledReply::NotAccepted);
    assert!(mount.tables.prepare_lookup(fid).is_ok());
}
