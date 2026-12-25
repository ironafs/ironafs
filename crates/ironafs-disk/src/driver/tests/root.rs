// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The calls on the entries of the root (seams and scheduling
//! specification, 5.5, points 1 and 2, and the cases of 10.5, point 1).

use std::ffi::OsString;
use std::fs::{self, Permissions};
use std::io::ErrorKind;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use ironafs_cache::{
    Disk, DiskError, DiskOp, EntryKind, ReadRange, RootFamily, RootPage, RootRecord, RootReplace,
    RootTemp, RootWriter,
};

use super::failures::io;
use super::{Driver, Recorder, RootHandle, SET_GROUP_ID, Scratch, StdHost, WHOLE, dir, make_pipe};
use crate::host::{Host, Kind};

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
fn replace_root_makes_and_replaces_a_record_for_the_owner_only() {
    let mut root = Root::new();
    assert_eq!(root.read(WHOLE), Err(DiskError::NotFound));
    for bytes in [b"first", b"again"] {
        root.writer.replace_root(replace(), bytes).unwrap();
        assert_eq!(root.read(WHOLE), Ok(bytes.to_vec()));
        assert!(!root.temp.exists());
    }
    let mode = fs::metadata(&root.record).unwrap().permissions().mode();
    assert_eq!(mode & 0o7777, 0o600);
}

#[test]
fn replace_root_never_takes_a_temporary_that_is_there() {
    let mut root = Root::new();
    fs::write(&root.temp, b"stale").unwrap();
    let replaced = root.writer.replace_root(replace(), b"new");
    assert_eq!(replaced, Err(DiskError::Exists));
    assert_eq!(fs::read(&root.temp).unwrap(), b"stale");
    assert!(!root.record.exists());
}

