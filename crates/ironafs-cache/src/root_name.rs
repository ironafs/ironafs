// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The entries of the state directory's root that a `Disk` call can name
//! (seams and scheduling specification, 5.5, point 2).
//!
//! Every record family shares the root, so its names are one closed list,
//! kept here: each family's fixed records ([`RootRecord`]) and the one
//! grammar of its temporaries ([`RootTemp`]). No value of these types
//! names anything else, so a `_root` call reaches only an entry a family
//! reserved. That a listing shows one family's temporaries and nothing
//! foreign is the driver's contract ([`crate::Disk::list_root`]), not a
//! property of a type.
//!
//! A root name is not a [`crate::StoreName`], so it is never a file's name
//! below the root by mistake. Its text can still be made into one; that
//! names another file, in a store's directory:
//!
//! ```compile_fail,E0308
//! use ironafs_cache::{RootRecord, StoreDir, StorePath};
//!
//! let shard = StoreDir::parse("clean").unwrap();
//! let _ = StorePath::new(shard, RootRecord::GenerationA);
//! ```
//!
//! A temporary is built from its parts, never from a literal, and a
//! replacement only by [`RootReplace::new`], which takes the family from
//! the record, so no value renames onto another family's record:
//!
//! ```compile_fail,E0451
//! use ironafs_cache::{RootFamily, RootTemp};
//!
//! let _ = RootTemp { family: RootFamily::Generation, instance: [0; 16], attempt: 1 };
//! ```
//!
//! ```compile_fail,E0451
//! use ironafs_cache::{RootFamily, RootRecord, RootReplace, RootTemp};
//!
//! let from = RootTemp::new(RootFamily::Generation, [0; 16], 1);
//! let _ = RootReplace { from, to: RootRecord::GenerationA };
//! ```

use alloc::format;
use alloc::string::String;

#[cfg(test)]
mod tests;

/// A family of records in the root: the owner of its fixed records and of
/// its temporaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RootFamily {
    /// The cells' configuration generations (state directory
    /// specification, G03).
    Generation,
}

impl RootFamily {
    /// Every family.
    pub const ALL: &'static [Self] = &[Self::Generation];

    /// What the name of each of the family's temporaries starts with. No
    /// family's prefix starts another's, and no record's name starts with
    /// one.
    #[must_use]
    pub const fn temp_prefix(self) -> &'static str {
        match self {
            Self::Generation => "cfggen-t-",
        }
    }
}

/// A fixed record of the root. It comes into being and changes only by a
/// rename onto it ([`RootReplace`]), and no `Disk` call removes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RootRecord {
    /// The first copy of the generations.
    GenerationA,
    /// The second copy of the generations.
    GenerationB,
    /// The first copy of the generations' evidence.
    GenerationEvidenceA,
    /// The second copy of the generations' evidence.
    GenerationEvidenceB,
}

impl RootRecord {
    /// Every record.
    pub const ALL: &'static [Self] = &[
        Self::GenerationA,
        Self::GenerationB,
        Self::GenerationEvidenceA,
        Self::GenerationEvidenceB,
    ];

    /// The family that owns the record.
    #[must_use]
    pub const fn family(self) -> RootFamily {
        match self {
            Self::GenerationA
            | Self::GenerationB
            | Self::GenerationEvidenceA
            | Self::GenerationEvidenceB => RootFamily::Generation,
        }
    }

    /// The record's name in the root.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::GenerationA => "cfggen-a",
            Self::GenerationB => "cfggen-b",
            Self::GenerationEvidenceA => "cfggen-e",
            Self::GenerationEvidenceB => "cfggen-e2",
        }
    }
}

/// The hex digits of a temporary's instance id.
const INSTANCE_DIGITS: usize = 32;

/// The hex digits of a temporary's attempt number.
const ATTEMPT_DIGITS: usize = 16;

