// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Standalone kernel-test child for a loopback mount.

use std::process::ExitCode;

#[cfg(target_os = "linux")]
mod linux {
    //! Startup limits and observations confined to this standalone fixture.
    use std::os::unix::process::CommandExt as _;
    use std::{ffi::OsStr, fs, io, path::Path};

    use ironafs_rx_lab::{
        model::{SECOND_VOLUME, VOLUME},
        mount::{
            LabMount, RunMode, RunTimes,
            linux::{ChildIds, serve_lab, start_timed_child},
        },
    };

    pub(super) fn run() -> io::Result<()> {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        let check_fd_limit = args
            .first()
            .is_some_and(|option| option == "--lab-check-fd-limit");
        let (mode, early_mark, args) = match args.as_slice() {
            [option, rest @ ..]
                if option == "--lab-limit-one"
                    || option == "--lab-limit-two"
                    || option == "--lab-limit-three"
                    || option == "--lab-limit-helper" =>
            {
                return Err(limit_threads(option, rest));
            }
            [option, rest @ ..] if option == "--lab" || check_fd_limit => {
                (RunMode::Lab, false, rest)
            }
            [option, rest @ ..] if option == "--lab-early-mark" => (RunMode::Lab, true, rest),
            args => (RunMode::Models, false, args),
        };
        let [signals, uid, gid, words @ .., start, mark, end] = args else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        let ids = ChildIds::parse(uid, gid)?;
        let lab = LabMount::parse(words).map_err(io::Error::other)?;
        let [location, file] = lab.endpoints();
        if !location.ip().is_loopback()
            || !file.ip().is_loopback()
            || lab.volume() != VOLUME.as_bytes()
            || lab
                .second_volume()
                .is_some_and(|name| name != SECOND_VOLUME.as_bytes())
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        // Exercise the child's cutoff within CI's budget. The Lab parent keeps
        // its original times and observes the child's exit.
        let early;
        let mark = if early_mark {
            early = start
                .to_str()
                .and_then(|word| word.parse::<u64>().ok())
                .and_then(|start| start.checked_add(14_000_000_000))
                .ok_or(io::ErrorKind::InvalidInput)?
                .to_string();
            OsStr::new(&early)
        } else {
            mark.as_os_str()
        };
        let times = RunTimes::parse(start, mark, end)?;
        let startup = start_timed_child(ids, mode, times);
        if let Some(watcher_limit) = std::env::var_os("IRONAFS_WATCHER_LIMIT") {
            if let Err(error) = record_watchers(Path::new(signals)) {
                if let Err(startup_error) = &startup {
                    eprintln!("socket fixture child failed: {startup_error}");
                }
                return Err(io::Error::other(format!(
                    "watcher observation failed: {error}"
                )));
            }
            if startup.is_ok() && watcher_limit != "helper" {
                return Err(io::Error::other("watcher control: both started"));
            }
        }
        let (device, limit) = startup?;
        let signals = Path::new(signals);
        fs::write(
            signals.join("mark"),
            limit.mark().instant().as_nanos().to_string(),
        )?;
        fs::write(
            signals.join("end"),
            limit.end().instant().as_nanos().to_string(),
        )?;
        fs::write(signals.join("child-pid"), std::process::id().to_string())?;
        if check_fd_limit {
            record_fd_limit(signals)?;
        }
        serve_lab::<false>(device, ids, &lab, &limit).map(|never| match never {})
    }

    fn record_fd_limit(signals: &Path) -> io::Result<()> {
        let limits = fs::read_to_string("/proc/self/limits")?;
        let limit = limits
            .lines()
            .find_map(|line| line.strip_prefix("Max open files"))
            .ok_or(io::ErrorKind::InvalidData)?;
        let mut descriptors = fs::read_dir("/proc/self/fd")?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<io::Result<Vec<_>>>()?;
        // Collection closes the directory descriptor. Exclude it by readback.
        descriptors.retain(|name| fs::read_link(Path::new("/proc/self/fd").join(name)).is_ok());
        descriptors.sort();
        let descriptors = descriptors
            .iter()
            .map(|name| name.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ");
        fs::write(
            signals.join("fd-limit"),
            format!("{}\n{descriptors}\n", limit.trim()),
        )
    }

    fn record_watchers(signals: &Path) -> io::Result<()> {
        use ironafs_time::Clock as _;
        let clock = ironafs_clock::SystemClock::polling();
        let end = clock
            .awake()
            .map_err(io::Error::other)?
            .checked_add(std::time::Duration::from_secs(5))
            .ok_or(io::ErrorKind::InvalidInput)?;
        let tasks = loop {
            let mut tasks = fs::read_dir("/proc/self/task")?
                .map(|entry| entry.and_then(|entry| fs::read_to_string(entry.path().join("comm"))))
                .collect::<io::Result<Vec<_>>>()?;
            tasks.sort();
            if tasks
                .iter()
                .filter(|name| matches!(name.trim(), "mount-parent" | "mount-mark"))
                .count()
                + 1
                == tasks.len()
                || clock.awake().map_err(io::Error::other)? >= end
            {
                break tasks;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        fs::write(signals.join("watcher-tasks"), tasks.concat())?;
        fs::write(
            signals.join("watcher-status"),
            fs::read("/proc/self/status")?,
        )
    }

    #[expect(
        clippy::disallowed_types,
        reason = "rule 7: exec with a fixture-only process limit"
    )]
    fn limit_threads(option: &OsStr, rest: &[std::ffi::OsString]) -> io::Error {
        let limit = if option == "--lab-limit-one" {
            "--nproc=1:1"
        } else if option == "--lab-limit-two" {
            "--nproc=2:2"
        } else {
            "--nproc=3:3"
        };
        let executable = match std::env::current_exe() {
            Ok(executable) => executable,
            Err(error) => return error,
        };
        std::process::Command::new("/usr/bin/prlimit")
            .args([limit, "--"])
            .arg(executable)
            .arg("--lab")
            .env(
                "IRONAFS_WATCHER_LIMIT",
                if option == "--lab-limit-helper" {
                    "helper"
                } else {
                    "1"
                },
            )
            .args(rest)
            .exec()
    }
}

#[cfg(target_os = "linux")]
fn main() -> ExitCode {
    match linux::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("socket fixture child failed: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() -> ExitCode {
    ExitCode::FAILURE
}
