// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Split-input parsing and checks shared by the property, replay and fuzz tests.

use ironafs_crypto::ipc_schema_sha256::{Hasher, TooLong, digest};
use ironafs_crypto::opaque_reference_hmac::{
    Computation, KEY_LEN, Key, Reference, Wipe, WrongKeyLength, compute,
};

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

    pub(super) fn update_parts<E>(
        &self,
        mut update: impl FnMut(&'a [u8]) -> Result<(), E>,
    ) -> Result<(), E> {
        let mut start = 0;
        for end in self
            .cuts
            .iter()
            .copied()
            .chain(std::iter::once(self.message.len()))
        {
            let part = self.message.get(start..end);
            assert!(part.is_some(), "cut is outside the message or out of order");
            update(part.unwrap_or_default())?;
            start = end;
        }
        Ok(())
    }

    fn streaming_digest(&self) -> Result<[u8; 32], TooLong> {
        let mut hasher = Hasher::new();
        self.update_parts(|part| hasher.update(part))?;
        Ok(hasher.finish())
    }

    fn checked_reference(&self, input: &[u8]) -> Result<Reference, &'static str> {
        let key = synthetic_key(input).map_err(|_| "fixed-width key was refused")?;
        let mut stream = Computation::new(&key).map_err(|_| "stream start was refused")?;
        self.update_parts(|part| stream.update(part))
            .map_err(|_| "split update was refused")?;
        let streamed = stream.finish().map_err(|_| "stream finish was refused")?;
        let whole = compute(&key, self.message).map_err(|_| "one-shot was refused")?;
        assert_eq!(
            streamed.as_bytes(),
            whole.as_bytes(),
            "split reference differs from one-shot"
        );
        Ok(streamed)
    }
}

pub(super) fn synthetic_key(input: &[u8]) -> Result<Key, WrongKeyLength> {
    let mut bytes = [0; KEY_LEN];
    let (prefix, _) = input.split_at(input.len().min(bytes.len()));
    bytes.split_at_mut(prefix.len()).0.copy_from_slice(prefix);
    Key::new(&mut bytes, Wipe::new(|slice| slice.fill(0)))
}

/// Checks streaming against the whole message and repeats the same split.
pub(super) fn check_input(input: &[u8]) -> Split<'_> {
    let split = Split::new(input);
    let actual = split.streaming_digest();
    assert!(actual.is_ok(), "bounded SHA-256 stream failed: {actual:?}");
    assert_eq!(
        actual,
        digest(split.message),
        "split digest differs from one-shot"
    );

    let reference = split.checked_reference(input);
    assert!(
        reference.is_ok(),
        "bounded HMAC-SHA-256 input failed: {reference:?}"
    );
    let replay = Split::new(input);
    assert_eq!(
        replay.streaming_digest(),
        actual,
        "split digest changed on replay"
    );
    let replayed = replay.checked_reference(input);
    assert_eq!(
        replayed.as_ref().map(Reference::as_bytes),
        reference.as_ref().map(Reference::as_bytes),
        "split reference changed on replay"
    );
    split
}
