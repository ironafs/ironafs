// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Linux process and descriptor supervision for the boot-time limit.

use std::{
    convert::Infallible,
    ffi::OsStr,
    fs::File,
    io,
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

use ironafs_client::{Cutoff, SendCutoff, SendLimit};
use ironafs_fuse::{driver::Device, init::Negotiated};
use ironafs_time::{AwakeDeadline, BootDeadline, Stamp};

use crate::mount::{
    LabMount, RunMode, RunTimes, RunVerdict, adapter,
    limit::{ChildEnd, STEP, clean_sample, detach_step, watch_mark, watch_parent},
};
use crate::{
    CALLBACK_PORT, Link, OsTime, Source as _, SystemClock, SystemRandom, model::ModelLink,
};

use super::{
    ChildIds, Command, detach, detach_command, detach_with, run_models, run_mount, serving_device,
    user_command, with_mount,
};

/// SIGABRT is the Linux signal raised by the process cutoff.
const SIGABRT: i32 = 6;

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
    ironafs_os::disable_dumps().map_err(io::Error::other)?;
    let device = serving_device(ids)?;
    let watcher_clock = SystemClock::new(OsTime);
    times.validate(&watcher_clock, mode)?;
    let serve_clock = SystemClock::new(OsTime);
    let handoff = times.validate(&serve_clock, mode)?;
    let parent_pipe = File::from(io::stdout().as_fd().try_clone_to_owned()?);
    if !parent_pipe.metadata()?.file_type().is_fifo() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "missing parent pipe",
        ));
    }
    thread::Builder::new()
        .name("mount-parent".into())
        .spawn(move || {
            watch_parent(parent_pipe);
            ProcessLimit::cutoff();
        })?;
    thread::Builder::new()
        .name("mount-mark".into())
        .spawn(move || {
            watch_mark(&watcher_clock, times.mark(), |step| OsTime.sleep(step));
            ProcessLimit::cutoff();
        })?;
    let limit = ProcessLimit {
        times,
        clock: serve_clock,
        handoff,
    };
    limit.check();
    Ok((device, limit))
}

/// The serving thread's independent check and the absolute times for the owner.
#[derive(Debug)]
pub struct ProcessLimit {
    times: RunTimes,
    clock: SystemClock<OsTime>,
    handoff: Stamp,
}

impl ProcessLimit {
    /// The limit to use for startup, requests, calls and waits.
    #[must_use]
    pub fn mark(&self) -> BootDeadline {
        self.times.mark()
    }

    /// The outer limit used to classify post-send observations.
    #[must_use]
    pub fn end(&self) -> BootDeadline {
        self.times.end()
    }

    /// Ends the process if the serving thread cannot prove it is before the mark.
    pub fn check(&self) {
        if !clean_sample(&self.clock).is_ok_and(|now| !self.mark().has_passed(now.boot)) {
            Self::cutoff();
        }
    }

    /// Ends all serving threads and closes all process descriptors.
    pub fn cutoff() -> ! {
        std::process::abort()
    }
}

impl Cutoff for ProcessLimit {
    fn stop(&self, _reason: SendCutoff) -> ! {
        Self::cutoff()
    }
}

/// Serves a validated lab mount through one IPv4 socket under the process limit.
///
/// # Errors
///
/// Returns a bind or owner construction error before serving.
pub fn serve_lab(
    device: impl Device,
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
    adapter::with_owner(link, lab.cell(), &limit.clock, &SystemRandom, |owner| {
        run_mount(
            TimedDevice { device, limit },
            &mut owner.with_send_limit(send_limit),
            config,
            || limit.check(),
        )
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

/// Checks the serving thread immediately before and after each device operation.
struct TimedDevice<'a, D> {
    device: D,
    limit: &'a ProcessLimit,
}

impl<D: Device> Device for TimedDevice<'_, D> {
    fn receive(&self, buffer: &mut [u8]) -> io::Result<usize> {
        self.limit.check();
        let received = self.device.receive(buffer);
        self.limit.check();
        received
    }

    fn send(&self, reply: &[u8]) -> io::Result<usize> {
        self.limit.check();
        let sent = self.device.send(reply);
        self.limit.check();
        sent
    }

    fn protocol_settled(&self, negotiated: Negotiated) {
        self.device.protocol_settled(negotiated);
    }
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
) -> io::Result<RunVerdict> {
    let clock = SystemClock::new(OsTime);
    let times = RunTimes::new(&clock, mode)?;
    let (reader, writer) = io::pipe()?;
    let mut command = user_command(ids.uid, ids.gid);
    command
        .arg(executable)
        .args(arguments)
        .args(times.arguments())
        .stdout(Stdio::from(reader));
    with_mount(target, outside, ids, |target, mount_id, device| {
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
            Ok(timely) => timely,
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
    })
}

/// After a late or doubtful observation, finish cleanup under ordinary bounds.
fn timed_detach(
    target: &Path,
    mount_id: u64,
    clock: &SystemClock<OsTime>,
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
    clock: &SystemClock<OsTime>,
    end: BootDeadline,
    wait: Duration,
    command: &mut Command,
    target: &Path,
    flags: &[&str],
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
    let within_end = poll_detach(clock, end, attempt, &mut child);
    // Reap a timed-out command before inspecting the mount or trying again.
    // A kernel that will not release a killed process can delay cleanup.
    if !within_end {
        let _ = child.kill();
        let _ = child.wait();
    }
    within_end
}

fn poll_detach(
    clock: &SystemClock<OsTime>,
    end: BootDeadline,
    attempt: AwakeDeadline,
    child: &mut Child,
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
            OsTime.sleep(step);
        }
    }
    false
}
