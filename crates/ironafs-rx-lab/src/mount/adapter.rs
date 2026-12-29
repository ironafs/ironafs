// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The direct driver boundary of the read-only mount.

use std::{io, net::Ipv4Addr, sync::Arc, time::Duration};

use ironafs_client::{
    Context, Datagram, HandleKind as RunnerHandleKind, HeldReply, MountConfig, MountRequest,
    MountRunner, Owner, Policy, SettledReply,
};
use ironafs_config::{CellName, Protocol};
use ironafs_fuse::driver::{
    Device, Direct, DirectCore, DriverError, Ended, HandleKind, Held, Settled, serve_direct,
};
use ironafs_proto::fs::REPLY_MAX;
use ironafs_time::{Clock, Rng};
use ironafs_vfs::{
    Attestation, BindingId, CallerCap, Completion, ContextId, CredentialGeneration, Envelope,
    HandleCap, Ingress, Mint, NodeId, RequestId, VfsError,
};

use crate::{
    IDENTITY_QUESTION, Identity, LINK_ENDPOINT,
    listing::Never,
    model::{ENDPOINTS, FILE, LOCATION, ModelLink, VOLUME},
};

#[cfg(test)]
mod tests;

/// Builds an anonymous owner confined to the two in-process model endpoints.
pub(super) fn with_model_owner<T>(
    link: ModelLink,
    clock: &dyn Clock,
    random: &dyn Rng,
    run: impl FnOnce(&mut Owner<'_, ModelLink>) -> io::Result<T>,
) -> io::Result<T> {
    let cell = CellName::new(b"model.invalid").map_err(io::Error::other)?;
    with_owner(link, &cell, clock, random, |owner| {
        run(&mut owner.with_allowed_endpoints(&ENDPOINTS))
    })
}

/// Builds an owner for a single anonymous context and one run-specific identity.
pub(super) fn with_owner<D: Datagram, T>(
    link: D,
    cell: &CellName,
    clock: &dyn Clock,
    random: &dyn Rng,
    run: impl FnOnce(Owner<'_, D>) -> io::Result<T>,
) -> io::Result<T> {
    let identity = Identity::draw(random).map_err(io::Error::other)?;
    let procedures = identity.procedures();
    let context = Context {
        cell,
        protocol: Protocol::Afs3,
        configuration: 1,
        credential: (1, 1),
    };
    let policy = Policy::new(context, None, None, false, false);
    let budget = usize::try_from(REPLY_MAX + 64).map_err(io::Error::other)?;
    let owner = Owner::new(
        link,
        clock,
        random,
        LINK_ENDPOINT,
        Some(policy),
        (&procedures, &IDENTITY_QUESTION),
        (Duration::from_millis(50), budget),
    )
    .map_err(io::Error::other)?;
    run(owner)
}

pub(super) fn model_config(uid: u32) -> MountConfig<'static> {
    config(uid, VOLUME.as_bytes(), LOCATION, &[FILE], false)
}

pub(super) fn config<'a>(
    uid: u32,
    volume: &'a [u8],
    location: Ipv4Addr,
    file_addresses: &'a [Ipv4Addr],
    location_loopback_only: bool,
) -> MountConfig<'a> {
    MountConfig {
        volume,
        location,
        location_loopback_only,
        file_addresses,
        binding: BINDING,
        context: ContextId(1),
        generation: CredentialGeneration(1),
        permitted_uid: uid,
    }
}

/// Starts the runner before it can be exposed as a direct core.
pub(super) fn start<'a, 'owner, D: Datagram>(
    owner: &'a mut Owner<'owner, D>,
    config: MountConfig<'a>,
    second: Option<&'a [u8]>,
    random: &'a dyn Rng,
) -> Result<Runner<'a, 'owner, D>, VfsError> {
    let mint = Mint::new();
    let cancel = Arc::new(Never);
    match second {
        Some(second) => MountRunner::start_two_volumes(owner, config, second, mint, random, cancel),
        None => MountRunner::start(owner, config, mint, random, cancel),
    }
    .map(Runner)
}

pub(super) const BINDING: BindingId = BindingId(1);

pub(super) fn run(
    device: &dyn Device,
    runner: &mut Runner<'_, '_, impl Datagram>,
) -> Result<Ended, DriverError> {
    serve_direct(device, runner, BINDING)
}

/// Exposes a successfully started runner as a direct core.
pub(super) struct Runner<'a, 'owner, D>(MountRunner<'a, 'owner, D>);

impl<D: Datagram> DirectCore for Runner<'_, '_, D> {
    fn root(&self) -> NodeId {
        self.0.root()
    }

    fn arrive(&mut self, id: RequestId) -> Result<Ingress, VfsError> {
        self.0.arrive(id)
    }

    fn attest(&mut self, who: Attestation) -> Result<CallerCap, VfsError> {
        self.0.attest(who)
    }

    fn answer(&mut self, envelope: Envelope, request: Direct<'_>) -> Completion {
        let request = match request {
            Direct::Lookup {
                caller,
                parent,
                name,
            } => MountRequest::Lookup {
                caller,
                parent,
                name,
            },
            Direct::GetAttributes { caller, node } => MountRequest::GetAttributes { caller, node },
            Direct::Access { caller, node, mask } => MountRequest::Access { caller, node, mask },
            Direct::Open { caller, open } => MountRequest::Open { caller, open },
            Direct::OpenDirectory { caller, node } => MountRequest::OpenDirectory { caller, node },
            Direct::ReadLink { caller, node } => MountRequest::ReadLink { caller, node },
            Direct::GetInformation { handle, node } => {
                MountRequest::GetInformation { handle, node }
            }
            Direct::Read {
                handle,
                node,
                range,
            } => MountRequest::Read {
                handle,
                node,
                range,
            },
            Direct::ReadDirectory {
                handle,
                node,
                cookie,
                budget,
            } => MountRequest::ReadDirectory {
                handle,
                node,
                cookie,
                budget,
            },
        };
        self.0.answer(&envelope, request)
    }

    fn directory_kinds(
        &mut self,
        count: usize,
    ) -> Result<Vec<Option<ironafs_vfs::NodeKind>>, VfsError> {
        self.0.directory_kinds(count)
    }

    fn check(&mut self, held: Held) -> Result<(), VfsError> {
        self.0.check(match held {
            Held::Answer => HeldReply::Answer,
            Held::Error => HeldReply::Error,
        })
    }

    fn settle(&mut self, reply: Settled) {
        self.0.settle(match reply {
            Settled::Accepted { entries } => SettledReply::Accepted { entries },
            Settled::NotAccepted => SettledReply::NotAccepted,
        });
    }

    fn forget(&mut self, node: NodeId, count: u64) {
        self.0.forget(node, count);
    }

    fn release(
        &mut self,
        kind: HandleKind,
        node: NodeId,
        handle: &HandleCap,
    ) -> Result<(), VfsError> {
        let kind = match kind {
            HandleKind::File => RunnerHandleKind::File,
            HandleKind::Directory => RunnerHandleKind::Directory,
        };
        self.0.release(kind, node, handle)
    }

    fn end(&mut self) -> bool {
        self.0.end()
    }
}
