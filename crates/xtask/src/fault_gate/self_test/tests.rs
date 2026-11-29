// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The self-test's private directory: made by this user alone, checked
//! from handles, or refused.

use super::{Inspected, base_problem, left_behind, parent_problem, runner_ran};
#[cfg(unix)]
use super::{private_base, process_uid};

/// A fresh temporary directory of this test's own, to stand for the host's.
#[cfg(unix)]
fn temporary(case: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("fault-private-{case}-{}", std::process::id()));
    crate::fixture::remove_dir(&dir).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::canonicalize(dir).unwrap()
}

const OWN: u32 = 501;

fn dir(uid: u32, mode: u32, dev: u64, ino: u64) -> Inspected {
    Inspected {
        dir: true,
        uid,
        mode,
        dev,
        ino,
    }
}

#[test]
fn parent_problem_refuses_a_foreign_owner_a_writable_parent_and_a_file() {
    assert_eq!(parent_problem(&dir(OWN, 0o40755, 1, 2), OWN), None);
    assert_eq!(parent_problem(&dir(OWN, 0o40700, 1, 2), OWN), None);
    assert!(
        parent_problem(&dir(0, 0o40755, 1, 2), OWN)
            .unwrap()
            .contains("owned by uid 0")
    );
    assert!(
        parent_problem(&dir(OWN, 0o40775, 1, 2), OWN)
            .unwrap()
            .contains("group or others can write")
    );
    assert!(
        parent_problem(&dir(OWN, 0o40757, 1, 2), OWN)
            .unwrap()
            .contains("group or others can write")
    );
    let file = Inspected {
        dir: false,
        ..dir(OWN, 0o100_644, 1, 2)
    };
    assert!(
        parent_problem(&file, OWN)
            .unwrap()
            .contains("not a directory")
    );
}

#[test]
fn base_problem_refuses_a_base_replaced_after_its_creation() {
    let parent = dir(OWN, 0o40755, 1, 2);
    let base = dir(OWN, 0o40700, 1, 3);
    assert_eq!(base_problem(&base, &parent, &parent, OWN), None);
    // Another user's directory put in its place.
    assert!(
        base_problem(&dir(1000, 0o40700, 1, 3), &parent, &parent, OWN)
            .unwrap()
            .contains("owned by uid 1000")
    );
    // One of this user's, but not made private.
    assert!(
        base_problem(&dir(OWN, 0o40755, 1, 3), &parent, &parent, OWN)
            .unwrap()
            .contains("mode 0755")
    );
    // A file, or a link resolved to one.
    let file = Inspected {
        dir: false,
        ..dir(OWN, 0o100_700, 1, 3)
    };
    assert!(
        base_problem(&file, &parent, &parent, OWN)
            .unwrap()
            .contains("not a directory")
    );
    // Moved under another parent: its canonical parent is not the one
    // that was checked.
    let other = dir(OWN, 0o40755, 1, 9);
    assert!(
        base_problem(&base, &parent, &other, OWN)
            .unwrap()
            .contains("not the parent that was checked")
    );
}

#[cfg(unix)]
#[test]
fn process_uid_is_the_owner_of_a_file_this_run_creates() {
    use std::os::unix::fs::MetadataExt;
    let temporary = temporary("uid");
    let own = process_uid(&temporary).unwrap();
    let made = temporary.join("made");
    std::fs::write(&made, "").unwrap();
    assert_eq!(std::fs::metadata(&made).unwrap().uid(), own);
    assert_eq!(std::fs::read_dir(&temporary).unwrap().count(), 1);
    crate::fixture::remove_dir(&temporary).unwrap();
}

#[cfg(unix)]
#[test]
fn private_base_is_made_by_this_user_alone_with_mode_0700() {
    use std::os::unix::fs::PermissionsExt;
    let temporary = temporary("made");
    let own = process_uid(&temporary).unwrap();
    let base = private_base(&temporary, own).unwrap();
    let mode = std::fs::metadata(&base).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o700);
    assert!(base.starts_with(temporary.join("xtask-self-test")));
    crate::fixture::remove_dir(&temporary).unwrap();
}

#[cfg(unix)]
#[test]
fn private_base_refuses_one_that_already_exists() {
    let temporary = temporary("exists");
    let own = process_uid(&temporary).unwrap();
    let base = private_base(&temporary, own).unwrap();
    std::fs::write(base.join("planted"), "").unwrap();
    assert!(
        private_base(&temporary, own)
            .unwrap_err()
            .to_string()
            .contains("already exists")
    );
    assert!(base.join("planted").exists());
    crate::fixture::remove_dir(&temporary).unwrap();
}

#[cfg(unix)]
#[test]
fn private_base_refuses_a_parent_that_is_a_link_or_others_can_write() {
    use std::os::unix::fs::PermissionsExt;
    let temporary = temporary("link");
    let own = process_uid(&temporary).unwrap();
    let elsewhere = temporary.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, temporary.join("xtask-self-test")).unwrap();
    assert!(
        private_base(&temporary, own)
            .unwrap_err()
            .to_string()
            .contains("is a link")
    );
    std::fs::remove_file(temporary.join("xtask-self-test")).unwrap();
    std::fs::create_dir(temporary.join("xtask-self-test")).unwrap();
    std::fs::set_permissions(
        temporary.join("xtask-self-test"),
        std::fs::Permissions::from_mode(0o775),
    )
    .unwrap();
    assert!(
        private_base(&temporary, own)
            .unwrap_err()
            .to_string()
            .contains("group or others can write")
    );
    assert_eq!(
        std::fs::read_dir(temporary.join("xtask-self-test"))
            .unwrap()
            .count(),
        0
    );
    crate::fixture::remove_dir(&temporary).unwrap();
}

/// A fresh directory of this test's own, on every host.
fn scratch(case: &str) -> std::path::PathBuf {
    let dir =
        crate::fixture::fresh_dir(&std::env::temp_dir(), &format!("fault-after-{case}")).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_runner_record_is_credited_only_from_an_empty_read() {
    let dir = scratch("log");
    let log = dir.join("forwarding-runner.log");
    // Never initialized, or not readable as a file: not credited.
    assert!(matches!(runner_ran(&log), Err(crate::Error::Missing(_))));
    std::fs::create_dir(&log).unwrap();
    assert!(matches!(runner_ran(&log), Err(crate::Error::Missing(_))));
    std::fs::remove_dir(&log).unwrap();
    std::fs::write(&log, "").unwrap();
    assert!(!runner_ran(&log).unwrap());
    std::fs::write(&log, "cargo test\n").unwrap();
    assert!(runner_ran(&log).unwrap());
    crate::fixture::remove_dir(&dir).unwrap();
}

#[test]
fn cleanup_is_credited_only_when_absent_or_read_empty() {
    let dir = scratch("cleanup");
    let private = dir.join("xtask-self-test");
    assert!(!left_behind(&private).unwrap());
    std::fs::create_dir(&private).unwrap();
    assert!(!left_behind(&private).unwrap());
    std::fs::write(private.join("check-fault-release-1"), "").unwrap();
    assert!(left_behind(&private).unwrap());
    crate::fixture::remove_dir(&private).unwrap();
    // A file where the directory should be cannot be read as one.
    std::fs::write(&private, "").unwrap();
    assert!(matches!(
        left_behind(&private),
        Err(crate::Error::Missing(_))
    ));
    crate::fixture::remove_dir(&dir).unwrap();
}
