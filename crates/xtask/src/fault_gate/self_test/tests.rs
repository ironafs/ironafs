// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The self-test's private directory: made by this user alone, or refused.

use super::owner_problem;
#[cfg(unix)]
use super::private_base;

/// A fresh temporary directory of this test's own, to stand for the host's.
#[cfg(unix)]
fn temporary(case: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("fault-private-{case}-{}", std::process::id()));
    crate::fixture::remove_dir(&dir).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::canonicalize(dir).unwrap()
}

#[cfg(unix)]
#[test]
fn private_base_is_made_by_this_user_alone_with_mode_0700() {
    use std::os::unix::fs::PermissionsExt;
    let temporary = temporary("made");
    let base = private_base(&temporary).unwrap();
    let mode = std::fs::metadata(&base).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o700);
    assert!(base.starts_with(temporary.join("xtask-self-test")));
    crate::fixture::remove_dir(&temporary).unwrap();
}

#[cfg(unix)]
#[test]
fn private_base_refuses_one_that_already_exists() {
    let temporary = temporary("exists");
    let base = private_base(&temporary).unwrap();
    std::fs::write(base.join("planted"), "").unwrap();
    assert!(
        private_base(&temporary)
            .unwrap_err()
            .to_string()
            .contains("already exists")
    );
    assert!(base.join("planted").exists());
    crate::fixture::remove_dir(&temporary).unwrap();
}

#[cfg(unix)]
#[test]
fn private_base_refuses_a_parent_that_is_a_link() {
    let temporary = temporary("link");
    let elsewhere = temporary.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, temporary.join("xtask-self-test")).unwrap();
    assert!(
        private_base(&temporary)
            .unwrap_err()
            .to_string()
            .contains("is a link")
    );
    crate::fixture::remove_dir(&temporary).unwrap();
}

#[test]
fn owner_problem_refuses_another_owner_and_a_parent_others_can_write() {
    assert_eq!(owner_problem(501, 501, 0o700), None);
    assert_eq!(owner_problem(501, 501, 0o755), None);
    assert!(
        owner_problem(0, 501, 0o755)
            .unwrap()
            .contains("owned by uid 0")
    );
    assert!(
        owner_problem(501, 501, 0o777)
            .unwrap()
            .contains("others can write")
    );
    assert!(
        owner_problem(501, 501, 0o775)
            .unwrap()
            .contains("others can write")
    );
}
