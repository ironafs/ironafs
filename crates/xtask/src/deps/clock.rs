// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The dedicated dependency, target and feature rule for `ironafs-clock`
//! (ADR 0004, C4, point 3).

use std::fmt;
use std::fs;

use super::package;
use crate::metadata::{self, Declaration, Workspace};
use crate::pure::TARGET_KINDS;

#[cfg(test)]
mod tests;

/// The production clock driver crate.
pub(crate) const CLOCK_DRIVER: &str = "ironafs-clock";

/// Target predicates allowed on `ironafs-clock`'s normal dependency on
/// `ironafs-os`: only targets that supply a raw monotonic clock pair.
const OS_TARGETS: &[&str] = &["cfg(target_os = \"linux\")"];

/// Composing programs allowed to declare a normal edge to `ironafs-clock`.
const NORMAL_CALLERS: &[&str] = &["ironafs-rx-lab", "ironafsd"];

/// Crates forbidden from declaring an edge of any kind to `ironafs-clock`,
/// including a benchmark development edge.
const EXCLUDED_CALLERS: &[&str] = &[
    "ironafs-test-support",
    "ironafs-sim",
    "ironafs-cli",
    "xtask",
];

/// One violation of `ironafs-clock`'s C4.3 contract.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Violation {
    /// `ironafs-clock` has a forbidden Cargo target (such as a build script).
    Target { target: String },
    /// `ironafs-clock` declares a Cargo feature.
    Feature { feature: String },
    /// `ironafs-clock` declares a dependency outside its closed list, kind,
    /// workspace identity or target predicate.
    DriverDependency {
        declaration: String,
        reason: &'static str,
    },
    /// A package declares a forbidden dependency on `ironafs-clock`.
    CallerDependency {
        from: String,
        declaration: String,
        reason: &'static str,
    },
}

impl fmt::Display for Violation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Target { target } => write!(
                formatter,
                "{CLOCK_DRIVER} has a {target} target: it has no build script and ships only its \
                 library (ADR 0004, C4, point 3)"
            ),
            Self::Feature { feature } => write!(
                formatter,
                "{CLOCK_DRIVER} declares feature `{feature}`: it has no features \
                 (ADR 0004, C4, point 3)"
            ),
            Self::DriverDependency {
                declaration,
                reason,
            } => write!(
                formatter,
                "{CLOCK_DRIVER} declares `{declaration}`: {reason} (ADR 0004, C4, point 3)"
            ),
            Self::CallerDependency {
                from,
                declaration,
                reason,
            } => write!(
                formatter,
                "{from} declares `{declaration}`: {reason} (ADR 0004, C4, point 3)"
            ),
        }
    }
}

fn describe(declared: &Declaration) -> String {
    let mut text = format!("{} {}", declared.kind, declared.package);
    if declared.optional {
        text.push_str(" (optional)");
    }
    if let Some(target) = &declared.target {
        text.push_str(" [");
        text.push_str(target);
        text.push(']');
    }
    text
}

/// Whether `declared` points to the workspace member of its package name.
fn is_workspace_member(workspace: &Workspace, declared: &Declaration) -> bool {
    let Some(path) = &declared.path else {
        return false;
    };
    let Some(member) = workspace
        .members
        .iter()
        .find(|member| member.name == declared.package)
    else {
        return false;
    };
    if path == &member.dir {
        return true;
    }
    matches!(
        (fs::canonicalize(path), fs::canonicalize(&member.dir)),
        (Ok(left), Ok(right)) if left == right
    )
}

