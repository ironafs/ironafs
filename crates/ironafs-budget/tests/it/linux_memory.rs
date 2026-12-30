// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Samples the Linux procfs `smaps_rollup` field `Anonymous` for this test
//! process at rest and at the fixture's peak admitted capacity. The samples
//! cover the process, including its harness and the touched resident buffer.

use std::cell::Cell;
use std::fs::{self, File};
use std::io::{Read, Seek};

use super::{allocation::Row, workload};

const RESIDENT_ROWS: usize = (4 * 1024 * 1024) / size_of::<Row>();

fn anonymous_kib(mut rollup: &File) -> usize {
    rollup.rewind().unwrap();
    let mut bytes = [0; 4096];
    let mut filled = 0;
    while filled < bytes.len() {
        let read = rollup.read(&mut bytes[filled..]).unwrap();
        if read == 0 {
            break;
        }
        filled += read;
    }
    let mut fields = std::str::from_utf8(&bytes[..filled])
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("Anonymous:"))
        .unwrap()
        .split_ascii_whitespace();
    let kib = fields.next().unwrap().parse().unwrap();
    assert_eq!(fields.next(), Some("kB"));
    kib
}

#[test]
#[ignore = "run alone on the Linux measurement system"]
fn anonymous_memory_at_rest_and_fixture_peak() {
    let release = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap();
    let rollup = File::open("/proc/self/smaps_rollup").unwrap();
    let rest_kib = anonymous_kib(&rollup);
    let resident_bytes = RESIDENT_ROWS * size_of::<Row>();
    let peak = Cell::new((0, 0));
    let unreconciled_bytes = workload::run(RESIDENT_ROWS, &|held| {
        if held > resident_bytes && held > peak.get().0 {
            peak.set((held, anonymous_kib(&rollup)));
        }
    });
    let (held_bytes, peak_kib) = peak.get();
    let ceiling_bytes = resident_bytes + workload::CEILING;
    assert!(held_bytes > resident_bytes && held_bytes <= ceiling_bytes);
    println!(
        "Linux {} {} process anonymous RSS: rest={rest_kib} KiB admitted_fixture_peak={peak_kib} KiB \
         touched_resident_buffer={resident_bytes} B admitted_capacity_peak={held_bytes} B \
         unreconciled_capacity_peak={unreconciled_bytes} B fixture_ceiling={ceiling_bytes} B \
         anonymous_above_fixture_ceiling={} B",
        release.trim(),
        std::env::consts::ARCH,
        (peak_kib * 1024).saturating_sub(ceiling_bytes),
    );
}
