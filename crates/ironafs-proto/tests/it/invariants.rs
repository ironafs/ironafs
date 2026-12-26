// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Offline replay of the tracked seeds with the fuzz targets' assertions.

use std::fs::read;
use std::path::Path;

use super::support::capture;

mod fs;
mod vl;

#[test]
fn seed_replay_checks_every_reduced_reply() {
    replay(
        "vl",
        &[
            "vl-entry-2-sites",
            "vl-entry-3-sites",
            "vl-entry-rw-only",
            "vl-get-addrs",
        ],
        4096,
        vl::check,
    );
    replay(
        "fs",
        &[
            "fs-fetch-data64-count-10",
            "fs-fetch-data64-count-11",
            "fs-fetch-data64-count-40",
            "fs-fetch-status-directory",
        ],
        1_050_624,
        fs::check,
    );
}

fn replay(service: &str, names: &[&str], cap: usize, check: fn(&[u8])) {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fuzz/seeds")
        .join(format!("ironafs-proto_{service}_decode"));
    for name in names {
        let seed = read(directory.join(name)).unwrap();
        assert_eq!(
            seed,
            capture(&format!("{service}/{name}.reply.hex")),
            "{name}"
        );
        check(&seed);
    }
    for (name, length) in [("reply-at-cap", cap), ("reply-over-cap", cap + 1)] {
        let seed = read(directory.join(name)).unwrap();
        assert_eq!(seed.len(), length);
        check(&seed);
    }
}
