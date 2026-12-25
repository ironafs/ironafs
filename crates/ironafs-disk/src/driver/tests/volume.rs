// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The state directory's one real volume (seams and
//! scheduling specification, 5.5, point 10, and 10.5, point 1), on Linux.
//! What needs a small volume is ignored where none is mounted.

use std::path::Path;

use ironafs_cache::{Disk, DiskError, DiskOp, ReadRange};

use super::{Scratch, StdHost, dir, file, put};
use crate::driver::Driver;

/// The path of an empty tmpfs of one mebibyte that nothing else writes to.
const TMPFS: &str = "IRONAFS_DISK_TEST_TMPFS";

#[test]
#[ignore = "needs an empty tmpfs of one mebibyte at IRONAFS_DISK_TEST_TMPFS: run on a configured Linux machine"]
fn a_full_volume_is_no_space_and_leaves_a_prefix() {
    let scratch = Scratch::under(Path::new(&std::env::var(TMPFS).unwrap()));
    let driver = scratch.driver();
    driver.create_dir(&dir("d")).unwrap();
    put(&driver, &file("d", "kept"), b"kept");
    let bytes = vec![7_u8; 2 << 20];
    assert_eq!(
        driver.create(&file("d", "big"), &bytes),
        Err(DiskError::NoSpace)
    );
    let left = std::fs::read(scratch.at("d/big")).unwrap();
    assert!(left.len() < bytes.len());
    assert!(bytes.starts_with(&left));
    // What was there is untouched, and the caller's cleanup makes room.
    let whole = ReadRange::Whole { max: 9 };
    assert_eq!(driver.read(&file("d", "kept"), whole), Ok(b"kept".to_vec()));
    driver.remove(&file("d", "big")).unwrap();
    put(&driver, &file("d", "again"), b"x");
}

#[test]
#[ignore = "needs an empty tmpfs of one mebibyte at IRONAFS_DISK_TEST_TMPFS, in the directory clean of a directory only this account can use: run on a configured Linux machine"]
fn a_volume_mounted_in_the_state_directory_is_not_used() {
    let mounted = std::env::var(TMPFS).unwrap();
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
