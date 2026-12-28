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
}
