// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A path never leaves the state directory (seams and scheduling
//! specification, 5.5, point 2): a link is refused at every component by
//! every call, and an entry exchanged during a call or on another volume is
//! not used. The tests' host follows a link in an open; where a case needs
//! the refusal of a production host, the call is made to fail.

use std::fs;
use std::os::unix::fs::symlink;

use ironafs_cache::{Disk, DiskError, DiskOp, EntryKind};

use super::failures::io;
use super::{Scratch, WHOLE, dir, file, name, put, with_dir};

/// Renames in the directory `d`.
fn rename(driver: &impl Disk, from: &str, to: &str) -> Result<(), DiskError> {
    driver.rename(&dir("d"), &name(from), &name(to))
}

/// Asserts how each call refuses an unusable directory on its path.
#[track_caller]
fn assert_all_refuse(driver: &impl Disk, parent: &str, refused: impl Fn(DiskOp) -> DiskError) {
    let path = file(parent, "a");
    let below = dir(&format!("{parent}/new"));
    let parent = dir(parent);
    assert_eq!(driver.create(&path, b""), Err(refused(DiskOp::Create)));
    assert_eq!(driver.read(&path, WHOLE), Err(refused(DiskOp::Read)));
    assert_eq!(driver.create_dir(&below), Err(refused(DiskOp::CreateDir)));
    assert_eq!(driver.remove_dir(&below), Err(refused(DiskOp::RemoveDir)));
    let renamed = driver.rename(&parent, &name("a"), &name("b"));
    assert_eq!(renamed, Err(refused(DiskOp::Rename)));
    assert_eq!(driver.remove(&path), Err(refused(DiskOp::Remove)));
    assert_eq!(
        driver.list(Some(&parent), None, 9),
        Err(refused(DiskOp::List))
    );
}

#[test]
fn a_file_in_place_of_a_directory_fails_each_call_at_its_own_step() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    put(&driver, &file("d", "a"), b"x");
    assert_all_refuse(&driver, "d/a", io);
    assert_all_refuse(&driver, "d/a/e", io);
    assert_eq!(fs::read(scratch.at("d/a")).unwrap(), b"x");
}

#[test]
fn a_link_at_any_directory_component_is_refused_by_every_call() {
    let scratch = Scratch::new();
    let outside = scratch.base.join("outside");
    fs::create_dir_all(outside.join("e")).unwrap();
    fs::write(outside.join("a"), b"secret").unwrap();
    fs::write(outside.join("e/a"), b"secret").unwrap();
    let driver = with_dir(&scratch);
    symlink(&outside, scratch.at("first")).unwrap();
    symlink(&outside, scratch.at("d/second")).unwrap();
    for parent in ["first", "first/e", "d/second", "d/second/e"] {
        assert_all_refuse(&driver, parent, |_| DiskError::IsLink);
    }
    assert_eq!(fs::read(outside.join("a")).unwrap(), b"secret");
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 2);
}

#[test]
fn a_link_in_place_of_the_clean_tree_is_refused() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    let (clean, moved) = (scratch.root().join("clean"), scratch.base.join("moved"));
    fs::rename(&clean, &moved).unwrap();
    symlink(&moved, &clean).unwrap();
    assert_all_refuse(&driver, "d", |_| DiskError::IsLink);
    let top = driver.list(None, None, 9).map(|_| ());
    assert_eq!(top, Err(DiskError::IsLink));
}

#[test]
fn a_link_as_the_named_entry_is_refused_and_left() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    let target = scratch.base.join("target");
    fs::write(&target, b"secret").unwrap();
    put(&driver, &file("d", "a"), b"x");
    for (link, leads_to) in [("live", &target), ("dangling", &scratch.base.join("no"))] {
        symlink(leads_to, scratch.at(&format!("d/{link}"))).unwrap();
        let refused = Err(DiskError::IsLink);
        let path = file("d", link);
        let as_dir = dir(&format!("d/{link}"));
        assert_eq!(driver.read(&path, WHOLE).map(|_| ()), refused);
        assert_eq!(driver.create(&path, b""), refused);
        assert_eq!(driver.create_dir(&as_dir), refused);
        assert_eq!(driver.remove_dir(&as_dir), refused);
        assert_eq!(driver.remove(&path), refused);
        assert_eq!(rename(&driver, link, "b"), refused);
        assert_eq!(rename(&driver, "a", link), refused);
    }
    assert_eq!(fs::read(&target).unwrap(), b"secret");
    assert_eq!(
        driver.list(Some(&dir("d")), None, 9),
        Ok(vec![
            (name("a"), EntryKind::File),
            (name("dangling"), EntryKind::Other),
            (name("live"), EntryKind::Other),
        ])
    );
}

#[test]
fn a_file_exchanged_for_a_link_before_the_open_is_not_read() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    put(&driver, &file("d", "a"), b"x");
    let target = scratch.base.join("target");
    fs::write(&target, b"secret").unwrap();
    let at = scratch.at("d/a");
    recorder.before("open-file", move || {
        fs::remove_file(&at).unwrap();
        symlink(&target, &at).unwrap();
    });
    assert_eq!(
        driver.read(&file("d", "a"), WHOLE),
        Err(DiskError::Io { op: DiskOp::Read })
    );
}

