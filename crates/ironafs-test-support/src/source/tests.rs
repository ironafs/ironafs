// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for drawing, recording and replaying choices.

use std::panic;

use super::Source;
use crate::shrink::shrink;
use crate::{Exhaustive, SplitMix64, SweepFailure};

fn draw_mixture(source: &mut Source) -> (u64, bool, u8, i64, Vec<u8>, Vec<u16>) {
    (
        source.u64_in(10..=20),
        source.bool(),
        source.u8(),
        source.i64(),
        source.bytes(0..=8),
        source.vec_of(1..=4, Source::u16),
    )
}

#[test]
fn replay_of_record_reproduces_values() {
    for seed in 0..32 {
        let mut fresh = Source::from_seed(seed);
        let original = draw_mixture(&mut fresh);
        let record = fresh.into_record();
        let mut replay = Source::from_choices(record.clone());
        assert_eq!(draw_mixture(&mut replay), original, "seed {seed}");
        assert_eq!(replay.into_record(), record, "seed {seed}");
    }
}

#[test]
fn marks_preserve_draws_and_choice_bytes_when_tracking() {
    let mut plain = Source::from_seed(7);
    let mut marked = Source::from_seed(7);
    marked.track_labels();

    let first = plain.u16();
    let second = plain.u8();
    assert_eq!(marked.u16(), first);
    marked.mark_label("between draws");
    assert_eq!(marked.u8(), second);
    assert!(marked.reached_label("between draws"));
    assert_eq!(marked.choices(), plain.choices());
    assert_eq!(marked.choice_bytes(), plain.choice_bytes());

    let mut replay = Source::from_choices(plain.choices().to_vec());
    let mut bytes = Source::from_bytes(&plain.choice_bytes());
    let mut exhaustive = Source::enumerating(plain.choices().to_vec());
    for source in [&mut replay, &mut bytes, &mut exhaustive] {
        assert_eq!(source.u16(), first);
        source.mark_label("between draws");
        assert!(!source.reached_label("between draws"));
        assert_eq!(source.u8(), second);
        assert_eq!(source.choices(), plain.choices());
        assert_eq!(source.choice_bytes(), plain.choice_bytes());
    }
}

