// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Git tree modes and literal file deltas.

use crate::{oid::Oid, patch_text::Operation};

/// The canonical mode of a tree entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Regular,
    Executable,
    Directory,
    Symlink,
    Gitlink,
}

/// Literal file delta with mode and identity on each present side.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct DeltaEntry {
    pub(super) path: String,
    pub(super) op: Operation,
    pub(super) old: Option<(Mode, Oid)>,
    pub(super) new: Option<(Mode, Oid)>,
}
