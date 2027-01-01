// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Linux process and descriptor supervision for the boot-time limit.

use std::{
    convert::Infallible,
    ffi::OsStr,
    fs::{self, File},
    io::{self, Write as _},
    net::Ipv4Addr,
    os::{
        fd::AsFd as _,
        unix::{fs::FileTypeExt as _, process::ExitStatusExt as _},
    },
    path::Path,
    process::{Child, Stdio},
    sync::Arc,
    thread,
    time::Duration,
};

use ironafs_budget::{Account, PROCESS_BYTES};
use ironafs_client::{Cutoff, SendLimit};
use ironafs_clock::{SystemClock, pause};
use ironafs_fuse::driver::Device;
#[cfg(all(test, target_env = "gnu"))]
use ironafs_time::{BootDeadline, Clock};

use crate::mount::{
    HELPER_INTERVAL, LabMount, RunMode, RunTimes, RunVerdict, ServeError, WatchdogStorage, adapter,
    close_owner,
    limit::{
        self, ChildEnd, SampleFault, TimedDevice, watch_mark, watch_parent, with_dumps_disabled,
    },
    parent::{
        DetachKind, ParentOps, SupervisedProcess, run_ordinary_detach, supervise_timed_parent,
    },
    serve_idle, stop,
};
use crate::{CALLBACK_PORT, Link, MountLink, SystemRandom, listing::Never, model::ModelLink};

use super::{
    ChildIds, Command, detach_command, open_fuse_blocking, open_fuse_nonblocking, run_models,
    run_mount, serving_device, user_command, with_mount,
};

/// SIGABRT is the Linux signal raised by the process cutoff.
const SIGABRT: i32 = 6;

#[cfg(test)]
mod tests;

/// Starts the timed child with the privilege checks and both watchers in force.
///
/// # Errors
///
/// Refuses dump suppression, privilege, clock, handoff, descriptor or thread
/// creation failures before the caller can serve.
pub fn start_timed_child(
    ids: ChildIds,
    mode: RunMode,
    times: RunTimes,
) -> io::Result<(File, ProcessLimit)> {
    with_dumps_disabled(
        || ironafs_os::disable_dumps().map_err(io::Error::other),
        || start_watchers(ids, mode, times),
    )
}

fn start_watchers(
    ids: ChildIds,
    mode: RunMode,
    times: RunTimes,
) -> io::Result<(File, ProcessLimit)> {
    let device = serving_device(ids)?;
    let watcher_clock = SystemClock::polling();
    times
        .validate(&watcher_clock, mode)
        .map_err(SampleFault::into_io)?;
    let serve_clock = SystemClock::polling();
    let handoff = times
        .validate(&serve_clock, mode)
        .map_err(SampleFault::into_io)?;
    let mut parent_pipe = File::from(io::stdout().as_fd().try_clone_to_owned()?);
    if !parent_pipe.metadata()?.file_type().is_fifo() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "missing parent pipe",
        ));
    }
    thread::Builder::new()
        .name("mount-parent".into())
        .spawn(move || {
            watch_parent(&mut parent_pipe);
            ProcessLimit::cutoff();
        })?;
    thread::Builder::new()
        .name("mount-mark".into())
        .spawn(move || {
            watch_mark(&watcher_clock, times.mark(), pause);
            ProcessLimit::cutoff();
        })?;
    let limit = ProcessLimit {
        times,
        clock: serve_clock,
        handoff,
        mode,
        cutoff: ProcessLimit::cutoff,
    };
    limit.check();
    Ok((device, limit))
}

/// The serving thread's process limit with its own system clock history.
pub type ProcessLimit = limit::ProcessLimit<SystemClock>;

impl ProcessLimit {
    /// Ends all serving threads and closes all process descriptors.
    pub fn cutoff() -> ! {
        std::process::abort()
    }
}

/// Serves a validated lab mount through one IPv4 socket under the process limit.
///
/// # Errors
///
/// Returns a bind or owner construction error before serving.
///
/// ```compile_fail,E0107
/// use ironafs_rx_lab::mount::linux::serve_lab;
/// let _ = serve_lab::<true>;
/// ```
pub fn serve_lab(
    device: File,
    ids: ChildIds,
    lab: &LabMount<'_>,
    limit: &ProcessLimit,
) -> io::Result<Infallible> {
    serve_lab_mode::<false>(device, ids, lab, limit)
}

