// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an `open` carries (ADR 0004, C7, point 2; the contract
//! specification, 5.4, point 1).
//!
//! Disposition and share access travel with the open, so that an SMB
//! create is one atomic call. The parent is a node and never a path: a
//! layer resolves components one lookup at a time, and the core
//! authorises each (5.4, point 2).

use crate::{Mode, Name, NodeId, OpenFlags, ShareAccess, VfsError};

#[cfg(test)]
mod tests;

/// What an open does when the entry exists, and when it does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Disposition {
    /// Open the entry; fail if there is none.
    Open,
    /// Create the entry; replace the file if there is one.
    Create,
    /// Create the entry; fail if there is one.
    CreateNew,
    /// Open the entry, or create it if there is none.
    OpenOrCreate,
    /// Open the entry and replace its data; fail if there is none.
    Overwrite,
    /// Open the entry and replace its data, or create it if there is
    /// none.
    OverwriteOrCreate,
}

/// What the handle of an open may be used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccessMode {
    /// Reading the data.
    Read,
    /// Writing the data.
    Write,
    /// Reading and writing the data.
    ReadWrite,
    /// Neither: the attributes only.
    AttributesOnly,
}

/// How an open selects its object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenTarget {
    /// By a name in a directory.
    Entry {
        /// The directory the entry is in.
        parent: NodeId,
        /// The entry's name in it.
        name: Name,
    },
    /// By a node the binding holds a reference to, for a layer whose
    /// operating system opens what it has looked up: a FUSE open names a
    /// node and no name. The id gives no right by itself. Such an open
    /// never creates, replaces or truncates ([`Open::refusal`]), and gives
    /// the binding no further reference to the node (5.4, point 6).
    Node(NodeId),
}

/// The payload of an `open` (the contract specification, 5.4).
///
/// Every field has a type that holds only what the contract defines, so
/// an `Open` carries no value over a cap (5.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    /// The object to open.
    pub target: OpenTarget,
    /// What to do when the entry exists, and when it does not.
    pub disposition: Disposition,
    /// What the handle may be used for.
    pub access: AccessMode,
    /// What other opens of the file may do meanwhile.
    pub share: ShareAccess,
    /// The open's flags.
    pub flags: OpenFlags,
    /// The mode of the file, for an open that may create one.
    pub mode: Option<Mode>,
    /// The named stream to open, if any. It is reserved: until a volume
    /// offers named streams, the core refuses an open that names one as
    /// [`Reserved::NamedStream`](crate::Reserved::NamedStream) says (5.6,
    /// point 8).
    pub stream: Option<Name>,
}

impl Open {
    /// The error the core refuses this open with for what it asks of its
    /// target, if any: an open by node takes only [`Disposition::Open`]
    /// and no [`OpenFlags::TRUNCATE`], and any other is out of range.
    #[must_use]
    pub fn refusal(&self) -> Option<VfsError> {
        match self.target {
            OpenTarget::Entry { .. } => None,
            OpenTarget::Node(_) => {
                let opens_only = self.disposition == Disposition::Open
                    && self.flags.bits() & OpenFlags::TRUNCATE == 0;
                (!opens_only).then_some(VfsError::OutOfRange)
            }
        }
    }
}
