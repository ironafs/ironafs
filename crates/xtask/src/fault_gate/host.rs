// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The host stage: a host unit of the disk exists only when a build or
//! proc-macro dependency path reaches it, and its effective settings come
//! from the release profile's `build-override`, which the release stage
//! does not see. So no such path may exist; while one does, the stage
//! reports MISSING. And the step-1 diagnostic, which grants nothing: for
//! each binary of each binary member, whether it reaches the disk in the
//! all-features graph.

use super::{Bound, DISK, Refused, Stage};
use crate::deps::{self, Kind};
use crate::metadata::{Package, Workspace};

#[cfg(test)]
mod tests;

/// The host stage and the step-1 diagnostic, on the bound member's graph.
///
/// # Errors
///
/// Returns MISSING if a host path reaches the disk.
pub(crate) fn stage(bound: &Bound) -> Result<Vec<String>, Refused> {
    let found = host_path(&bound.workspace, &bound.id).map_err(|problem| {
        Refused::missing(
            Stage::Host,
            format!("MISSING: the host stage cannot establish the graph's closure: {problem}"),
        )
    })?;
    if let Some(path) = found {
        return Err(Refused::missing(
            Stage::Host,
            format!(
                "MISSING: a host path to ironafs-disk exists ({}); host-unit evidence is not \
                 designed (Q24)",
                path.join(" → ")
            ),
        ));
    }
    let mut report =
        vec!["host units: none (no build or proc-macro path to ironafs-disk)".to_owned()];
    report.extend(diagnostic(&bound.workspace, &bound.id));
    Ok(report)
}

fn package<'a>(workspace: &'a Workspace, id: &str) -> Option<&'a Package> {
    workspace.packages.iter().find(|package| package.id == id)
}

/// A path to the package `disk` from a root of the host set, by package
/// names: from a package's build edge on through normal and build edges,
/// or from a proc-macro package, itself included. Development edges are
/// not followed. The walk beyond each root is `deps::reachable`'s.
///
/// # Errors
///
/// Returns the id of a root the graph holds no package for: the closure
/// is then not established.
pub(crate) fn host_path(workspace: &Workspace, disk: &str) -> Result<Option<Vec<String>>, String> {
    // Each root: the names before it, and the package to walk from.
    let mut roots: Vec<(Vec<String>, &str)> = Vec::new();
    for found in &workspace.packages {
        for target in &found.build_dependencies {
            roots.push((vec![found.name.clone()], target));
        }
        if found.target_kinds.iter().any(|kind| kind == "proc-macro") {
            roots.push((Vec::new(), &found.id));
        }
    }
    for (mut path, start) in roots {
        let root =
            package(workspace, start).ok_or_else(|| format!("the graph has no package {start}"))?;
        path.push(root.name.clone());
        if start == disk {
            return Ok(Some(path));
        }
        if let Some((found, via)) = deps::reachable(workspace, start, &|_| true)
            .into_iter()
            .find(|(found, _)| found.id == disk)
        {
            path.extend(via);
            path.push(found.name.clone());
            return Ok(Some(path));
        }
    }
    Ok(None)
}

/// The step-1 diagnostic lines: each binary target of each binary member,
/// and whether its member reaches the disk in the graph. It grants
/// nothing.
pub(crate) fn diagnostic(workspace: &Workspace, disk: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for member in workspace
        .members
        .iter()
        .filter(|member| deps::kind_of(&member.name) == Some(Kind::Binary))
    {
        let reached = deps::reachable(workspace, &member.id, &|_| true)
            .into_iter()
            .find(|(found, _)| found.id == disk);
        let declared_none = package(workspace, &member.id)
            .is_some_and(|found| found.declarations.is_empty() && found.dependencies.is_empty());
        for target in member
            .targets
            .iter()
            .filter(|target| target.kinds.iter().any(|kind| kind == "bin"))
        {
            let bin = &target.name;
            lines.push(match &reached {
                Some((_, via)) => {
                    let mut path = vec![member.name.clone()];
                    path.extend(via.iter().cloned());
                    path.push(DISK.to_owned());
                    format!(
                        "{bin}: reaches {DISK} in the graph ({}); a diagnostic, no credit",
                        path.join(" → ")
                    )
                }
                None if declared_none => format!(
                    "{bin}: no Cargo-managed dependency path from `{}` (no dependency declared, \
                     no dependency in its lock entry); graph unreachable; not built",
                    member.name
                ),
                None => format!("{bin}: graph unreachable; not built"),
            });
        }
    }
    lines
}
