// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The exact file calls of the durable write and the durable removal
//! (seams and scheduling specification, 5.5, points 3 and 6). A step
//! missing, added or on another handle changes the list.

use ironafs_cache::{Disk, Durability};

use super::{Scratch, dir, file, name, put};

#[test]
fn durable_replace_syncs_the_file_then_renames_then_syncs_the_held_directory() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    assert_eq!(recorder.take(), ["make-dir 0 d"]);

    driver
        .create(&file("d", "tmp"), b"record", Durability::Synced)
        .unwrap();
    driver.rename(&dir("d"), &name("tmp"), &name("a")).unwrap();
    driver.sync_dir(&dir("d")).unwrap();
    assert_eq!(
        recorder.take(),
        [
            // The directory's handle is open before the first change in it.
            "entry 0 d",
            "open-dir 0 d",
            "dir-status 2",
            "create-file 2 tmp",
            "write 6",
            "sync-file created",
            "entry 0 d",
            "entry 2 tmp",
            "entry 2 a",
            "rename 2 tmp a",
            "entry 0 d",
            "sync-dir 2",
        ]
    );
    assert_eq!(std::fs::read(scratch.at("d/a")).unwrap(), b"record");
}

#[test]
fn durable_removal_removes_then_syncs_the_held_directory() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    put(&driver, &file("d", "a"), b"x");
    recorder.take();
    driver.remove(&file("d", "a")).unwrap();
    driver.sync_dir(&dir("d")).unwrap();
    assert_eq!(
        recorder.take(),
        [
            "entry 0 d",
            "entry 2 a",
            "remove-file 2 a",
            "entry 0 d",
            "sync-dir 2",
        ]
    );
}

#[test]
fn an_unsynced_create_makes_no_sync() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    put(&driver, &file("d", "a"), b"x");
    let calls = recorder.take();
    assert!(calls.contains(&"write 1".to_owned()), "{calls:?}");
    assert!(
        !calls.iter().any(|call| call.starts_with("sync")),
        "{calls:?}"
    );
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
