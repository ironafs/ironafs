// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The VL and fileserver models driven through the simulator, one
//! scenario per behaviour they serve (`docs/specs/vl-fs-read.md`), with
//! requests scripted in each test. Each scenario runs twice per seed and
//! must give byte-identical traces.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use ironafs_sim::model::cell::{Cell, serve_in};
use ironafs_sim::model::codes::{
    NOT_ON_SERVER, SERVER_RESTARTING, UNKNOWN_PROCEDURE, VL_NO_ENTRY, VOLUME_BUSY, VOLUME_MOVED,
};
use ironafs_sim::model::fs::{BulkFault, FileServer, FileSpec};
use ironafs_sim::model::types::{
    Addr, Answer, Busy, ClientId, Fid, FileKind, ProcName, Procedure, Release, Results, Service,
    Site, SiteServer, Status, VlEntry, VolumeId, VolumeIds, VolumeKind,
};
use ironafs_sim::scenario::pause;
use ironafs_sim::sched::{Config, Outcome, TaskCx, run};
use ironafs_time::Waited;

use crate::support::{
    self, FS1, FS2, GIB2, GIB4, ME, PEER, Shared, VL, big, file_server, lookup, model_call, small,
    status_call,
};

type Log = Arc<Mutex<Vec<Result<Answer, Waited>>>>;
type Script = fn(&TaskCx, &Shared, &Log);

/// One VL server; volume `user.a` (100) on FS1 with a 10-byte file and
/// one of 4 GiB + 100 bytes; FS2 with no volume.
#[track_caller]
fn cell() -> Cell {
    let mut cell = Cell::new();
    cell.add_vl_server(VL);
    cell.vldb().add_volume(VlEntry {
        name: b"user.a".to_vec(),
        ids: VolumeIds {
            read_write: Some(VolumeId(100)),
            ..VolumeIds::default()
        },
        sites: vec![Site {
            server: SiteServer::Addr(FS1),
            partition: 0,
            holds: VolumeKind::ReadWrite,
            release: Release::Released,
        }],
    });
    cell.add_file_server(file_server(GIB4 + 100));
    cell.add_file_server(FileServer::new(FS2));
    cell
}

/// Sends `procedure` to `to`'s `service` as `client`, through the
/// simulator, and logs what came back.
fn ask(
    cx: &TaskCx,
    log: &Log,
    to: Addr,
    service: Service,
    client: ClientId,
    procedure: Procedure,
) -> Result<Answer, Waited> {
    let answer = model_call(cx, to, service, client, procedure, Duration::from_secs(1));
    log.lock().unwrap().push(answer.clone());
    answer
}

fn fs(cx: &TaskCx, log: &Log, to: Addr, procedure: Procedure) -> Result<Answer, Waited> {
    ask(cx, log, to, Service::Fs, ME, procedure)
}

fn vl(cx: &TaskCx, log: &Log, procedure: Procedure) -> Result<Answer, Waited> {
    ask(cx, log, VL, Service::Vl, ME, procedure)
}

fn fetch64(fid: Fid, offset: u64, length: u64) -> Procedure {
    Procedure::FsFetchData64 {
        fid,
        offset,
        length,
    }
}

/// Runs `tasks` against a fresh cell and keeps the final cell and each task's log.
fn simulate(name: &'static str, seed: u64, tasks: &[Script]) -> (Outcome, (Vec<Log>, Cell)) {
    let shared: Shared = Arc::new(Mutex::new(cell()));
    let logs: Vec<Log> = tasks.iter().map(|_| Log::default()).collect();
    let outcome = run(&Config::new(name, seed), None, None, |setup| {
        serve_in(setup, &shared);
        for (script, log) in tasks.iter().zip(&logs) {
            let (script, log, cell) = (*script, Arc::clone(log), Arc::clone(&shared));
            setup.task("client", move |cx: &TaskCx| script(cx, &cell, &log));
        }
    });
    let cell = shared.lock().unwrap().clone();
    (outcome, (logs, cell))
}

