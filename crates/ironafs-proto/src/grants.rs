// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The AFS-3 mask evaluator and its protocol-neutral results.

use crate::ObjectKind;

#[cfg(test)]
mod tests;

/// An operation that can be decided by the grant evaluator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Resolve a name in a directory.
    Lookup,
    /// Read a directory for listing.
    ReadDirectory,
    /// Give a directory search access answer.
    Search,
    /// Read regular file data.
    Read,
    /// Give a file execute access answer.
    Execute,
    /// Read a link target.
    ReadLink,
    /// Inspect a no-execute link as mount-point text.
    ReadMountText,
}

/// The evaluation of one operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// The reply supplies the required right.
    Granted,
    /// The reply establishes that the required right is absent.
    Denied,
    /// The evidence leaves the operation to the caller's fresh request.
    Undecided,
}

/// The operation decisions from one anonymous status record.
///
/// The caller binds any grant it uses to the object and request that
/// supplied the evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OperationGrants {
    directory: Decision,
    mount_text: Decision,
}

impl OperationGrants {
    /// Looks up an operation's decision. Only a grant backs an access answer.
    #[must_use]
    pub const fn decision(self, operation: Operation) -> Decision {
        match operation {
            Operation::Lookup | Operation::ReadDirectory | Operation::Search => self.directory,
            Operation::ReadMountText => self.mount_text,
            Operation::Read | Operation::Execute | Operation::ReadLink => Decision::Undecided,
        }
    }
}

/// The observed standard-right letters and the presence of other bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RightsReport {
    known: u32,
    unknown: bool,
}

impl RightsReport {
    /// Lists the standard rights set in the agreed mask.
    pub fn letters(self) -> impl Iterator<Item = char> {
        RIGHTS
            .into_iter()
            .filter_map(move |(bit, letter)| (self.known & bit != 0).then_some(letter))
    }

    /// Whether the mask held any bit outside the observed table.
    #[must_use]
    pub const fn has_unknown_bits(self) -> bool {
        self.unknown
    }
}

const LOOKUP: u32 = 8;
const RIGHTS: [(u32, char); 7] = [
    (1, 'r'),
    (2, 'w'),
    (4, 'i'),
    (LOOKUP, 'l'),
    (16, 'd'),
    (32, 'k'),
    (64, 'a'),
];

/// The two unordered access words of an anonymous status record.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Afs3Rights(pub(crate) u32, pub(crate) u32);

pub(crate) const EXECUTE_BITS: u32 = 0o111;

/// Uses agreed anonymous masks for directory grants and mount-text denials.
pub(crate) fn grants_from_afs3(kind: ObjectKind, masks: Afs3Rights, mode: u32) -> OperationGrants {
    let lookup = if masks.0 != masks.1 {
        Decision::Undecided
    } else if masks.0 & LOOKUP == 0 {
        Decision::Denied
    } else {
        Decision::Granted
    };
    let directory = if kind == ObjectKind::Directory {
        if mode & EXECUTE_BITS != 0 { Decision::Granted } else { Decision::Denied }
    } else {
        Decision::Undecided
    };
    let mount_text =
        if kind == ObjectKind::Link && mode & EXECUTE_BITS == 0 && lookup == Decision::Denied {
            Decision::Denied
        } else {
            Decision::Undecided
        };
    OperationGrants {
        directory,
        mount_text,
    }
}

/// Describes the common mask when the anonymous words agree.
pub(crate) fn rights_report(masks: Afs3Rights) -> Option<RightsReport> {
    if masks.0 != masks.1 {
        return None;
    }
    let known = RIGHTS.into_iter().fold(0, |bits, (bit, _)| bits | bit);
    Some(RightsReport {
        known: masks.0 & known,
        unknown: masks.0 & !known != 0,
    })
}
