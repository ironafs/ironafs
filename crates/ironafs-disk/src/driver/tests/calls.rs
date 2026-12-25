// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The exact file calls of the plans (seams and scheduling specification,
//! 5.5, points 3 and 6). A step missing, added or on another handle changes
//! the list.

use ironafs_cache::{Disk, DiskError, ReadRange, RootRecord, RootWriter};

use super::root::{A, TEMP, replace, temp};
use super::{Scratch, WHOLE, dir, file, name, put};

#[test]
fn durable_replace_syncs_the_file_then_renames_then_syncs_the_root() {
    let scratch = Scratch::new();
    let (_driver, mut root, recorder) = scratch.recorded_root();
    root.create_root(temp(), b"record").unwrap();
    root.rename_root(replace()).unwrap();
    root.sync_root().unwrap();
    assert_eq!(
        recorder.take(),
        [
            &format!("create-file state {TEMP}"),
            "write 0 6",
            "sync-file 0",
            &format!("entry state {TEMP}"),
            &format!("entry state {A}"),
            &format!("rename state {TEMP} {A}"),
            // The root is not opened again: `state` is the construction's.
            "sync-dir state",
        ]
    );
    assert_eq!(std::fs::read(scratch.root().join(A)).unwrap(), b"record");
}

#[test]
fn durable_removal_removes_then_syncs_the_root() {
    let scratch = Scratch::new();
    let (_driver, mut root, recorder) = scratch.recorded_root();
    root.create_root(temp(), b"x").unwrap();
    recorder.take();
    root.remove_root(temp()).unwrap();
    root.sync_root().unwrap();
    assert_eq!(
        recorder.take(),
        [
            &format!("entry state {TEMP}"),
            &format!("remove-file state {TEMP}"),
            "sync-dir state",
        ]
    );
}

#[test]
fn a_clean_chunk_is_written_and_renamed_without_a_sync() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    recorder.take();
    put(&driver, &file("d", "tmp"), b"x");
    driver.rename(&dir("d"), &name("tmp"), &name("a")).unwrap();
    let walk = [
        "entry state clean",
        "open-dir state clean",
        "dir-status clean",
        "entry clean d",
        "open-dir clean d",
        "dir-status d",
    ];
    let create = ["create-file d tmp", "write 0 1"];
    let rename = ["entry d tmp", "entry d a", "rename d tmp a"];
    let expected = [&walk[..], &create, &walk, &rename].concat();
    assert_eq!(recorder.take(), expected);
}

#[test]
fn every_call_closes_what_it_opened() {
    let scratch = Scratch::new();
    let (driver, mut root, recorder) = scratch.recorded_root();
    let path = file("d/e", "a");
    let whole = |disk: &dyn Disk| disk.read(&path, WHOLE).map(|_| ());
    // The root's handle alone, and never the parent's.
    let only_root = |what: &str| assert_eq!(recorder.open_dirs(), 1, "{what}");
    only_root("construction");
    driver.create_dir(&dir("d")).unwrap();
    driver.create_dir(&dir("d/e")).unwrap();
    only_root("create_dir");
    put(&driver, &path, b"x");
    only_root("create");
    whole(&driver).unwrap();
    only_root("read");
    driver.rename(&dir("d/e"), &name("a"), &name("b")).unwrap();
    only_root("rename");
    assert_eq!(whole(&driver), Err(DiskError::NotFound));
    only_root("a failed read");
    driver.list(Some(&dir("d/e")), None, 9).unwrap();
    driver.list(None, None, 9).unwrap();
    only_root("list");
    driver.remove(&file("d/e", "b")).unwrap();
    only_root("remove");
    driver.remove_dir(&dir("d/e")).unwrap();
    only_root("remove_dir");
    root.create_root(temp(), b"x").unwrap();
    root.rename_root(replace()).unwrap();
    root.sync_root().unwrap();
    driver
        .read_root(RootRecord::GenerationA, ReadRange::Whole { max: 1 })
        .unwrap();
    only_root("the root's calls");
}
