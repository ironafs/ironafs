// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use ironafs_crypto::opaque_reference_hmac::{Computation, compute};
use ironafs_test_support::{Property, Source};

use super::sha256_split_invariants::{Split, check_input, synthetic_key};

const MULTIPLE_PARTS: &str = "at least two non-empty parts";
const BLOCK_BOUNDARY: &str = "a cut on a 64-byte boundary";

fn generate(source: &mut Source) -> Vec<u8> {
    let input = if source.bool() {
        source.bytes(0..=32)
    } else {
        let message = source.bulk_bytes(0..=1024);
        let mut cuts = source.vec_of(0..=15, Source::u16);
        if let Some(first) = cuts.first_mut()
            && message.len() > 64
            && source.bool()
        {
            *first = 64;
        }
        let mut input = vec![u8::try_from(cuts.len()).unwrap()];
        input.extend(cuts.into_iter().flat_map(u16::to_le_bytes));
        input.extend(message);
        input
    };
    let split = Split::new(&input);
    let internal_cuts = || {
        split
            .cuts
            .iter()
            .copied()
            .filter(|&cut| cut > 0 && cut < split.message.len())
    };
    if internal_cuts().next().is_some() {
        source.mark_label(MULTIPLE_PARTS);
    }
    if internal_cuts().any(|cut| cut.is_multiple_of(64)) {
        source.mark_label(BLOCK_BOUNDARY);
    }
    input
}

#[test]
fn streaming_matches_one_shot_for_seeded_splits() {
    Property::new("SHA-256 and HMAC-SHA-256 streaming match one-shot across splits")
        .cases(512)
        .require_label(MULTIPLE_PARTS, 48)
        .require_label(BLOCK_BOUNDARY, 32)
        .check(generate, |input| {
            let _ = check_input(input);
        });
}

#[track_caller]
fn check_received_parts(input: &[u8], expected: &[&[u8]]) {
    let split = Split::new(input);
    let key = synthetic_key(input).unwrap();
    let mut stream = Computation::new(&key).unwrap();
    let mut received = Vec::new();
    split
        .update_parts(|part| {
            received.push(part);
            stream.update(part)
        })
        .unwrap();
    assert_eq!(received, expected);
    assert_eq!(
        stream.finish().unwrap().as_bytes(),
        compute(&key, split.message).unwrap().as_bytes()
    );
    let _ = check_input(input);
}

#[test]
fn empty_message_delivers_every_empty_part() {
    check_received_parts(&[], &[&[]]);
    check_received_parts(&[2, 0, 0, 0, 0], &[&[], &[], &[]]);
}

#[test]
fn boundary_cuts_deliver_every_part_in_order() {
    let message: Vec<_> = (0_u8..67).collect();
    let cuts = [67_u16, 64, 55, 0, 56, 63, 65, 64, 67];
    let mut input = vec![u8::try_from(cuts.len()).unwrap()];
    input.extend(cuts.into_iter().flat_map(u16::to_le_bytes));
    input.extend(&message);
    check_received_parts(
        &input,
        &[
            &[],
            &message[..55],
            &message[55..56],
            &message[56..63],
            &message[63..64],
            &[],
            &message[64..65],
            &message[65..],
            &[],
            &[],
        ],
    );
}
