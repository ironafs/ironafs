// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A path never leaves the state directory (seams and scheduling
//! specification, 5.5, point 2): a link is refused at every component by
//! every call, and an entry exchanged during a call or on another volume is
//! not used. The tests' host follows a link in an open; where a case needs
//! the refusal of a production host, the call is made to fail.

use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::symlink;

use ironafs_cache::{Disk, DiskError, DiskOp, Durability, EntryKind};

use super::{Scratch, WHOLE, dir, file, name, put, with_dir};

/// Renames in the directory `d`.
fn rename(driver: &impl Disk, from: &str, to: &str) -> Result<(), DiskError> {
    driver.rename(&dir("d"), &name(from), &name(to))
}

/// Asserts that every call through the directory `parent` answers `IsLink`.
#[track_caller]
fn assert_all_refuse(driver: &impl Disk, parent: &str) {
    let refused = Err(DiskError::IsLink);
    let path = file(parent, "a");
    let below = dir(&format!("{parent}/new"));
    let parent = dir(parent);
    let create = driver.create(&path, b"", Durability::Unsynced);
    assert_eq!(create, refused);
    assert_eq!(driver.read(&path, WHOLE).map(|_| ()), refused);
    assert_eq!(driver.create_dir(&below), refused);
    assert_eq!(driver.remove_dir(&below), refused);
    assert_eq!(driver.rename(&parent, &name("a"), &name("b")), refused);
    assert_eq!(driver.sync_dir(&parent), refused);
    assert_eq!(driver.remove(&path), refused);
    assert_eq!(driver.list(&parent, None, 9).map(|_| ()), refused);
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
        assert_all_refuse(&driver, parent);
    }
    assert_eq!(fs::read(outside.join("a")).unwrap(), b"secret");
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 2);
}

#[test]
fn a_link_put_in_place_of_a_held_directory_is_refused() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    driver.sync_dir(&dir("d")).unwrap();
    let moved = scratch.base.join("moved");
    fs::rename(scratch.at("d"), &moved).unwrap();
    symlink(&moved, scratch.at("d")).unwrap();
    assert_all_refuse(&driver, "d");
}

#[test]
fn another_directory_in_place_of_a_held_one_is_not_used() {
    let scratch = Scratch::new();
    let driver = with_dir(&scratch);
    driver.sync_dir(&dir("d")).unwrap();
    fs::rename(scratch.at("d"), scratch.base.join("moved")).unwrap();
    fs::create_dir(scratch.at("d")).unwrap();
    let op = DiskOp::SyncDir;
    assert_eq!(driver.sync_dir(&dir("d")), Err(DiskError::Io { op }));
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
        assert_eq!(driver.create(&path, b"", Durability::Synced), refused);
        assert_eq!(driver.create_dir(&as_dir), refused);
        assert_eq!(driver.remove_dir(&as_dir), refused);
        assert_eq!(driver.remove(&path), refused);
        assert_eq!(rename(&driver, link, "b"), refused);
        assert_eq!(rename(&driver, "a", link), refused);
    }
    assert_eq!(fs::read(&target).unwrap(), b"secret");
    assert_eq!(
        driver.list(&dir("d"), None, 9),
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
fn a_directory_exchanged_for_a_link_before_the_open_is_not_held() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    let outside = scratch.base.join("outside");
    fs::create_dir(&outside).unwrap();
    let (at, target) = (scratch.at("d"), outside.clone());
    recorder.before("open-dir", move || {
        fs::remove_dir(&at).unwrap();
        symlink(&target, &at).unwrap();
    });
    let path = file("d", "a");
    assert_eq!(
        driver.create(&path, b"x", Durability::Synced),
        Err(DiskError::Io { op: DiskOp::Create })
    );
    // Nor is the wrong handle kept for the next call.
    assert_eq!(
        driver.create(&path, b"x", Durability::Synced),
        Err(DiskError::IsLink)
    );
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

#[test]
fn a_directory_on_another_volume_is_not_opened() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    driver.create_dir(&dir("d/mounted")).unwrap();
    recorder.elsewhere("mounted");
    recorder.take();
    assert_eq!(
        driver.create(&file("d/mounted", "a"), b"x", Durability::Unsynced),
        Err(DiskError::Io { op: DiskOp::Create })
    );
    assert_eq!(recorder.take(), ["entry 0 d", "entry 2 mounted"]);
    let op = DiskOp::SyncDir;
    assert_eq!(
        driver.sync_dir(&dir("d/mounted")),
        Err(DiskError::Io { op })
    );
}