pub(super) fn serve_lab_mode<const KEEP_ROUTES: bool>(
    device: File,
    ids: ChildIds,
    lab: &LabMount<'_>,
    limit: &ProcessLimit,
) -> io::Result<Infallible> {
    limit.check();
    let [location, file] = lab.endpoints();
    let loopback = location.ip().is_loopback() && file.ip().is_loopback();
    let local = if loopback {
        Ipv4Addr::LOCALHOST
    } else {
        Ipv4Addr::UNSPECIFIED
    };
    let link = Link::bind(local, CALLBACK_PORT).map_err(io::Error::other)?;
    let send_limit = match SendLimit::new(
        location,
        file,
        limit.mark().instant(),
        limit.end().instant(),
        limit.handoff,
        limit,
    ) {
        Ok(send_limit) => send_limit,
        Err(reason) => limit.stop(reason),
    };
    let files = [*file.ip()];
    let config = adapter::config(
        ids.uid,
        lab.volume(),
        *location.ip(),
        &files,
        location.ip().is_loopback(),
    );
    let account = Account::new(PROCESS_BYTES);
    if !KEEP_ROUTES && matches!(limit.mode, RunMode::Models) {
        return adapter::with_owner(link, lab.cell(), &limit.clock, &SystemRandom, |owner| {
            run_mount(
                TimedDevice { device, limit },
                owner.with_send_limit(send_limit),
                &account,
                config,
                lab.second_volume(),
                || limit.check(),
                Link::close,
            )
        });
    }

    let mut names = [""; 2];
    let routes = if KEEP_ROUTES {
        let name = |bytes| std::str::from_utf8(bytes).map_err(io::Error::other);
        names[0] = name(lab.volume())?;
        if let Some(second) = lab.second_volume() {
            names[1] = name(second)?;
            adapter::MountRoutes::Kept(&names)
        } else {
            adapter::MountRoutes::Kept(&names[..1])
        }
    } else {
        adapter::MountRoutes::Fresh(lab.second_volume())
    };
    let watchdog = WatchdogStorage::new(&account).map_err(io::Error::other)?;
    // All stop-watch holders stay in the serving process until teardown.
    let _stop_charge = stop::reserve_watch(&account).map_err(io::Error::other)?;
    let account = &account;
    let poll_device = device.try_clone()?;
    let (reader, writer) = stop::channel()?;
    let guarded = TimedDevice { device, limit };
    serve_idle(guarded, HELPER_INTERVAL, &watchdog, move |device| {
        // Keep the wake writer alive through Closing. Only the owner receives
        // the watch used by the serving loop.
        let _writer = writer;
        let link = MountLink::new(link, poll_device.as_fd(), &reader)?;
        adapter::with_owner(link, lab.cell(), &limit.clock, &SystemRandom, |owner| {
            Ok((|| {
                let owner = owner
                    .with_send_limit(send_limit)
                    .with_idle_service(reader.watch())
                    .map_err(ServeError::IdleSetup)?;
                let (mut owner, storage) =
                    adapter::prepare(owner, account).map_err(ServeError::Setup)?;
                let served = adapter::start_with_cancel(
                    &mut owner,
                    config,
                    routes,
                    &SystemRandom,
                    Arc::new(Never),
                )
                .map(|runner| {
                    adapter::run_idle_prepared(device, runner, MountLink::close, storage)
                });
                let result = match served {
                    Ok(ended) => ended.map_err(ServeError::from),
                    Err(error) => {
                        device.stopping();
                        close_owner(&mut owner);
                        Err(ServeError::Setup(error))
                    }
                };
                limit.check();
                result
            })())
        })?
    })
}

/// Runs the models with the process cutoff at the device and owner boundaries.
///
/// # Errors
///
/// Returns a model owner construction error before serving.
pub fn serve_timed_models(
    device: impl Device,
    ids: ChildIds,
    link: ModelLink,
    limit: &ProcessLimit,
) -> io::Result<Infallible> {
    limit.check();
    run_models(
        TimedDevice { device, limit },
        ids,
        link,
        &limit.clock,
        || limit.check(),
    )
}

/// Mounts, passes the absolute times and lifetime pipe, then supervises child
/// exit and bounded detach.
///
/// # Errors
///
/// Returns a failed clock sample, isolation, mount or child launch error.
///
/// ```compile_fail,E0107
/// use ironafs_rx_lab::mount::linux::run_timed_parent;
/// let _ = run_timed_parent::<true>;
/// ```
pub fn run_timed_parent(
    target: &Path,
    outside: &OsStr,
    ids: ChildIds,
    executable: &Path,
    arguments: &[&OsStr],
    mode: RunMode,
    lab: Option<&LabMount<'_>>,
) -> io::Result<RunVerdict> {
    run_timed_parent_mode::<false>(target, outside, ids, executable, arguments, mode, lab)
}