#[test]
fn remove_root_takes_a_temporary_once() {
    let mut root = Root::new();
    fs::write(&root.temp, b"x").unwrap();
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
fn assert_refused(
    plant: impl Fn(&PathBuf),
    created: DiskError,
    refused: impl Fn(DiskOp) -> DiskError,
) {
    let mut root = Root::new();
    plant(&root.record);
    assert_eq!(root.read(WHOLE), Err(refused(DiskOp::Read)));
    // As the record replaced: the new image stays under its own name.
    let replaced = root.writer.replace_root(replace(), b"x");
    assert_eq!(replaced, Err(refused(DiskOp::Rename)));
    assert!(root.record.symlink_metadata().is_ok());
    // As the temporary created, renamed and removed.
    fs::remove_file(&root.temp).unwrap();
    plant(&root.temp);
    let replaced = root.writer.replace_root(replace(), b"x");
    assert_eq!(replaced, Err(created));
    let removed = root.writer.remove_root(temp());
    assert_eq!(removed, Err(refused(DiskOp::Remove)));
    assert!(root.temp.symlink_metadata().is_ok());
}

#[test]
fn a_directory_a_link_or_a_pipe_under_a_roots_name_is_refused() {
    let exists = DiskError::Exists;
    assert_refused(
        |at| fs::create_dir(at).unwrap(),
        exists,
        |_| DiskError::IsDir,
    );
    let link = DiskError::IsLink;
    assert_refused(|at| symlink("/nowhere", at).unwrap(), link, |_| link);
    assert_refused(|at| make_pipe(at), exists, io);
}

#[test]
fn replace_root_never_writes_through_a_link() {
    let mut root = Root::new();
    let target = root.scratch.base.join("target");
    symlink(&target, &root.temp).unwrap();
    let replaced = root.writer.replace_root(replace(), b"x");
    assert_eq!(replaced, Err(DiskError::IsLink));
    assert!(!target.exists());
    // One put in the record's place after the look is replaced itself.
    fs::remove_file(&root.temp).unwrap();
    let (record, to) = (root.record.clone(), target.clone());
    root.recorder
        .before("rename", move || symlink(to, record).unwrap());
    root.writer.replace_root(replace(), b"x").unwrap();
    assert!(!target.exists());
    assert!(!root.record.is_symlink());
}

/// Puts a directory at `at` just before the next `call`.
fn exchange(recorder: &Recorder, call: &'static str, at: &Path) {
    let at = at.to_owned();
    recorder.before(call, move || {
        fs::remove_file(&at).unwrap();
        fs::create_dir(&at).unwrap();
    });
}

#[test]
fn an_entry_exchanged_for_a_directory_before_the_rename_is_refused_as_one() {
    // At the driver's look, then at the system's own refusal.
    for (call, record) in [("sync-file", false), ("rename", false), ("rename", true)] {
        let mut root = Root::new();
        fs::write(&root.record, b"old").unwrap();
        let at = if record { &root.record } else { &root.temp };
        exchange(&root.recorder, call, at);
        let replaced = root.writer.replace_root(replace(), b"new");
        assert_eq!(replaced, Err(DiskError::IsDir), "{call}, record {record}");
        let last = root.recorder.take().pop().unwrap();
        assert!(!last.starts_with("sync-dir"), "{last}");
    }
}

#[test]
fn a_failed_step_ends_the_replacement_with_its_own_error() {
    let steps = [
        ("create-file", DiskOp::Create),
        ("write", DiskOp::Write),
        ("sync-file", DiskOp::Sync),
        ("rename", DiskOp::Rename),
        ("sync-dir", DiskOp::SyncDir),
    ];
    for (call, op) in steps {
        let mut root = Root::new();
        fs::write(&root.record, b"old").unwrap();
        root.recorder.fail(call, ErrorKind::Other);
        let replaced = root.writer.replace_root(replace(), b"new!");
        assert_eq!(replaced, Err(io(op)));
        // Nothing follows: no second sync, no look, no cleanup.
        let last = root.recorder.take().pop().unwrap();
        assert!(last.starts_with(call), "{last}");
        let whole: &[u8] = if call == "sync-dir" { b"new!" } else { b"old" };
        assert_eq!(fs::read(&root.record).unwrap(), whole);
    }
}

#[test]
fn a_failed_step_ends_the_removal_with_its_own_error() {
    for (call, op) in [
        ("remove-file", DiskOp::Remove),
        ("sync-dir", DiskOp::SyncDir),
    ] {
        let mut root = Root::new();
        fs::write(&root.temp, b"x").unwrap();
        root.recorder.fail(call, ErrorKind::Other);
        assert_eq!(root.writer.remove_root(temp()), Err(io(op)));
        assert!(root.recorder.take().pop().unwrap().starts_with(call));
    }
}

#[test]
fn a_record_exchanged_for_a_directory_before_its_open_is_refused_as_one() {
    let root = Root::new();
    fs::write(&root.record, b"x").unwrap();
    exchange(&root.recorder, "open-file", &root.record);
    assert_eq!(root.read(WHOLE), Err(DiskError::IsDir));
}

#[test]
fn an_entry_of_the_root_on_another_volume_is_not_used() {
    let mut root = Root::new();
    fs::write(&root.record, b"x").unwrap();
    // Only the first file handle differs from the entry, in device alone.
    root.recorder.elsewhere(&["0"]);
    assert_eq!(root.read(WHOLE), Err(io(DiskOp::Read)));
    root.recorder.elsewhere(&[A]);
    assert_eq!(root.read(WHOLE), Err(io(DiskOp::Read)));
    let rename = Err(io(DiskOp::Rename));
    assert_eq!(root.writer.replace_root(replace(), b"y"), rename);
    fs::remove_file(&root.temp).unwrap();
    root.recorder.elsewhere(&[TEMP]);
    assert_eq!(root.writer.replace_root(replace(), b"y"), rename);
    let created = root.writer.replace_root(replace(), b"y");
    assert_eq!(created, Err(io(DiskOp::Create)));
    assert_eq!(root.writer.remove_root(temp()), Err(io(DiskOp::Remove)));
    assert_eq!(fs::read(&root.record).unwrap(), b"x");
}

#[test]
fn no_space_in_the_root_is_told_apart_and_a_sync_never_is() {
    for kind in [ErrorKind::StorageFull, ErrorKind::QuotaExceeded] {
        for (call, error, left) in [
            ("create-file", DiskError::NoSpace, None),
            ("write", DiskError::NoSpace, Some(b"ab".to_vec())),
            ("sync-file", io(DiskOp::Sync), Some(b"abcd".to_vec())),
            ("rename", io(DiskOp::Rename), Some(b"abcd".to_vec())),
        ] {
            let mut root = Root::new();
            root.recorder.fail(call, kind);
            let replaced = root.writer.replace_root(replace(), b"abcd");
            assert_eq!(replaced, Err(error), "{call}");
            assert_eq!(fs::read(&root.temp).ok(), left, "{call}");
            assert!(!root.record.exists());
        }
        let mut root = Root::new();
        root.recorder.fail("sync-dir", kind);
        let replaced = root.writer.replace_root(replace(), b"abcd");
        assert_eq!(replaced, Err(io(DiskOp::SyncDir)));
        fs::write(&root.temp, b"x").unwrap();
        root.recorder.fail("remove-file", kind);
        assert_eq!(root.writer.remove_root(temp()), Err(io(DiskOp::Remove)));
    }
}

/// The state directory's root as a start finds it, before `make_clean`.
fn opened(scratch: &Scratch) -> (Driver<Recorder>, RootHandle<Recorder>, Recorder) {
    let recorder = Recorder::default();
    let (driver, writer) = Driver::open(recorder.clone(), &scratch.root()).unwrap();
    recorder.take();
    (driver, writer, recorder)
}

#[test]
fn make_clean_syncs_the_root_only_when_it_made_the_directory() {
    let scratch = Scratch::new();
    let (driver, mut writer, recorder) = opened(&scratch);
    // Until then there is no clean tree.
    assert_eq!(driver.list(None, None, 9), Err(DiskError::NotFound));
    let op = DiskOp::CreateDir;
    assert_eq!(driver.create_dir(&dir("d")), Err(io(op)));
    recorder.take();
    writer.make_clean().unwrap();
    assert_eq!(recorder.take(), ["make-dir state clean", "sync-dir state"]);
    fs::write(scratch.at("kept"), b"").unwrap();
    writer.make_clean().unwrap();
    assert_eq!(
        recorder.take(),
        [
            "make-dir state clean",
            "entry state clean",
            "open-dir state clean",
            "dir-status clean",
        ]
    );
    assert!(scratch.at("kept").exists());
    let mode = fs::metadata(scratch.at("")).unwrap().permissions().mode();
    assert_eq!(mode & 0o7777 & !SET_GROUP_ID, 0o700);
}

#[test]
fn make_clean_returns_each_of_its_errors() {
    let scratch = Scratch::new();
    let (_driver, mut writer, recorder) = opened(&scratch);
    let create = io(DiskOp::CreateDir);
    let made = "make-dir state clean";
    for kind in [ErrorKind::StorageFull, ErrorKind::QuotaExceeded] {
        recorder.fail("make-dir", kind);
        assert_eq!(writer.make_clean(), Err(DiskError::NoSpace));
        assert_eq!(recorder.take(), [made]);
    }
    // It may have been made: the root is synced, and that sync's own error
    // is not the one returned.
    for sync_fails in [false, true] {
        recorder.fail("make-dir", ErrorKind::Other);
        if sync_fails {
            recorder.fail("sync-dir", ErrorKind::Other);
        }
        assert_eq!(writer.make_clean(), Err(create));
        assert_eq!(recorder.take(), [made, "sync-dir state"]);
    }
    // There at the creation, and gone at the look: never `NotFound`.
    recorder.fail("make-dir", ErrorKind::AlreadyExists);
    assert_eq!(writer.make_clean(), Err(create));
    assert_eq!(recorder.take(), [made, "entry state clean"]);
    recorder.fail("sync-dir", ErrorKind::StorageFull);
    assert_eq!(writer.make_clean(), Err(io(DiskOp::SyncDir)));
    // What has the name, and is no directory of this volume.
    recorder.elsewhere(&["clean"]);
    assert_eq!(writer.make_clean(), Err(create));
    let at = scratch.root().join("clean");
    fs::remove_dir(&at).unwrap();
    fs::write(&at, b"").unwrap();
    recorder.elsewhere(&["other"]);
    assert_eq!(writer.make_clean(), Err(create));
    fs::remove_file(&at).unwrap();
    symlink(&scratch.base, &at).unwrap();
    assert_eq!(writer.make_clean(), Err(DiskError::IsLink));
}

#[test]
fn make_clean_refuses_a_directory_that_is_not_the_daemons_alone() {
    let scratch = Scratch::new();
    let (_driver, mut writer, recorder) = opened(&scratch);
    writer.make_clean().unwrap();
    let clean = scratch.at("");
    let refused = |writer: &mut RootHandle<Recorder>| {
        recorder.take();
        assert_eq!(writer.make_clean(), Err(io(DiskOp::CreateDir)));
        let calls = recorder.take();
        assert!(
            !calls.iter().any(|call| call.starts_with("sync")),
            "{calls:?}"
        );
    };
    for right in [0o040, 0o020, 0o010, 0o004, 0o002, 0o001] {
        fs::set_permissions(&clean, Permissions::from_mode(0o700 | right)).unwrap();
        refused(&mut writer);
        // Refused, never repaired.
        let mode = fs::metadata(&clean).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700 | right);
    }
    for mode in [0o600, 0o500] {
        fs::set_permissions(&clean, Permissions::from_mode(mode)).unwrap();
        refused(&mut writer);
    }
    fs::set_permissions(&clean, Permissions::from_mode(0o700)).unwrap();
    // Without the right to read, the tests' host could not open it.
    recorder.mode("dir-status clean", 0o300);
    refused(&mut writer);
    for owner in [0, StdHost.account() + 1] {
        recorder.owned("clean", owner);
        refused(&mut writer);
    }
    recorder.owned("clean", StdHost.account());
    recorder.elsewhere(&["clean"]);
    refused(&mut writer);
    recorder.elsewhere(&[]);
    // Exchanged for a link after the look, and a handle that is something
    // else.
    recorder.link("open-dir clean");
    assert_eq!(writer.make_clean(), Err(DiskError::IsLink));
    recorder.show("dir-status clean", Kind::Special);
    refused(&mut writer);
    writer.make_clean().unwrap();
}

#[test]
fn a_failed_listing_of_the_root_is_an_error() {
    let root = Root::new();
    fs::write(&root.temp, b"x").unwrap();
    let first = RootPage::First(RootFamily::Generation);
    for call in ["entries", "list-entry"] {
        root.recorder.fail(call, ErrorKind::Other);
        let listed = root.driver.list_root(first, 9);
        assert_eq!(listed, Err(io(DiskOp::List)), "{call}");
    }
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
    let mut not_text = TEMP.as_bytes().to_vec();
    not_text[20] = 0xff;
    root.recorder.list_also(OsString::from_vec(not_text));
    assert_eq!(root.driver.list_root(first, 64), Ok(expected.to_vec()));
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
