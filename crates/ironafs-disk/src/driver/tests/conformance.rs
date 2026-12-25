// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each call returns (seams and scheduling specification, 5.5, point
//! 1, and the cases of 10.5, point 1), on a real directory.

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use ironafs_cache::{Disk, DiskError, DiskOp, EntryKind, ReadRange, RootWriter};

use super::failures::io;
use super::root::{A, replace};
use super::{SET_GROUP_ID, Scratch, StdHost, WHOLE, dir, file, make_pipe, name, put, with_dir};
use crate::driver::Driver;

#[test]
fn create_is_exclusive_and_never_replaces() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    let path = file("d", "a");
    driver.create(&path, b"one").unwrap();
    assert_eq!(driver.create(&path, b"two"), Err(DiskError::Exists));
    assert_eq!(driver.read(&path, WHOLE), Ok(b"one".to_vec()));
}

#[test]
fn create_dir_is_exclusive() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    assert_eq!(driver.create_dir(&dir("d")), Err(DiskError::Exists));
    put(&driver, &file("d", "a"), b"");
    assert_eq!(driver.create_dir(&dir("d/a")), Err(DiskError::Exists));
}

/// The mode of the entry at `path`, its set-id and sticky bits included.
fn mode(path: PathBuf) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o7777
}

/// Asserts that what each creating call makes in `d` and in the root is for
/// the owner only. A directory can take the set-group-id bit from its
/// parent: it opens nothing, as the group has no right to it.
fn assert_owner_only(scratch: &Scratch, driver: &impl Disk, mut root: impl RootWriter) {
    driver.create_dir(&dir("d/e")).unwrap();
    put(driver, &file("d", "a"), b"x");
    root.replace_root(replace(), b"x").unwrap();
    assert_eq!(mode(scratch.at("d/e")) & !SET_GROUP_ID, 0o700);
    assert_eq!(mode(scratch.at("d/a")), 0o600);
    assert_eq!(mode(scratch.root().join(A)), 0o600);
}

#[test]
fn what_is_created_is_for_the_owner_only() {
    let scratch = Scratch::new();
    let (driver, root, _) = scratch.recorded_root();
    driver.create_dir(&dir("d")).unwrap();
    assert_eq!(mode(scratch.at("d")) & !SET_GROUP_ID, 0o700);
    assert_eq!(mode(scratch.at("")) & !SET_GROUP_ID, 0o700);
    assert_owner_only(&scratch, &driver, root);
}

#[test]
fn a_parent_that_passes_its_group_on_opens_nothing() {
    let scratch = Scratch::new();
    let pass_on = |at| fs::set_permissions(at, Permissions::from_mode(0o2700)).unwrap();
    pass_on(scratch.root());
    let (driver, mut root) = Driver::open(StdHost, &scratch.root()).unwrap();
    root.make_clean().unwrap();
    assert_eq!(mode(scratch.at("")) & !SET_GROUP_ID, 0o700);
    driver.create_dir(&dir("d")).unwrap();
    pass_on(scratch.at("d"));
    assert_owner_only(&scratch, &driver, root);
}

/// Runs the two tests above again in a process whose default rights are the
/// widest: a mode that asks for too much passes under a narrower one.
#[test]
#[expect(
    clippy::disallowed_types,
    reason = "rule 7: the default rights are the whole process's, so only another process can \
              have others; the child's clock and randomness are not inputs to any assertion"
)]
fn the_widest_default_rights_open_nothing() {
    let ran = std::process::Command::new("sh")
        .args(["-c", "umask 000 && exec \"$0\" --exact \"$@\""])
        .arg(std::env::current_exe().unwrap())
        .args([
            "driver::tests::conformance::what_is_created_is_for_the_owner_only",
            "driver::tests::conformance::a_parent_that_passes_its_group_on_opens_nothing",
        ])
        .output()
        .unwrap();
    let told = String::from_utf8_lossy(&ran.stdout);
    assert!(ran.status.success(), "{told}");
    assert!(told.contains("2 passed"), "{told}");
}

#[test]
fn a_missing_parent_fails_a_creation_as_its_own_step() {
    let scratch = Scratch::new();
    let driver = scratch.driver();
    assert_eq!(
        driver.create(&file("d", "a"), b""),
        Err(DiskError::Io { op: DiskOp::Create })
    );
    let op = DiskOp::CreateDir;
    assert_eq!(driver.create_dir(&dir("d/e")), Err(DiskError::Io { op }));
}