/// Checks that each seed produced a reply and returns the first run's logs and cell.
#[track_caller]
fn deterministic(name: &'static str, tasks: &[Script]) -> (Vec<Vec<Result<Answer, Waited>>>, Cell) {
    let (_, (logs, cell)) = support::deterministic(
        |seed| simulate(name, seed, tasks),
        |seed, trace| assert!(trace.contains(" world reply c0 "), "seed {seed}"),
    );
    let logs = logs.iter().map(|log| log.lock().unwrap().clone()).collect();
    (logs, cell)
}

#[track_caller]
fn status(answer: &Result<Answer, Waited>) -> Status {
    match answer {
        Ok(Answer::Result(Results::Status { status, .. } | Results::Data { status, .. })) => {
            *status
        }
        other => panic!("no status: {other:?}"),
    }
}

#[track_caller]
fn data(answer: &Result<Answer, Waited>) -> Vec<u8> {
    match answer {
        Ok(Answer::Result(Results::Data { data, .. })) => data.clone(),
        other => panic!("no data: {other:?}"),
    }
}

#[track_caller]
fn vl_entry(answer: &Result<Answer, Waited>) -> VlEntry {
    match answer {
        Ok(Answer::Result(Results::VlEntry(entry))) => entry.clone(),
        other => panic!("no entry: {other:?}"),
    }
}

fn site(server: Addr, holds: VolumeKind) -> Site {
    Site {
        server: SiteServer::Addr(server),
        partition: 0,
        holds,
        release: Release::Released,
    }
}

#[track_caller]
fn sites(answer: &Result<Answer, Waited>) -> Vec<SiteServer> {
    match answer {
        Ok(Answer::Result(Results::VlEntry(entry))) => {
            entry.sites.iter().map(|site| site.server).collect()
        }
        other => panic!("no entry: {other:?}"),
    }
}

#[test]
fn vl_lookups_follow_a_move_and_an_offline_server_drops_its_calls() {
    let (logs, _) = deterministic(
        "models-vl",
        &[|cx, cell, log| {
            vl(cx, log, lookup()).unwrap();
            let _ = vl(
                cx,
                log,
                Procedure::VlGetEntryByName {
                    name: b"user.b".to_vec(),
                },
            );
            let _ = vl(
                cx,
                log,
                Procedure::VlGetEntryById {
                    volume: VolumeId(100),
                    kind: VolumeKind::ReadWrite,
                },
            );
            fs(cx, log, FS1, status_call()).unwrap();
            cx.op("move", "user.a", None);
            assert!(
                cell.lock()
                    .unwrap()
                    .move_volume(b"user.a", VolumeId(100), FS2)
            );
            let _ = fs(cx, log, FS1, status_call());
            let _ = vl(cx, log, lookup());
            let _ = fs(cx, log, FS2, status_call());
            cx.op("down", "fs2", None);
            cell.lock().unwrap().set_down(FS2, true);
            let _ = fs(cx, log, FS2, status_call());
            cell.lock().unwrap().set_down(VL, true);
            let _ = vl(cx, log, lookup());
            cell.lock().unwrap().set_down(VL, false);
            cell.lock()
                .unwrap()
                .vldb()
                .refuse(ProcName::VlGetEntryByName);
            let _ = vl(cx, log, lookup());
        }],
    );
    let log = &logs[0];
    assert_eq!(sites(&log[0]), vec![SiteServer::Addr(FS1)]);
    assert_eq!(log[1], Ok(Answer::Abort(VL_NO_ENTRY)));
    assert_eq!(sites(&log[2]), vec![SiteServer::Addr(FS1)]);
    assert_eq!(status(&log[3]).length, 10);
    assert_eq!(log[4], Ok(Answer::Abort(VOLUME_MOVED)));
    assert_eq!(sites(&log[5]), vec![SiteServer::Addr(FS2)]);
    assert_eq!(status(&log[6]).length, 10);
    assert_eq!(log[7], Err(Waited::DeadlinePassed));
    assert_eq!(log[8], Err(Waited::DeadlinePassed));
    assert_eq!(log[9], Ok(Answer::Abort(UNKNOWN_PROCEDURE)));
    assert_eq!(log.len(), 10);
}

