// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parent and serving-process entry points for the Linux fixture.

use std::{
    env,
    ffi::{OsStr, OsString},
    io::{self, Write as _},
    path::Path,
};

use ironafs_rx_lab::{
    model::{ModelLink, Models},
    mount::{
        LabMount, RunMode, RunTimes, RunVerdict,
        linux::{
            ChildIds, run_parent, run_timed_parent, serve_lab, serve_models, serve_timed_models,
            serving_device, start_timed_child,
        },
    },
};

mod fixture;

pub(super) fn run() -> io::Result<RunVerdict> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    match arguments.as_slice() {
        [mode, target, outside, uid, gid, words @ ..] if mode == "mount-lab" => {
            let ids = ChildIds::parse(uid, gid)?;
            let lab = LabMount::parse(words).map_err(invalid_argument)?;
            let [location, file] = lab.endpoints();
            writeln!(
                io::stderr().lock(),
                "using real servers: location {location}, file {file}",
            )?;
            let mut child = vec![OsStr::new("serve-lab"), uid, gid];
            child.extend(words.iter().map(OsString::as_os_str));
            timed_parent(target, outside, ids, &child, RunMode::Lab)
        }
        [mode, uid, gid, words @ .., start, mark, end] if mode == "serve-lab" => {
            let ids = ChildIds::parse(uid, gid)?;
            let lab = LabMount::parse(words).map_err(invalid_argument)?;
            let (device, limit) =
                start_timed_child(ids, RunMode::Lab, RunTimes::parse(start, mark, end)?)?;
            serve_lab(device, ids, &lab, &limit).map(|never| match never {})
        }
        [mode, uid, gid] if mode == "serve" => {
            let ids = ChildIds::parse(uid, gid)?;
            let device = serving_device(ids)?;
            serve_models(device, ids, ModelLink::new(Models::new()?)).map(|never| match never {})
        }
        [mode, target, outside, uid, gid] if mode == "mount" => {
            let status = run_parent(
                Path::new(target),
                outside,
                ChildIds::parse(uid, gid)?,
                &env::current_exe()?,
                &[OsStr::new("serve"), uid, gid],
            )?;
            if status.success() {
                Ok(RunVerdict::Good)
            } else {
                eprintln!("mount serving process ended with {status}");
                Ok(RunVerdict::Failed)
            }
        }
        [mode, target, outside, uid, gid, options @ ..]
            if mode == "mount-cutoff-models" && matches!(options.len(), 0 | 2) =>
        {
            let mut child = vec![OsStr::new("serve-cutoff-models"), uid, gid];
            child.extend(options.iter().map(OsString::as_os_str));
            timed_parent(
                target,
                outside,
                ChildIds::parse(uid, gid)?,
                &child,
                RunMode::Models,
            )
        }
        [mode, uid, gid, options @ .., start, mark, end] if mode == "serve-cutoff-models" => {
            let ids = ChildIds::parse(uid, gid)?;
            let (device, limit) =
                start_timed_child(ids, RunMode::Models, RunTimes::parse(start, mark, end)?)?;
            match options {
                [] => serve_timed_models(device, ids, ModelLink::new(Models::new()?), &limit),
                [signals, action] => {
                    fixture::serve(device, ids, &limit, Path::new(signals), action)
                }
                _ => Err(io::ErrorKind::InvalidInput.into()),
            }
            .map(|never| match never {})
        }
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            concat!(
                "expected mount MOUNTPOINT OUTER-MOUNT-NAMESPACE UID GID or ",
                "mount-lab MOUNTPOINT OUTER-MOUNT-NAMESPACE UID GID ",
                "CELL VOLUME LOCATION-IP:PORT FILE-IP:PORT",
            ),
        )),
    }
}

fn timed_parent(
    target: &OsStr,
    outside: &OsStr,
    ids: ChildIds,
    child: &[&OsStr],
    mode: RunMode,
) -> io::Result<RunVerdict> {
    let verdict = run_timed_parent(
        Path::new(target),
        outside,
        ids,
        &env::current_exe()?,
        child,
        mode,
    )?;
    if verdict == RunVerdict::Failed {
        eprintln!("mount failed: child exit or detach did not satisfy the run limit");
    }
    Ok(verdict)
}

fn invalid_argument(error: ironafs_rx_lab::BadArgument) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, error)
}
