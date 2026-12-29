// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Samples the Linux procfs `smaps_rollup` field `Anonymous` for this test
//! process at rest and when the seeded fixture reaches its live capacity
//! peak. The samples cover the whole process, including its harness.

use std::cell::Cell;
use std::fs::{self, File};
use std::io::{Read, Seek};

use super::workload;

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
    let peak = Cell::new((0, 0));
    workload::run(&|held| {
        let (peak_held, peak_kib) = peak.get();
        if held >= peak_held {
            let sample_kib = anonymous_kib(&rollup);
            peak.set((
                held,
                if held == peak_held {
                    peak_kib.max(sample_kib)
                } else {
                    sample_kib
                },
            ));
        }
    });
    let (held_bytes, peak_kib) = peak.get();
    assert!(held_bytes > 0);
    println!(
        "Linux {} {}: anonymous_rest={rest_kib} KiB anonymous_at_fixture_peak={peak_kib} KiB \
         fixture_peak_held={held_bytes} B fixture_ceiling={} B above_fixture_ceiling={} B",
        release.trim(),
        std::env::consts::ARCH,
        workload::CEILING,
        (peak_kib * 1024).saturating_sub(workload::CEILING),
    );
}
