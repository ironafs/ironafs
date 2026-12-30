// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Standalone kernel-test child for a loopback mount.

use std::process::ExitCode;

#[cfg(target_os = "linux")]
fn main() -> ExitCode {
    use std::{ffi::OsStr, fs, io, path::Path};

    use ironafs_rx_lab::{
        model::{SECOND_VOLUME, VOLUME},
        mount::{
            LabMount, RunMode, RunTimes,
            linux::{ChildIds, serve_lab, start_timed_child},
        },
    };

    fn run() -> io::Result<()> {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        let (mode, early_mark, args) = match args.as_slice() {
            [option, rest @ ..] if option == "--lab" => (RunMode::Lab, false, rest),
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
        let (device, limit) = start_timed_child(ids, mode, times)?;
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
        serve_lab(device, ids, &lab, &limit).map(|never| match never {})
    }

    match run() {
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
