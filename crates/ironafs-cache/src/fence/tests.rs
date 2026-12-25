// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use core::sync::atomic::AtomicU64;

use super::{EpochSource, FenceTuple, PauseGeneration, ServerTuple, Stamp, Suspicion, VolumeEpoch};

fn tuple(values: [u64; 6]) -> FenceTuple {
    let [object, volume, suspect_epoch, pause, resume, epoch] = values;
    FenceTuple {
        object: Stamp(object),
        volume: Stamp(volume),
        server: ServerTuple {
            suspect_epoch: Stamp(suspect_epoch),
            pause: PauseGeneration(pause),
            resume: Stamp(resume),
        },
        volume_epoch: Some(VolumeEpoch(epoch)),
    }
}

#[test]
fn stamp_none_matches_nothing() {
    assert!(!Stamp::NONE.matches(Stamp::NONE));
    assert!(!Stamp::NONE.matches(Stamp(1)));
    assert!(!Stamp(1).matches(Stamp::NONE));
    assert!(Stamp(7).matches(Stamp(7)));
    assert!(!Stamp(7).matches(Stamp(8)));
}

#[test]
fn epoch_source_never_repeats() {
    let source = EpochSource::new();
    let taken: [Option<Stamp>; 4] = core::array::from_fn(|_| source.take());
    assert_eq!(
        taken,
        [
            Some(Stamp(1)),
            Some(Stamp(2)),
            Some(Stamp(3)),
            Some(Stamp(4))
        ]
    );
}

#[test]
fn epoch_source_exhausted_returns_none() {
    let source = EpochSource {
        next: AtomicU64::new(u64::MAX - 1),
    };
    assert_eq!(source.take(), Some(Stamp(u64::MAX - 1)));
    assert_eq!(source.take(), Some(Stamp(u64::MAX)));
    assert_eq!(source.take(), None);
    assert_eq!(source.take(), None);
}

/// The suspicion with the flags `flags` sets, in the tuple's order.
fn suspicion(flags: [bool; 6]) -> Suspicion {
    let [object, volume, suspect_epoch, pause, resume, volume_epoch] = flags;
    Suspicion {
        object,
        volume,
        suspect_epoch,
        pause,
        resume,
        volume_epoch,
    }
}

#[test]
fn compare_names_exactly_the_changed_values() {
    // Every combination of changed values.
    let recorded = tuple([1, 2, 3, 4, 5, 6]);
    for mask in 0_u8..64 {
        let changed: [bool; 6] = core::array::from_fn(|index| mask & (1 << index) != 0);
        let mut values = [1, 2, 3, 4, 5, 6];
        for (value, changed) in values.iter_mut().zip(changed) {
            *value += 10 * u64::from(changed);
        }
        let got = recorded.compare(&tuple(values));
        assert_eq!(got, suspicion(changed), "{values:?}");
        assert_eq!(got.is_clear(), mask == 0, "{values:?}");
        // Narrow is the object's own counter, alone.
        assert_eq!(got.is_narrow(), mask == 1, "{values:?}");
    }
}

#[test]
fn compare_fails_on_absent_values_even_when_equal() {
    // Pause generation 0 is a value like any other; the rest are absent.
    let mut recorded = tuple([0; 6]);
    recorded.volume_epoch = None;
    assert_eq!(
        recorded.compare(&recorded),
        suspicion([true, true, true, false, true, true])
    );
}
