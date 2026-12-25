// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! One handle per directory, for as long as the directory is there (seams
//! and scheduling specification, 5.5, point 3): a sync never goes through a
//! handle opened after a change in the directory.
//!
//! The concurrent cases run the second caller's calls at the one point
//! where they could do harm: just after the first caller's change took
//! effect, before its call returns.

use std::io::ErrorKind;
use std::sync::Arc;

use ironafs_cache::{Disk, DiskError, DiskOp, Durability};

use super::{Recorder, Scratch, dir, file, name, put};
use crate::driver::{Driver, MAX_HELD};

/// Makes a file under a temporary name in `parent` and renames it.
fn replace(driver: &impl Disk, parent: &str) {
    let path = file(parent, "tmp");
    driver.create(&path, b"record", Durability::Synced).unwrap();
    let parent = dir(parent);
    driver.rename(&parent, &name("tmp"), &name("a")).unwrap();
}

/// The number of the handle the one `call` in `calls` was made on.
#[track_caller]
fn handle(calls: &[String], call: &str) -> String {
    let mut on = calls
        .iter()
        .filter_map(|line| line.strip_prefix(call)?.split(' ').nth(1));
    let (Some(number), None) = (on.next(), on.next()) else {
        panic!("not one {call} in {calls:?}");
    };
    number.to_owned()
}

/// Asserts that a sync of `parent` goes through the handle the one rename
/// since the last look was made on.
#[track_caller]
fn assert_syncs_the_renames_handle(driver: &Driver<Recorder>, recorder: &Recorder, parent: &str) {
    let renamed = handle(&recorder.take(), "rename");
    driver.sync_dir(&dir(parent)).unwrap();
    assert_eq!(handle(&recorder.take(), "sync-dir"), renamed);
}

#[test]
fn every_sync_of_a_directory_uses_its_one_handle() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    driver.create_dir(&dir("d/e")).unwrap();
    for _ in 0..3 {
        driver.sync_dir(&dir("d")).unwrap();
        driver.sync_dir(&dir("d/e")).unwrap();
    }
    let calls = recorder.take();
    let count = |wanted: &str| calls.iter().filter(|call| *call == wanted).count();
    assert_eq!((count("open-dir 0 d"), count("sync-dir 2")), (1, 3));
    assert_eq!((count("open-dir 2 e"), count("sync-dir 3")), (1, 3));
}

#[test]
fn a_directory_made_again_gets_a_new_handle() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    driver.sync_dir(&dir("d")).unwrap();
    driver.remove_dir(&dir("d")).unwrap();
    driver.create_dir(&dir("d")).unwrap();
    recorder.take();
    driver.sync_dir(&dir("d")).unwrap();
    assert_eq!(
        recorder.take(),
        ["entry 0 d", "open-dir 0 d", "dir-status 3", "sync-dir 3"]
    );
}

#[test]
fn a_change_during_the_directorys_creation_keeps_its_handle() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    let driver = Arc::new(driver);
    let other = Arc::clone(&driver);
    recorder.after("make-dir", move || replace(&*other, "d"));
    driver.create_dir(&dir("d")).unwrap();
    assert_syncs_the_renames_handle(&driver, &recorder, "d");
}

#[test]
fn a_late_removal_keeps_the_handle_on_the_directory_made_since() {
    for held_before in [false, true] {
        let scratch = Scratch::new();
        let (driver, recorder) = scratch.recorded();
        driver.create_dir(&dir("d")).unwrap();
        if held_before {
            driver.sync_dir(&dir("d")).unwrap();
            recorder.take();
        }
        let driver = Arc::new(driver);
        let other = Arc::clone(&driver);
        recorder.after("remove-dir", move || {
            other.create_dir(&dir("d")).unwrap();
            replace(&*other, "d");
        });
        driver.remove_dir(&dir("d")).unwrap();
        assert_syncs_the_renames_handle(&driver, &recorder, "d");
    }
}

#[test]
fn a_late_removal_below_a_directory_made_again_keeps_the_new_handle() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    driver.create_dir(&dir("d/e")).unwrap();
    driver.sync_dir(&dir("d/e")).unwrap();
    recorder.take();
    let driver = Arc::new(driver);
    let other = Arc::clone(&driver);
    // The late caller still has the old `d` in hand, where `e` is gone.
    recorder.after("remove-dir", move || {
        other.remove_dir(&dir("d")).unwrap();
        other.create_dir(&dir("d")).unwrap();
        other.create_dir(&dir("d/e")).unwrap();
        replace(&*other, "d/e");
    });
    driver.remove_dir(&dir("d/e")).unwrap();
    assert_syncs_the_renames_handle(&driver, &recorder, "d/e");
}

#[test]
fn a_failed_sync_keeps_the_handle() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    replace(&driver, "d");
    recorder.fail("sync-dir", ErrorKind::Other);
    let op = DiskOp::SyncDir;
    assert_eq!(driver.sync_dir(&dir("d")), Err(DiskError::Io { op }));
    let before = handle(&recorder.take(), "sync-dir");
    // Neither a refused creation nor a refused removal of the directory
    // ends it.
    assert_eq!(driver.create_dir(&dir("d")), Err(DiskError::Exists));
    assert_eq!(driver.remove_dir(&dir("d")), Err(DiskError::NotEmpty));
    recorder.fail("make-dir", ErrorKind::Other);
    driver.create_dir(&dir("d")).unwrap_err();
    recorder.fail("remove-dir", ErrorKind::Other);
    driver.remove_dir(&dir("d")).unwrap_err();
    recorder.take();
    driver.sync_dir(&dir("d")).unwrap();
    assert_eq!(handle(&recorder.take(), "sync-dir"), before);
}

#[test]
fn a_directory_is_usable_after_changes_wrongly_reported_as_failed() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    driver.sync_dir(&dir("d")).unwrap();
    recorder.uncertain("remove-dir", ErrorKind::Other);
    let op = DiskOp::RemoveDir;
    assert_eq!(driver.remove_dir(&dir("d")), Err(DiskError::Io { op }));
    recorder.uncertain("make-dir", ErrorKind::Other);
    let op = DiskOp::CreateDir;
    assert_eq!(driver.create_dir(&dir("d")), Err(DiskError::Io { op }));
    assert_eq!(driver.create_dir(&dir("d")), Err(DiskError::Exists));
    replace(&driver, "d");
    driver.sync_dir(&dir("d")).unwrap();
}

#[test]
fn a_directory_past_the_bound_is_refused_and_none_is_dropped() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    let numbered = |number: usize| format!("d{number}");
    for number in 0..=MAX_HELD {
        driver.create_dir(&dir(&numbered(number))).unwrap();
    }
    for number in 0..MAX_HELD {
        driver.sync_dir(&dir(&numbered(number))).unwrap();
    }
    let last = numbered(MAX_HELD);
    let op = DiskOp::SyncDir;
    assert_eq!(driver.sync_dir(&dir(&last)), Err(DiskError::Io { op }));
    recorder.take();
    driver.sync_dir(&dir("d0")).unwrap();
    assert_eq!(recorder.take(), ["entry 0 d0", "sync-dir 2"]);
    // A removed directory makes room.
    driver.remove_dir(&dir("d1")).unwrap();
    put(&driver, &file(&last, "a"), b"x");
}
