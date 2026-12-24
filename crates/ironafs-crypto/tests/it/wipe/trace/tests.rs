// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Comparator controls over fabricated integer ranges.

use ironafs_test_support::wipe::{Event, Report};

use super::{CORE, Checkpoint, Expected, Fault, Place, compare};

fn fabricate() -> (Vec<Expected>, Report) {
    let expected: Vec<_> = [(Place::Q, 32), (Place::K, 32)]
        .into_iter()
        .chain(CORE)
        .enumerate()
        .map(|(i, (place, length))| Expected {
            place,
            length,
            address: Some(256 * i + 1),
            live: 0..3,
        })
        .collect();
    let events = expected
        .iter()
        .map(|entry| Event {
            address: entry.address.unwrap(),
            length: entry.length,
        })
        .collect();
    (
        expected,
        Report {
            events,
            nonzero: vec![],
        },
    )
}

#[test]
fn comparator_distinguishes_overlap_from_private_identity() {
    // Q, K, B, I, O, IH, IB, IN, OH, OB, ON in an artificial common lifetime.
    for (edits, overlap_count) in [
        (&[(4, 3)][..], 1),
        (&[(8, 5), (9, 6), (10, 7)][..], 3),
        (&[(4, 3), (8, 5), (9, 6), (10, 7)][..], 4),
        (&[(3, 4), (4, 3)][..], 0),
        (&[(3, 20)][..], 0),
        (&[(1, 21)][..], 0),
    ] {
        let (mut expected, mut report) = fabricate();
        assert_eq!(compare(&expected, &[], &report), Ok(()));
        for &(dest, source) in edits {
            report.events[dest].address = 256 * source + 1;
        }
        let at = edits[0].0;
        assert_eq!(
            compare(&expected, &[], &report),
            Err(Fault::Address(at, expected[at].place))
        );
        for entry in &mut expected[1..] {
            entry.address = None;
        }
        let public = compare(&expected, &[], &report);
        if overlap_count > 0 {
            assert!(matches!(public, Err(Fault::Overlap(pairs)) if pairs.len() == overlap_count));
        } else {
            assert_eq!(public, Ok(()));
        }
    }
}

#[test]
fn comparator_allows_address_reuse_after_retirement_and_empty_q() {
    let (mut expected, mut report) = fabricate();
    expected[4].address = None;
    report.events[4].address = report.events[3].address;
    assert_eq!(
        compare(&expected, &[], &report),
        Err(Fault::Overlap(vec![(3, Place::I, 4, Place::O)]))
    );
    expected[4].live = 3..4;
    assert_eq!(compare(&expected, &[], &report), Ok(()));
    expected[0].length = 0;
    expected[0].address = Some(report.events[3].address);
    report.events[0].length = 0;
    report.events[0].address = report.events[3].address;
    assert_eq!(compare(&expected, &[], &report), Ok(()));
    report.events[0].address = 5;
    assert_eq!(
        compare(&expected, &[], &report),
        Err(Fault::Address(0, Place::Q))
    );
    report.events[0].address = report.events[3].address;
    report.events[4].address = usize::MAX;
    assert_eq!(
        compare(&expected, &[], &report),
        Err(Fault::Overflow(4, Place::O))
    );
}

#[test]
fn comparator_rejects_misordered_checkpoints_even_with_the_same_final_log() {
    let (expected, report) = fabricate();
    for (at, due) in [
        ("success return", 1),
        ("refusal return", 1),
        ("unwind marker", 1),
        ("U2 setup", 3),
    ] {
        let mut point = Checkpoint {
            at,
            due,
            observed: due,
        };
        assert_eq!(
            compare(&expected, core::slice::from_ref(&point), &report),
            Ok(())
        );
        point.observed = 0;
        assert_eq!(
            compare(&expected, &[point], &report),
            Err(Fault::Checkpoint(at, due, 0))
        );
    }
}

#[test]
fn comparator_rejects_missing_extra_wrong_width_and_nonzero() {
    let (expected, mut report) = fabricate();
    let last = report.events.pop().unwrap();
    assert_eq!(compare(&expected, &[], &report), Err(Fault::Count(11, 10)));
    report.events.push(last);
    report.events.push(Event {
        address: 9999,
        length: 8,
    });
    assert_eq!(compare(&expected, &[], &report), Err(Fault::Count(11, 12)));
    report.events.pop();
    report.events[1].length = 31;
    assert_eq!(
        compare(&expected, &[], &report),
        Err(Fault::Length(1, Place::K))
    );
    report.events[1].length = 32;
    report.nonzero.push(1);
    assert_eq!(compare(&expected, &[], &report), Err(Fault::Nonzero(1)));
}
