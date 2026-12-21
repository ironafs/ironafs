// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Split-input parsing and checks shared by the property, replay and fuzz tests.

use ironafs_crypto::ipc_schema_sha256::{Hasher, TooLong, digest};

#[derive(Debug)]
pub(super) struct Split<'a> {
    pub(super) message: &'a [u8],
    pub(super) cuts: Vec<usize>,
}

impl<'a> Split<'a> {
    #[expect(
        clippy::chunks_exact_to_as_chunks,
        reason = "the split input format reads successive complete two-byte cuts"
    )]
    pub(super) fn new(input: &'a [u8]) -> Self {
        let Some((&count, rest)) = input.split_first() else {
            return Self {
                message: input,
                cuts: Vec::new(),
            };
        };
        let words = rest.chunks_exact(2);
        let cut_count = words.len().min(usize::from(count % 16));
        let message = cut_count
            .checked_mul(2)
            .and_then(|bytes| rest.get(bytes..))
            .unwrap_or_default();
        let modulus = message.len().checked_add(1);
        let mut cuts: Vec<_> = words
            .take(cut_count)
            .filter_map(|word| match word {
                &[low, high] => usize::from(u16::from_le_bytes([low, high])).checked_rem(modulus?),
                _ => None,
            })
            .collect();
        cuts.sort_unstable();
        Self { message, cuts }
    }

    fn streaming_digest(&self) -> Result<[u8; 32], TooLong> {
        let mut hasher = Hasher::new();
        let mut start = 0;
        for end in self
            .cuts
            .iter()
            .copied()
            .chain(std::iter::once(self.message.len()))
        {
            let part = self.message.get(start..end);
            assert!(part.is_some(), "cut is outside the message or out of order");
            hasher.update(part.unwrap_or_default())?;
            start = end;
        }
        Ok(hasher.finish())
    }
}

/// Checks streaming against the whole message and repeats the same split.
pub(super) fn check_input(input: &[u8]) -> Split<'_> {
    let split = Split::new(input);
    let actual = split.streaming_digest();
    assert_eq!(
        actual,
        digest(split.message),
        "split digest differs from one-shot"
    );
    assert_eq!(
        Split::new(input).streaming_digest(),
        actual,
        "split digest changed on replay"
    );
    split
}
