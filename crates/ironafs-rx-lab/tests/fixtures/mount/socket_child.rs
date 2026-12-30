// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Standalone kernel-test child for a loopback mount with short fixture bounds.

use std::process::ExitCode;

#[cfg(target_os = "linux")]
fn main() -> ExitCode {
    use std::{fs, io, path::Path};

    use ironafs_rx_lab::{
        model::{SECOND_VOLUME, VOLUME},
        mount::{
            LabMount, RunMode, RunTimes,
            linux::{ChildIds, serve_lab, start_timed_child},
        },
    };

    fn run() -> io::Result<()> {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        let [signals, uid, gid, words @ .., start, mark, end] = args.as_slice() else {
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
        let times = RunTimes::parse(start, mark, end)?;
        let (device, limit) = start_timed_child(ids, RunMode::Models, times)?;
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
