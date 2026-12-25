// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A failed file call: which error the interface gives, and what is left
//! (seams and scheduling specification, 5.5, points 1 and 4).

use std::io::ErrorKind;

use ironafs_cache::{Disk, DiskError, DiskOp, ReadRange, Space};

use super::{Recorder, Scratch, dir, file, name, put};
use crate::driver::Driver;
use crate::host::Kind;

/// One call of the interface, its value left out.
type Run<'a> = &'a dyn Fn() -> Result<(), DiskError>;

pub(super) fn io(op: DiskOp) -> DiskError {
    DiskError::Io { op }
}

/// A recorded driver over a state directory that holds `d` and `d/a`.
fn prepared(scratch: &Scratch) -> (Driver<Recorder>, Recorder) {
    let (driver, recorder) = scratch.recorded();
    driver.create_dir(&dir("d")).unwrap();
    put(&driver, &file("d", "a"), b"abcd");
    recorder.take();
    (driver, recorder)
}

#[test]
fn no_space_at_the_open_leaves_no_entry() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    for kind in [ErrorKind::StorageFull, ErrorKind::QuotaExceeded] {
        recorder.fail("create-file", kind);
        assert_eq!(
            driver.create(&file("d", "b"), b"abcd"),
            Err(DiskError::NoSpace)
        );
        assert!(!scratch.at("d/b").exists());
        recorder.fail("make-dir", kind);
        assert_eq!(driver.create_dir(&dir("d/e")), Err(DiskError::NoSpace));
    }
}

#[test]
fn no_space_at_a_write_leaves_a_prefix() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    for kind in [ErrorKind::StorageFull, ErrorKind::QuotaExceeded] {
        recorder.fail("write", kind);
        assert_eq!(
            driver.create(&file("d", "b"), b"abcd"),
            Err(DiskError::NoSpace)
        );
        assert_eq!(std::fs::read(scratch.at("d/b")).unwrap(), b"ab");
        driver.remove(&file("d", "b")).unwrap();
    }
    // After the caller's cleanup, the same name again.
    put(&driver, &file("d", "b"), b"abcd");
}

#[test]
fn each_failed_call_names_its_step() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    driver.create_dir(&dir("d/e")).unwrap();
    let path = file("d", "a");
    let read = |range| driver.read(&path, range).map(|_| ());
    let whole = || read(ReadRange::Whole { max: 9 });
    let part = || read(ReadRange::Part { offset: 0, len: 2 });
    let create = |entry| driver.create(&file("d", entry), b"x");
    let cases: [(&str, DiskOp, Run<'_>); 11] = [
        ("open-file", DiskOp::Read, &whole),
        ("file-status", DiskOp::Read, &whole),
        ("read", DiskOp::Read, &whole),
        ("read", DiskOp::Read, &part),
        ("create-file", DiskOp::Create, &|| create("b")),
        ("write", DiskOp::Write, &|| create("c")),
        ("make-dir", DiskOp::CreateDir, &|| {
            driver.create_dir(&dir("d/f"))
        }),
        ("rename", DiskOp::Rename, &|| {
            driver.rename(&dir("d"), &name("a"), &name("g"))
        }),
        ("remove-file", DiskOp::Remove, &|| driver.remove(&path)),
        ("remove-dir", DiskOp::RemoveDir, &|| {
            driver.remove_dir(&dir("d/e"))
        }),
        ("entries", DiskOp::List, &|| {
            driver.list(Some(&dir("d")), None, 9).map(|_| ())
        }),
    ];
    for (call, op, run) in cases {
        recorder.fail(call, ErrorKind::Other);
        assert_eq!(run(), Err(io(op)), "{call}");
    }
}

#[test]
fn a_file_that_changes_during_a_read_gives_no_short_or_long_result() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    let path = file("d", "a");
    let rewrite = |bytes: &'static [u8]| {
        let at = scratch.at("d/a");
        recorder.before("read", move || std::fs::write(at, bytes).unwrap());
    };
    rewrite(b"a");
    assert_eq!(
        driver.read(&path, ReadRange::Part { offset: 0, len: 3 }),
        Err(io(DiskOp::Read))
    );
    // Shrunk and grown, both within what the caller takes.
    for bytes in [&b""[..], b"abc"] {
        rewrite(bytes);
        assert_eq!(
            driver.read(&path, ReadRange::Whole { max: 4 }),
            Err(io(DiskOp::Read))
        );
    }
    rewrite(b"abcdef");
    assert_eq!(
        driver.read(&path, ReadRange::Whole { max: 4 }),
        Err(DiskError::TooLarge)
    );
}

