// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The driver's construction (seams and scheduling specification, 5.5,
//! point 6): the walk, the checks, the lock, the sync of the parent and
//! the clean tree's directory. The rights are real ones; another account is
//! shown by the host.

use std::fs::{self, Permissions};
use std::io::ErrorKind;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use ironafs_cache::{Disk, DiskError, DiskOp, RootWriter};

use super::{Recorder, Scratch, StdHost, dir, make_pipe};
use crate::driver::Driver;
use crate::driver::construction::{Fault, OpenError};
use crate::host::{Host, Kind};

fn refusal(recorder: &Recorder, root: &Path) -> OpenError {
    Driver::open(recorder.clone(), root)
        .map(|_| ())
        .unwrap_err()
}

/// Asserts that the directory at `at` refuses the start for `fault`, and
/// that nothing was locked, synced or made.
#[track_caller]
fn assert_refuses(recorder: &Recorder, root: &Path, at: &Path, fault: fn(&Fault) -> bool) {
    let refused = refusal(recorder, root);
    assert!(
        matches!(&refused, OpenError::Place(place, found) if place == at && fault(found)),
        "{refused:?}"
    );
    let calls = recorder.take();
    let changing = |call: &&String| {
        ["lock", "sync", "make"]
            .iter()
            .any(|change| call.starts_with(change))
    };
    assert_eq!(calls.iter().find(changing), None);
}

fn chmod(path: &Path, mode: u32) {
    fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

#[test]
fn construction_walks_checks_locks_syncs_the_parent_and_makes_clean() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    let (_driver, _root) = Driver::open(recorder.clone(), &scratch.root()).unwrap();
    let calls = recorder.take();
    let names: Vec<_> = scratch
        .base
        .iter()
        .map(|name| name.to_str().unwrap())
        .collect();
    let mut expected = vec!["open-top /".to_owned(), "dir-status /".to_owned()];
    for pair in [&names[..], &["state"]].concat().windows(2) {
        let (above, name) = (pair[0], pair[1]);
        expected.push(format!("entry {above} {name}"));
        expected.push(format!("open-dir {above} {name}"));
        expected.push(format!("dir-status {name}"));
    }
    let base = names.last().unwrap();
    expected.push("lock state".to_owned());
    // The handle of the walk: the parent is not opened a second time.
    expected.push(format!("sync-dir {base}"));
    expected.push("make-dir state clean".to_owned());
    assert_eq!(calls, expected);
}

#[test]
fn clean_is_kept_and_a_start_goes_on_without_it() {
    let scratch = Scratch::new();
    drop(scratch.driver());
    fs::write(scratch.at("kept"), b"").unwrap();
    drop(scratch.driver());
    assert!(scratch.at("kept").exists());

    let scratch = Scratch::new();
    let recorder = Recorder::default();
    recorder.fail("make-dir", ErrorKind::StorageFull);
    let (driver, mut root) = Driver::open(recorder, &scratch.root()).unwrap();
    assert_eq!(driver.list(None, None, 9), Err(DiskError::NotFound));
    let op = DiskOp::CreateDir;
    assert_eq!(driver.create_dir(&dir("d")), Err(DiskError::Io { op }));
    root.sync_root().unwrap();
}

#[test]
fn a_failed_sync_of_the_parent_refuses_the_start() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    recorder.fail("sync-dir", ErrorKind::StorageFull);
    let refused = refusal(&recorder, &scratch.root());
    assert!(
        matches!(&refused, OpenError::Parent(error) if error.kind() == ErrorKind::StorageFull),
        "{refused:?}"
    );
    assert!(!scratch.at("").exists());
    // The refused start leaves no lock behind.
    let _driver = scratch.driver();
}

#[test]
fn a_second_driver_is_refused_until_both_halves_are_gone() {
    let scratch = Scratch::new();
    let (driver, root, _) = scratch.recorded_root();
    let locked = || {
        let refused = refusal(&Recorder::default(), &scratch.root());
        assert!(matches!(refused, OpenError::Locked), "{refused:?}");
    };
    locked();
    drop(driver);
    locked();
    drop(root);
    let _second = scratch.driver();
}

#[test]
fn a_lock_that_cannot_be_taken_is_not_told_as_held() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    recorder.fail("lock", ErrorKind::Unsupported);
    let refused = refusal(&recorder, &scratch.root());
    assert!(
        matches!(&refused, OpenError::Lock(error) if error.kind() == ErrorKind::Unsupported),
        "{refused:?}"
    );
}

#[test]
fn a_path_that_is_not_absolute_and_plain_is_refused() {
    let recorder = Recorder::default();
    for path in ["", "state", "/", "/a/../b"] {
        let refused = refusal(&recorder, Path::new(path));
        assert!(matches!(refused, OpenError::Path(_)), "{refused:?}");
    }
    assert_eq!(recorder.take(), Vec::<String>::new());
}

