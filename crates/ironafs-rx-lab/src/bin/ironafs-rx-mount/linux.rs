// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parent and serving-process entry points for the Linux fixture.

use std::{
    env,
    ffi::{OsStr, OsString},
    io,
    path::Path,
};

use ironafs_rx_lab::{
    model::{ModelLink, Models},
    mount::{
        RunMode, RunTimes, RunVerdict,
        linux::{
            ChildIds, run_parent, run_timed_parent, serve_models, serve_timed_models,
            serving_device, start_timed_child,
        },
    },
};

mod fixture;

pub(super) fn run() -> io::Result<RunVerdict> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    match arguments.as_slice() {
        [mode, uid, gid] if mode == "serve" => {
            let ids = ids(uid, gid)?;
            let device = serving_device(ids)?;
            serve_models(device, ids, ModelLink::new(Models::new()?)).map(|never| match never {})
        }
        [mode, target, outside, uid, gid] if mode == "mount" => {
            let status = run_parent(
                Path::new(target),
                outside,
                ids(uid, gid)?,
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
            let verdict = run_timed_parent(
                Path::new(target),
                outside,
                ids(uid, gid)?,
                &env::current_exe()?,
                &child,
                RunMode::Models,
            )?;
            if verdict == RunVerdict::Failed {
                eprintln!("mount failed: child exit or detach did not satisfy the run limit");
            }
            Ok(verdict)
        }
        [mode, uid, gid, options @ .., start, mark, end] if mode == "serve-cutoff-models" => {
            let ids = ids(uid, gid)?;
            let times = RunTimes::from_nanos(number(start)?, number(mark)?, number(end)?);
            let (device, limit) = start_timed_child(ids, RunMode::Models, times)?;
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
            "expected mount MOUNTPOINT OUTER-MOUNT-NAMESPACE UID GID",
        )),
    }
}

fn number<T: std::str::FromStr>(word: &OsStr) -> io::Result<T> {
    word.to_str()
        .and_then(|word| word.parse().ok())
        .ok_or(io::ErrorKind::InvalidInput.into())
}

fn ids(uid: &OsStr, gid: &OsStr) -> io::Result<ChildIds> {
    Ok(ChildIds {
        uid: number(uid)?,
        gid: number(gid)?,
    })
}
