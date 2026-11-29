// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the self-test credits after a case: the runner's record and a
//! stage's cleanup, only from reads.

use super::{left_behind, runner_ran};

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
