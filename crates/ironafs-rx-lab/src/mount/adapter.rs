// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The direct driver boundary of the read-only mount.

use std::{io, net::Ipv4Addr, sync::Arc, time::Duration};

use ironafs_budget::Account;
use ironafs_client::{
    Context, Datagram, HandleKind as RunnerHandleKind, HeldReply, IdleStep, MountConfig,
    MountRequest, MountRunner, Owner, OwnerStop, Policy, SettledReply,
};
use ironafs_config::{CellName, Protocol};
#[cfg(any(target_os = "linux", test))]
use ironafs_fuse::driver::serve_direct_blocking_prepared;
use ironafs_fuse::driver::{
    Device, Direct, DirectCore, DirectEnded, DirectStorage, DriverError, Ended, HandleKind, Held,
    IdleProbe, LoopStep, Settled, StopCause, Stopped, serve_direct_prepared,
};
use ironafs_proto::fs::REPLY_MAX;
use ironafs_time::{Clock, Rng};
use ironafs_vfs::{
    Attestation, BindingId, CallerCap, Completion, ContextId, CredentialGeneration, Envelope,
    HandleCap, Ingress, Mint, NodeId, RequestId, VfsError,
};

use crate::{
    Identity, LINK_ENDPOINT,
    listing::Never,
    model::{ENDPOINTS, FILE, LOCATION, ModelLink, VOLUME},
};

use super::ServeError;

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::hold_idle_closing;
#[cfg(all(test, target_os = "linux", target_env = "gnu"))]
pub(super) use tests::serve_kernel_trial;