#[test]
fn a_failed_space_query_is_an_error_and_never_a_number() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    recorder.fail("available", ErrorKind::Other);
    assert_eq!(driver.space(), Err(io(DiskOp::Space)));
    // The root's own handle is asked, each time.
    assert_eq!(driver.space(), Ok(Space { available: 1000 }));
    assert_eq!(recorder.take(), ["available state", "available state"]);
}

#[test]
fn an_opened_file_of_another_kind_is_not_read() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    // The number of a removed file can be given to a pipe or a directory.
    let cases = [
        (Kind::Special, io(DiskOp::Read)),
        (Kind::Dir, DiskError::IsDir),
    ];
    for (kind, refused) in cases {
        recorder.show("file-status", kind);
        assert_eq!(
            driver.read(&file("d", "a"), ReadRange::Part { offset: 0, len: 2 }),
            Err(refused)
        );
        assert!(!recorder.take().iter().any(|call| call.starts_with("read")));
    }
}

#[test]
fn an_opened_directory_of_another_kind_is_not_used() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    recorder.show("dir-status d", Kind::Special);
    let refused = Err(io(DiskOp::Create));
    assert_eq!(driver.create(&file("d", "b"), b"x"), refused);
    assert_eq!(recorder.take().last().unwrap(), "dir-status d");
}

#[test]
fn a_failed_look_after_a_refused_creation_is_the_calls_failure() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    recorder.fail("make-dir", ErrorKind::AlreadyExists);
    recorder.fail("entry e", ErrorKind::Other);
    let refused = Err(io(DiskOp::CreateDir));
    assert_eq!(driver.create_dir(&dir("e")), refused);
}

#[test]
fn an_entry_gone_since_the_look_is_told_as_missing() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    driver.create_dir(&dir("e")).unwrap();
    let missing = Err(DiskError::NotFound);
    let path = file("d", "a");
    for call in ["open-dir d", "open-file"] {
        recorder.fail(call, ErrorKind::NotFound);
        assert_eq!(driver.read(&path, super::WHOLE).map(|_| ()), missing);
    }
    recorder.fail("remove-file", ErrorKind::NotFound);
    assert_eq!(driver.remove(&path), missing);
    recorder.fail("rename", ErrorKind::NotFound);
    assert_eq!(driver.rename(&dir("d"), &name("a"), &name("b")), missing);
    recorder.fail("remove-dir", ErrorKind::NotFound);
    assert_eq!(driver.remove_dir(&dir("e")), missing);
}

#[test]
fn a_name_taken_and_gone_again_was_there() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    recorder.fail("make-dir", ErrorKind::AlreadyExists);
    assert_eq!(driver.create_dir(&dir("e")), Err(DiskError::Exists));
    recorder.fail("create-file", ErrorKind::AlreadyExists);
    let created = driver.create(&file("d", "b"), b"x");
    assert_eq!(created, Err(DiskError::Exists));
}

#[test]
fn either_error_of_a_full_directory_is_not_empty() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    // rmdir(2) allows both.
    for kind in [ErrorKind::DirectoryNotEmpty, ErrorKind::AlreadyExists] {
        recorder.fail("remove-dir", kind);
        assert_eq!(driver.remove_dir(&dir("d")), Err(DiskError::NotEmpty));
    }
}

#[test]
fn a_file_over_the_callers_maximum_is_not_read() {
    let scratch = Scratch::new();
    let (driver, recorder) = prepared(&scratch);
    let read = driver.read(&file("d", "a"), ReadRange::Whole { max: 3 });
    assert_eq!(read, Err(DiskError::TooLarge));
    assert!(!recorder.take().iter().any(|call| call.starts_with("read")));
}
