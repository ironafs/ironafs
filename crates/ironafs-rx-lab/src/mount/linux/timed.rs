// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Linux process and descriptor supervision for the boot-time limit.

use std::{
    convert::Infallible,
    ffi::OsStr,
    fs::File,
    io::{self, Write as _},
    net::Ipv4Addr,
    os::{
        fd::AsFd as _,
        unix::{fs::FileTypeExt as _, process::ExitStatusExt as _},
    },
    path::Path,
    process::{Child, Stdio},
    thread,
    time::Duration,
};

use ironafs_budget::{Account, PROCESS_BYTES};
use ironafs_client::{Cutoff, SendLimit};
use ironafs_clock::{SystemClock, pause};
use ironafs_fuse::driver::Device;
use ironafs_time::{AwakeDeadline, BootDeadline, Clock};

use crate::mount::{
    HELPER_INTERVAL, LabMount, RunMode, RunTimes, RunVerdict, ServeError, WatchdogStorage, adapter,
    close_owner,
    limit::{
        self, ChildEnd, STEP, SampleFault, TimedDevice, clean_sample, detach_step, watch_mark,
        watch_parent, with_dumps_disabled,
    },
    serve_idle, stop,
};
use crate::{CALLBACK_PORT, Link, MountLink, SystemRandom, model::ModelLink};

use super::{
    ChildIds, Command, detach, detach_command, detach_with, open_fuse_blocking,
    open_fuse_nonblocking, run_models, run_mount, serving_device, user_command, with_mount,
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
pub fn serve_lab(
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
    if matches!(limit.mode, RunMode::Models) {
        return adapter::with_owner(link, lab.cell(), &limit.clock, &SystemRandom, |owner| {
            run_mount(
                TimedDevice { device, limit },
                owner.with_send_limit(send_limit),
                &account,
                config,
                lab.second_volume(),
                || limit.check(),
            )
        });
    }

    let watchdog = WatchdogStorage::new(&account).map_err(io::Error::other)?;
    // All stop-watch holders stay in the serving process until teardown.
    let _stop_charge = account
        .reserve(core::mem::size_of::<stop::StopWatch>())
        .map_err(io::Error::other)?;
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
                let served = adapter::start(&mut owner, config, lab.second_volume(), &SystemRandom)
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

/// Mounts, passes the absolute times and lifetime pipe, then supervises detach.
///
/// # Errors
///
/// Returns a failed clock sample, isolation, mount, launch, wait or detach error.
pub fn run_timed_parent(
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
        let status = child.and_then(|mut child| child.wait());
        drop(writer);
        let before_mark = clean_sample(&clock).is_ok_and(|now| !times.mark().has_passed(now.boot));
        let detached = timed_detach(target, mount_id, &clock, times.end(), mode.detach_wait());
        let status = status?;
        let child = if status.signal() == Some(SIGABRT) {
            ChildEnd::Aborted
        } else if status.success() {
            ChildEnd::Success
        } else {
            ChildEnd::Failure
        };
        let before_end = match detached {
            Ok(false) => {
                eprintln!("detach was not proved before the run end");
                false
            }
            Ok(true) => true,
            Err(error) if matches!(child, ChildEnd::Aborted) => {
                eprintln!("detach failed: {error}");
                false
            }
            Err(error) => return Err(error),
        };
        Ok(RunVerdict::from_observations(
            child,
            before_mark,
            before_end,
        ))
    };
    with_mount(target, outside, ids, open_device, notice, supervise)
}

/// After a late or doubtful observation, finish cleanup under ordinary bounds.
pub(in crate::mount) fn timed_detach(
    target: &Path,
    mount_id: u64,
    clock: &dyn Clock,
    end: BootDeadline,
    wait: Duration,
) -> io::Result<bool> {
    let timely = || clean_sample(clock).is_ok_and(|now| !end.has_passed(now.boot));
    if timely() {
        let result = detach_with(target, mount_id, |flags| {
            detach_attempt(
                clock,
                end,
                wait,
                &mut Command::new("/usr/bin/umount"),
                target,
                flags,
                pause,
            )
        });
        if timely() && !matches!(result, Ok(false)) {
            return result;
        }
    }
    detach(target, mount_id)?;
    Ok(false)
}

/// Runs one umount directly so that killing it leaves no wrapper or inner process.
fn detach_attempt(
    clock: &dyn Clock,
    end: BootDeadline,
    wait: Duration,
    command: &mut Command,
    target: &Path,
    flags: &[&str],
    sleep: impl FnMut(Duration),
) -> bool {
    let Ok(now) = clean_sample(clock) else {
        return false;
    };
    if end.has_passed(now.boot) {
        return false;
    }
    let Some(attempt) = AwakeDeadline::after(now.awake, wait) else {
        return false;
    };
    let Ok(mut child) = detach_command(command, target, flags).spawn() else {
        return true;
    };
    let within_end = poll_detach(clock, end, attempt, &mut child, sleep);
    // Reap a timed-out command before inspecting the mount or trying again.
    // A kernel that will not release a killed process can delay cleanup.
    if !within_end {
        let _ = child.kill();
        let _ = child.wait();
    }
    within_end
}

fn poll_detach(
    clock: &dyn Clock,
    end: BootDeadline,
    attempt: AwakeDeadline,
    child: &mut Child,
    mut sleep: impl FnMut(Duration),
) -> bool {
    let mut killed = false;
    while let Ok(now) = clean_sample(clock) {
        if end.has_passed(now.boot) {
            return false;
        }
        match child.try_wait() {
            Ok(Some(_)) => return true,
            Err(_) => return false,
            Ok(None) => {}
        }
        let step = if killed {
            STEP.min(end.remaining(now.boot))
        } else {
            detach_step(now, end, attempt)
        };
        if step.is_zero() {
            let _ = child.kill();
            killed = true;
        } else {
            sleep(step);
        }
    }
    false
}
