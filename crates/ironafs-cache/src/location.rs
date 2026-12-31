// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The trial's raw location record.

#[cfg(test)]
mod tests;

/// The number of words after the entry name.
pub const LOCATION_WORDS: usize = 197;

/// The effect of a location observation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocationUse {
    /// No retained proof may use this observation.
    Fresh,
    /// The trial record is established and agrees with this observation.
    Kept,
    /// The owner advances the count once, ends all handles and cookies
    /// immediately and answers `Stale` without retry.
    Retire,
}

/// The first mount's location record for the anonymous trial.
#[derive(Debug, Default)]
pub struct TrialLocation {
    words: Option<[u32; LOCATION_WORDS]>,
}

impl TrialLocation {
    /// Compares an accepted entry after its ticket passes and before any
    /// site or route refusal. A failed ticket supplies no words. The owner
    /// establishes layout qualification, absence of release flags and any
    /// known difference against live handles or earlier entries. Set
    /// `known_difference` also when a known read/write volume ID differs
    /// from the requesting node's or handle's, even without a retained
    /// record. Use the fresh location pair for routing and retain the
    /// deciding evidence for claim.
    pub fn observe(
        &mut self,
        words: Option<&[u32; LOCATION_WORDS]>,
        may_start: bool,
        known_difference: bool,
    ) -> LocationUse {
        let Some(words) = words else {
            return LocationUse::Fresh;
        };
        if known_difference || self.words.as_ref().is_some_and(|kept| kept != words) {
            self.clear();
            return LocationUse::Retire;
        }
        if self.words.is_none() && may_start {
            self.words = Some(*words);
        }
        if self.is_kept() {
            LocationUse::Kept
        } else {
            LocationUse::Fresh
        }
    }

    /// Whether a trial record is present.
    #[must_use]
    pub const fn is_kept(&self) -> bool {
        self.words.is_some()
    }

    /// Releases the record when it no longer supports retention.
    pub fn clear(&mut self) {
        self.words = None;
    }
}
