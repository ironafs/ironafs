// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The driver's construction (seams and scheduling specification, 5.5,
//! point 6): the walk, the checks and the lock. The rights are real ones;
//! another account, the administrator's and another volume are shown by the
//! host.

use std::fs::{self, Permissions};
use std::io::ErrorKind;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use super::{Recorder, Scratch, StdHost, make_pipe};
use crate::driver::Driver;
use crate::driver::construction::{Cause, Fault, OpenError};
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
    assert_changed_nothing(recorder);
}

/// Asserts that the directory at `at` counts as missing for `cause`, and
/// that nothing was locked, synced or made.
#[track_caller]
fn assert_missing(recorder: &Recorder, root: &Path, at: &Path, cause: Cause) {
    let refused = refusal(recorder, root);
    assert!(
        matches!(&refused, OpenError::Missing(place, found) if place == at && *found == cause),
        "{refused:?}"
    );
    assert_changed_nothing(recorder);
}

#[track_caller]
fn assert_changed_nothing(recorder: &Recorder) {
    let calls = recorder.take();
    let only_looks = |call: &&String| {
        let name = call.split(' ').next().unwrap();
        ["open-top", "open-above", "open-dir", "dir-status", "entry"].contains(&name)
    };
    assert_eq!(calls.iter().find(|call| !only_looks(call)), None);
}

/// The directories `above`, `parent` and `state` of a test, each in the one
/// before, with the rights an administrator would give them.
fn make_path(base: &Path) -> [PathBuf; 3] {
    let above = base.join("above");
    let parent = above.join("parent");
    let state = parent.join("state");
    fs::create_dir_all(&state).unwrap();
    for (path, mode) in [(&above, 0o755), (&parent, 0o755), (&state, 0o700)] {
        chmod(path, mode);
    }
    [above, parent, state]
}

fn chmod(path: &Path, mode: u32) {
    fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

#[test]
fn construction_walks_checks_locks_and_makes_nothing() {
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
        let open = if name == "state" {
            "open-dir"
        } else {
            "open-above"
        };
        expected.push(format!("{open} {above} {name}"));
        expected.push(format!("dir-status {name}"));
    }
    expected.push("lock state".to_owned());
    assert_eq!(calls, expected);
    assert_eq!(fs::read_dir(scratch.root()).unwrap().count(), 0);
}

/// An entry's path, mode, time of change and bytes.
type Entry = (PathBuf, u32, (i64, i64), Vec<u8>);

/// Every entry below `dir`.
fn entries_below(dir: &Path) -> Vec<Entry> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let status = fs::symlink_metadata(&path).unwrap();
        let bytes = if status.is_dir() {
            found.extend(entries_below(&path));
            Vec::new()
        } else {
            fs::read(&path).unwrap()
        };
        let changed = (status.ctime(), status.ctime_nsec());
        found.push((path, status.mode(), changed, bytes));
    }
    found.sort();
    found
}

#[test]
fn construction_changes_nothing_in_the_root_whatever_it_holds() {
    let scratch = Scratch::new();
    let state = scratch.root();
    let same = || {
        let before = entries_below(&state);
        drop(Driver::open(StdHost, &state).unwrap());
        assert_eq!(entries_below(&state), before);
    };
    same();
    // The driver knows no format: records it can name, and then those of a
    // release it does not know.
    fs::write(state.join("cfggen-a"), b"record").unwrap();
    fs::create_dir(state.join("clean")).unwrap();
    fs::write(state.join("clean/chunk"), b"chunk").unwrap();
    same();
    fs::write(state.join("newer"), b"version 9").unwrap();
    chmod(&state.join("newer"), 0o644);
    chmod(&state.join("clean"), 0o755);
    same();
}

#[test]
fn a_daemon_that_runs_as_root_is_refused() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    recorder.runs_as(0);
    // The directory is the administrator's own then, so no later check
    // refuses it.
    recorder.owned("state", 0);
    let refused = refusal(&recorder, &scratch.root());
    assert!(matches!(refused, OpenError::Administrator), "{refused:?}");
    assert_eq!(recorder.take(), Vec::<String>::new());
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
    // The other half alone keeps the lock too.
    let second = scratch.driver();
    locked();
    drop(second);
    let _third = scratch.driver();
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
    for path in ["", "state", "a/state", "/", "/a/../b"] {
        let refused = refusal(&recorder, Path::new(path));
        assert!(matches!(refused, OpenError::Path(_)), "{refused:?}");
    }
    assert_eq!(recorder.take(), Vec::<String>::new());
}

#[test]
fn a_missing_component_is_missing_and_nothing_is_made() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    let path = make_path(&scratch.base);
    let state = &path[2];
    for at in &path {
        fs::remove_dir_all(at).unwrap();
        assert_missing(&recorder, state, at, Cause::Absent);
        assert!(!at.exists());
        make_path(&scratch.base);
        drop(Driver::open(recorder.clone(), state).unwrap());
        recorder.take();
    }
    // There at the look, and gone at the open.
    for (open, at) in [
        ("open-above above", &path[0]),
        ("open-above parent", &path[1]),
        ("open-dir state", state),
    ] {
        recorder.fail(open, ErrorKind::NotFound);
        assert_missing(&recorder, state, at, Cause::Absent);
    }
}

