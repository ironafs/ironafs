// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A failed file call: which error the interface gives, and what is left
//! (seams and scheduling specification, 5.5, points 1 and 4).

use std::io::ErrorKind;

use ironafs_cache::{Disk, DiskError, DiskOp, Durability, ReadRange, Space};

use super::{Recorder, Scratch, dir, file, name, put};
use crate::driver::Driver;

/// One call of the interface, its value left out.
type Run<'a> = &'a dyn Fn() -> Result<(), DiskError>;

fn io(op: DiskOp) -> DiskError {
    DiskError::Io { op }
}

/// A recorded driver over a state directory that holds `d` and `d/a`.
fn prepared(scratch: &Scratch) -> (Driver<Recorder>, Recorder) {
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    put(&driver, &file("d", "a"), b"abcd");
    recorder.take();
    (driver, recorder)
}

#[test]
fn no_space_at_the_open_leaves_no_entry() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    for kind in [ErrorKind::StorageFull, ErrorKind::QuotaExceeded] {
        recorder.fail("create-file", kind);
        assert_eq!(
            driver.create(&file("d", "b"), b"abcd", Durability::Synced),
            Err(DiskError::NoSpace)
        );
        assert!(!scratch.at("d/b").exists());
        recorder.fail("make-dir", kind);
        assert_eq!(driver.create_dir(&dir("d/e")), Err(DiskError::NoSpace));
    }
}

#[test]
fn no_space_at_a_write_leaves_a_prefix_and_makes_no_sync() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    recorder.fail("write", ErrorKind::StorageFull);
    assert_eq!(
        driver.create(&file("d", "b"), b"abcd", Durability::Synced),
        Err(DiskError::NoSpace)
    );
    assert_eq!(std::fs::read(scratch.at("d/b")).unwrap(), b"ab");
    assert_eq!(recorder.take(), ["entry 0 d", "create-file 2 b", "write 4"]);
    // The caller's cleanup, and the same name again.
    driver.remove(&file("d", "b")).unwrap();
    put(&driver, &file("d", "b"), b"abcd");
}

#[test]
fn a_failed_file_sync_is_reported_and_not_tried_again() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    // A full volume first seen by the sync is a failed sync too.
    for (kind, entry) in [(ErrorKind::Other, "b"), (ErrorKind::StorageFull, "c")] {
        recorder.fail("sync-file", kind);
        assert_eq!(
            driver.create(&file("d", entry), b"x", Durability::Synced),
            Err(io(DiskOp::Sync))
        );
        let create = format!("create-file 2 {entry}");
        assert_eq!(
            recorder.take(),
            ["entry 0 d", &create, "write 1", "sync-file created"]
        );
    }
}

#[test]
fn a_failed_directory_sync_is_reported_and_not_tried_again() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    recorder.fail("sync-dir", ErrorKind::StorageFull);
    assert_eq!(driver.sync_dir(&dir("d")), Err(io(DiskOp::SyncDir)));
    assert_eq!(recorder.take(), ["entry 0 d", "sync-dir 2"]);
}

#[test]
fn each_failed_call_names_its_step() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    driver.create_dir(&dir("d/e")).unwrap();
    let path = file("d", "a");
    let read = |range| driver.read(&path, range).map(|_| ());
    let whole = || read(ReadRange::Whole { max: 9 });
    let part = || read(ReadRange::Part { offset: 0, len: 2 });
    let create = |entry| driver.create(&file("d", entry), b"x", Durability::Synced);
    let cases: [(&str, DiskOp, Run<'_>); 12] = [
        ("open-file", DiskOp::Read, &whole),
        ("file-status", DiskOp::Read, &whole),
        ("read", DiskOp::Read, &whole),
        ("read", DiskOp::Read, &part),
        ("create-file", DiskOp::Create, &|| create("b")),
        ("write", DiskOp::Write, &|| create("c")),
        ("make-dir", DiskOp::CreateDir, &|| {
            driver.create_dir(&dir("d/f"))
        }),
        ("rename", DiskOp::Rename, &|| {
            driver.rename(&dir("d"), &name("a"), &name("g"))
        }),
        ("remove-file", DiskOp::Remove, &|| driver.remove(&path)),
        ("remove-dir", DiskOp::RemoveDir, &|| {
            driver.remove_dir(&dir("d/e"))
        }),
        ("entries", DiskOp::List, &|| {
            driver.list(&dir("d"), None, 9).map(|_| ())
        }),
        ("entry", DiskOp::SyncDir, &|| driver.sync_dir(&dir("d"))),
    ];
    for (call, op, run) in cases {
        recorder.fail(call, ErrorKind::Other);
        assert_eq!(run(), Err(io(op)), "{call}");
    }
}

#[test]
fn a_file_that_changes_during_a_read_gives_no_short_or_long_result() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    let path = file("d", "a");
    let rewrite = |bytes: &'static [u8]| {
        let at = scratch.at("d/a");
        recorder.before("read", move || std::fs::write(at, bytes).unwrap());
    };
    rewrite(b"a");
    assert_eq!(
        driver.read(&path, ReadRange::Part { offset: 0, len: 3 }),
        Err(io(DiskOp::Read))
    );
    rewrite(b"abcdef");
    assert_eq!(
        driver.read(&path, ReadRange::Whole { max: 4 }),
        Err(DiskError::TooLarge)
    );
}

#[test]
fn a_failed_space_query_is_an_error_and_never_a_number() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    recorder.fail("available", ErrorKind::Other);
    assert_eq!(driver.space(), Err(io(DiskOp::Space)));
    // The root's own handle is asked, each time.
    assert_eq!(driver.space(), Ok(Space { available: 1000 }));
    assert_eq!(recorder.take(), ["available 0", "available 0"]);
}
