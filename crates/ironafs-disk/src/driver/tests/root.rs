// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The calls on the entries of the root (seams and scheduling
//! specification, 5.5, points 1 and 2, and the cases of 10.5, point 1).

use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;

use ironafs_cache::{
    Disk, DiskError, DiskOp, EntryKind, ReadRange, RootFamily, RootPage, RootRecord, RootReplace,
    RootTemp, RootWriter,
};

use super::failures::io;
use super::{Driver, Recorder, RootHandle, Scratch, WHOLE, make_pipe};

/// The name of [`temp`].
pub(super) const TEMP: &str = "cfggen-t-07070707070707070707070707070707-0000000000000003";
/// The name of the record of [`replace`].
pub(super) const A: &str = "cfggen-a";

pub(super) fn temp() -> RootTemp {
    replace().temp()
}

pub(super) fn replace() -> RootReplace {
    RootReplace::new(RootRecord::GenerationA, [7; 16], 3)
}

/// A state directory, both halves of its driver and the paths of the
/// temporary and of the record.
struct Root {
    driver: Driver<Recorder>,
    writer: RootHandle<Recorder>,
    recorder: Recorder,
    temp: PathBuf,
    record: PathBuf,
    scratch: Scratch,
}

impl Root {
    fn new() -> Self {
        let scratch = Scratch::new();
        let (driver, writer, recorder) = scratch.recorded_root();
        Self {
            driver,
            writer,
            recorder,
            temp: scratch.root().join(TEMP),
            record: scratch.root().join(A),
            scratch,
        }
    }

    fn read(&self, range: ReadRange) -> Result<Vec<u8>, DiskError> {
        self.driver.read_root(RootRecord::GenerationA, range)
    }
}

#[test]
fn create_root_is_exclusive_and_for_the_owner_only() {
    let mut root = Root::new();
    root.writer.create_root(temp(), b"one").unwrap();
    assert_eq!(
        root.writer.create_root(temp(), b"two"),
        Err(DiskError::Exists)
    );
    assert_eq!(fs::read(&root.temp).unwrap(), b"one");
    let mode = fs::metadata(&root.temp).unwrap().permissions().mode();
    assert_eq!(mode & 0o7777, 0o600);
}

#[test]
fn rename_root_makes_and_replaces_a_record() {
    let mut root = Root::new();
    assert_eq!(root.writer.rename_root(replace()), Err(DiskError::NotFound));
    assert_eq!(root.read(WHOLE), Err(DiskError::NotFound));
    for bytes in [b"first", b"again"] {
        root.writer.create_root(temp(), bytes).unwrap();
        root.writer.rename_root(replace()).unwrap();
        assert_eq!(root.read(WHOLE), Ok(bytes.to_vec()));
    }
    assert!(!root.temp.exists());
}

#[test]
fn remove_root_takes_a_temporary_once() {
    let mut root = Root::new();
    root.writer.create_root(temp(), b"x").unwrap();
    root.writer.remove_root(temp()).unwrap();
    assert_eq!(root.writer.remove_root(temp()), Err(DiskError::NotFound));
}

#[test]
fn read_root_keeps_the_ranges_of_read() {
    let root = Root::new();
    fs::write(&root.record, b"abcdef").unwrap();
    let part = |offset, len| root.read(ReadRange::Part { offset, len });
    assert_eq!(part(1, 2), Ok(b"bc".to_vec()));
    assert_eq!(part(4, 9), Ok(b"ef".to_vec()));
    assert_eq!(part(6, 1), Ok(Vec::new()));
    assert_eq!(part(u64::MAX, 1), Err(DiskError::TooLarge));
    assert_eq!(
        root.read(ReadRange::Whole { max: 6 }),
        Ok(b"abcdef".to_vec())
    );
    root.recorder.take();
    assert_eq!(
        root.read(ReadRange::Whole { max: 5 }),
        Err(DiskError::TooLarge)
    );
    let calls = root.recorder.take();
    assert!(
        !calls.iter().any(|call| call.starts_with("read")),
        "{calls:?}"
    );
}

