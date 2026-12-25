// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The driver's construction (seams and scheduling specification, 5.5,
//! point 6): the lock, the held root and the sync of its parent.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use ironafs_cache::Disk;

use super::{Recorder, Scratch, StdHost, dir};
use crate::driver::{Driver, OpenError};

fn refusal(recorder: Recorder, root: &Path) -> OpenError {
    Driver::open(recorder, root).map(|_| ()).unwrap_err()
}

#[test]
fn construction_locks_the_root_and_syncs_its_parent() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    let _driver = Driver::open(recorder.clone(), &scratch.root()).unwrap();
    assert_eq!(
        recorder.take(),
        [
            "open-root state",
            "dir-status 0",
            "lock 0",
            "open-dir 0 ..",
            "sync-dir 1",
        ]
    );
}

#[test]
fn a_failed_sync_of_the_parent_refuses_the_start() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    recorder.fail("sync-dir", ErrorKind::StorageFull);
    let refused = refusal(recorder, &scratch.root());
    assert!(
        matches!(&refused, OpenError::Parent(error) if error.kind() == ErrorKind::StorageFull),
        "{refused:?}"
    );
    // The refused start leaves no lock behind.
    let _driver = scratch.driver();
}

#[test]
fn a_second_driver_is_refused_until_the_first_is_gone() {
    let scratch = Scratch::new();
    let first = scratch.driver();
    let refused = refusal(Recorder::default(), &scratch.root());
    assert!(matches!(refused, OpenError::Locked), "{refused:?}");
    drop(first);
    let _second = scratch.driver();
}

#[test]
fn a_root_that_is_missing_or_a_file_is_refused() {
    let scratch = Scratch::new();
    let missing = refusal(Recorder::default(), &scratch.base.join("no"));
    assert!(
        matches!(&missing, OpenError::Root(error) if error.kind() == ErrorKind::NotFound),
        "{missing:?}"
    );
    fs::write(scratch.at("file"), b"").unwrap();
    let file = refusal(Recorder::default(), &scratch.at("file"));
    assert!(matches!(file, OpenError::NotDirectory), "{file:?}");
}

#[test]
fn a_link_to_the_root_holds_the_directory_it_leads_to() {
    let scratch = Scratch::new();
    let link = scratch.base.join("link");
    std::os::unix::fs::symlink(scratch.root(), &link).unwrap();
    let driver = Driver::open(StdHost, &link).unwrap();
    driver.create_dir(&dir("d")).unwrap();
    assert!(scratch.at("d").is_dir());
}

#[test]
fn open_error_messages_are_lowercase_without_a_trailing_period() {
    let cause = || ErrorKind::NotFound.into();
    for error in [
        OpenError::Root(cause()),
        OpenError::NotDirectory,
        OpenError::Locked,
        OpenError::Lock(cause()),
        OpenError::Parent(cause()),
    ] {
        let message = error.to_string();
        assert!(message.starts_with(char::is_lowercase), "{message}");
        assert!(!message.ends_with('.'), "{message}");
    }
}
