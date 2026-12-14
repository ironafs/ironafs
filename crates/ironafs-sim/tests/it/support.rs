// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared model requests and supervised runs of the simulator.

use std::path::Path;
use std::time::Duration;

use ironafs_sim::child::Exit;
use ironafs_sim::model::envelope::{decode_answer, encode_request};
use ironafs_sim::model::fs::{FileServer, FileSpec};
use ironafs_sim::model::types::{
    Addr, Answer, ClientId, ContextId, Fid, Procedure, Request, Service, VolumeId,
};
use ironafs_sim::scenario::boot_deadline;
use ironafs_sim::sched::TaskCx;
use ironafs_sim::supervisor::{self, Ended, Supervised};
use ironafs_time::Waited;

/// The outer limit for one child: the margin plus ten seconds of run.
const LIMIT: Duration = Duration::from_secs(10).saturating_add(supervisor::LIMIT_MARGIN);

/// Runs the child with `args` and `stdin`.
pub(crate) fn child(args: &[&str], stdin: &[u8]) -> Supervised {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    supervisor::run(
        Path::new(env!("CARGO_BIN_EXE_ironafs-sim")),
        &args,
        stdin,
        LIMIT,
    )
    .unwrap()
}

/// Runs `scenario` at `seed` with `plants` and returns its trace, after
/// checking the child ended as `expected`.
#[track_caller]
pub(crate) fn trace(scenario: &str, seed: u64, plants: &[&str], expected: Exit) -> String {
    let seed = seed.to_string();
    let mut args = vec!["run", scenario, seed.as_str()];
    for plant in plants {
        args.push("--plant");
        args.push(plant);
    }
    let run = child(&args, b"");
    assert_eq!(
        run.ended,
        Ended::Exited(expected),
        "{}",
        String::from_utf8_lossy(&run.report)
    );
    String::from_utf8(run.trace).unwrap()
}

/// The fileserver that initially holds volume 100.
pub(crate) const FS1: Addr = Addr([10, 0, 0, 2]);
/// The client under test.
pub(crate) const ME: ClientId = ClientId(0);
/// The other client that writes to the same files.
pub(crate) const PEER: ClientId = ClientId(1);

/// The ten-byte file on volume 100.
pub(crate) fn small() -> Fid {
    Fid::new(100, 2, 1)
}

/// The larger file, whose length depends on the scenario.
pub(crate) fn big() -> Fid {
    Fid::new(100, 4, 1)
}

/// FS1 with both files on volume 100.
#[track_caller]
pub(crate) fn file_server(big_length: u64) -> FileServer {
    let mut server = FileServer::new(FS1);
    server.add_volume(VolumeId(100), b"user.a");
    assert!(server.add_file(small(), FileSpec::file(10)));
    assert!(server.add_file(big(), FileSpec::file(big_length)));
    server
}

/// Sends a model request in context 1 and decodes the reply if it arrives.
#[track_caller]
pub(crate) fn model_call(
    cx: &TaskCx,
    to: Addr,
    service: Service,
    client: ClientId,
    procedure: Procedure,
    timeout: Duration,
) -> Result<Answer, Waited> {
    cx.op("ask", procedure.name().name(), None);
    let request = encode_request(&Request {
        to,
        service,
        client,
        context: ContextId(1),
        procedure,
    });
    let deadline = boot_deadline(cx, timeout).unwrap();
    cx.call(&request, deadline)
        .map(|reply| decode_answer(&reply).unwrap())
}
