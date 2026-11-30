// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The private directory: each directory on its path judged from the
//! filesystem root down before anything is made below it, the leaf made
//! by this user alone, and removed only while it is the one this run made.

use super::{Inspected, Parent, component_problem, leaf_problem, parent_problem};
#[cfg(unix)]
use super::{make, process_uid};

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
fn component_problem_refuses_a_directory_another_user_can_change() {
    let path = std::path::Path::new("/d1");
    // Root-owned and this user's directories that no one else can write.
    assert_eq!(component_problem(path, &dir(0, 0o40755, 1, 2), OWN), None);
    assert_eq!(component_problem(path, &dir(OWN, 0o40700, 1, 2), OWN), None);
    // A sticky directory others can write.
    assert_eq!(component_problem(path, &dir(0, 0o41777, 1, 2), OWN), None);
    // Another user's directory: its owner can rename what is in it.
    assert!(
        component_problem(path, &dir(1000, 0o40755, 1, 2), OWN)
            .unwrap()
            .contains("owned by uid 1000")
    );
    // Writable by group or others and not sticky.
    for mode in [0o40775, 0o40757, 0o40777] {
        assert!(
            component_problem(path, &dir(OWN, mode, 1, 2), OWN)
                .unwrap()
                .contains("can replace what is in /d1")
        );
    }
    let file = Inspected {
        dir: false,
        ..dir(OWN, 0o100_644, 1, 2)
    };
    assert!(
        component_problem(path, &file, OWN)
            .unwrap()
            .contains("not a directory")
    );
}

#[test]
fn the_self_test_s_parent_must_be_this_user_s_alone() {
    let protected = [
        dir(0, 0o41777, 1, 2),
        dir(OWN, 0o40755, 1, 2),
        dir(OWN, 0o40700, 1, 2),
    ];
    for parent in protected {
        assert_eq!(parent_problem(&parent, Parent::Protected, OWN), None);
    }
    assert_eq!(
        parent_problem(&dir(OWN, 0o40755, 1, 2), Parent::Own, OWN),
        None
    );
    assert!(
        parent_problem(&dir(0, 0o40755, 1, 2), Parent::Own, OWN)
            .unwrap()
            .contains("owned by uid 0")
    );
    assert!(
        parent_problem(&dir(OWN, 0o41777, 1, 2), Parent::Own, OWN)
            .unwrap()
            .contains("group or others can write")
    );
}

#[test]
fn leaf_problem_refuses_a_leaf_this_run_did_not_make_private() {
    assert_eq!(leaf_problem(&dir(OWN, 0o40700, 1, 3), OWN), None);
    assert!(
        leaf_problem(&dir(1000, 0o40700, 1, 3), OWN)
            .unwrap()
            .contains("owned by uid 1000")
    );
    assert!(
        leaf_problem(&dir(OWN, 0o40755, 1, 3), OWN)
            .unwrap()
            .contains("mode 0755")
    );
}

/// A fresh temporary directory of this test's own, to stand for the
/// host's or the checkout's.
#[cfg(unix)]
fn temporary(case: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("fault-private-{case}-{}", std::process::id()));
    crate::fixture::remove_dir(&dir).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::canonicalize(dir).unwrap()
}

/// `make` on another thread, which must return within a bound: a
/// blocking open would hang the check.
#[cfg(unix)]
fn make_in_time(top: &std::path::Path, rule: Parent) -> Result<super::PrivateDir, String> {
    let (send, receive) = std::sync::mpsc::channel();
    let top = top.to_path_buf();
    std::thread::spawn(move || send.send(make(&top, &["xtask-self-test"], "leaf", rule)));
    receive
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("make did not return: an open blocked")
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
fn the_leaf_is_made_by_this_user_alone_with_mode_0700_and_removed() {
    use std::os::unix::fs::PermissionsExt;
    let temporary = temporary("made");
    for rule in [Parent::Own, Parent::Protected] {
        let made = make_in_time(&temporary, rule).unwrap();
        let path = made.path().to_path_buf();
        assert_eq!(path, temporary.join("xtask-self-test").join("leaf"));
        for dir in [&path, &temporary.join("xtask-self-test")] {
            let permissions = std::fs::metadata(dir).unwrap().permissions();
            assert_eq!(permissions.mode() & 0o777, 0o700);
        }
        crate::fixture::write_file(&path.join("inside").join("file"), "x").unwrap();
        made.remove().unwrap();
        assert!(!path.exists());
        assert!(temporary.join("xtask-self-test").is_dir());
    }
    crate::fixture::remove_dir(&temporary).unwrap();
}

#[cfg(unix)]
#[test]
fn an_existing_leaf_is_refused_and_kept() {
    let temporary = temporary("exists");
    let kept = temporary.join("xtask-self-test").join("leaf").join("kept");
    crate::fixture::write_file(&kept, "kept\n").unwrap();
    let refused = make_in_time(&temporary, Parent::Protected).unwrap_err();
    assert!(refused.contains("already exists"), "{refused}");
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "kept\n");
    crate::fixture::remove_dir(&temporary).unwrap();
}