#[test]
fn a_directory_exchanged_for_a_link_before_the_open_is_not_used() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    let outside = scratch.base.join("outside");
    fs::create_dir(&outside).unwrap();
    let (at, target) = (scratch.at("d"), outside.clone());
    recorder.before("open-dir d", move || {
        fs::remove_dir(&at).unwrap();
        symlink(&target, &at).unwrap();
    });
    let path = file("d", "a");
    assert_eq!(
        driver.create(&path, b"x"),
        Err(DiskError::Io { op: DiskOp::Create })
    );
    // Nothing was asked of the wrong handle but what it is.
    assert_eq!(recorder.take().last().unwrap(), "dir-status d");
    // Nor is the wrong handle kept for the next call.
    assert_eq!(driver.create(&path, b"x"), Err(DiskError::IsLink));
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

#[test]
fn a_directory_on_another_volume_is_not_opened() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    driver.create_dir(&dir("d/mounted")).unwrap();
    recorder.elsewhere(&["mounted"]);
    recorder.take();
    assert_eq!(
        driver.create(&file("d/mounted", "a"), b"x"),
        Err(DiskError::Io { op: DiskOp::Create })
    );
    let calls = recorder.take();
    assert_eq!(calls.last().unwrap(), "entry d mounted");
    // Only the handle is on another volume, with the same inode number.
    let opened = recorder.clone();
    recorder.before("open-dir d", move || opened.elsewhere(&["d"]));
    assert_eq!(
        driver.create(&file("d", "a"), b"x"),
        Err(io(DiskOp::Create))
    );
}

#[test]
fn an_open_that_refuses_a_link_says_so_without_a_second_look() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    put(&driver, &file("d", "a"), b"x");
    for (call, last) in [
        ("open-file", "open-file d a"),
        ("open-dir d", "open-dir clean d"),
    ] {
        recorder.link(call);
        recorder.take();
        let read = driver.read(&file("d", "a"), WHOLE).map(|_| ());
        assert_eq!(read, Err(DiskError::IsLink));
        assert_eq!(recorder.take().last().unwrap(), last);
    }
}

#[test]
fn a_directory_exchanged_for_a_link_is_not_removed() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("e")).unwrap();
    let (at, target) = (scratch.at("e"), scratch.base.clone());
    recorder.before("remove-dir", move || {
        fs::remove_dir(&at).unwrap();
        symlink(&target, &at).unwrap();
    });
    // rmdir(2) refuses a link itself, as it does a file.
    let op = DiskOp::RemoveDir;
    assert_eq!(driver.remove_dir(&dir("e")), Err(DiskError::Io { op }));
    assert!(scratch.at("e").is_symlink());
}

#[test]
fn a_file_exchanged_for_a_directory_is_refused_as_one() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    let exchange = |call, at: &str| {
        let at = scratch.at(at);
        recorder.before(call, move || {
            let _ = fs::remove_file(&at);
            fs::create_dir(&at).unwrap();
        });
    };
    for entry in ["a", "b", "c", "r"] {
        put(&driver, &file("d", entry), b"x");
    }
    exchange("open-file", "d/r");
    let read = driver.read(&file("d", "r"), WHOLE).map(|_| ());
    assert_eq!(read, Err(DiskError::IsDir));
    exchange("remove-file", "d/a");
    // unlink(2): POSIX has another error for it than Linux, and that one has
    // other causes too.
    let refused = if cfg!(target_os = "linux") {
        DiskError::IsDir
    } else {
        DiskError::Io { op: DiskOp::Remove }
    };
    assert_eq!(driver.remove(&file("d", "a")), Err(refused));
    // The name replaced, then the name renamed.
    exchange("rename", "d/new");
    assert_eq!(rename(&driver, "b", "new"), Err(DiskError::IsDir));
    fs::remove_dir(scratch.at("d/new")).unwrap();
    put(&driver, &file("d", "new"), b"x");
    exchange("rename", "d/c");
    assert_eq!(rename(&driver, "c", "new"), Err(DiskError::IsDir));
}

#[test]
fn an_entry_on_another_volume_is_refused_by_every_call() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    driver.create_dir(&dir("d/mounted")).unwrap();
    put(&driver, &file("d", "a"), b"x");
    put(&driver, &file("d", "b"), b"x");
    recorder.elsewhere(&["mounted"]);
    assert_all_refuse(&driver, "d/mounted", io);
    let mounted = dir("d/mounted");
    // The volume's own top directory.
    assert_eq!(driver.create_dir(&mounted), Err(io(DiskOp::CreateDir)));
    assert_eq!(driver.remove_dir(&mounted), Err(io(DiskOp::RemoveDir)));
    assert!(scratch.at("d/mounted").is_dir());
    // A single file mounted over one.
    recorder.elsewhere(&["a"]);
    let path = file("d", "a");
    assert_eq!(driver.create(&path, b"x"), Err(io(DiskOp::Create)));
    assert_eq!(driver.read(&path, WHOLE).map(|_| ()), Err(io(DiskOp::Read)));
    assert_eq!(driver.remove(&path), Err(io(DiskOp::Remove)));
    assert_eq!(rename(&driver, "a", "b"), Err(io(DiskOp::Rename)));
    assert_eq!(rename(&driver, "b", "a"), Err(io(DiskOp::Rename)));
    assert!(scratch.at("d/a").is_file());
}
