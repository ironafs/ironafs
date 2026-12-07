// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Incremental SHA-256 for the evidence writer and its pure verifier (FIPS 180-4).

use crate::cell::definition::Digest;

const INITIAL: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

const ROUND: [u32; 64] = [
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

pub(super) struct Sha256 {
    state: [u32; 8],
    block: [u8; 64],
    used: usize,
    bytes: u64,
}

impl Sha256 {
    pub(super) const fn new() -> Self {
        Self {
            state: INITIAL,
            block: [0; 64],
            used: 0,
            bytes: 0,
        }
    }

    pub(super) fn update(&mut self, bytes: &[u8]) {
        self.bytes = self.bytes.wrapping_add(bytes.len() as u64);
        for &byte in bytes {
            self.append(byte);
        }
    }

    fn append(&mut self, byte: u8) {
        if let Some(slot) = self.block.get_mut(self.used) {
            *slot = byte;
            self.used += 1;
        }
        if self.used == self.block.len() {
            self.compress();
            self.used = 0;
        }
    }

    pub(super) fn finish(mut self) -> Digest {
        let length = self.bytes.wrapping_mul(8).to_be_bytes();
        self.append(0x80);
        while self.used != 56 {
            self.append(0);
        }
        self.update(&length);
        let mut digest = [0; 32];
        for (word, bytes) in self.state.into_iter().zip(digest.as_chunks_mut::<4>().0) {
            *bytes = word.to_be_bytes();
        }
        Digest(digest)
    }

    #[expect(
        clippy::many_single_char_names,
        reason = "SHA-256 working variables as named in FIPS 180-4"
    )]
    fn compress(&mut self) {
        let mut schedule = self
            .block
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_be_bytes);
        let mut window = [0u32; 16];
        let mut working = self.state;
        for constant in ROUND {
            let word = schedule.next().unwrap_or_else(|| {
                // The rotating window holds W[t-16] through W[t-1].
                let [w16, w15, _, _, _, _, _, _, _, w7, _, _, _, _, w2, _] = window;
                let sigma0 = w15.rotate_right(7) ^ w15.rotate_right(18) ^ (w15 >> 3);
                let sigma1 = w2.rotate_right(17) ^ w2.rotate_right(19) ^ (w2 >> 10);
                w16.wrapping_add(sigma0)
                    .wrapping_add(w7)
                    .wrapping_add(sigma1)
            });
            window.rotate_left(1);
            let [.., last] = &mut window;
            *last = word;

            let [a, b, c, d, e, f, g, h] = working;
            let sum1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let choice = (e & f) ^ (!e & g);
            let t1 = h
                .wrapping_add(sum1)
                .wrapping_add(choice)
                .wrapping_add(constant)
                .wrapping_add(word);
            let sum0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let majority = (a & b) ^ (a & c) ^ (b & c);
            let t2 = sum0.wrapping_add(majority);
            working = [t1.wrapping_add(t2), a, b, c, d.wrapping_add(t1), e, f, g];
        }
        for (state, word) in self.state.iter_mut().zip(working) {
            *state = state.wrapping_add(word);
        }
    }
}
