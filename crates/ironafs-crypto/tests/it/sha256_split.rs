// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use ironafs_test_support::{Property, Source};

use super::sha256_split_invariants::{Split, check_input};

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
    Property::new("SHA-256 streaming matches one-shot across splits")
        .cases(512)
        .require_label(MULTIPLE_PARTS, 48)
        .require_label(BLOCK_BOUNDARY, 32)
        .check(generate, |input| {
            let _ = check_input(input);
        });
}
