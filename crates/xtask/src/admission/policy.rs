// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Versioned component rules and the controller-reviewed input closure.

use std::collections::BTreeSet;

use super::{
    Refusal,
    tree::{self, Tree},
};
use crate::intake::{Attempt, Digest, frame::valid_path};

const PREFIXES: &[&str] = &[
    ".github",
    "crates/ironafs-bans-canary",
    "crates/xtask",
    "docs/adr",
    "licenses",
];
const COMPONENTS: &[&str] = &[
    ".agents",
    ".cargo",
    ".claude",
    ".clippy.toml",
    ".codex",
    ".config",
    ".editorconfig",
    ".git",
    ".gitattributes",
    ".gitignore",
    ".gitmodules",
    ".reuse",
    ".rustfmt.toml",
    "action.yaml",
    "action.yml",
    "agents.md",
    "agents.override.md",
    "build.rs",
    "cargo.lock",
    "cargo.toml",
    "claude.md",
    "clippy.toml",
    "deny.toml",
    "dockerfile",
    "gemini.md",
    "gnumakefile",
    "justfile",
    "makefile",
    "reuse.toml",
    "rust-toolchain",
    "rust-toolchain.toml",
    "rustfmt.toml",
    "skill.md",
];
const EXACT: &[&str] = &[
    "ai.md",
    "contributing.md",
    "crates/ironafs-os/sites.json",
    "docs/coding-standards.md",
    "docs/workflow.md",
    "fuzz/decoders.tsv",
    "license",
    "licensing.md",
];
const VERIFIED_INPUTS: &[&str] = &[
    ".cargo/config.toml",
    ".config/nextest.toml",
    "crates/ironafs-bans-canary/cargo.toml",
    "crates/ironafs-bans-canary/src/lib.rs",
    "crates/ironafs-os/build.rs",
    "crates/ironafs-os/sites.json",
    "crates/xtask/cargo.toml",
    "crates/xtask/src/bin/xtask/main.rs",
    "crates/xtask/src/check.rs",
    "deny.toml",
    "docs/adr/0005-ironafs-os.md",
    "fuzz/deny.toml",
];

/// Controller-reviewed path projection and supporting inventory as UTF-8.
/// Byte-sorted literal paths separated by LF come first, then two LF bytes
/// and the nonempty inventory. The digest covers all bytes. Absence means unresolved.
#[derive(Clone, Copy)]
pub(crate) struct Reviewed<'a> {
    pub(crate) data: &'a str,
    pub(crate) digest: Digest,
}

pub(super) struct Policy {
    pub(super) revision: Digest,
    inputs: BTreeSet<String>,
}

impl Policy {
    /// Validates the reviewed projection and measures the versioned policy.
    pub(super) fn load(
        attempt: &Attempt<'_>,
        reviewed: Option<Reviewed<'_>>,
    ) -> Result<Self, Refusal> {
        let reviewed = reviewed.ok_or(Refusal::Unresolved)?;
        if reviewed.data.len() > tree::LISTING {
            return Err(Refusal::ClosureData);
        }
        let (paths, _) = reviewed
            .data
            .split_once("\n\n")
            .filter(|(_, evidence)| !evidence.is_empty())
            .ok_or(Refusal::ClosureData)?;
        let mut inputs = BTreeSet::new();
        let mut last = "";
        for (index, path) in paths.split_terminator('\n').enumerate() {
            if index >= tree::ENTRIES || path <= last || !valid_path(path) {
                return Err(Refusal::ClosureData);
            }
            inputs.insert(fold(path));
            last = path;
        }
        if attempt
            .measure(reviewed.data.as_bytes())
            .map_err(Refusal::Hash)?
            != reviewed.digest
        {
            return Err(Refusal::ClosureDigest);
        }
        let mut canonical = b"ironafs-protected-path-policy-v1\n".to_vec();
        for (tag, rules) in [
            (b'p', PREFIXES),
            (b'c', COMPONENTS),
            (b'e', EXACT),
            (b'i', VERIFIED_INPUTS),
        ] {
            for rule in rules {
                canonical.extend([tag, b' ']);
                canonical.extend_from_slice(rule.as_bytes());
                canonical.push(b'\n');
            }
        }
        canonical.extend_from_slice(reviewed.digest.as_bytes());
        let revision = attempt.measure(&canonical).map_err(Refusal::Hash)?;
        Ok(Self { revision, inputs })
    }

    pub(super) fn denies(&self, path: &str) -> bool {
        let key = fold(path);
        key.split('/').any(|part| COMPONENTS.contains(&part))
            || PREFIXES.iter().any(|prefix| {
                key == *prefix
                    || key
                        .strip_prefix(prefix)
                        .is_some_and(|rest| rest.starts_with('/'))
            })
            || EXACT.contains(&key.as_str())
            || VERIFIED_INPUTS.contains(&key.as_str())
            || self.inputs.contains(&key)
    }

    /// Collects protected base content and the ancestors needed to resolve it.
    pub(super) fn base_denials<'a>(&self, tree: &'a Tree) -> (BTreeSet<String>, BTreeSet<&'a str>) {
        let mut ancestors = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for (path, (_, id)) in tree.iter().filter(|(path, _)| self.denies(path)) {
            ids.insert(id.as_str());
            for (end, _) in path.match_indices('/') {
                if let Some(ancestor) = path.get(..end) {
                    ancestors.insert(fold(ancestor));
                }
            }
        }
        (ancestors, ids)
    }
}

pub(super) fn fold(path: &str) -> String {
    path.to_ascii_lowercase()
}
