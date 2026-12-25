// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The suspect-epoch counter, taken from several threads at once.

use std::sync::Barrier;
use std::thread;

use ironafs_cache::{EpochSource, Stamp};

#[test]
fn epochs_taken_by_several_threads_never_repeat() {
    const THREADS: usize = 4;
    const EACH: usize = 10_000;
    let source = EpochSource::new();
    let start = Barrier::new(THREADS);
    let take = || {
        start.wait();
        let taken: Vec<Stamp> = (0..EACH).map(|_| source.take().unwrap()).collect();
        taken
    };
    let mut taken: Vec<u64> = thread::scope(|scope| {
        let threads: Vec<_> = (0..THREADS).map(|_| scope.spawn(take)).collect();
        threads
            .into_iter()
            .flat_map(|thread| thread.join().unwrap())
            .map(Stamp::get)
            .collect()
    });
    taken.sort_unstable();
    let count = u64::try_from(THREADS * EACH).unwrap();
    assert!(taken.into_iter().eq(1..=count));
}
