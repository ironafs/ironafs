// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent sample declarations.

use crate::dump::harness::{command, role, run};

const ENTRY: &str = "cases::child";

#[ignore]
#[test]
fn marker_a() {}
#[test]
#[ignore]
fn marker_b() {}
#[test]
#[ignore]
fn privileged_a() {}
#[ignore = "requires a configured system"]
#[test]
fn privileged_b() {}
#[cfg(target_env = "gnu")]
#[ignore]
#[test]
fn single() {}

mod ports {
    #[test]
    #[ignore]
    fn sandbox_case() {}
    #[ignore]
    #[test]
    fn local_only() {}
}

#[test]
fn parent() {
    run(&mut command(ENTRY, "launch"));
}

#[test]
#[ignore = "run only as a child of cases::parent"]
fn child() {
    let Some(role) = role() else { return };
    match role.as_str() {
        "launch" => {}
        _ => panic!("unknown role"),
    }
}

/// ```
/// #[test]
/// #[ignore]
/// fn rustdoc_example() {}
/// ```
fn documented() {}
