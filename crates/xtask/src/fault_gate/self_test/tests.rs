// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The self-test's private directory: made by this user alone, checked
//! from handles, or refused.

use super::{Inspected, ancestry_problem, base_problem, left_behind, parent_problem, runner_ran};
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
    assert_eq!(base_problem(&base, &parent, &parent, &base, OWN), None);
    // Another user's directory put in its place.
    let foreign = dir(1000, 0o40700, 1, 3);
    assert!(
        base_problem(&foreign, &parent, &parent, &foreign, OWN)
            .unwrap()
            .contains("owned by uid 1000")
    );
    // One of this user's, but not made private.
    let open = dir(OWN, 0o40755, 1, 3);
    assert!(
        base_problem(&open, &parent, &parent, &open, OWN)
            .unwrap()
            .contains("mode 0755")
    );
    // A file, or a link resolved to one.
    let file = Inspected {
        dir: false,
        ..dir(OWN, 0o100_700, 1, 3)
    };
    assert!(
        base_problem(&file, &parent, &parent, &file, OWN)
            .unwrap()
            .contains("not a directory")
    );
    // Moved under another parent: its canonical parent is not the one
    // that was checked.
    let other = dir(OWN, 0o40755, 1, 9);
    assert!(
        base_problem(&base, &parent, &other, &base, OWN)
            .unwrap()
            .contains("not the parent that was checked")
    );
    // Its canonical path names another directory than the one opened.
    let elsewhere = dir(OWN, 0o40700, 1, 4);
    assert!(
        base_problem(&base, &parent, &parent, &elsewhere, OWN)
            .unwrap()
            .contains("not the directory that was opened")
    );
}

#[test]
fn ancestry_problem_refuses_a_path_another_user_can_change() {
    use std::path::PathBuf;
    let chain = |modes: &[(u32, u32)]| -> Vec<(PathBuf, Inspected)> {
        let mut path = PathBuf::from("/");
        modes
            .iter()
            .enumerate()
            .map(|(at, (uid, mode))| {
                if at > 0 {
                    path.push(format!("d{at}"));
                }
                (path.clone(), dir(*uid, *mode, 1, at as u64))
            })
            .collect()
    };
    let base = (OWN, 0o40700);
    // Root-owned and this user's directories that no one else can write.
    assert_eq!(
        ancestry_problem(&chain(&[(0, 0o40755), (OWN, 0o40755), base]), OWN),
        None
    );
    // A sticky directory others can write, over this user's entry.
    assert_eq!(
        ancestry_problem(&chain(&[(0, 0o41777), (OWN, 0o40755), base]), OWN),
        None
    );
    // Another user's directory: its owner can rename what is in it.
    assert!(
        ancestry_problem(&chain(&[(0, 0o40755), (1000, 0o40755), base]), OWN)
            .unwrap()
            .contains("owned by uid 1000")
    );
    // Writable by others and not sticky.
    assert!(
        ancestry_problem(&chain(&[(0, 0o40777), (OWN, 0o40755), base]), OWN)
            .unwrap()
            .contains("can replace /d1 in /")
    );
    // Sticky, but over another user's entry.
    assert!(
        ancestry_problem(&chain(&[(0, 0o41777), (1000, 0o40700), base]), OWN)
            .unwrap()
            .contains("can replace /d1 in /")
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

/// `private_base` on another thread, which must return within a bound:
/// a blocking open would hang the check.
#[cfg(unix)]
fn private_base_in_time(
    temporary: &std::path::Path,
    own: u32,
) -> Result<std::path::PathBuf, crate::Error> {
    let (send, receive) = std::sync::mpsc::channel();
    let temporary = temporary.to_path_buf();
    std::thread::spawn(move || send.send(private_base(&temporary, own)));
    receive
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("private_base did not return: an open blocked")
}

#[cfg(unix)]
#[test]
fn private_base_refuses_a_fifo_parent_without_opening_it() {
    let temporary = temporary("fifo");
    let own = process_uid(&temporary).unwrap();
    let fifo = temporary.join("xtask-self-test");
    let made = crate::Command::new("mkfifo").arg(&fifo).status().unwrap();
    assert!(made.success());
    let refused = private_base_in_time(&temporary, own)
        .unwrap_err()
        .to_string();
    assert!(refused.contains("is not a directory"), "{refused}");
    crate::fixture::remove_dir(&temporary).unwrap();
}

#[cfg(unix)]
#[test]
fn private_base_refuses_an_ancestor_others_can_rename_in() {
    use std::os::unix::fs::PermissionsExt;
    let temporary = temporary("ancestry");
    let own = process_uid(&temporary).unwrap();
    // Group and others may write, and nothing keeps them from renaming
    // this user's entries.
    std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(0o777)).unwrap();
    let refused = private_base_in_time(&temporary, own)
        .unwrap_err()
        .to_string();
    assert!(refused.starts_with("MISSING: "), "{refused}");
    assert!(
        refused.contains("can replace") && refused.contains(&temporary.display().to_string()),
        "{refused}"
    );
    crate::fixture::remove_dir(&temporary).unwrap();
}

#[cfg(unix)]
#[test]
fn private_base_accepts_a_sticky_ancestor_over_this_user_s_entry() {
    use std::os::unix::fs::PermissionsExt;
    let temporary = temporary("sticky");
    let own = process_uid(&temporary).unwrap();
    std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(0o1777)).unwrap();
    let base = private_base_in_time(&temporary, own).unwrap();
    assert!(base.starts_with(temporary.join("xtask-self-test")));
    crate::fixture::remove_dir(&temporary).unwrap();
}

/// The replacements between a parent's inspection and its open, which no
/// test can time: each is planted between the two calls instead.
#[cfg(unix)]
#[test]
fn a_directory_replaced_after_its_inspection_is_not_opened_as_it() {
    let temporary = temporary("replaced");
    let path = temporary.join("parent");
    std::fs::create_dir(&path).unwrap();
    let seen = Inspected::directory(&path).unwrap();
    // A FIFO in its place: the open of `path/.` fails at once.
    std::fs::remove_dir(&path).unwrap();
    let made = crate::Command::new("mkfifo").arg(&path).status().unwrap();
    assert!(made.success());
    let (send, receive) = std::sync::mpsc::channel();
    let fifo = path.clone();
    std::thread::spawn(move || send.send(Inspected::open_dir(&fifo, &seen)));
    let found = receive
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the open blocked");
    assert!(
        found
            .unwrap_err()
            .contains("cannot be opened as a directory")
    );
    // A link to another directory in its place: the handle is not the
    // directory seen.
    std::fs::remove_file(&path).unwrap();
    let other = temporary.join("other");
    std::fs::create_dir(&other).unwrap();
    std::os::unix::fs::symlink(&other, &path).unwrap();
    assert!(
        Inspected::open_dir(&path, &seen)
            .unwrap_err()
            .contains("was replaced after it was inspected")
    );
    crate::fixture::remove_dir(&temporary).unwrap();
}
