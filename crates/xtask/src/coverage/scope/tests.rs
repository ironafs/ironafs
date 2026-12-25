// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The crates' tables against the testing specification.

use super::{Table, table_of, unmeasured};
use crate::deps::CRATES;

/// The architecture's crates for which `keep` holds.
fn crates(keep: impl Fn(&str, crate::deps::Kind) -> bool) -> Vec<&'static str> {
    let kept = CRATES.iter().filter(|(name, kind)| keep(name, *kind));
    kept.map(|(name, _)| *name).collect()
}

#[test]
fn every_architecture_crate_has_the_specifications_table() {
    let of = |table| crates(|name, kind| table_of(name, kind) == table);
    assert_eq!(
        of(Table::Pure),
        [
            "ironafs-xdr",
            "ironafs-rx",
            "ironafs-rxkad",
            "ironafs-rxgk",
            "ironafs-proto",
            "ironafs-vfs",
            "ironafs-cache",
            "ironafs-auth",
            "ironafs-ipc",
            "ironafs-config",
            "ironafs-events",
        ]
    );
    assert_eq!(of(Table::Generated), [""; 0]);
    assert_eq!(
        of(Table::System),
        [
            "ironafs-client",
            "ironafs-net",
            "ironafs-gss",
            "ironafs-os",
            "ironafs-disk",
            "ironafs-fuse",
            "ironafs-smb",
            "ironafs-cloudfiles",
        ]
    );
    assert_eq!(
        of(Table::Other),
        [
            "ironafs-crypto",
            "ironafs-time",
            "ironafsd",
            "ironafs-cli",
            "xtask",
            "ironafs-sim",
            "ironafs-test-support",
            "ironafs-bans-canary",
        ]
    );
}

#[test]
fn only_the_layers_and_the_canary_are_not_measured() {
    assert_eq!(
        crates(|name, kind| unmeasured(name, kind).is_some()),
        [
            "ironafs-fuse",
            "ironafs-smb",
            "ironafs-cloudfiles",
            "ironafs-bans-canary",
        ]
    );
}