pub(super) fn run_timed_parent_mode<const KEEP_ROUTES: bool>(
    target: &Path,
    outside: &OsStr,
    ids: ChildIds,
    executable: &Path,
    arguments: &[&OsStr],
    mode: RunMode,
    lab: Option<&LabMount<'_>>,
) -> io::Result<RunVerdict> {
    let clock = SystemClock::polling();
    let times = RunTimes::new(&clock, mode)?;
    let (reader, writer) = io::pipe()?;
    let mut command = user_command(ids.uid, ids.gid);
    command
        .arg(executable)
        .args(arguments)
        .args(times.arguments())
        .stdout(Stdio::from(reader));
    let notice = || {
        if KEEP_ROUTES {
            writeln!(io::stderr().lock(), "mount mode: kept volume routes")?;
        }
        if let Some(lab) = lab {
            let [location, file] = lab.endpoints();
            writeln!(
                io::stderr().lock(),
                "using real servers: location {location}, file {file}",
            )?;
        }
        Ok(())
    };
    let open_device = match mode {
        RunMode::Lab => open_fuse_nonblocking,
        RunMode::Models => open_fuse_blocking,
    };
    let supervise = |target: &Path, mount_id, device| {
        command.stdin(Stdio::from(device));
        let child = command.spawn();
        drop(command);
        let mut ops = OsParentOps;
        match child {
            Ok(child) => {
                let mut child = OsProcess {
                    label: "serving child",
                    child,
                };
                let report = supervise_timed_parent(
                    target,
                    mount_id,
                    times,
                    mode.detach_wait(),
                    &clock,
                    &mut child,
                    &mut ops,
                );
                drop(writer);
                report
                    .detach
                    .write_diagnostics(target, &mut io::stderr().lock());
                Ok(report.verdict)
            }
            Err(error) => {
                drop(writer);
                let detach = run_ordinary_detach(
                    target,
                    mount_id,
                    times.end(),
                    mode.detach_wait(),
                    &clock,
                    &mut ops,
                );
                detach.write_diagnostics(target, &mut io::stderr().lock());
                Err(error)
            }
        }
    };
    with_mount(target, outside, ids, open_device, notice, supervise)
}

/// Runs ordinary bounded detach for the kernel cutoff tests.
#[cfg(all(test, target_env = "gnu"))]
pub(in crate::mount) fn timed_detach(
    target: &Path,
    mount_id: u64,
    clock: &dyn Clock,
    end: BootDeadline,
    wait: Duration,
) -> io::Result<bool> {
    use crate::mount::parent::DetachStatus;
    let mut ops = OsParentOps;
    let detach = run_ordinary_detach(target, mount_id, end, wait, clock, &mut ops);
    match detach.status {
        DetachStatus::Confirmed => Ok(detach.timely && !detach.timed_out),
        DetachStatus::Refused => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "mountpoint is occupied by another mount",
        )),
        DetachStatus::Unconfirmed => Err(io::Error::other(
            detach
                .notes
                .into_iter()
                .next()
                .unwrap_or_else(|| "mount remains after detach".into()),
        )),
    }
}

pub(super) struct OsProcess {
    label: &'static str,
    child: Child,
}

impl SupervisedProcess for OsProcess {
    fn name(&self) -> String {
        format!("{} (pid {})", self.label, self.child.id())
    }

    fn try_wait(&mut self) -> io::Result<Option<ChildEnd>> {
        self.child.try_wait().map(|status| {
            status.map(|status| {
                if status.signal() == Some(SIGABRT) {
                    ChildEnd::Aborted
                } else if status.success() {
                    ChildEnd::Success
                } else {
                    ChildEnd::Failure
                }
            })
        })
    }

    fn kill(&mut self) -> io::Result<()> {
        self.child.kill()
    }
}

pub(super) struct OsParentOps;

impl ParentOps for OsParentOps {
    type Command = OsProcess;

    fn mount_table(&mut self) -> io::Result<Vec<u8>> {
        fs::read("/proc/self/mountinfo")
    }

    fn spawn_detach(&mut self, kind: DetachKind, target: &Path) -> io::Result<Self::Command> {
        let mut command = Command::new("/usr/bin/umount");
        let child = detach_command(&mut command, target, kind.flags()).spawn()?;
        Ok(OsProcess {
            label: kind.label(),
            child,
        })
    }

    fn sleep(&mut self, duration: Duration) {
        pause(duration);
    }
}