#[test]
fn rename_replaces_within_the_directory() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    put(&driver, &file("d", "tmp"), b"new");
    put(&driver, &file("d", "a"), b"old");
    driver.rename(&dir("d"), &name("tmp"), &name("a")).unwrap();
    assert_eq!(driver.read(&file("d", "a"), WHOLE), Ok(b"new".to_vec()));
    assert_eq!(
        driver.read(&file("d", "tmp"), WHOLE),
        Err(DiskError::NotFound)
    );
}

#[test]
fn rename_refuses_a_directory_under_either_name() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    // Two empty directories: the system's own rename would replace one.
    driver.create_dir(&dir("d/e")).unwrap();
    driver.create_dir(&dir("d/f")).unwrap();
    put(&driver, &file("d", "a"), b"x");
    for (from, to) in [("e", "f"), ("e", "a"), ("a", "e"), ("e", "new")] {
        assert_eq!(
            driver.rename(&dir("d"), &name(from), &name(to)),
            Err(DiskError::IsDir),
            "{from} to {to}"
        );
    }
}

#[test]
fn remove_takes_a_file_and_remove_dir_an_empty_directory() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    driver.create_dir(&dir("d/e")).unwrap();
    put(&driver, &file("d/e", "a"), b"x");
    assert_eq!(driver.remove(&file("d", "e")), Err(DiskError::IsDir));
    assert_eq!(driver.remove_dir(&dir("d/e")), Err(DiskError::NotEmpty));
    let op = DiskOp::RemoveDir;
    assert_eq!(driver.remove_dir(&dir("d/e/a")), Err(DiskError::Io { op }));
    driver.remove(&file("d/e", "a")).unwrap();
    driver.remove_dir(&dir("d/e")).unwrap();
    assert!(!scratch.at("d/e").exists());
}

#[test]
fn a_missing_entry_is_not_found() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    let missing = Err(DiskError::NotFound);
    for parent in ["d", "gone", "d/gone"] {
        assert_eq!(driver.read(&file(parent, "a"), WHOLE).map(|_| ()), missing);
        assert_eq!(driver.remove(&file(parent, "a")), missing);
        assert_eq!(driver.rename(&dir(parent), &name("a"), &name("b")), missing);
    }
    assert_eq!(driver.remove_dir(&dir("gone")), missing);
    assert_eq!(
        driver.list(Some(&dir("gone")), None, 9).map(|_| ()),
        missing
    );
}

/// Reads a part of the file `d/a`.
fn read_part(driver: &impl Disk, offset: u64, len: u64) -> Result<Vec<u8>, DiskError> {
    driver.read(&file("d", "a"), ReadRange::Part { offset, len })
}

#[test]
fn part_inside_is_exact() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    let bytes: Vec<u8> = (0..8192_u32).map(|at| at.to_le_bytes()[0]).collect();
    put(&driver, &file("d", "a"), &bytes);
    let part = |offset, len| read_part(&driver, offset, len);
    assert_eq!(part(0, 4096), Ok(bytes[..4096].to_vec()));
    assert_eq!(part(100, 50), Ok(bytes[100..150].to_vec()));
    assert_eq!(part(4097, 4095), Ok(bytes[4097..].to_vec()));
}

#[test]
fn part_past_end() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    put(&driver, &file("d", "a"), b"abcdef");
    let part = |offset, len| read_part(&driver, offset, len);
    assert_eq!(part(4, 9), Ok(b"ef".to_vec()));
    assert_eq!(part(6, 1), Ok(Vec::new()));
    assert_eq!(part(u64::MAX, 0), Ok(Vec::new()));
    assert_eq!(part(u64::MAX, 1), Err(DiskError::TooLarge));
}

#[test]
fn whole_over_max() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    let path = file("d", "a");
    put(&driver, &path, b"abcdef");
    let whole = |max| driver.read(&path, ReadRange::Whole { max });
    assert_eq!(whole(5), Err(DiskError::TooLarge));
    assert_eq!(whole(6), Ok(b"abcdef".to_vec()));
    assert_eq!(whole(u64::MAX), Ok(b"abcdef".to_vec()));
}

