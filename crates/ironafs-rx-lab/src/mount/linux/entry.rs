// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parent and serving-process entry points for the Linux fixture.

use std::{
    env,
    ffi::{OsStr, OsString},
    io,
    path::Path,
    process::ExitCode,
};

use crate::{
    model::{ModelLink, Models},
    mount::{
        LabMount, RunMode, RunTimes, RunVerdict, finish_mount_result,
        linux::{
            ChildIds, run_parent, serve_models, serve_timed_models, serving_device,
            start_timed_child,
        },
        mode::{Combined, Mode, Ordinary, Routes, Selection},
        report_timed_verdict,
    },
};

use super::timed::{run_timed_parent_mode, serve_lab_mode};

mod fixture;

/// Runs the ordinary Linux mount program.
pub fn run_mount_program() -> ExitCode {
    run::<Ordinary>()
}

/// Runs the fixed kept-route lab program.
pub fn run_routes_program() -> ExitCode {
    run::<Routes>()
}

/// Runs the fixed combined idle-service lab program.
pub fn run_combined_program() -> ExitCode {
    run::<Combined>()
}

fn run<M: Selection>() -> ExitCode {
    finish_mount_result(dispatch::<M>(), &mut io::stderr().lock())
}

fn dispatch<M: Selection>() -> io::Result<RunVerdict> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    match arguments.as_slice() {
        [mode, target, outside, uid, gid, words @ ..] if mode == "mount-lab" => {
            let ids = ChildIds::parse(uid, gid)?;
            let lab = parse_lab::<M>(words)?;
            let mut child = vec![OsStr::new("serve-lab"), uid, gid];
            child.extend(words.iter().map(OsString::as_os_str));
            timed_parent::<M>(target, outside, ids, &child, RunMode::Lab, Some(&lab))
        }
        [mode, uid, gid, words @ .., start, mark, end] if mode == "serve-lab" => {
            let ids = ChildIds::parse(uid, gid)?;
            let lab = parse_lab::<M>(words)?;
            let (device, limit) =
                start_timed_child(ids, RunMode::Lab, RunTimes::parse(start, mark, end)?)?;
            if let Some(notice) = M::MODE.notice(true) {
                eprintln!("{notice}");
            }
            serve_lab_mode::<M>(device, ids, &lab, &limit).map(|never| match never {})
        }
        [mode, uid, gid] if M::MODE == Mode::Ordinary && mode == "serve" => {
            let ids = ChildIds::parse(uid, gid)?;
            let device = serving_device(ids)?;
            serve_models(device, ids, ModelLink::new(Models::new()?)).map(|never| match never {})
        }
        [mode, target, outside, uid, gid] if M::MODE == Mode::Ordinary && mode == "mount" => {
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
            if M::MODE == Mode::Ordinary
                && mode == "mount-cutoff-models"
                && matches!(options.len(), 0 | 2) =>
        {
            let mut child = vec![OsStr::new("serve-cutoff-models"), uid, gid];
            child.extend(options.iter().map(OsString::as_os_str));
            timed_parent::<Ordinary>(
                target,
                outside,
                ChildIds::parse(uid, gid)?,
                &child,
                RunMode::Models,
                None,
            )
        }
        [mode, uid, gid, options @ .., start, mark, end]
            if M::MODE == Mode::Ordinary && mode == "serve-cutoff-models" =>
        {
            let ids = ChildIds::parse(uid, gid)?;
            match options {
                [] => {
                    let (device, limit) = start_timed_child(
                        ids,
                        RunMode::Models,
                        RunTimes::parse(start, mark, end)?,
                    )?;
                    serve_timed_models(device, ids, ModelLink::new(Models::new()?), &limit)
                }
                [signals, action] => {
                    fixture::serve(ids, [start, mark, end], Path::new(signals), action)
                }
                _ => Err(io::ErrorKind::InvalidInput.into()),
            }
            .map(|never| match never {})
        }
        _ if M::MODE == Mode::Combined => Err(invalid_argument(crate::BadArgument(
            "mount-lab MOUNTPOINT OUTER-MOUNT-NAMESPACE UID GID CELL VOLUME \
             LOCATION-IP:PORT FILE-IP:PORT (child: serve-lab)",
        ))),
        _ if M::MODE == Mode::Routes => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected mount-lab MOUNTPOINT OUTER-MOUNT-NAMESPACE UID GID CELL VOLUME \
             [SECOND-VOLUME] LOCATION-IP:PORT FILE-IP:PORT (child: serve-lab)",
        )),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            concat!(
                "expected mount MOUNTPOINT OUTER-MOUNT-NAMESPACE UID GID or ",
                "mount-lab MOUNTPOINT OUTER-MOUNT-NAMESPACE UID GID ",
                "CELL VOLUME [SECOND-VOLUME] LOCATION-IP:PORT FILE-IP:PORT",
            ),
        )),
    }
}

fn parse_lab<M: Selection>(words: &[OsString]) -> io::Result<LabMount<'_>> {
    if M::MODE == Mode::Combined {
        LabMount::parse_one(words)
    } else {
        LabMount::parse(words)
    }
    .map_err(invalid_argument)
}

fn timed_parent<M: Selection>(
    target: &OsStr,
    outside: &OsStr,
    ids: ChildIds,
    child: &[&OsStr],
    mode: RunMode,
    lab: Option<&LabMount<'_>>,
) -> io::Result<RunVerdict> {
    let verdict = run_timed_parent_mode::<M>(
        Path::new(target),
        outside,
        ids,
        &env::current_exe()?,
        child,
        mode,
        lab,
    )?;
    Ok(report_timed_verdict(verdict, &mut io::stderr().lock()))
}

fn invalid_argument(error: crate::BadArgument) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, error)
}
