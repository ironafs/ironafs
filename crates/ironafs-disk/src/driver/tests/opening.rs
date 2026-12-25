// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The driver's construction (seams and scheduling specification, 5.5,
//! point 6): the lock, the held root and the sync of its parent.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use super::{Recorder, Scratch};
use crate::driver::{Driver, OpenError};
use crate::host::Kind;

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
            "root-entry state",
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
    let recorder = Recorder::default();
    let file = refusal(recorder.clone(), &scratch.at("file"));
    assert!(matches!(file, OpenError::NotDirectory), "{file:?}");
    // It is not opened: a pipe there would hold the open.
    assert_eq!(recorder.take(), ["root-entry state"]);
}

#[test]
fn a_root_exchanged_before_its_open_is_refused() {
    let scratch = Scratch::new();
    // The open that takes nothing but a directory finds something else.
    let recorder = Recorder::default();
    recorder.fail("open-root", ErrorKind::NotADirectory);
    let refused = refusal(recorder, &scratch.root());
    assert!(matches!(refused, OpenError::NotDirectory), "{refused:?}");
    let recorder = Recorder::default();
    recorder.show("dir-status", Kind::Special);
    let refused = refusal(recorder, &scratch.root());
    assert!(matches!(refused, OpenError::NotDirectory), "{refused:?}");
    // Another directory: not the one whose parent the path names.
    let (root, moved) = (scratch.root(), scratch.base.join("moved"));
    let recorder = Recorder::default();
    recorder.before("open-root", move || {
        fs::rename(&root, moved).unwrap();
        fs::create_dir(root).unwrap();
    });
    let refused = refusal(recorder, &scratch.root());
    assert!(matches!(refused, OpenError::Root(_)), "{refused:?}");
}

#[test]
fn a_link_as_the_root_is_refused_and_not_opened() {
    let scratch = Scratch::new();
    let link = scratch.base.join("link");
    std::os::unix::fs::symlink(scratch.root(), &link).unwrap();
    // A slash at the end of a path makes the system follow the link.
    for path in [link.clone(), link.join("")] {
        let recorder = Recorder::default();
        let refused = refusal(recorder.clone(), &path);
        assert!(matches!(refused, OpenError::Link), "{refused:?}");
        assert_eq!(recorder.take(), ["root-entry state"]);
    }
}

#[test]
fn open_error_messages_are_lowercase_without_a_trailing_period() {
    let cause = || ErrorKind::NotFound.into();
    for error in [
        OpenError::Root(cause()),
        OpenError::Link,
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
