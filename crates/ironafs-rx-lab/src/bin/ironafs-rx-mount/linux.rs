// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parent and serving-process entry points for the Linux fixture.

use std::{env, ffi::OsStr, fs::File, io, path::Path, process::ExitStatus};

use ironafs_rx_lab::{
    model::{ModelLink, Models},
    mount::linux::{ChildIds, run_parent, serve_models, serving_device},
};

pub(super) fn run() -> io::Result<ExitStatus> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    match arguments.as_slice() {
        [mode, uid, gid] if mode == "serve" => {
            let ids = ids(uid, gid)?;
            let device = serving_device(ids)?;
            run_adapter(device, ids, ModelLink::new(Models::new()?))
        }
        [mode, target, outside, uid, gid] if mode == "mount" => run_parent(
            Path::new(target),
            outside,
            ids(uid, gid)?,
            &env::current_exe()?,
            &[OsStr::new("serve"), uid, gid],
        ),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected mount MOUNTPOINT OUTER-MOUNT-NAMESPACE UID GID",
        )),
    }
}

fn ids(uid: &OsStr, gid: &OsStr) -> io::Result<ChildIds> {
    let number = |word: &OsStr| {
        word.to_str()
            .and_then(|word| word.parse::<u32>().ok())
            .ok_or(io::ErrorKind::InvalidInput)
    };
    Ok(ChildIds {
        uid: number(uid)?,
        gid: number(gid)?,
    })
}

fn run_adapter(device: File, ids: ChildIds, link: ModelLink) -> io::Result<ExitStatus> {
    serve_models(device, ids, link).map(|never| match never {})
}
