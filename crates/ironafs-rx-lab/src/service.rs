// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The answers of the first anonymous read (callbacks.md, 5.1.1, point 2,
//! and 5.5, points 3 and 4).

use core::fmt;

use ironafs_rx::acceptor::{Procedure, Request};
use ironafs_time::{Rng, RngError};

/// The whole request of procedure 65538.
pub const IDENTITY_QUESTION: [u8; 4] = [0x00, 0x01, 0x00, 0x02];

const RESET: u32 = 213;
const RESET_LENGTH: usize = 48;
const ANSWER: usize = 440;
/// The capability word count, the only word outside the UUID that is not zero.
const CAPABILITY_COUNT: usize = 108 * 4 + 3;

/// The answer to 65538 for one host UUID, built once for a run.
pub struct Identity([u8; ANSWER]);

impl Identity {
    /// Draws a fresh version-four host UUID for one run.
    ///
    /// # Errors
    ///
    /// Returns the random source's failure.
    pub fn draw(random: &dyn Rng) -> Result<Self, RngError> {
        let mut uuid = [0; 16];
        random.fill(&mut uuid)?;
        let [_, _, _, _, _, _, version, _, variant, ..] = &mut uuid;
        *version = *version & 0x0f | 0x40;
        *variant = *variant & 0x3f | 0x80;
        Ok(Self::new(uuid))
    }

    /// Lays out the answer: no address, one empty capability word, and the
    /// UUID with each of its last eight octets in a word of its own.
    #[must_use]
    pub fn new(uuid: [u8; 16]) -> Self {
        let mut answer = [0; ANSWER];
        // Octets 4 to 47 are three time fields, right-aligned in their
        // words, and then the eight single octets.
        let places = [4, 5, 6, 7, 10, 11, 14, 15, 19, 23, 27, 31, 35, 39, 43, 47];
        for (octet, place) in uuid.into_iter().zip(places) {
            if let Some(to) = answer.get_mut(place) {
                *to = octet;
            }
        }
        if let Some(count) = answer.get_mut(CAPABILITY_COUNT) {
            *count = 1;
        }
        Self(answer)
    }

    /// The two procedures that are answered, in the ascending order that the
    /// acceptor requires. Every other question stays without an answer.
    #[must_use]
    pub fn procedures(&self) -> [Procedure<'_>; 2] {
        [
            Procedure {
                request: Request::Word {
                    word: RESET,
                    length: RESET_LENGTH,
                },
                reply: &[],
                identity: false,
            },
            Procedure {
                request: Request::Exact(&IDENTITY_QUESTION),
                reply: &self.0,
                identity: true,
            },
        ]
    }
}

/// Bytes drawn from the Linux system through the random seam.
#[cfg(target_os = "linux")]
#[derive(Debug)]
pub struct SystemRandom;

#[cfg(target_os = "linux")]
impl Rng for SystemRandom {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RngError> {
        ironafs_os::fill_random(bytes).map_err(|_| RngError::new())
    }
}

impl fmt::Debug for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Identity").finish_non_exhaustive()
    }
}
