// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source rules for the production clock driver (`ironafs-clock`) and the
//! `Clock` seam (docs/specs/seams-and-scheduling.md, "Clock implementation
//! checks").
//!
//! These checks read Rust source as text and tokens and expand no macros, so
//! review still covers what macro expansion, second wall reads inside listed
//! items, forwarding adapter delegation and build-script `cfg` can introduce.

use std::fmt;
use std::path::{Path, PathBuf};

use super::WorkspaceSources;
use super::census::{Inventory, ObservedImpl, TraitResolution};
use crate::metadata::Workspace;

mod allowances;
mod manifest;
pub(super) mod self_test;
mod surface;
#[cfg(test)]
mod tests;

/// Crates allowed to implement `Clock` outside test targets and `cfg(test)`
/// modules.
const CLOCK_IMPLEMENTER_CRATES: &[&str] = &["ironafs-clock", "ironafs-sim", "ironafs-test-support"];

/// One violation of the clock implementation source rules.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Violation {
    /// A `Clock` implementation outside the allowed roles and exact forwarding
    /// adapter identity.
    DisallowedClockImpl {
        file: PathBuf,
        line: usize,
        krate: String,
        header: String,
    },
    /// A trait implementation whose trait the census could not resolve to a
    /// non-`Clock` trait outside test targets and `cfg(test)` modules.
    UnresolvedTraitImpl {
        file: PathBuf,
        line: usize,
        krate: String,
        header: String,
    },
    /// A crate other than `ironafs-os` and `ironafs-clock` names `read_clock`.
    OutsideReadClock {
        file: PathBuf,
        line: usize,
        krate: String,
    },
    /// `ironafs-clock` re-exports an item from `ironafs-os`.
    DriverOsReexport { file: PathBuf, line: usize },
    /// `ironafs-clock` exposes a public item outside ADR 0004 C37.8.
    ExtraPublicItem {
        file: PathBuf,
        line: usize,
        detail: String,
    },
    /// An allowance or lint-table entry that can lift
    /// `clippy::disallowed_methods` does not match the exact list.
    DisallowedMethodsAllowance {
        file: PathBuf,
        line: usize,
        detail: String,
    },
}

/// Records a `clippy::disallowed_methods` allowance violation at `file`:`line`.
pub(super) fn push_allowance(
    file: &Path,
    line: usize,
    detail: impl Into<String>,
    violations: &mut Vec<Violation>,
) {
    violations.push(Violation::DisallowedMethodsAllowance {
        file: file.to_path_buf(),
        line,
        detail: detail.into(),
    });
}

impl fmt::Display for Violation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DisallowedClockImpl {
                file,
                line,
                krate,
                header,
            } => write!(
                formatter,
                "{}:{line}: {krate} implements Clock outside the allowed roles ({header})",
                file.display(),
            ),
            Self::UnresolvedTraitImpl {
                file,
                line,
                krate,
                header,
            } => write!(
                formatter,
                "{}:{line}: {krate} has an impl whose trait the census cannot resolve to a \
                 non-Clock trait ({header})",
                file.display(),
            ),
            Self::OutsideReadClock { file, line, krate } => write!(
                formatter,
                "{}:{line}: {krate} names `read_clock`: only ironafs-os and ironafs-clock may \
                 name ironafs_os::read_clock",
                file.display(),
            ),
            Self::DriverOsReexport { file, line } => write!(
                formatter,
                "{}:{line}: ironafs-clock re-exports from ironafs-os: OS items must stay private \
                 to the driver (ADR 0004, C37, point 8)",
                file.display(),
            ),
            Self::ExtraPublicItem { file, line, detail } => write!(
                formatter,
                "{}:{line}: ironafs-clock exposes `{detail}` beyond the C37.8 public surface",
                file.display(),
            ),
            Self::DisallowedMethodsAllowance { file, line, detail } => write!(
                formatter,
                "{}:{line}: unlisted or forbidden clippy::disallowed_methods allowance: {detail}",
                file.display(),
            ),
        }
    }
}

fn is_deadline_clock(observed: &ObservedImpl) -> bool {
    observed.krate == "ironafs-client"
        && observed.library
        && !observed.in_block
        && observed.module == ["owner", "send_limit"]
        && (observed.self_type == ["DeadlineClock"]
            || observed.self_type == ["DeadlineClock", "<", "'_", ">"])
}

fn allowed_clock_impl(observed: &ObservedImpl) -> bool {
    CLOCK_IMPLEMENTER_CRATES.contains(&observed.krate.as_str()) || is_deadline_clock(observed)
}

/// Rule C: checks every allowance or lint-table entry that can lift
/// `clippy::disallowed_methods` in non-test targets against the exact list.
pub(super) fn allowance_violations(
    workspace: &Workspace,
    sources: &WorkspaceSources,
    inventory: &Inventory,
) -> Vec<Violation> {
    allowances::violations(workspace, sources, inventory)
}

/// Rule B: checks `read_clock` confinement and `ironafs-clock`'s C37.8 surface.
pub(super) fn surface_violations(
    workspace: &Workspace,
    canonical_root: &Path,
    sources: &WorkspaceSources,
    inventory: &Inventory,
) -> Vec<Violation> {
    surface::violations(workspace, canonical_root, sources, inventory)
}

/// Rule A: checks every trait implementation observed by the census outside
/// test targets and `cfg(test)` modules.
pub(super) fn clock_impl_violations(inventory: &Inventory) -> Vec<Violation> {
    let mut violations = Vec::new();
    for observed in &inventory.impls {
        if observed.in_cfg_test_module
            || (!observed.target_kinds.is_empty()
                && observed.target_kinds.iter().all(|kind| kind == "test"))
        {
            continue;
        }
        match observed.resolution {
            TraitResolution::Seam("Clock") if !allowed_clock_impl(observed) => {
                violations.push(Violation::DisallowedClockImpl {
                    file: observed.file.clone(),
                    line: observed.line,
                    krate: observed.krate.clone(),
                    header: observed.header.clone(),
                });
            }
            TraitResolution::Unresolved => {
                violations.push(Violation::UnresolvedTraitImpl {
                    file: observed.file.clone(),
                    line: observed.line,
                    krate: observed.krate.clone(),
                    header: observed.header.clone(),
                });
            }
            TraitResolution::Seam(_) | TraitResolution::NonSeam => {}
        }
    }
    violations
}
