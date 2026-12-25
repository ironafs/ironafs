// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared model requests and supervised runs of the simulator.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ironafs_sim::child::Exit;
use ironafs_sim::model::cell::Cell;
use ironafs_sim::model::envelope::{decode_answer, encode_request};
use ironafs_sim::model::fs::{FileServer, FileSpec};
use ironafs_sim::model::types::{
    Addr, Answer, ClientId, ContextId, Fid, Procedure, Request, Service, VolumeId,
};
use ironafs_sim::scenario::{boot_deadline, lock, pause};
use ironafs_sim::sched::{Failure, Outcome, TaskCx};
use ironafs_sim::supervisor::{self, Ended, Supervised};
use ironafs_sim::trace::terminal;
use ironafs_time::Waited;

/// The model cell shared by the tasks in a scenario.
pub(crate) type Shared = Arc<Mutex<Cell>>;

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

/// Runs a fresh scenario twice for each seed, checking both runs end
/// with `expected` and their traces match. Checks the first run's trace
/// and state once per seed and returns the first run's trace and state
/// for seed 1.
#[track_caller]
pub(crate) fn deterministic<T>(
    expected: Option<&Failure>,
    simulate: impl Fn(u64) -> (Outcome, T),
    check: impl Fn(u64, &str, &mut T),
) -> (String, T) {
    let expected_end = expected.map_or_else(
        || "end ok".to_owned(),
        |failure| format!("end failed {}", failure.code()),
    );
    let run = |seed| {
        let (outcome, state) = simulate(seed);
        assert_eq!(
            outcome.failure.as_ref(),
            expected,
            "seed {seed}: {}",
            outcome.trace
        );
        assert_eq!(terminal(&outcome.trace), Some(expected_end.as_str()));
        (outcome.trace, state)
    };
    let mut first = None;
    for seed in 1..=3 {
        let (trace, mut state) = run(seed);
        let (again, _) = run(seed);
        assert_eq!(trace, again, "seed {seed}");
        check(seed, &trace, &mut state);
        if first.is_none() {
            first = Some((trace, state));
        }
    }
    first.unwrap()
}

/// Yields every `interval` until `ready` holds of `FS1`. When `max_polls`
/// is `Some`, panics if `ready` does not hold within that many checks.
#[track_caller]
pub(crate) fn await_fs1(
    cx: &TaskCx,
    cell: &Shared,
    interval: Duration,
    max_polls: Option<usize>,
    ready: impl Fn(&FileServer) -> bool,
) {
    let mut polls = 0_usize;
    loop {
        if ready(lock(cell).file_server(FS1).unwrap()) {
            return;
        }
        pause(cx, interval).unwrap();
        if let Some(limit) = max_polls {
            polls += 1;
            assert!(polls < limit, "the cell never became ready");
        }
    }
}

/// The volume location server.
pub(crate) const VL: Addr = Addr([10, 0, 0, 1]);
/// The fileserver that initially holds volume 100.
pub(crate) const FS1: Addr = Addr([10, 0, 0, 2]);
/// The destination of the volume move.
pub(crate) const FS2: Addr = Addr([10, 0, 0, 3]);
/// Two GiB in bytes.
pub(crate) const GIB2: u64 = 1 << 31;
/// Four GiB in bytes.
pub(crate) const GIB4: u64 = 1 << 32;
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

/// Looks up volume 100 by name.
pub(crate) fn lookup() -> Procedure {
    Procedure::VlGetEntryByName {
        name: b"user.a".to_vec(),
    }
}

/// Requests the status of the ten-byte file.
pub(crate) fn status_call() -> Procedure {
    Procedure::FsFetchStatus { fid: small() }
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