#[test]
fn moving_writable_volume_keeps_read_only_sibling_at_source() {
    let (logs, _) = deterministic(
        "models-move-sibling",
        &[|cx, cell, log| {
            let ro = VolumeId(101);
            let ro_fid = Fid::new(101, 2, 1);
            {
                let mut cell = cell.lock().unwrap();
                cell.vldb().add_volume(VlEntry {
                    name: b"user.a".to_vec(),
                    ids: VolumeIds {
                        read_write: Some(VolumeId(100)),
                        read_only: Some(ro),
                        backup: None,
                    },
                    sites: vec![
                        site(FS1, VolumeKind::ReadWrite),
                        site(FS1, VolumeKind::ReadOnly),
                    ],
                });
                let one = cell.file_server(FS1).unwrap();
                one.add_volume(ro, b"user.a.readonly");
                assert!(one.add_file(ro_fid, FileSpec::file(20)));
            }
            vl(cx, log, lookup()).unwrap();
            cx.op("move", "user.a", None);
            assert!(
                cell.lock()
                    .unwrap()
                    .move_volume(b"user.a", VolumeId(100), FS2)
            );
            let _ = fs(cx, log, FS1, status_call());
            let _ = fs(cx, log, FS2, status_call());
            let _ = vl(cx, log, lookup());
            let _ = fs(cx, log, FS1, Procedure::FsFetchStatus { fid: ro_fid });
            let _ = fs(cx, log, FS2, Procedure::FsFetchStatus { fid: ro_fid });
            let _ = vl(
                cx,
                log,
                Procedure::VlGetEntryById {
                    volume: ro,
                    kind: VolumeKind::ReadOnly,
                },
            );
        }],
    );
    let log = &logs[0];
    let ro_site = site(FS1, VolumeKind::ReadOnly);
    let before_sites = [site(FS1, VolumeKind::ReadWrite), ro_site];
    let moved_sites = [site(FS2, VolumeKind::ReadWrite), ro_site];
    assert_eq!(vl_entry(&log[0]).sites, before_sites);
    assert_eq!(log[1], Ok(Answer::Abort(VOLUME_MOVED)));
    assert_eq!(status(&log[2]).length, 10);
    assert_eq!(vl_entry(&log[3]).sites, moved_sites);
    assert_eq!(status(&log[4]).length, 20);
    assert_eq!(log[5], Ok(Answer::Abort(NOT_ON_SERVER)));
    assert_eq!(vl_entry(&log[6]).sites, moved_sites);
    assert_eq!(log.len(), 7);
}

