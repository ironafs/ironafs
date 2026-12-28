// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Diagnostics from rejected real-server mount invocations.

use std::{fs, process::Command};

#[expect(
    clippy::disallowed_types,
    reason = "rule 7: the test invokes the built mount program to inspect its diagnostics"
)]
#[test]
fn mount_lab_refuses_outer_namespace_before_announcing_servers() {
    let outside = fs::read_link("/proc/self/ns/mnt").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ironafs-rx-mount"))
        .args(["mount-lab", "/"])
        .arg(outside)
        .args([
            "1000",
            "1000",
            "test.invalid",
            "vol",
            "127.0.0.1:7003",
            "127.0.0.1:7000",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let diagnostic = String::from_utf8(output.stderr).unwrap();
    assert!(
        diagnostic.contains("mount requires a separate mount namespace"),
        "{diagnostic}"
    );
    assert!(!diagnostic.contains("using real servers"), "{diagnostic}");
}