#[cfg(unix)]
#[test]
fn a_parent_that_is_a_link_or_others_can_write_is_refused_before_the_leaf() {
    use std::os::unix::fs::PermissionsExt;
    let temporary = temporary("link");
    let elsewhere = temporary.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, temporary.join("xtask-self-test")).unwrap();
    let refused = make_in_time(&temporary, Parent::Protected).unwrap_err();
    assert!(refused.contains("is a link"), "{refused}");
    assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0);
    std::fs::remove_file(temporary.join("xtask-self-test")).unwrap();
    std::fs::create_dir(temporary.join("xtask-self-test")).unwrap();
    std::fs::set_permissions(
        temporary.join("xtask-self-test"),
        std::fs::Permissions::from_mode(0o775),
    )
    .unwrap();
    for rule in [Parent::Own, Parent::Protected] {
        let refused = make_in_time(&temporary, rule).unwrap_err();
        assert!(refused.contains("can replace what is in"), "{refused}");
    }
    assert_eq!(
        std::fs::read_dir(temporary.join("xtask-self-test"))
            .unwrap()
            .count(),
        0
    );
    crate::fixture::remove_dir(&temporary).unwrap();
}

#[cfg(unix)]
#[test]
fn a_fifo_on_the_path_is_refused_without_opening_it() {
    let temporary = temporary("fifo");
    let fifo = temporary.join("xtask-self-test");
    let made = crate::Command::new("mkfifo").arg(&fifo).status().unwrap();
    assert!(made.success());
    let refused = make_in_time(&temporary, Parent::Own).unwrap_err();
    assert!(refused.contains("is not a directory"), "{refused}");
    crate::fixture::remove_dir(&temporary).unwrap();
}

#[cfg(unix)]
#[test]
fn an_ancestor_others_can_rename_in_is_refused_before_anything_is_made() {
    use std::os::unix::fs::PermissionsExt;
    let temporary = temporary("ancestry");
    // Group and others may write, and nothing keeps them from renaming
    // this user's entries.
    std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(0o777)).unwrap();
    let refused = make_in_time(&temporary, Parent::Own).unwrap_err();
    assert!(
        refused.contains("can replace") && refused.contains(&temporary.display().to_string()),
        "{refused}"
    );
    // The ancestry is refused before either directory is made.
    assert_eq!(std::fs::read_dir(&temporary).unwrap().count(), 0);
    crate::fixture::remove_dir(&temporary).unwrap();
}

#[cfg(unix)]
#[test]
fn a_sticky_ancestor_over_this_user_s_entry_is_accepted() {
    use std::os::unix::fs::PermissionsExt;
    let temporary = temporary("sticky");
    std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(0o1777)).unwrap();
    let made = make_in_time(&temporary, Parent::Own).unwrap();
    assert!(made.path().starts_with(temporary.join("xtask-self-test")));
    made.remove().unwrap();
    crate::fixture::remove_dir(&temporary).unwrap();
}

#[cfg(unix)]
#[test]
fn a_leaf_replaced_during_the_run_is_left_in_place() {
    let temporary = temporary("replaced-leaf");
    let made = make_in_time(&temporary, Parent::Protected).unwrap();
    let path = made.path().to_path_buf();
    // Another real directory in the leaf's place; the one made is kept
    // aside, so the replacement cannot reuse its inode.
    std::fs::rename(&path, temporary.join("aside")).unwrap();
    let kept = path.join("kept");
    crate::fixture::write_file(&kept, "kept\n").unwrap();
    let refused = made.remove().unwrap_err();
    assert!(refused.contains("is left in place"), "{refused}");
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "kept\n");
    crate::fixture::remove_dir(&temporary).unwrap();
}

#[cfg(unix)]
#[test]
fn a_leaf_whose_parent_was_replaced_is_left_in_place() {
    let temporary = temporary("replaced-parent");
    let made = make_in_time(&temporary, Parent::Protected).unwrap();
    let parent = temporary.join("xtask-self-test");
    std::fs::rename(&parent, temporary.join("aside")).unwrap();
    let kept = made.path().join("kept");
    crate::fixture::write_file(&kept, "kept\n").unwrap();
    let refused = made.remove().unwrap_err();
    assert!(refused.contains("is left in place"), "{refused}");
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "kept\n");
    crate::fixture::remove_dir(&temporary).unwrap();
}

/// The replacements between a directory's inspection and its open, which
/// no test can time: each is planted between the two calls instead. The
/// directory inspected is kept aside, not removed, so no replacement can
/// be given its inode.
#[cfg(unix)]
#[test]
fn a_directory_replaced_after_its_inspection_is_not_opened_as_it() {
    let temporary = temporary("replaced");
    let path = temporary.join("parent");
    std::fs::create_dir(&path).unwrap();
    let seen = Inspected::directory(&path).unwrap();
    std::fs::rename(&path, temporary.join("aside")).unwrap();
    // A FIFO in its place: the open of `path/.` fails at once.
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