#[test]
fn fs_serves_status_data_and_a_refused_inline_bulk_leaves_bulk_status() {
    let (logs, _) = deterministic(
        "models-fs",
        &[|cx, cell, log| {
            fs(cx, log, FS1, status_call()).unwrap();
            fs(cx, log, FS1, fetch64(small(), 0, 64)).unwrap();
            let fids = vec![small(), big()];
            fs(
                cx,
                log,
                FS1,
                Procedure::FsInlineBulkStatus { fids: fids.clone() },
            )
            .unwrap();
            cell.lock()
                .unwrap()
                .file_server(FS1)
                .unwrap()
                .refuse(ProcName::FsInlineBulkStatus);
            fs(
                cx,
                log,
                FS1,
                Procedure::FsInlineBulkStatus { fids: fids.clone() },
            )
            .unwrap();
            fs(cx, log, FS1, Procedure::FsBulkStatus { fids: fids.clone() }).unwrap();
            let faults = [BulkFault::DropLast, BulkFault::UnclassifiedAt(1)];
            for fault in faults {
                cell.lock()
                    .unwrap()
                    .file_server(FS1)
                    .unwrap()
                    .bulk_fault(Some(fault));
                fs(cx, log, FS1, Procedure::FsBulkStatus { fids: fids.clone() }).unwrap();
            }
            fs(
                cx,
                log,
                FS1,
                Procedure::FsGetVolumeStatus {
                    volume: VolumeId(100),
                },
            )
            .unwrap();
        }],
    );
    let log = &logs[0];
    assert_eq!(status(&log[0]).kind, FileKind::File);
    assert_eq!(data(&log[1]).len(), 10);
    let kinds = |answer: &Result<Answer, Waited>| match answer {
        Ok(Answer::Result(Results::Bulk {
            statuses, promises, ..
        })) => {
            assert_eq!(statuses.len(), promises.len());
            statuses
                .iter()
                .map(|status| status.kind)
                .collect::<Vec<_>>()
        }
        other => panic!("no bulk: {other:?}"),
    };
    assert_eq!(kinds(&log[2]), vec![FileKind::File, FileKind::File]);
    assert_eq!(log[3], Ok(Answer::Abort(UNKNOWN_PROCEDURE)));
    assert_eq!(kinds(&log[4]), vec![FileKind::File, FileKind::File]);
    assert_eq!(kinds(&log[5]), vec![FileKind::File]);
    assert_eq!(kinds(&log[6])[1], FileKind::Unclassified(0xff));
    assert!(matches!(
        log[7],
        Ok(Answer::Result(Results::VolumeStatus(_)))
    ));
}

#[test]
fn fetch64_at_and_across_2_and_4_gib_and_a_server_that_refuses_it() {
    let (logs, cell) = deterministic(
        "models-fetch",
        &[|cx, cell, log| {
            for offset in [GIB2 - 8, GIB2, GIB4 - 8, GIB4, GIB4 + 92] {
                fs(cx, log, FS1, fetch64(big(), offset, 16)).unwrap();
            }
            cell.lock()
                .unwrap()
                .file_server(FS1)
                .unwrap()
                .refuse(ProcName::FsFetchData64);
            fs(cx, log, FS1, fetch64(big(), 0, 16)).unwrap();
            fs(
                cx,
                log,
                FS1,
                Procedure::FsFetchData {
                    fid: big(),
                    // The last range a client may send on the 32-bit
                    // call ends at 2^31 - 1 (vl-fs-read.md, 5.5, point 2).
                    offset: u32::try_from(GIB2 - 17).unwrap(),
                    length: 16,
                },
            )
            .unwrap();
        }],
    );
    let log = &logs[0];
    let mut cell = cell;
    let server = cell.file_server(FS1).unwrap();
    for (index, offset) in [GIB2 - 8, GIB2, GIB4 - 8, GIB4].into_iter().enumerate() {
        assert_eq!(Some(data(&log[index])), server.content(big(), offset, 16));
    }
    // Eight bytes are left at 4 GiB + 92 of a file of 4 GiB + 100.
    assert_eq!(data(&log[4]), server.content(big(), GIB4 + 92, 8).unwrap());
    assert_eq!(status(&log[4]).length, GIB4 + 100);
    assert_eq!(log[5], Ok(Answer::Abort(UNKNOWN_PROCEDURE)));
    assert_eq!(Some(data(&log[6])), server.content(big(), GIB2 - 17, 16));
}

#[test]
fn a_busy_server_answers_busy_then_serves() {
    let (logs, _) = deterministic(
        "models-busy",
        &[|cx, cell, log| {
            {
                let mut cell = cell.lock().unwrap();
                cell.file_server(FS1).unwrap().busy(Busy {
                    code: VOLUME_BUSY,
                    calls: 1,
                });
                cell.vldb().busy(Busy {
                    code: SERVER_RESTARTING,
                    calls: 1,
                });
            }
            for _ in 0..2 {
                fs(cx, log, FS1, status_call()).unwrap();
                vl(cx, log, lookup()).unwrap();
            }
        }],
    );
    let log = &logs[0];
    assert_eq!(log[0], Ok(Answer::Abort(VOLUME_BUSY)));
    assert_eq!(log[1], Ok(Answer::Abort(SERVER_RESTARTING)));
    assert_eq!(status(&log[2]).length, 10);
    assert_eq!(sites(&log[3]), vec![SiteServer::Addr(FS1)]);
}