/// Asserts what every call answers when `plant` made each of its entries.
#[track_caller]
fn assert_refused(plant: impl Fn(&PathBuf), refused: impl Fn(DiskOp) -> DiskError) {
    let mut root = Root::new();
    plant(&root.record);
    assert_eq!(root.read(WHOLE), Err(refused(DiskOp::Read)));
    // As the record replaced, then as the temporary renamed or removed.
    fs::write(&root.temp, b"x").unwrap();
    let rename = Err(refused(DiskOp::Rename));
    assert_eq!(root.writer.rename_root(replace()), rename);
    fs::remove_file(&root.temp).unwrap();
    plant(&root.temp);
    assert_eq!(root.writer.rename_root(replace()), rename);
    let remove = Err(refused(DiskOp::Remove));
    assert_eq!(root.writer.remove_root(temp()), remove);
    assert!(root.temp.symlink_metadata().is_ok());
}

#[test]
fn a_directory_a_link_or_a_pipe_under_a_roots_name_is_refused() {
    assert_refused(|at| fs::create_dir(at).unwrap(), |_| DiskError::IsDir);
    assert_refused(|at| symlink("/nowhere", at).unwrap(), |_| DiskError::IsLink);
    assert_refused(|at| make_pipe(at), io);
}

#[test]
fn create_root_refuses_a_link_and_leaves_its_target() {
    let mut root = Root::new();
    let target = root.scratch.base.join("target");
    symlink(&target, &root.temp).unwrap();
    assert_eq!(
        root.writer.create_root(temp(), b"x"),
        Err(DiskError::IsLink)
    );
    assert!(!target.exists());
}

#[test]
fn an_entry_exchanged_during_a_rename_is_told_as_what_it_is() {
    let exchange = |root: &Root, at: &PathBuf, link: bool| {
        let at = at.clone();
        root.recorder.before("rename", move || {
            fs::remove_file(&at).unwrap();
            if link {
                symlink("/nowhere", &at).unwrap();
            } else {
                fs::create_dir(&at).unwrap();
            }
        });
        // An error that does not say what was met.
        root.recorder.fail("rename", ErrorKind::Other);
    };
    for link in [false, true] {
        let refused = if link {
            DiskError::IsLink
        } else {
            DiskError::IsDir
        };
        for record in [false, true] {
            let mut root = Root::new();
            fs::write(&root.temp, b"new").unwrap();
            fs::write(&root.record, b"old").unwrap();
            let at = if record { &root.record } else { &root.temp };
            exchange(&root, at, link);
            let renamed = root.writer.rename_root(replace());
            assert_eq!(renamed, Err(refused), "link {link}, record {record}");
        }
    }
}

#[test]
fn a_record_exchanged_for_a_directory_before_its_open_is_refused_as_one() {
    let root = Root::new();
    fs::write(&root.record, b"x").unwrap();
    let at = root.record.clone();
    root.recorder.before("open-file", move || {
        fs::remove_file(&at).unwrap();
        fs::create_dir(&at).unwrap();
    });
    assert_eq!(root.read(WHOLE), Err(DiskError::IsDir));
}

#[test]
fn an_entry_of_the_root_on_another_volume_is_not_used() {
    let mut root = Root::new();
    fs::write(&root.record, b"x").unwrap();
    fs::write(&root.temp, b"x").unwrap();
    root.recorder.elsewhere(A);
    assert_eq!(root.read(WHOLE), Err(io(DiskOp::Read)));
    assert_eq!(root.writer.rename_root(replace()), Err(io(DiskOp::Rename)));
    root.recorder.elsewhere(TEMP);
    assert_eq!(root.writer.remove_root(temp()), Err(io(DiskOp::Remove)));
}

