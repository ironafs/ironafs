// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The state directory's one real volume (seams and scheduling
//! specification, 5.5, point 10, and 10.5, point 1). What needs a small volume
//! is ignored where none is mounted.

use std::fs;
use std::path::Path;

use ironafs_cache::{Disk, DiskError, DiskOp, ReadRange, RootWriter};

use super::root::{A, TEMP, replace, temp};
use super::{Scratch, StdHost, dir, file, put};
use crate::driver::Driver;

/// The path of an empty volume of one mebibyte, for one test at a time, that
/// nothing else writes to. On Linux it is a tmpfs mounted with a limit of 64
/// inodes, or its creations find no limit.
const VOLUME: &str = "IRONAFS_DISK_TEST_VOLUME";

/// More bytes than the volume has.
const TOO_MANY: usize = 2 << 20;

fn on_the_volume() -> Scratch {
    Scratch::under(Path::new(&std::env::var(VOLUME).unwrap()))
}

#[test]
#[ignore = "needs an empty volume of one mebibyte at IRONAFS_DISK_TEST_VOLUME: run on a configured machine"]
fn a_full_volume_is_no_space_and_leaves_a_prefix() {
    let scratch = on_the_volume();
    let driver = scratch.driver();
    driver.create_dir(&dir("d")).unwrap();
    put(&driver, &file("d", "kept"), b"kept");
    let bytes = vec![7_u8; TOO_MANY];
    assert_eq!(
        driver.create(&file("d", "big"), &bytes),
        Err(DiskError::NoSpace)
    );
    let left = fs::read(scratch.at("d/big")).unwrap();
    assert!(left.len() < bytes.len());
    assert!(bytes.starts_with(&left));
    // What was there is untouched, and the caller's cleanup makes room.
    let whole = ReadRange::Whole { max: 9 };
    assert_eq!(driver.read(&file("d", "kept"), whole), Ok(b"kept".to_vec()));
    driver.remove(&file("d", "big")).unwrap();
    put(&driver, &file("d", "again"), b"x");
}

#[test]
#[ignore = "needs an empty volume of one mebibyte at IRONAFS_DISK_TEST_VOLUME: run on a configured machine"]
fn a_full_volume_keeps_the_record_and_the_removal_makes_room() {
    let scratch = on_the_volume();
    let (_driver, mut root, _) = scratch.recorded_root();
    root.replace_root(replace(), b"old").unwrap();
    let bytes = vec![7_u8; TOO_MANY];
    let replaced = root.replace_root(replace(), &bytes);
    assert_eq!(replaced, Err(DiskError::NoSpace));
    assert_eq!(fs::read(scratch.root().join(A)).unwrap(), b"old");
    let left = fs::read(scratch.root().join(TEMP)).unwrap();
    assert!(left.len() < bytes.len());
    assert!(bytes.starts_with(&left));
    root.remove_root(temp()).unwrap();
    root.replace_root(replace(), b"new").unwrap();
    assert_eq!(fs::read(scratch.root().join(A)).unwrap(), b"new");
}

#[test]
#[ignore = "needs an empty volume of one mebibyte at IRONAFS_DISK_TEST_VOLUME: run on a configured machine"]
fn a_volume_without_room_for_an_entry_is_no_space_and_leaves_none() {
    let scratch = on_the_volume();
    let (driver, mut root, _) = scratch.recorded_root();
    driver.create_dir(&dir("d")).unwrap();
    root.replace_root(replace(), b"old").unwrap();
    // All bytes first: some filesystems keep entries among them.
    let bytes = vec![7_u8; TOO_MANY];
    let big = driver.create(&file("d", "big"), &bytes);
    assert_eq!(big, Err(DiskError::NoSpace));
    let refused = (0..100_000).find_map(|index| {
        let path = file("d", &format!("e{index}"));
        let error = driver.create(&path, b"").err()?;
        Some((index, error))
    });
    let (index, error) = refused.expect("the volume takes entries without end");
    assert_eq!(error, DiskError::NoSpace);
    let absent = file("d", &format!("e{index}"));
    assert_eq!(driver.remove(&absent), Err(DiskError::NotFound));
    assert_eq!(driver.create_dir(&dir("d/f")), Err(DiskError::NoSpace));
    assert!(!scratch.at("d/f").exists());
    let replaced = root.replace_root(replace(), b"new");
    assert_eq!(replaced, Err(DiskError::NoSpace));
    assert_eq!(root.remove_root(temp()), Err(DiskError::NotFound));
    let record = scratch.root().join(A);
    assert_eq!(fs::read(&record).unwrap(), b"old");
    // The caller makes room, and the same names can be used again.
    driver.remove(&file("d", "big")).unwrap();
    for index in 0..index {
        driver.remove(&file("d", &format!("e{index}"))).unwrap();
    }
    put(&driver, &absent, b"x");
    root.replace_root(replace(), b"new").unwrap();
    assert_eq!(fs::read(&record).unwrap(), b"new");
}

#[test]
#[ignore = "needs an empty volume of one mebibyte at IRONAFS_DISK_TEST_VOLUME, in the directory clean of a directory only this account can use: run on a configured machine"]
fn a_volume_mounted_in_the_state_directory_is_not_used() {
    let mounted = std::env::var(VOLUME).unwrap();
    let mounted = Path::new(&mounted);
    let state = mounted.parent().unwrap().parent().unwrap();
    let (driver, _root) = Driver::open(StdHost, state).unwrap();
    let name = mounted.file_name().unwrap().to_str().unwrap();
    let op = DiskOp::Create;
    assert_eq!(
        driver.create(&file(name, "a"), b"x"),
        Err(DiskError::Io { op })
    );
    assert!(!mounted.join("a").exists());
}