/// Builds an anonymous owner confined to the two in-process model endpoints.
pub(super) fn with_model_owner<T>(
    link: ModelLink,
    clock: &dyn Clock,
    random: &dyn Rng,
    run: impl FnOnce(Owner<'_, ModelLink>) -> io::Result<T>,
) -> io::Result<T> {
    let cell = CellName::new(b"model.invalid").map_err(io::Error::other)?;
    with_owner(link, &cell, clock, random, |owner| {
        run(owner.with_allowed_endpoints(&ENDPOINTS))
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
        configuration: 1_u128.to_be_bytes(),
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
        &procedures,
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

/// Prepares both owners against one account before starting the runner.
pub(super) fn prepare<'a, 'account, D: Datagram>(
    owner: Owner<'a, D>,
    account: &'account Account,
) -> Result<(Owner<'account, D>, DirectStorage<'account>), VfsError>
where
    'a: 'account,
{
    let storage = DirectStorage::new(account)?;
    Ok((owner.with_safety(account)?, storage))
}

/// Starts the runner before it can be exposed as a direct core.
pub(super) fn start<'a, 'owner, D: Datagram>(
    owner: &'a mut Owner<'owner, D>,
    config: MountConfig<'a>,
    second: Option<&'a [u8]>,
    random: &'a dyn Rng,
) -> Result<Runner<'a, 'owner, D>, VfsError> {
    start_with_cancel(
        owner,
        config,
        MountRoutes::Fresh(second),
        random,
        Arc::new(Never),
    )
}

#[derive(Clone, Copy)]
pub(super) enum MountRoutes<'a, 'owner> {
    Fresh(Option<&'a [u8]>),
    Kept(&'owner [&'owner str]),
}

pub(super) fn start_with_cancel<'a, 'owner, D: Datagram>(
    owner: &'a mut Owner<'owner, D>,
    config: MountConfig<'a>,
    routes: MountRoutes<'a, 'owner>,
    random: &'a dyn Rng,
    cancel: ironafs_time::WatchRef,
) -> Result<Runner<'a, 'owner, D>, VfsError> {
    let mint = Mint::new();
    match routes {
        MountRoutes::Fresh(Some(second)) => {
            MountRunner::start_two_volumes(owner, config, second, mint, random, cancel)
        }
        MountRoutes::Fresh(None) => MountRunner::start(owner, config, mint, random, cancel),
        // This process has one owner and one canonical configured cell.
        MountRoutes::Kept(names) => {
            MountRunner::start_routes(owner, config, names, (1, 1), mint, random, cancel)
        }
    }
    .map(|mount| Runner {
        mount,
        blocking: false,
        close_transport: None,
        stopped: None,
        #[cfg(test)]
        observe: SubmissionObserver::default(),
        #[cfg(test)]
        withdraw_policy: None,
    })
}

pub(super) const BINDING: BindingId = BindingId(1);

#[cfg(test)]
pub(super) fn run(
    device: &dyn Device,
    runner: &mut Runner<'_, '_, impl Datagram>,
) -> Result<Ended, DriverError> {
    ironafs_fuse::driver::serve_direct_blocking(device, runner, BINDING)
}

#[cfg(any(target_os = "linux", test))]
pub(super) fn blocking_run<'a, 'owner, D: Datagram>(
    config: MountConfig<'a>,
    second: Option<&'a [u8]>,
    random: &'a dyn Rng,
    storage: DirectStorage<'a>,
    check: impl Fn(),
    close_transport: fn(&mut D),
) -> impl FnOnce(&mut Owner<'owner, D>, &dyn Device) -> Result<Ended, ServeError> {
    move |owner, device| {
        check();
        let mut runner = start(owner, config, second, random).map_err(ServeError::Setup)?;
        runner.blocking = true;
        runner.close_transport = Some(close_transport);
        Ok(serve_direct_blocking_prepared(
            device,
            &mut runner,
            BINDING,
            storage,
        )?)
    }
}

#[cfg(test)]
pub(super) fn run_idle<D: Datagram>(
    device: &dyn Device,
    mut runner: Runner<'_, '_, D>,
    close_transport: fn(&mut D),
) -> Result<DirectEnded, DriverError> {
    runner.close_transport = Some(close_transport);
    ironafs_fuse::driver::serve_direct(device, &mut runner, BINDING)
}

pub(super) fn run_idle_prepared<D: Datagram>(
    device: &dyn Device,
    mut runner: Runner<'_, '_, D>,
    close_transport: fn(&mut D),
    storage: DirectStorage<'_>,
) -> Result<DirectEnded, DriverError> {
    runner.close_transport = Some(close_transport);
    serve_direct_prepared(device, &mut runner, BINDING, storage)
}

/// Exposes a successfully started runner as a direct core.
pub(super) struct Runner<'a, 'owner, D: Datagram> {
    mount: MountRunner<'a, 'owner, D>,
    blocking: bool,
    close_transport: Option<fn(&mut D)>,
    stopped: Option<Stopped>,
    #[cfg(test)]
    observe: SubmissionObserver<'a>,
    #[cfg(test)]
    withdraw_policy: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

#[cfg(test)]
#[derive(Clone, Copy)]
enum Submission {
    CoreEntered,
    Checking,
    Claim,
    ErrorClaim,
    TimeoutClaim,
    Settled(Settled),
    Stopped(StopCause),
    RunnerDropped,
    Forgot(NodeId, u64),
}

/// Its field follows the runner so the observation comes after table drop.
#[cfg(test)]
#[derive(Default)]
struct SubmissionObserver<'a>(Option<&'a dyn Fn(Submission)>);

#[cfg(test)]
impl Drop for SubmissionObserver<'_> {
    fn drop(&mut self) {
        if let Some(observe) = self.0 {
            observe(Submission::RunnerDropped);
        }
    }
}

fn stop_cause(cause: OwnerStop) -> StopCause {
    match cause {
        OwnerStop::ClockFailed => StopCause::ClockFailed,
        OwnerStop::CountExhausted => StopCause::CountExhausted,
        OwnerStop::PeriodExhausted => StopCause::PeriodExhausted,
        OwnerStop::NetworkExhausted => StopCause::NetworkExhausted,
        OwnerStop::Rebind => StopCause::Rebind,
        OwnerStop::Signal => StopCause::Signal,
        OwnerStop::WaitFailure => StopCause::WaitFailure,
        OwnerStop::OwnerRefusal | OwnerStop::Shutdown => StopCause::OwnerRefusal,
    }
}

fn owner_cause(cause: StopCause) -> OwnerStop {
    match cause {
        StopCause::ClockFailed => OwnerStop::ClockFailed,
        StopCause::CountExhausted => OwnerStop::CountExhausted,
        StopCause::PeriodExhausted => OwnerStop::PeriodExhausted,
        StopCause::NetworkExhausted => OwnerStop::NetworkExhausted,
        StopCause::Rebind => OwnerStop::Rebind,
        StopCause::Signal => OwnerStop::Signal,
        StopCause::WaitFailure => OwnerStop::WaitFailure,
        StopCause::OwnerRefusal => OwnerStop::OwnerRefusal,
        _ => OwnerStop::Shutdown,
    }
}

impl<D: Datagram> DirectCore for Runner<'_, '_, D> {
    fn root(&self) -> NodeId {
        self.mount.root()
    }

    fn arrive(&mut self, id: RequestId) -> Result<Ingress, VfsError> {
        let arrival = self.mount.arrive(id);
        #[cfg(test)]
        if arrival.is_ok()
            && let Some(observe) = self.observe.0
        {
            observe(Submission::CoreEntered);
        }
        arrival
    }

    fn attest(&mut self, who: Attestation) -> Result<CallerCap, VfsError> {
        self.mount.attest(who)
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
        let answer = self.mount.answer(&envelope, request);
        #[cfg(test)]
        if self.observe.0.is_some() {
            let _ = self.stopped();
        }
        answer
    }

    fn directory_kinds(
        &mut self,
        count: usize,
    ) -> Result<Vec<Option<ironafs_vfs::NodeKind>>, VfsError> {
        self.mount.directory_kinds(count)
    }

    fn check(&mut self, held: Held) -> Result<Option<VfsError>, StopCause> {
        #[cfg(test)]
        if let Some(observe) = self.observe.0 {
            observe(Submission::Checking);
        }
        #[cfg(test)]
        if self
            .withdraw_policy
            .as_ref()
            .is_some_and(|flag| flag.swap(false, std::sync::atomic::Ordering::Relaxed))
        {
            self.mount.withdraw_policy();
        }
        let held = match held {
            Held::Answer => HeldReply::Answer,
            Held::Error => HeldReply::Error,
        };
        let verdict = if self.close_transport.is_some() && !self.blocking {
            self.mount.check_idle(held)
        } else {
            let verdict = self.mount.check(held).err();
            if matches!(verdict, Some(VfsError::Stale | VfsError::TimedOut)) {
                self.mount.stopped().map_or(Ok(verdict), Err)
            } else {
                Ok(verdict)
            }
        }
        .map_err(|cause| {
            let cause = stop_cause(cause);
            #[cfg(test)]
            if let Some(observe) = self.observe.0 {
                observe(Submission::Stopped(cause));
            }
            cause
        })?;
        #[cfg(test)]
        if let Some(observe) = self.observe.0 {
            observe(match verdict {
                Some(VfsError::TimedOut) => Submission::TimeoutClaim,
                Some(_) => Submission::ErrorClaim,
                None if held == HeldReply::Error => Submission::ErrorClaim,
                None => Submission::Claim,
            });
        }
        Ok(verdict)
    }

    fn settle(&mut self, reply: Settled) {
        self.mount.settle(match reply {
            Settled::Accepted { entries } => SettledReply::Accepted { entries },
            Settled::NotAccepted => SettledReply::NotAccepted,
        });
        #[cfg(test)]
        if let Some(observe) = self.observe.0 {
            observe(Submission::Settled(reply));
        }
    }

    fn forget(&mut self, node: NodeId, count: u64) {
        self.mount.forget(node, count);
        #[cfg(test)]
        if let Some(observe) = self.observe.0 {
            observe(Submission::Forgot(node, count));
        }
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
        self.mount.release(kind, node, handle)
    }

    fn end(&mut self) -> LoopStep {
        let stopped = self.mount.end();
        if let Some(cause) = self.stopped() {
            LoopStep::Stop(cause)
        } else if self.mount.settlement_failed() {
            LoopStep::Stop(StopCause::DriverFailure)
        } else if stopped {
            LoopStep::Stop(StopCause::OwnerRefusal)
        } else {
            LoopStep::Continue
        }
    }

    fn idle(&mut self, probe: IdleProbe) -> LoopStep {
        let mut no_progress = matches!(probe, IdleProbe::Empty | IdleProbe::Interrupted);
        loop {
            match self.mount.idle_step(core::mem::take(&mut no_progress)) {
                IdleStep::ReadDevice => return LoopStep::Continue,
                IdleStep::TurnAgain => (),
                IdleStep::Stopped(cause) => {
                    let cause = stop_cause(cause);
                    #[cfg(test)]
                    if let Some(observe) = self.observe.0 {
                        observe(Submission::Stopped(cause));
                    }
                    return LoopStep::Stop(cause);
                }
                IdleStep::Failed(_) => {
                    return LoopStep::Stop(self.stopped().unwrap_or(StopCause::WaitFailure));
                }
                IdleStep::WrongState => return LoopStep::Stop(StopCause::DriverFailure),
            }
        }
    }

    fn turn(&mut self) -> LoopStep {
        self.mount.turn();
        self.stopped().map_or(LoopStep::Continue, LoopStep::Stop)
    }

    fn stopped(&self) -> Option<StopCause> {
        if let Some(stopped) = self.stopped {
            return Some(stopped.cause);
        }
        self.close_transport?;
        let cause = self.mount.stopped().map(stop_cause);
        #[cfg(test)]
        if let (Some(observe), Some(cause)) = (self.observe.0, cause) {
            observe(Submission::Stopped(cause));
        }
        cause
    }

    fn stop(&mut self, cause: StopCause) -> Stopped {
        if let Some(stopped) = self.stopped {
            return stopped;
        }
        #[cfg(test)]
        if let Some(observe) = self.observe.0 {
            observe(Submission::Stopped(cause));
        }
        let transport = self.close_transport.take();
        let result = self.mount.stop(owner_cause(cause), |link| {
            if let Some(close) = transport {
                close(link);
            }
        });
        let stopped = Stopped {
            cause: cause.prefer(result.cause.map(stop_cause)),
            closing_clean: result.closing_clean,
            error: result.error,
        };
        #[cfg(test)]
        if let Some(observe) = self.observe.0 {
            observe(Submission::Stopped(stopped.cause));
        }
        self.stopped = Some(stopped);
        stopped
    }
}