#[test]
fn an_open_that_refuses_an_exchanged_entry_says_what_it_met() {
    let scratch = Scratch::new();
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    let target = scratch.base.join("target");
    fs::write(&target, b"secret").unwrap();
    // The entry is a link just before `call`, which refuses it.
    let exchange = |call, at: &str| {
        let (at, target) = (scratch.at(at), target.clone());
        recorder.before(call, move || {
            let _ = fs::remove_file(&at);
            let _ = fs::remove_dir(&at);
            symlink(&target, &at).unwrap();
        });
        recorder.fail(call, ErrorKind::Other);
    };
    let path = |entry| file("d", entry);
    for entry in ["a", "b", "c"] {
        put(&driver, &path(entry), b"x");
    }
    exchange("open-file", "d/a");
    let read = driver.read(&path("a"), WHOLE).map(|_| ());
    assert_eq!(read, Err(DiskError::IsLink));
    exchange("remove-file", "d/b");
    assert_eq!(driver.remove(&path("b")), Err(DiskError::IsLink));
    exchange("rename", "d/c");
    assert_eq!(rename(&driver, "c", "new"), Err(DiskError::IsLink));
    driver.create_dir(&dir("e")).unwrap();
    exchange("remove-dir", "e");
    assert_eq!(driver.remove_dir(&dir("e")), Err(DiskError::IsLink));
    driver.create_dir(&dir("f")).unwrap();
    exchange("open-dir", "f");
    assert_eq!(driver.sync_dir(&dir("f")), Err(DiskError::IsLink));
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
    for entry in ["a", "b", "c"] {
        put(&driver, &file("d", entry), b"x");
    }
    exchange("remove-file", "d/a");
    assert_eq!(driver.remove(&file("d", "a")), Err(DiskError::IsDir));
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
    recorder.elsewhere("mounted");
    let io = |op| Err(DiskError::Io { op });
    let (inside, below) = (file("d/mounted", "a"), dir("d/mounted/e"));
    let mounted = dir("d/mounted");
    assert_eq!(driver.read(&inside, WHOLE).map(|_| ()), io(DiskOp::Read));
    let create = driver.create(&inside, b"x", Durability::Unsynced);
    assert_eq!(create, io(DiskOp::Create));
    assert_eq!(driver.create_dir(&below), io(DiskOp::CreateDir));
    assert_eq!(
        driver.rename(&mounted, &name("a"), &name("b")),
        io(DiskOp::Rename)
    );
    assert_eq!(driver.sync_dir(&mounted), io(DiskOp::SyncDir));
    assert_eq!(driver.remove(&inside), io(DiskOp::Remove));
    assert_eq!(driver.remove_dir(&below), io(DiskOp::RemoveDir));
    assert_eq!(driver.list(&mounted, None, 9).map(|_| ()), io(DiskOp::List));
    // The volume's own top directory.
    assert_eq!(driver.remove_dir(&mounted), io(DiskOp::RemoveDir));
    assert!(scratch.at("d/mounted").is_dir());
    // A single file mounted over one.
    recorder.elsewhere("a");
    let path = file("d", "a");
    assert_eq!(driver.read(&path, WHOLE).map(|_| ()), io(DiskOp::Read));
    assert_eq!(driver.remove(&path), io(DiskOp::Remove));
    assert_eq!(rename(&driver, "a", "b"), io(DiskOp::Rename));
    assert_eq!(rename(&driver, "b", "a"), io(DiskOp::Rename));
    assert!(scratch.at("d/a").is_file());
}