#[test]
fn replay_past_end_draws_zero_choices() {
    let mut source = Source::from_choices(vec![3]);
    assert_eq!(source.u64_in(0..=9), 3);
    assert_eq!(source.u64_in(5..=9), 5);
    assert!(!source.bool());
    assert_eq!(source.i64(), 0);
    assert_eq!(source.bytes(2..=5), vec![0, 0]);
    assert_eq!(source.into_record(), vec![3, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn replay_choices_omit_only_trailing_zeros() {
    let cases: &[(&[u64], &[u64])] = &[
        (&[], &[]),
        (&[0], &[]),
        (&[0, 0], &[]),
        (&[1, 0, 2], &[1, 0, 2]),
        (&[1, 0, 2, 0, 0], &[1, 0, 2]),
        (&[0, 3], &[0, 3]),
    ];
    for &(choices, expected) in cases {
        assert_eq!(
            super::without_trailing_zeros(choices.to_vec()),
            expected,
            "{choices:?}"
        );
    }
}

#[test]
fn sweep_and_zero_budget_shrink_omit_the_same_trailing_zeros() {
    let failing = [1, 0, 1, 0, 0];
    let generate =
        |source: &mut Source| -> [u64; 5] { std::array::from_fn(|_| source.u64_in(0..=1)) };
    let result = Exhaustive::new("five binary draws", 32).run(generate, |value| {
        assert_ne!(*value, failing);
    });
    let Err(SweepFailure::Failed(failed)) = result else {
        panic!("expected a failed input, got {result:?}");
    };
    assert_eq!(*failed.value(), failing);
    assert_eq!(failed.choices(), &[1, 0, 1]);

    let mut source = Source::from_choices(failing.to_vec());
    let value = generate(&mut source);
    let recording = source.into_recording();
    assert_eq!(recording.choices, failing);
    let shrunk = shrink(recording, value, 0, || false, |_| None);
    assert_eq!(shrunk.runs, 0);
    assert_eq!(shrunk.choices, [1, 0, 1]);
}

#[test]
fn replay_reduces_out_of_range_choice_into_range() {
    let mut source = Source::from_choices(vec![25, 7]);
    assert_eq!(source.u64_in(100..=109), 105);
    assert_eq!(source.u8(), 7);
    assert_eq!(source.into_record(), vec![5, 7]);
}

#[test]
fn fresh_draws_stay_in_their_ranges() {
    let mut source = Source::from_seed(7);
    for _ in 0..1000 {
        let value = source.u64_in(3..=5);
        assert!((3..=5).contains(&value), "{value}");
        let length = source.usize_in(2..=3);
        assert!((2..=3).contains(&length), "{length}");
        let bytes = source.bytes(1..=2);
        assert!((1..=2).contains(&bytes.len()), "{bytes:?}");
    }
}

#[test]
fn fresh_draws_cover_a_small_range() {
    let mut source = Source::from_seed(11);
    let mut seen = [false; 4];
    for _ in 0..200 {
        seen[usize::try_from(source.u64_in(0..=3)).unwrap()] = true;
    }
    assert_eq!(seen, [true; 4]);
}

#[test]
fn fresh_draw_is_scaled_generator_output_or_boundary() {
    let mut generator = SplitMix64::new(5);
    let mut source = Source::from_seed(5);
    for _ in 0..1000 {
        let output = generator.next_u64();
        let value = source.u64();
        assert!(
            value == output || [0, 1, u64::MAX - 1, u64::MAX].contains(&value),
            "{value:#x} for output {output:#x}"
        );
    }
}

#[test]
fn fresh_draws_hit_boundaries() {
    let mut source = Source::from_seed(13);
    let values: Vec<u64> = (0..2000).map(|_| source.u64()).collect();
    for boundary in [0, 1, u64::MAX - 1, u64::MAX] {
        assert!(values.contains(&boundary), "{boundary:#x}");
    }
    let ranged: Vec<u64> = (0..2000).map(|_| source.u64_in(10..=1_000_000)).collect();
    for boundary in [10, 11, 999_999, 1_000_000] {
        assert!(ranged.contains(&boundary), "{boundary}");
    }
    let signed: Vec<i64> = (0..2000).map(|_| source.i64()).collect();
    for boundary in [0, -1, i64::MIN, i64::MAX] {
        assert!(signed.contains(&boundary), "{boundary}");
    }
}

#[test]
fn fresh_draws_are_mostly_not_boundaries() {
    let mut source = Source::from_seed(17);
    let boundaries = (0..1600)
        .map(|_| source.u64())
        .filter(|value| [0, 1, u64::MAX - 1, u64::MAX].contains(value))
        .count();
    // One draw in 16 is a boundary: about 100 of 1600.
    assert!((50..=150).contains(&boundaries), "{boundaries}");
}

#[test]
fn from_seed_draws_as_a_fresh_source() {
    let mut seeded = Source::from_seed(3);
    let mut fresh = Source::from_seed(3);
    assert_eq!(draw_mixture(&mut seeded), draw_mixture(&mut fresh));
    assert_eq!(seeded.choices(), fresh.into_record().as_slice());
}

#[test]
fn from_choices_replays_and_records() {
    let mut source = Source::from_choices(vec![5, 1, 9]);
    assert_eq!((source.u8(), source.option_of(Source::u8)), (5, Some(9)));
    assert_eq!(source.choices(), [5, 1, 9]);
}

#[test]
fn signed_draws_shrink_toward_zero() {
    let mut source = Source::from_choices(vec![0, 1, 2, 3, 4]);
    assert_eq!(
        [source.i64(), source.i64(), source.i64(), source.i64()],
        [0, -1, 1, -2]
    );
    assert_eq!(source.i32(), 2);
}

#[test]
fn i64_in_shrinks_toward_zero_inside_range() {
    let mut source = Source::from_choices((0..=7).collect());
    let values: Vec<i64> = (0..=7).map(|_| source.i64_in(-2..=5)).collect();
    assert_eq!(values, [0, -1, 1, -2, 2, 3, 4, 5]);
    let mut source = Source::from_choices((0..=6).collect());
    let values: Vec<i64> = (0..=6).map(|_| source.i64_in(-5..=1)).collect();
    assert_eq!(values, [0, -1, 1, -2, -3, -4, -5]);
}

#[test]
fn i64_in_shrinks_toward_end_nearer_zero() {
    let mut source = Source::from_choices(vec![2, 2]);
    assert_eq!((source.i64_in(3..=9), source.i64_in(-9..=-3)), (5, -5));
}

#[test]
fn i64_in_full_range_reaches_the_extremes() {
    let mut source = Source::from_choices(vec![u64::MAX, u64::MAX - 1]);
    assert_eq!(
        (
            source.i64_in(i64::MIN..=i64::MAX),
            source.i64_in(i64::MIN..=i64::MAX)
        ),
        (i64::MIN, i64::MAX)
    );
}

#[test]
fn option_of_shrinks_toward_none() {
    let mut source = Source::from_choices(vec![0, 1, 7]);
    assert_eq!(
        (source.option_of(Source::u8), source.option_of(Source::u8)),
        (None, Some(7))
    );
}

#[test]
fn weighted_replays_index_choice() {
    let mut source = Source::from_choices(vec![2, 0, 4]);
    let weights = [5, 1, 1];
    assert_eq!(
        [
            source.weighted(&weights),
            source.weighted(&weights),
            source.weighted(&weights)
        ],
        [2, 0, 1]
    );
}

#[test]
fn weighted_fresh_follows_weights() {
    let mut source = Source::from_seed(19);
    let mut counts = [0_u32; 3];
    for _ in 0..1000 {
        counts[source.weighted(&[1, 8, 1])] += 1;
    }
    // Expected 100, 800, 100.
    assert!((700..=900).contains(&counts[1]), "{counts:?}");
    assert!(counts[0] > 50 && counts[2] > 50, "{counts:?}");
}

#[test]
fn signed_draws_reach_the_extremes() {
    let mut source = Source::from_choices(vec![u64::MAX, u64::MAX - 1, u64::from(u32::MAX)]);
    assert_eq!(source.i64(), i64::MIN);
    assert_eq!(source.i64(), i64::MAX);
    assert_eq!(source.i32(), i32::MIN);
}

#[test]
fn vec_of_draws_continuation_before_each_element_past_minimum() {
    let mut source = Source::from_choices(vec![9, 8, 1, 7, 1, 6, 0, 5]);
    assert_eq!(
        (source.vec_of(2..=5, Source::u8), source.u8()),
        (vec![9, 8, 7, 6], 5)
    );
}

#[test]
fn vec_of_reads_and_ignores_continuation_at_maximum() {
    let mut source = Source::from_choices(vec![1, 5, 1, 6, 1, 3]);
    assert_eq!(
        (source.vec_of(0..=2, Source::u8), source.u8()),
        (vec![5, 6], 3)
    );
}

#[test]
fn fresh_vec_lengths_cover_their_range() {
    let mut seen = [false; 4];
    for seed in 0..200 {
        let mut source = Source::from_seed(seed);
        seen[source.vec_of(0..=3, Source::u8).len()] = true;
    }
    assert_eq!(seen, [true; 4]);
}

#[test]
fn pick_selects_by_choice() {
    let items = ["a", "b", "c"];
    let mut source = Source::from_choices(vec![2, 0, 4]);
    assert_eq!(
        [
            *source.pick(&items),
            *source.pick(&items),
            *source.pick(&items)
        ],
        ["c", "a", "b"]
    );
}

#[test]
fn u64_in_empty_range_panics_with_message() {
    let (start, end) = (5, 4);
    let result = panic::catch_unwind(|| Source::from_choices(Vec::new()).u64_in(start..=end));
    let payload = result.unwrap_err();
    assert_eq!(
        payload.downcast_ref::<&str>(),
        Some(&"u64_in needs a non-empty range")
    );
}

#[test]
fn pick_from_empty_slice_panics_with_message() {
    let result = panic::catch_unwind(|| *Source::from_choices(Vec::new()).pick::<u8>(&[]));
    let payload = result.unwrap_err();
    assert_eq!(
        payload.downcast_ref::<&str>(),
        Some(&"pick needs at least one item")
    );
}

#[test]
fn i64_in_empty_range_panics_with_message() {
    let (start, end) = (5, 4);
    let result = panic::catch_unwind(|| Source::from_choices(Vec::new()).i64_in(start..=end));
    let payload = result.unwrap_err();
    assert_eq!(
        payload.downcast_ref::<&str>(),
        Some(&"i64_in needs a non-empty range")
    );
}

#[test]
fn weighted_rejects_empty_and_zero_weights() {
    for weights in [&[][..], &[1, 0][..]] {
        let result = panic::catch_unwind(|| Source::from_choices(Vec::new()).weighted(weights));
        let payload = result.unwrap_err();
        assert_eq!(
            payload.downcast_ref::<&str>(),
            Some(&"weighted needs at least one weight, and no zero weight"),
            "{weights:?}"
        );
    }
}

#[test]
fn vec_of_empty_length_range_panics_with_message() {
    let (start, end) = (5, 4);
    let result =
        panic::catch_unwind(|| Source::from_choices(Vec::new()).vec_of(start..=end, Source::u8));
    let payload = result.unwrap_err();
    assert_eq!(
        payload.downcast_ref::<&str>(),
        Some(&"vec_of needs a non-empty length range")
    );
}

#[test]
fn vec_of_records_a_span_for_each_element_past_minimum() {
    let mut source = Source::from_choices(vec![4, 1, 1, 5, 6, 1, 7, 8, 0, 9]);
    let values = source.vec_of(1..=4, |source| (source.u8(), source.u8()));
    assert_eq!(values, vec![(4, 1), (5, 6), (7, 8)]);
    assert_eq!(source.u8(), 9);
    let recording = source.into_recording();
    assert_eq!(recording.choices, vec![4, 1, 1, 5, 6, 1, 7, 8, 0, 9]);
    assert_eq!(recording.spans, vec![2..5, 5..8]);
}

#[test]
fn nested_vec_of_records_outer_spans_before_inner_ones() {
    let mut source = Source::from_choices(vec![1, 1, 3, 1, 4, 0, 0]);
    let values = source.vec_of(0..=2, |source| source.vec_of(0..=2, Source::u8));
    assert_eq!(values, vec![vec![3, 4]]);
    assert_eq!(source.into_recording().spans, vec![0..6, 1..3, 3..5]);
}

#[test]
fn string_replays_code_points_without_surrogates() {
    // Choice 0xd800 is the first scalar value after the surrogates.
    let mut source = Source::from_choices(vec![1, 0xe9, 1, 0xd800, 1, 0x41, 0]);
    assert_eq!(source.string(16), "\u{e9}\u{e000}A");
    let recording = source.into_recording();
    assert_eq!(recording.spans, vec![0..2, 2..4, 4..6]);
}

#[test]
fn string_stops_at_its_byte_cap() {
    // Two bytes left after "é": a three-byte choice is reduced to fit.
    let mut source = Source::from_choices(vec![1, 0xe9, 1, 0xd800, 1, 0x41]);
    let text = source.string(3);
    assert!(text.len() <= 3, "{text:?}");
    assert_eq!(text.chars().next(), Some('\u{e9}'));
    assert_eq!(Source::from_choices(vec![1, 0x41, 1]).string(1), "A");
}

#[test]
fn ascii_string_reduces_choices_to_ascii() {
    let mut source = Source::from_choices(vec![1, 0xe9, 0]);
    assert_eq!(source.ascii_string(8), "i");
}

#[test]
fn fresh_strings_stay_within_cap_and_cover_ranges() {
    let mut source = Source::from_seed(11);
    let (mut ascii, mut wider, mut astral, mut lengths) = (false, false, false, [false; 13]);
    for _ in 0..2000 {
        let text = source.string(12);
        assert!(text.len() <= 12, "{text:?}");
        if let Some(seen) = lengths.get_mut(text.len()) {
            *seen = true;
        }
        for character in text.chars() {
            match character.len_utf8() {
                1 => ascii = true,
                4 => astral = true,
                _ => wider = true,
            }
        }
        let text = source.ascii_string(12);
        assert!(text.len() <= 12 && text.is_ascii(), "{text:?}");
    }
    assert!(ascii && wider && astral);
    assert!(lengths.iter().all(|seen| *seen), "{lengths:?}");
}

#[test]
fn bulk_bytes_records_length_then_seed() {
    let mut source = Source::from_seed(23);
    let bytes = source.bulk_bytes(0..=1 << 20);
    assert_eq!(source.choices().len(), 2);
    assert_eq!(source.choices()[0], u64::try_from(bytes.len()).unwrap());
}

#[test]
fn bulk_bytes_fills_from_the_seed_little_endian() {
    let mut source = Source::from_choices(vec![10, 7]);
    let bytes = source.bulk_bytes(2..=20);
    let mut generator = SplitMix64::new(7);
    let mut expected = generator.next_u64().to_le_bytes().to_vec();
    expected.extend_from_slice(&generator.next_u64().to_le_bytes()[..4]);
    assert_eq!(bytes, expected);
}

#[test]
fn bulk_bytes_seed_zero_is_all_zero() {
    let mut source = Source::from_choices(vec![5]);
    assert_eq!(source.bulk_bytes(3..=9), vec![0; 8]);
    assert_eq!(source.into_record(), vec![5, 0]);
}

#[test]
fn bulk_bytes_seeds_zero_and_one_differ() {
    let zero = Source::from_choices(vec![16, 0]).bulk_bytes(0..=16);
    let one = Source::from_choices(vec![16, 1]).bulk_bytes(0..=16);
    assert_ne!(zero, one);
}

#[test]
fn bulk_bytes_fresh_lengths_stay_in_range() {
    let mut source = Source::from_seed(29);
    let mut seen = [false; 4];
    for _ in 0..200 {
        let length = source.bulk_bytes(5..=8).len();
        assert!((5..=8).contains(&length), "{length}");
        seen[length - 5] = true;
    }
    assert_eq!(seen, [true; 4]);
}

#[test]
fn bulk_bytes_empty_length_range_panics_with_message() {
    let (start, end) = (5, 4);
    let result = panic::catch_unwind(|| Source::from_choices(Vec::new()).bulk_bytes(start..=end));
    let payload = result.unwrap_err();
    assert_eq!(
        payload.downcast_ref::<&str>(),
        Some(&"bulk_bytes needs a non-empty length range")
    );
}

#[test]
fn from_bytes_reads_each_choice_big_endian_in_its_width() {
    let mut source = Source::from_bytes(&[0x12, 0x34, 0x56, 0x01, 0x07]);
    assert_eq!(source.u16(), 0x1234);
    assert_eq!(source.u8(), 0x56);
    assert!(source.bool());
    assert_eq!(source.u64_in(0..=9), 7);
    assert_eq!(source.choices(), [0x1234, 0x56, 1, 7]);
}

#[test]
fn from_bytes_reduces_into_range_and_reads_zero_past_end() {
    let mut source = Source::from_bytes(&[0xff, 0x01, 0x02]);
    assert_eq!(source.u64_in(0..=9), 5);
    assert_eq!(source.u32(), 0x0102);
    assert_eq!(source.u64(), 0);
    assert_eq!(source.u64_in(7..=7), 7);
    assert_eq!(source.choices(), [5, 0x0102, 0, 0]);
}

#[test]
fn from_bytes_same_bytes_give_same_values() {
    let bytes: Vec<u8> = (0..=255).collect();
    let mut first = Source::from_bytes(&bytes);
    let mut second = Source::from_bytes(&bytes);
    assert_eq!(draw_mixture(&mut first), draw_mixture(&mut second));
    assert_eq!(first.choices(), second.choices());
}

#[test]
fn choice_bytes_drive_from_bytes_to_the_seeded_values() {
    for seed in 0..64 {
        let mut fresh = Source::from_seed(seed);
        let original = (
            draw_mixture(&mut fresh),
            fresh.string(12),
            fresh.bulk_bytes(0..=64),
        );
        let bytes = fresh.choice_bytes();
        let mut driven = Source::from_bytes(&bytes);
        let replayed = (
            draw_mixture(&mut driven),
            driven.string(12),
            driven.bulk_bytes(0..=64),
        );
        assert_eq!(replayed, original, "seed {seed}");
        assert_eq!(driven.choices(), fresh.choices(), "seed {seed}");
    }
}

#[test]
fn from_bytes_any_input_gives_valid_values() {
    let items = [1, 2, 3];
    let mut reached = [false; 3];
    crate::Property::new("any byte string drives the draws")
        .cases(2000)
        .check(
            |source| source.bytes(0..=96),
            |bytes| {
                let mut source = Source::from_bytes(bytes);
                let (number, _, _, _, small, words) = draw_mixture(&mut source);
                assert!((10..=20).contains(&number));
                assert!(small.len() <= 8 && (1..=4).contains(&words.len()));
                assert!(source.string(10).len() <= 10);
                assert!(source.ascii_string(10).is_ascii());
                assert!((3..=40).contains(&source.bulk_bytes(3..=40).len()));
                assert!(source.weighted(&[1, 2, 3]) < 3);
                assert!((-5..=5).contains(&source.i64_in(-5..=5)));
                let picked = source.pick(&items);
                let position = items.iter().position(|item| item == picked);
                assert!(position.is_some(), "{picked} is not one of {items:?}");
                if let Some(position) = position {
                    reached[position] = true;
                }
            },
        );
    // Over 2000 byte strings, `pick` reaches every item, not only one.
    assert_eq!(reached, [true; 3]);
}

#[test]
fn fresh_string_length_target_counts_bytes() {
    let mut source = Source::from_seed(31);
    let total: usize = (0..2000).map(|_| source.string(64).len()).sum();
    // A target uniform in 0..=64 bytes averages 32; the last character can
    // overshoot it by up to three bytes.
    let mean = total / 2000;
    assert!((28..=36).contains(&mean), "{mean}");
}

#[test]
fn fresh_strings_are_mostly_ascii() {
    let mut source = Source::from_seed(37);
    let (mut ascii, mut all) = (0_u32, 0_u32);
    for _ in 0..2000 {
        for character in source.string(32).chars() {
            all += 1;
            ascii += u32::from(character.is_ascii());
        }
    }
    // Three characters in four are drawn from ASCII.
    let percent = ascii * 100 / all;
    assert!((70..=80).contains(&percent), "{percent}");
}

/// The seed of the golden values below.
const GOLDEN_SEED: u64 = 0x1f2e_3d4c;

/// Pins what each fresh draw gives for one seed. The mapping from seed to
/// values is a contract, as `SplitMix64`'s output is: a change to it moves
/// every property's inputs, so it shows here as a reviewed test change.
#[test]
fn fresh_choice_matches_golden_values() {
    let mut generator = SplitMix64::new(GOLDEN_SEED);
    let maxima = [0, 1, 9, 255, 1000, u64::MAX];
    let mut choices: Vec<u64> = maxima
        .iter()
        .map(|max| super::fresh_choice(&mut generator, *max))
        .collect();
    choices.extend((0..16).map(|_| super::fresh_choice(&mut generator, 7)));
    assert_eq!(
        choices,
        [
            0,
            1,
            4,
            0,
            779,
            10_422_107_572_459_976_024,
            6,
            3,
            3,
            7,
            1,
            4,
            5,
            4,
            4,
            6,
            3,
            5,
            6,
            5,
            2,
            5
        ]
    );
}

#[test]
fn fresh_draws_match_golden_values() {
    let mut source = Source::from_seed(GOLDEN_SEED);
    let ranged: Vec<u64> = (0..6).map(|_| source.u64_in(100..=199)).collect();
    assert_eq!(ranged, [112, 177, 145, 100, 177, 156]);
    let weighted: Vec<usize> = (0..8).map(|_| source.weighted(&[5, 1, 2])).collect();
    assert_eq!(weighted, [0, 0, 0, 2, 1, 0, 1, 0]);
    let signed: Vec<i64> = (0..3).map(|_| source.i64()).collect();
    assert_eq!(
        signed,
        [
            4_974_872_153_555_404_541,
            6_940_958_884_645_644_652,
            -4_550_755_826_802_599_464
        ]
    );
    let flags: Vec<bool> = (0..6).map(|_| source.bool()).collect();
    assert_eq!(flags, [true, false, true, false, true, false]);
    assert_eq!(source.vec_of(0..=6, Source::u8), Vec::<u8>::new());
    assert_eq!(source.string(16), "\u{f}\u{8}W\u{d18d3}\u{10ffff}\u{6a7d}");
    assert_eq!(source.ascii_string(8), "+23");
    assert_eq!(
        source.bulk_bytes(0..=20),
        [243, 195, 181, 167, 52, 58, 57, 142, 116, 175, 33, 217, 160]
    );
    let lengths: Vec<usize> = (0..8)
        .map(|_| source.vec_of(0..=6, Source::u8).len())
        .collect();
    assert_eq!(lengths, [4, 6, 6, 1, 2, 0, 6, 0]);
    assert_eq!(source.choices().len(), 104);
}
