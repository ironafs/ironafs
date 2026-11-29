// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The texts `check-fault` holds: the six files of `ironafs-disk` in its
//! gate-only phase, byte for byte, and the files it writes for its own
//! runs. A change to any of them is a change to this module in the same
//! pull request.

/// The package's directory, relative to the workspace root.
pub(crate) const DIR: &str = "crates/ironafs-disk";

/// `Cargo.toml`, exactly.
pub(crate) const CARGO_TOML: &str = r#"# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

# ADR 0004, C4, point 3: the one home of the Cargo feature `fault`, in its
# gate-only phase: no dependency of any kind and no build script. Its text
# is held by `cargo xtask check-fault`, which refuses any other.
[package]
name = "ironafs-disk"
description = "IronAFS's Disk driver over std::fs; in its first phase, only the fault feature and its gate"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
repository.workspace = true
publish.workspace = true

# Off by default: no `default` key.
[features]
fault = []

[lints]
workspace = true
"#;

/// `src/lib.rs`, exactly.
pub(crate) const LIB_RS: &str = r"// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `Disk` driver over `std::fs` (ADR 0004, C4, point 3), in its
//! gate-only phase: the Cargo feature `fault` and its one gate, and nothing
//! else. Every fault and crash-point entry point is reached only through
//! the gate (test strategy, S4).

mod gate;
";

/// `src/gate.rs`, exactly.
pub(crate) const GATE_RS: &str = r#"// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The vocabulary of the fault gate: the sites where a fault or crash point
//! may act, and what an entry point makes a site do.

mod door;
#[cfg(test)]
mod tests;

#[cfg_attr(
    not(test),
    expect(unused_imports, reason = "gate-only phase: no site until #99")
)]
pub(crate) use door::check;

/// A place in the driver where a fault or crash point may act.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "gate-only phase: no site until #99")
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Site {
    /// The positive control's site.
    #[cfg(test)]
    Probe { armed: bool },
}

/// What an armed entry point makes a site do.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "gate-only phase: no site until #99")
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fired {
    /// The probe's witness.
    #[cfg(all(test, feature = "fault"))]
    Probe { reached: u32 },
}
"#;

/// `src/gate/door.rs`, exactly.
pub(crate) const DOOR_RS: &str = r#"// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The one gate: the only module that reaches the fault entry points, and
//! only through `check`.

#[cfg(feature = "fault")]
mod entry;

use super::{Fired, Site};

/// The one gate.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "gate-only phase: no site until #99")
)]
#[must_use]
pub(crate) fn check(site: Site) -> Option<Fired> {
    #[cfg(feature = "fault")]
    {
        entry::fire(site)
    }
    #[cfg(not(feature = "fault"))]
    {
        let _ = site;
        None
    }
}
"#;

/// `src/gate/door/entry.rs`, exactly.
pub(crate) const ENTRY_RS: &str = r#"// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fault and crash-point entry points, compiled only with the feature
//! `fault` and reached only through the gate.

use super::super::{Fired, Site};

// No shipped build compiles `fault` (ADR 0004, C4, point 3): a build
// without debug assertions, such as the release profile's, that selects
// `fault` by any route fails here.
#[cfg(not(debug_assertions))]
compile_error!(
    "ironafs-disk: the feature `fault` is compiled without debug assertions, as in a release \
     build; no shipped build compiles it (ADR 0004, C4, point 3; test strategy, S4)"
);

/// Dispatches a site to its entry point.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "gate-only phase: no site until #99")
)]
pub(super) fn fire(site: Site) -> Option<Fired> {
    match site {
        #[cfg(test)]
        Site::Probe { armed } => probe(armed),
    }
}

/// The positive control's entry point.
#[cfg(test)]
fn probe(armed: bool) -> Option<Fired> {
    std::thread_local! {
        static REACHED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }
    let reached = REACHED.with(|count| {
        let next = count.get().saturating_add(1);
        count.set(next);
        next
    });
    armed.then_some(Fired::Probe { reached })
}
"#;

/// `src/gate/tests.rs`, exactly.
pub(crate) const TESTS_RS: &str = r#"// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The gate's tests: the positive control and its pair, through `check`.

use super::{Site, check};

#[cfg(feature = "fault")]
#[test]
fn check_with_fault_reaches_the_probe_entry_point() {
    use super::Fired;
    assert_eq!(check(Site::Probe { armed: false }), None);
    assert_eq!(
        check(Site::Probe { armed: true }),
        Some(Fired::Probe { reached: 2 })
    );
    assert_eq!(
        check(Site::Probe { armed: true }),
        Some(Fired::Probe { reached: 3 })
    );
}

#[cfg(not(feature = "fault"))]
#[test]
fn check_without_fault_fires_nothing() {
    assert_eq!(check(Site::Probe { armed: true }), None);
}
"#;

/// Each file of the package, relative to its directory, `/`-separated,
/// with its text.
pub(crate) const FILES: [(&str, &str); 6] = [
    ("Cargo.toml", CARGO_TOML),
    ("src/lib.rs", LIB_RS),
    ("src/gate.rs", GATE_RS),
    ("src/gate/door.rs", DOOR_RS),
    ("src/gate/door/entry.rs", ENTRY_RS),
    ("src/gate/tests.rs", TESTS_RS),
];

/// The library's source, relative to the package's directory.
pub(crate) const LIB: &str = "src/lib.rs";

/// The module compiled only with `fault`, relative to the package's
/// directory.
pub(crate) const ENTRY: &str = "src/gate/door/entry.rs";

/// The nextest configuration of builds A, B and C: the repository's
/// `[profile.default]` keys, and nothing else, so no wrapper script, list
/// or run wrapper of another file is read.
pub(crate) const NEXTEST_TOML: &str = "[profile.default]
retries = 0
slow-timeout = { period = \"30s\", terminate-after = 2 }
fail-fast = true
";

/// The target runner of builds A, B and C: it runs its arguments
/// unchanged.
pub(crate) const RUNNER: &str = "#!/bin/sh
exec \"$@\"
";

/// The release stage fixture's lock file: the pinned Cargo's own output
/// for its two packages. Nothing generates it; `--locked` refuses a
/// resolution it does not match.
pub(crate) const FIXTURE_LOCK: &str = "# This file is automatically @generated by Cargo.
# It is not intended for manual editing.
version = 4

[[package]]
name = \"ironafs-cli\"
version = \"0.0.0\"
dependencies = [
 \"ironafs-disk\",
]

[[package]]
name = \"ironafs-disk\"
version = \"0.0.0\"
";