#[test]
fn a_failed_look_or_open_is_not_told_as_missing() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    let [_, parent, state] = make_path(&scratch.base);
    let denied = |fault: &Fault| matches!(fault, Fault::Io(error) if error.kind() == ErrorKind::PermissionDenied);
    for (call, at) in [
        ("entry parent", &parent),
        ("open-above parent", &parent),
        ("dir-status parent", &parent),
        ("entry state", &state),
        ("open-dir state", &state),
        ("dir-status state", &state),
    ] {
        recorder.fail(call, ErrorKind::PermissionDenied);
        assert_refuses(&recorder, &state, at, denied);
    }
    // The handle is held, so nothing it tells means an absent entry.
    recorder.fail("dir-status state", ErrorKind::NotFound);
    assert_refuses(&recorder, &state, &state, |fault| {
        matches!(fault, Fault::Io(_))
    });
}

#[test]
fn a_root_that_is_no_directory_is_refused() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    let not_directory = |fault: &Fault| matches!(fault, Fault::NotDirectory);
    let (file, pipe) = (scratch.base.join("file"), scratch.base.join("pipe"));
    fs::write(&file, b"").unwrap();
    make_pipe(&pipe);
    for path in [file, pipe] {
        assert_refuses(&recorder, &path, &path, not_directory);
    }
    // The look saw a directory: the open says it, or the handle does.
    let state = scratch.root();
    recorder.fail("open-dir state", ErrorKind::NotADirectory);
    assert_refuses(&recorder, &state, &state, not_directory);
    recorder.show("dir-status state", Kind::Special);
    assert_refuses(&recorder, &state, &state, not_directory);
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
fn a_component_exchanged_before_its_open_is_missing() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    let path = make_path(&scratch.base);
    let opens = ["open-above above", "open-above parent", "open-dir state"];
    for (index, (open, at)) in opens.into_iter().zip(&path).enumerate() {
        let base = scratch.base.clone();
        let (from, moved) = (at.clone(), base.join(format!("moved{index}")));
        recorder.before(open, move || {
            fs::rename(from, moved).unwrap();
            make_path(&base);
        });
        assert_missing(&recorder, &path[2], at, Cause::Exchanged);
        // What is there now is sound.
        drop(Driver::open(recorder.clone(), &path[2]).unwrap());
        recorder.take();
    }
    // The same inode number on another volume is also an exchange.
    let opened = recorder.clone();
    recorder.before("open-above parent", move || opened.elsewhere(&["parent"]));
    assert_missing(&recorder, &path[2], &path[1], Cause::Exchanged);
}

#[test]
fn a_root_on_another_volume_than_its_parent_is_refused() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    let [_, _, state] = make_path(&scratch.base);
    recorder.elsewhere(&["state"]);
    // Told before the owner, which is the mounted volume's.
    recorder.owned("state", 0);
    assert_refuses(&recorder, &state, &state, |fault| {
        matches!(fault, Fault::Volume)
    });
    // The parent can be where the volume is mounted.
    recorder.owned("state", StdHost.account());
    recorder.elsewhere(&["parent", "state"]);
    drop(Driver::open(recorder, &state).unwrap());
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
fn the_root_requires_read_write_and_search_for_its_owner() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    let state = scratch.root();
    let no_access = |fault: &Fault| matches!(fault, Fault::OwnerAccess);
    for mode in [0o600, 0o500] {
        chmod(&state, mode);
        assert_refuses(&recorder, &state, &state, no_access);
    }
    chmod(&state, 0o700);
    // Without the right to read, the tests' host could not open it.
    recorder.mode("dir-status state", 0o300);
    assert_refuses(&recorder, &state, &state, no_access);
    drop(Driver::open(recorder, &state).unwrap());
}

#[test]
fn a_directory_above_the_root_that_another_account_can_change_is_refused() {
    let scratch = Scratch::new();
    let recorder = Recorder::default();
    let [above, parent, state] = make_path(&scratch.base);
    // Others may read there, or only search.
    for mode in [0o755, 0o711] {
        chmod(&parent, mode);
        drop(Driver::open(recorder.clone(), &state).unwrap());
        recorder.take();
    }
    let top = Path::new("/");
    let access = |fault: &Fault| matches!(fault, Fault::Access);
    for right in [0o020, 0o002] {
        recorder.mode("dir-status /", 0o755 | right);
        assert_refuses(&recorder, &state, top, access);
        for at in [&above, &parent] {
            chmod(at, 0o755 | right);
            assert_refuses(&recorder, &state, at, access);
            chmod(at, 0o755);
        }
    }
    for (at, name) in [(top, "/"), (&above, "above"), (&parent, "parent")] {
        // Nor may the daemon own it.
        for owner in [StdHost.account(), StdHost.account() + 1] {
            recorder.owned(name, owner);
            assert_refuses(&recorder, &state, at, |fault| matches!(fault, Fault::Owner));
        }
    }
    // A missing child must not turn a refusal into a wait for the child.
    chmod(&above, 0o775);
    recorder.fail("entry parent", ErrorKind::NotFound);
    assert_refuses(&recorder, &state, &above, access);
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
        place(Fault::Volume),
        place(Fault::Owner),
        place(Fault::OwnerAccess),
        place(Fault::Access),
        OpenError::Locked,
        OpenError::Lock(cause()),
        OpenError::Administrator,
        OpenError::Missing(PathBuf::from("/a"), Cause::Absent),
        OpenError::Missing(PathBuf::from("/a"), Cause::Exchanged),
    ] {
        let message = error.to_string();
        assert!(!message.is_empty(), "{error:?}");
        assert_eq!(message, message.to_lowercase());
        assert!(!message.ends_with('.'), "{message}");
    }
}
