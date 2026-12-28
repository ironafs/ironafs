// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Typed identifiers and the object kinds reported by the file service.

/// An AFS-3 volume identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VolumeId(pub u32);

/// An AFS-3 vnode number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Vnode(pub u32);

/// An AFS-3 vnode uniquifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Uniquifier(pub u32);

/// The three components that identify a file in a cell.
///
/// ```
/// use ironafs_proto::{FileId, Uniquifier, Vnode, VolumeId};
///
/// let file = FileId { volume: VolumeId(1), vnode: Vnode(2), uniquifier: Uniquifier(3) };
/// assert_eq!(file.vnode, Vnode(2));
/// ```
///
/// ```compile_fail,E0308
/// use ironafs_proto::{FileId, Uniquifier, Vnode, VolumeId};
///
/// let file = FileId { volume: Vnode(2), vnode: VolumeId(1), uniquifier: Uniquifier(3) };
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FileId {
    /// The volume containing this file.
    pub volume: VolumeId,
    /// The file's vnode.
    pub vnode: Vnode,
    /// The uniquifier of this vnode.
    pub uniquifier: Uniquifier,
}

/// A version of a file's bytes. The read codec compares versions for equality.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DataVersion(pub u64);

/// A signed legacy protection identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ProtectionId(pub i32);

/// A server identity in UUID octet order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ServerUuid(pub [u8; 16]);

/// The observed file-service object kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectKind {
    /// A regular file.
    File,
    /// A directory.
    Directory,
    /// A link-shaped object. Namespace interpretation is a caller decision.
    Link,
}