fn check_driver_declaration(workspace: &Workspace, declared: &Declaration) -> Option<&'static str> {
    if declared.optional {
        return Some("it has no optional dependencies or features");
    }
    match declared.kind.as_str() {
        "normal" if declared.package == "ironafs-time" => {
            if !is_workspace_member(workspace, declared) {
                Some("it may depend only on the workspace member ironafs-time")
            } else if declared.target.is_some() {
                Some("ironafs-time is an unconditional normal dependency")
            } else {
                None
            }
        }
        "normal" if declared.package == "ironafs-os" => {
            if !is_workspace_member(workspace, declared) {
                Some("it may depend only on the workspace member ironafs-os")
            } else if !declared
                .target
                .as_deref()
                .is_some_and(|target| OS_TARGETS.contains(&target))
            {
                Some("ironafs-os is allowed only under cfg(target_os = \"linux\")")
            } else {
                None
            }
        }
        "normal" => {
            Some("its only normal dependencies are ironafs-time and target-gated ironafs-os")
        }
        "build" => Some("it has no build dependencies"),
        "dev" if declared.package == "ironafs-test-support" => {
            if !is_workspace_member(workspace, declared) {
                Some("it may depend only on the workspace member ironafs-test-support")
            } else if declared.target.is_some() {
                Some("ironafs-test-support is an unconditional development dependency")
            } else {
                None
            }
        }
        "dev" => Some("its sole development dependency is ironafs-test-support"),
        _ => Some("unknown dependency kind"),
    }
}

fn check_caller_declaration(
    workspace: &Workspace,
    caller_name: &str,
    caller_member: Option<&metadata::Member>,
    declared: &Declaration,
) -> Option<&'static str> {
    let Some(member) = caller_member else {
        return Some("no package outside the workspace may declare ironafs-clock");
    };
    if !is_workspace_member(workspace, declared) {
        return Some("a declaration of ironafs-clock must refer to the workspace member");
    }
    if EXCLUDED_CALLERS.contains(&caller_name) {
        return Some("this crate may declare no edge of any kind to ironafs-clock");
    }
    match declared.kind.as_str() {
        "normal" => (!NORMAL_CALLERS.contains(&caller_name)).then_some(
            "only ironafs-rx-lab and ironafsd may declare a normal edge to ironafs-clock",
        ),
        "build" => Some("no crate may declare a build edge to ironafs-clock"),
        "dev" => (!member.target_kinds.iter().any(|kind| kind == "bench"))
            .then_some("a development edge to ironafs-clock requires a benchmark target"),
        _ => Some("unknown dependency kind"),
    }
}

/// Checks `ironafs-clock`'s targets, features and declarations in both
/// directions (ADR 0004, C4, point 3).
pub(super) fn violations(workspace: &Workspace) -> Vec<Violation> {
    let mut violations = Vec::new();
    if let Some(member) = workspace
        .members
        .iter()
        .find(|member| member.name == CLOCK_DRIVER)
    {
        let mut reported_targets: Vec<&str> = Vec::new();
        for target in &member.target_kinds {
            if !TARGET_KINDS.contains(&target.as_str())
                && !reported_targets.contains(&target.as_str())
            {
                reported_targets.push(target);
                violations.push(Violation::Target {
                    target: target.clone(),
                });
            }
        }
        if member.build_script.is_some() && !reported_targets.contains(&"custom-build") {
            violations.push(Violation::Target {
                target: "custom-build".to_owned(),
            });
        }
        if let Some(pkg) = package(workspace, &member.id) {
            for (feature, _) in &pkg.features {
                violations.push(Violation::Feature {
                    feature: feature.clone(),
                });
            }
        }
        for declared in metadata::declarations(workspace, member) {
            if let Some(reason) = check_driver_declaration(workspace, declared) {
                violations.push(Violation::DriverDependency {
                    declaration: describe(declared),
                    reason,
                });
            }
        }
    }
    for pkg in &workspace.packages {
        if pkg.member && pkg.name == CLOCK_DRIVER {
            continue;
        }
        let caller_member = pkg
            .member
            .then(|| workspace.members.iter().find(|member| member.id == pkg.id))
            .flatten();
        for declared in &pkg.declarations {
            if declared.package != CLOCK_DRIVER {
                continue;
            }
            if let Some(reason) =
                check_caller_declaration(workspace, &pkg.name, caller_member, declared)
            {
                violations.push(Violation::CallerDependency {
                    from: pkg.name.clone(),
                    declaration: describe(declared),
                    reason,
                });
            }
        }
    }
    violations
}