#[test]
fn no_space_in_the_root_is_told_apart_and_a_sync_never_is() {
    let mut root = Root::new();
    for kind in [ErrorKind::StorageFull, ErrorKind::QuotaExceeded] {
        root.recorder.fail("create-file", kind);
        let created = root.writer.create_root(temp(), b"abcd");
        assert_eq!(created, Err(DiskError::NoSpace));
        assert!(!root.temp.exists());
        root.recorder.fail("write", kind);
        root.recorder.take();
        let created = root.writer.create_root(temp(), b"abcd");
        assert_eq!(created, Err(DiskError::NoSpace));
        let calls = root.recorder.take();
        assert!(!calls.iter().any(|call| call.starts_with("sync")));
        assert_eq!(fs::read(&root.temp).unwrap(), b"ab");
        root.writer.remove_root(temp()).unwrap();
        // Found by the sync, it is a failed sync.
        root.recorder.fail("sync-file", kind);
        let created = root.writer.create_root(temp(), b"abcd");
        assert_eq!(created, Err(io(DiskOp::Sync)));
        root.writer.remove_root(temp()).unwrap();
    }
}

#[test]
fn a_failed_sync_is_reported_and_not_tried_again() {
    let mut root = Root::new();
    root.recorder.fail("sync-file", ErrorKind::Other);
    let created = root.writer.create_root(temp(), b"x");
    assert_eq!(created, Err(io(DiskOp::Sync)));
    // The sync is on the handle that wrote.
    let create = format!("create-file state {TEMP}");
    assert_eq!(root.recorder.take(), [&create, "write 0 1", "sync-file 0"]);
    root.recorder.fail("sync-dir", ErrorKind::StorageFull);
    assert_eq!(root.writer.sync_root(), Err(io(DiskOp::SyncDir)));
    assert_eq!(root.recorder.take(), ["sync-dir state"]);
}

#[test]
fn a_failed_listing_of_the_root_is_an_error() {
    let root = Root::new();
    root.recorder.fail("entries", ErrorKind::Other);
    let listed = root
        .driver
        .list_root(RootPage::First(RootFamily::Generation), 9);
    assert_eq!(listed, Err(io(DiskOp::List)));
}

#[test]
fn list_root_pages_one_familys_temporaries_and_nothing_else() {
    let root = Root::new();
    let first = RootPage::First(RootFamily::Generation);
    assert_eq!(root.driver.list_root(first, 9), Ok(Vec::new()));
    let made = |instance, attempt| RootTemp::new(RootFamily::Generation, instance, attempt);
    // The later instance id has the lower attempt.
    let expected = [
        (made([1; 16], 8), EntryKind::File),
        (made([1; 16], 9), EntryKind::Other),
        (made([2; 16], 1), EntryKind::Dir),
        (made([2; 16], 2), EntryKind::File),
    ];
    let state = root.scratch.root();
    let at = |index: usize| state.join(expected[index].0.name());
    fs::write(at(0), b"").unwrap();
    symlink("/nowhere", at(1)).unwrap();
    fs::create_dir(at(2)).unwrap();
    fs::write(at(3), b"").unwrap();
    for record in RootRecord::ALL {
        fs::write(state.join(record.name()), b"").unwrap();
    }
    let near = format!("{TEMP}0");
    for foreign in ["lost+found", "cfggen-t-", &near] {
        fs::write(state.join(foreign), b"").unwrap();
    }
    // Not every filesystem takes a name that is not text.
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::ffi::OsStringExt;
        let mut name = TEMP.as_bytes().to_vec();
        name[20] = 0xff;
        let name = std::ffi::OsString::from_vec(name);
        fs::write(state.join(name), b"").unwrap();
    }
    for max in [1, 3, 64] {
        let (mut listed, mut page) = (Vec::new(), first);
        loop {
            let entries = root.driver.list_root(page, max).unwrap();
            assert!(entries.len() <= usize::try_from(max).unwrap());
            let Some((last, _)) = entries.last() else {
                break;
            };
            page = RootPage::After(*last);
            listed.extend(entries);
        }
        assert_eq!(listed, expected, "{max}");
    }
    // Nor are the foreign names counted: `list` counts the clean tree's.
    assert_eq!(root.driver.unlisted(), 0);
}