/// Yields until `ready` holds of the cell: the reader and the writer
/// hand over through the server's own state, so one seed gives one
/// outcome whatever the schedule between the handovers.
#[track_caller]
fn await_cell(cx: &TaskCx, cell: &Shared, ready: fn(&mut FileServer) -> bool) {
    for _ in 0..10_000 {
        if ready(cell.lock().unwrap().file_server(FS1).unwrap()) {
            return;
        }
        pause(cx, Duration::ZERO).unwrap();
    }
    panic!("the cell never became ready");
}

#[test]
fn a_second_clients_write_bumps_the_data_version_and_owes_a_break() {
    let reader: Script = |cx, cell, log| {
        fs(cx, log, FS1, fetch64(small(), 0, 10)).unwrap();
        await_cell(cx, cell, |server| !server.owed_breaks().is_empty());
        fs(cx, log, FS1, fetch64(small(), 0, 12)).unwrap();
    };
    let writer: Script = |cx, cell, log| {
        await_cell(cx, cell, |server| server.promise_holders(small()) == [ME]);
        ask(
            cx,
            log,
            FS1,
            Service::Fs,
            PEER,
            Procedure::PeerWrite {
                fid: small(),
                offset: 8,
                bytes: vec![0xaa; 4],
            },
        )
        .unwrap();
    };
    let (logs, cell) = deterministic("models-write", &[reader, writer]);
    let (read, wrote) = (&logs[0], &logs[1]);
    assert_eq!(status(&read[0]).data_version, 1);
    assert_eq!(
        wrote[0],
        Ok(Answer::Result(Results::Wrote { data_version: 2 }))
    );
    let after = status(&read[1]);
    assert_eq!((after.data_version, after.length), (2, 12));
    let bytes = data(&read[1]);
    assert_eq!(bytes[..8], data(&read[0])[..8]);
    assert_eq!(bytes[8..], [0xaa; 4]);
    let mut cell = cell;
    let server = cell.file_server(FS1).unwrap();
    // The write ended the reader's promise and owes it a break; the
    // reader's fetch after the write took a new one.
    assert_eq!(server.owed_breaks(), &[(ME, small())]);
    assert_eq!(server.promise_holders(small()), vec![ME]);
}

/// The workspace crates holding a client codec: a model that shared one
/// with the client would hide a codec bug in both.
const CLIENT_CODECS: &[&str] = &[
    "ironafs-xdr",
    "ironafs-rx",
    "ironafs-rxkad",
    "ironafs-rxgk",
    "ironafs-proto",
    "ironafs-client",
    "ironafs-cache",
];

/// The client codec crates `manifest` names as a dependency of any kind.
fn codec_dependencies(manifest: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    let mut in_dependencies = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_dependencies = line.trim_matches(['[', ']']).ends_with("dependencies");
            continue;
        }
        if !in_dependencies {
            continue;
        }
        let name = line.split(['=', '.', ' ']).next().unwrap_or_default();
        if let Some(codec) = CLIENT_CODECS.iter().find(|codec| **codec == name) {
            found.push(*codec);
        }
    }
    found
}

#[test]
fn the_models_depend_on_no_client_codec_crate() {
    let manifest = include_str!("../../Cargo.toml");
    assert_eq!(codec_dependencies(manifest), Vec::<&str>::new());
    // The check sees a planted dependency in each form.
    let planted = format!(
        "{manifest}\n[dev-dependencies]\nironafs-xdr.workspace = true\n\
         [target.'cfg(unix)'.dependencies]\nironafs-proto = {{ path = \"x\" }}\n"
    );
    assert_eq!(
        codec_dependencies(&planted),
        vec!["ironafs-xdr", "ironafs-proto"]
    );
}