/// A temporary file of the root: the only kind of file a `Disk` call
/// creates or removes there. Its name is its family's prefix, the
/// daemon's instance id as 32 lower-case hex digits, a hyphen, and the
/// attempt number as 16 lower-case hex digits.
///
/// The temporaries of one family order as their names do in byte order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RootTemp {
    family: RootFamily,
    instance: [u8; 16],
    attempt: u64,
}

impl RootTemp {
    /// The temporary of `family` that the run with the instance id
    /// `instance` numbered `attempt`.
    #[must_use]
    pub const fn new(family: RootFamily, instance: [u8; 16], attempt: u64) -> Self {
        Self {
            family,
            instance,
            attempt,
        }
    }

    /// The temporary named `name`, or `None` if `name` is not exactly one
    /// family's grammar: an entry that is not a temporary, whoever made
    /// it. `name` is untrusted: it is whatever the directory holds. A name
    /// that is not UTF-8 is no temporary either.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        RootFamily::ALL.iter().find_map(|&family| {
            let rest = name.strip_prefix(family.temp_prefix())?;
            let (instance, attempt) = rest.split_once('-')?;
            if !is_lower_hex(instance, INSTANCE_DIGITS) || !is_lower_hex(attempt, ATTEMPT_DIGITS) {
                return None;
            }
            Some(Self {
                family,
                instance: u128::from_str_radix(instance, 16).ok()?.to_be_bytes(),
                attempt: u64::from_str_radix(attempt, 16).ok()?,
            })
        })
    }

    /// The family that owns the temporary.
    #[must_use]
    pub const fn family(self) -> RootFamily {
        self.family
    }

    /// The instance id of the run that named the temporary.
    #[must_use]
    pub const fn instance(self) -> [u8; 16] {
        self.instance
    }

    /// The attempt number the run gave it.
    #[must_use]
    pub const fn attempt(self) -> u64 {
        self.attempt
    }

    /// The temporary's name in the root.
    #[must_use]
    pub fn name(self) -> String {
        format!(
            "{}{:032x}-{:016x}",
            self.family.temp_prefix(),
            u128::from_be_bytes(self.instance),
            self.attempt
        )
    }
}

/// Whether `text` is exactly `digits` hex digits in lower case. The
/// integer parsers also take a sign and upper case, which no name has.
fn is_lower_hex(text: &str, digits: usize) -> bool {
    text.len() == digits
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// The rename of a temporary onto a record of its own family: the only
/// rename in the root.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RootReplace {
    from: RootTemp,
    to: RootRecord,
}

impl RootReplace {
    /// The rename onto `record` of the temporary of its family that the
    /// run with the instance id `instance` numbered `attempt`.
    #[must_use]
    pub const fn new(record: RootRecord, instance: [u8; 16], attempt: u64) -> Self {
        Self {
            from: RootTemp::new(record.family(), instance, attempt),
            to: record,
        }
    }

    /// The temporary renamed.
    #[must_use]
    pub const fn temp(self) -> RootTemp {
        self.from
    }

    /// The record replaced.
    #[must_use]
    pub const fn record(self) -> RootRecord {
        self.to
    }
}

/// Where a page of [`crate::Disk::list_root`] starts. Both variants name a
/// single family. The type does not hold the driver to it: leaving out
/// every other entry is the driver's contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RootPage {
    /// At the family's first temporary.
    First(RootFamily),
    /// After this temporary, among those of its family.
    After(RootTemp),
}

impl RootPage {
    /// The family whose temporaries the page lists.
    #[must_use]
    pub const fn family(self) -> RootFamily {
        match self {
            Self::First(family) => family,
            Self::After(temp) => temp.family(),
        }
    }
}

/// Whether a family reserved `name` in the root: a record's name, or any
/// name that starts with a family's temporary prefix.
/// [`crate::StoreDir::parse`] refuses it as a first component, so a store
/// cannot use it for a directory of the root; below the root it is free.
pub(crate) fn is_reserved(name: &str) -> bool {
    RootRecord::ALL.iter().any(|record| record.name() == name)
        || RootFamily::ALL
            .iter()
            .any(|family| name.starts_with(family.temp_prefix()))
}