#[test]
fn a_root_that_is_missing_or_no_directory_is_refused() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    let missing = scratch.base.join("no");
    assert_refuses(
        &recorder,
        &missing,
        &missing,
        |fault| matches!(fault, Fault::Io(error) if error.kind() == ErrorKind::NotFound),
    );
    assert!(!missing.exists());
    let (file, pipe) = (scratch.base.join("file"), scratch.base.join("pipe"));
    fs::write(&file, b"").unwrap();
    make_pipe(&pipe);
    for path in [file, pipe] {
        assert_refuses(&recorder, &path, &path, |fault| {
            matches!(fault, Fault::NotDirectory)
        });
    }
}

#[test]
fn a_link_as_the_root_or_above_it_is_refused() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    let is_link = |fault: &Fault| matches!(fault, Fault::Link);
    let link = scratch.base.join("link");
    symlink(scratch.root(), &link).unwrap();
    // A slash at the end of a path makes the system follow the link.
    for path in [link.clone(), link.join("")] {
        assert_refuses(&recorder, &path, &link, is_link);
    }
    let above = scratch.base.join("above");
    symlink(&scratch.base, &above).unwrap();
    assert_refuses(&recorder, &above.join("state"), &above, is_link);
    // Exchanged after the look: the open says it.
    recorder.link("open-dir state");
    assert_refuses(&recorder, &scratch.root(), &scratch.root(), is_link);
}

#[test]
fn a_root_exchanged_before_its_open_is_refused() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    let state = scratch.root();
    let not_directory = |fault: &Fault| matches!(fault, Fault::NotDirectory);
    let exchanged = |fault: &Fault| matches!(fault, Fault::Exchanged);
    // The open that takes nothing but a directory finds something else.
    recorder.fail("open-dir state", ErrorKind::NotADirectory);
    assert_refuses(&recorder, &state, &state, not_directory);
    recorder.show("dir-status state", Kind::Special);
    assert_refuses(&recorder, &state, &state, exchanged);
    let (root, moved) = (scratch.root(), scratch.base.join("moved"));
    recorder.before("open-dir state", move || {
        fs::rename(&root, moved).unwrap();
        fs::create_dir(root).unwrap();
    });
    assert_refuses(&recorder, &state, &state, exchanged);
}

#[test]
fn a_root_another_account_owns_or_can_use_is_refused() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    let state = scratch.root();
    for right in [0o040, 0o020, 0o010, 0o004, 0o002, 0o001] {
        chmod(&state, 0o700 | right);
        assert_refuses(&recorder, &state, &state, |fault| {
            matches!(fault, Fault::Access)
        });
        // Refused, never repaired.
        let mode = fs::metadata(&state).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700 | right);
    }
    chmod(&state, 0o700);
    // The administrator's is not the daemon's either.
    for owner in [0, StdHost.account() + 1] {
        if owner == StdHost.account() {
            continue;
        }
        recorder.owned("state", owner);
        assert_refuses(&recorder, &state, &state, |fault| {
            matches!(fault, Fault::Owner)
        });
    }
}

#[test]
fn a_directory_above_the_root_that_another_account_can_change_is_refused() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    let above = scratch.base.join("above");
    let parent: PathBuf = above.join("parent");
    let state = parent.join("state");
    fs::create_dir_all(&state).unwrap();
    for (path, mode) in [(&above, 0o755), (&parent, 0o755), (&state, 0o700)] {
        chmod(path, mode);
    }
    // Others may read and search there, and the administrator own it.
    recorder.owned("above", 0);
    drop(Driver::open(recorder.clone(), &state).unwrap());
    recorder.take();
    for at in [&above, &parent] {
        for right in [0o020, 0o002] {
            chmod(at, 0o755 | right);
            assert_refuses(&recorder, &state, at, |fault| {
                matches!(fault, Fault::Access)
            });
        }
        chmod(at, 0o755);
    }
    for (at, name) in [(&above, "above"), (&parent, "parent")] {
        recorder.owned(name, StdHost.account() + 1);
        assert_refuses(&recorder, &state, at, |fault| matches!(fault, Fault::Owner));
    }
}

#[test]
fn open_error_messages_are_lowercase_without_a_trailing_period() {
    let cause = || ErrorKind::NotFound.into();
    let place = |fault| OpenError::Place(PathBuf::from("/a"), fault);
    for error in [
        OpenError::Path(PathBuf::from("a")),
        place(Fault::Io(cause())),
        place(Fault::Link),
        place(Fault::NotDirectory),
        place(Fault::Exchanged),
        place(Fault::Owner),
        place(Fault::Access),
        OpenError::Locked,
        OpenError::Lock(cause()),
        OpenError::Parent(cause()),
    ] {
        let message = error.to_string();
        assert!(message.starts_with(char::is_lowercase), "{message}");
        assert!(!message.ends_with('.'), "{message}");
    }
}