#[test]
fn read_refuses_what_is_not_a_file() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    driver.create_dir(&dir("d/e")).unwrap();
    assert_eq!(driver.read(&file("d", "e"), WHOLE), Err(DiskError::IsDir));
    // A file where a directory is needed.
    put(&driver, &file("d", "a"), b"x");
    assert_eq!(
        driver.read(&file("d/a", "b"), WHOLE),
        Err(DiskError::Io { op: DiskOp::Read })
    );
}

#[test]
fn a_pipe_is_never_opened_and_lists_as_other() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    make_pipe(&scratch.at("d/p"));
    put(&driver, &file("d", "a"), b"x");
    let path = file("d", "p");
    assert_eq!(driver.read(&path, WHOLE).map(|_| ()), Err(io(DiskOp::Read)));
    // As a directory of the path.
    let below = driver.read(&file("d/p", "b"), WHOLE).map(|_| ());
    assert_eq!(below, Err(io(DiskOp::Read)));
    assert_eq!(driver.create(&path, b""), Err(DiskError::Exists));
    assert_eq!(driver.remove(&path), Err(io(DiskOp::Remove)));
    assert_eq!(driver.remove_dir(&dir("d/p")), Err(io(DiskOp::RemoveDir)));
    for (from, to) in [("p", "a"), ("a", "p")] {
        let renamed = driver.rename(&dir("d"), &name(from), &name(to));
        assert_eq!(renamed, Err(io(DiskOp::Rename)));
    }
    let listed = driver.list(Some(&dir("d")), Some(&name("a")), 9);
    assert_eq!(listed, Ok(vec![(name("p"), EntryKind::Other)]));
}

#[test]
fn list_without_a_directory_is_of_the_clean_trees_top() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    fs::write(scratch.root().join("beside"), b"").unwrap();
    let listed = driver.list(None, None, 9);
    assert_eq!(listed, Ok(vec![(name("d"), EntryKind::Dir)]));
}

#[test]
fn list_pages_in_byte_order_to_the_end() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    assert_eq!(driver.list(Some(&dir("d")), None, 9), Ok(Vec::new()));
    for entry in ["b", "a-1", "a.1", "10", "9", "a_1"] {
        put(&driver, &file("d", entry), b"");
    }
    driver.create_dir(&dir("d/c")).unwrap();
    let mut listed = Vec::new();
    let mut after = None;
    loop {
        let page = driver.list(Some(&dir("d")), after.as_ref(), 3).unwrap();
        assert!(page.len() <= 3);
        let Some((last, _)) = page.last() else { break };
        after = Some(last.clone());
        listed.extend(page);
    }
    let file = EntryKind::File;
    let expected = [
        ("10", file),
        ("9", file),
        ("a-1", file),
        ("a.1", file),
        ("a_1", file),
        ("b", file),
        ("c", EntryKind::Dir),
    ]
    .map(|(entry, kind)| (name(entry), kind));
    assert_eq!(listed, expected);
    assert_eq!(driver.list(Some(&dir("d")), None, 0), Ok(Vec::new()));
}

#[test]
fn list_leaves_out_and_counts_a_name_the_interface_cannot_hold() {
    use std::os::unix::ffi::OsStringExt;

    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    for entry in ["CACHEDIR.TAG", "a", "b", "with space"] {
        fs::write(scratch.at("d").join(entry), b"").unwrap();
    }
    let (a, b) = ((name("a"), EntryKind::File), (name("b"), EntryKind::File));
    assert_eq!(driver.unlisted(), 0);
    assert_eq!(driver.list(Some(&dir("d")), None, 1), Ok(vec![a]));
    assert_eq!(driver.unlisted(), 2);
    // The later pages of one listing count nothing again.
    assert_eq!(
        driver.list(Some(&dir("d")), Some(&name("a")), 1),
        Ok(vec![b])
    );
    assert_eq!(driver.unlisted(), 2);
    driver.remove(&file("d", "a")).unwrap();
    driver.remove(&file("d", "b")).unwrap();
    // Not every filesystem takes a name that is not text.
    recorder.list_also(std::ffi::OsString::from_vec(vec![0xff]));
    assert_eq!(driver.list(Some(&dir("d")), None, 9), Ok(Vec::new()));
    assert_eq!(driver.unlisted(), 5);
    // What was left out still keeps the directory from being removed.
    assert_eq!(driver.remove_dir(&dir("d")), Err(DiskError::NotEmpty));
}
