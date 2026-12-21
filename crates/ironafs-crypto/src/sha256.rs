// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! SHA-256 on byte strings (FIPS 180-4, sections 4 to 6).

#[cfg(test)]
mod tests;

const BLOCK_LEN: usize = 64;
const LENGTH_OFFSET: usize = BLOCK_LEN - 8;
const MAX_BYTES: u64 = (1 << 61) - 1;

// FIPS 180-4, 5.3.3, in big-endian word order.
const INITIAL: [u8; 32] = [
    0x6a, 0x09, 0xe6, 0x67, 0xbb, 0x67, 0xae, 0x85, 0x3c, 0x6e, 0xf3, 0x72, 0xa5, 0x4f, 0xf5, 0x3a,
    0x51, 0x0e, 0x52, 0x7f, 0x9b, 0x05, 0x68, 0x8c, 0x1f, 0x83, 0xd9, 0xab, 0x5b, 0xe0, 0xcd, 0x19,
];

// FIPS 180-4, 4.2.2, in round order.
const ROUND_CONSTANTS: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// The persistent state is stored in byte arrays so its owner can wipe it in place.
pub(crate) struct State {
    /// Eight big-endian chaining words.
    chaining: [u8; 32],
    /// The pending message bytes occupy the first `buffered()` bytes.
    block: [u8; BLOCK_LEN],
    /// The total accepted message length in little-endian bytes.
    byte_count: [u8; 8],
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LengthError;

impl State {
    pub(crate) const fn new() -> Self {
        Self {
            chaining: INITIAL,
            block: [0; BLOCK_LEN],
            byte_count: [0; 8],
        }
    }

    pub(crate) fn update(&mut self, bytes: &[u8]) -> Result<(), LengthError> {
        let added = u64::try_from(bytes.len()).map_err(|_| LengthError)?;
        let count = u64::from_le_bytes(self.byte_count)
            .checked_add(added)
            .filter(|&count| count <= MAX_BYTES)
            .ok_or(LengthError)?;

        self.absorb(bytes);
        self.byte_count = count.to_le_bytes();
        Ok(())
    }

    /// Pads and compresses the final blocks in place (FIPS 180-4, 5.1.1).
    pub(crate) fn finalize(&mut self) -> &[u8; 32] {
        let buffered = self.buffered();
        let (_, padding) = self.block.split_at_mut(buffered);
        padding.fill(0);
        if let Some(marker) = padding.first_mut() {
            *marker = 0x80;
        }

        if buffered >= LENGTH_OFFSET {
            compress(&mut self.chaining, &self.block);
            self.block.fill(0);
        }
        // The accepted byte count is at most 2^61 - 1.
        let bit_count = u64::from_le_bytes(self.byte_count) << 3;
        self.block
            .split_at_mut(LENGTH_OFFSET)
            .1
            .copy_from_slice(&bit_count.to_be_bytes());
        compress(&mut self.chaining, &self.block);
        &self.chaining
    }

    /// Erases the three persistent fields through the owner's eraser.
    #[expect(dead_code, reason = "reserved for keyed state owners")]
    pub(crate) fn wipe(&mut self, erase: fn(&mut [u8])) {
        erase(&mut self.chaining);
        erase(&mut self.block);
        erase(&mut self.byte_count);
    }

    /// Gives tests the identities and lengths of the live field slices.
    #[cfg(test)]
    #[expect(dead_code, reason = "reserved for keyed state identity tests")]
    pub(crate) fn regions(&self) -> [(usize, usize); 3] {
        [
            (self.chaining.as_ptr().addr(), self.chaining.len()),
            (self.block.as_ptr().addr(), self.block.len()),
            (self.byte_count.as_ptr().addr(), self.byte_count.len()),
        ]
    }

    fn buffered(&self) -> usize {
        let [low, ..] = self.byte_count;
        usize::from(low) % BLOCK_LEN
    }

    fn absorb(&mut self, mut bytes: &[u8]) {
        let buffered = self.buffered();
        if buffered != 0 {
            let available = BLOCK_LEN - buffered;
            let (pending, rest) = bytes.split_at(available.min(bytes.len()));
            let (_, tail) = self.block.split_at_mut(buffered);
            tail.split_at_mut(pending.len()).0.copy_from_slice(pending);
            if pending.len() < available {
                return;
            }
            compress(&mut self.chaining, &self.block);
            bytes = rest;
        }

        let (blocks, remainder) = bytes.as_chunks::<BLOCK_LEN>();
        for block in blocks {
            compress(&mut self.chaining, block);
        }
        self.block
            .split_at_mut(remainder.len())
            .0
            .copy_from_slice(remainder);
    }
}

#[expect(
    clippy::many_single_char_names,
    reason = "FIPS 180-4 section 6.2 names the eight working variables a through h"
)]
fn compress(chaining: &mut [u8; 32], block: &[u8; BLOCK_LEN]) {
    let mut schedule = [0_u32; 64];
    for (slot, word) in schedule.iter_mut().zip(block.as_chunks::<4>().0) {
        *slot = u32::from_be_bytes(*word);
    }
    for round in 16..schedule.len() {
        let (prior, rest) = schedule.split_at_mut(round);
        if let (Some(&[w16, w15, _, _, _, _, _, _, _, w7, _, _, _, _, w2, _]), [next, ..]) =
            (prior.last_chunk::<16>(), rest)
        {
            let sigma0 = w15.rotate_right(7) ^ w15.rotate_right(18) ^ (w15 >> 3);
            let sigma1 = w2.rotate_right(17) ^ w2.rotate_right(19) ^ (w2 >> 10);
            *next = sigma1
                .wrapping_add(w7)
                .wrapping_add(sigma0)
                .wrapping_add(w16);
        }
    }

    let mut initial = [0_u32; 8];
    for (slot, word) in initial.iter_mut().zip(chaining.as_chunks::<4>().0) {
        *slot = u32::from_be_bytes(*word);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = initial;
    for (word, constant) in schedule.into_iter().zip(ROUND_CONSTANTS) {
        let choose = (e & f) ^ (!e & g);
        let majority = (a & b) ^ (a & c) ^ (b & c);
        let sigma0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let sigma1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let t1 = h
            .wrapping_add(sigma1)
            .wrapping_add(choose)
            .wrapping_add(constant)
            .wrapping_add(word);
        let t2 = sigma0.wrapping_add(majority);
        [a, b, c, d, e, f, g, h] = [t1.wrapping_add(t2), a, b, c, d.wrapping_add(t1), e, f, g];
    }
    for ((bytes, before), after) in chaining
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(initial)
        .zip([a, b, c, d, e, f, g, h])
    {
        *bytes = before.wrapping_add(after).to_be_bytes();
    }
}
