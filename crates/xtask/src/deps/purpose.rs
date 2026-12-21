// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The source boundary for the cryptography purpose modules.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::{fmt, fs};

use crate::Error;
use crate::metadata::Workspace;
use crate::os::grammar::{self, Kind, Vis};
use crate::rust_source::{self, Token, TokenKind, ident, identifier_like, opening, punct};

mod guarded;
mod walk;

#[cfg(test)]
mod tests;

fn forwarding(tokens: &[Token], crypto: bool, granted: bool) -> Vec<(usize, &'static str)> {
    let mut findings = Vec::new();
    for item in rust_source::use_items(tokens) {
        let (start, end) = item.tree;
        let Some(tree) = tokens.get(start..end) else {
            continue;
        };
        let visible = visible_use(tokens, start.saturating_sub(1));
        if visible
            && !crypto
            && tree
                .iter()
                .any(|token| ident(Some(token)) == Some("ironafs_crypto"))
        {
            findings.push((item.line, "F1"));
        }
        if visible && granted {
            findings.push((item.line, "F2"));
        }
        if item.renamed && root_alias(tree) {
            findings.push((item.line, "F3"));
        }
        if crypto
            && (visible && item.glob
                || tree.iter().enumerate().any(|(at, name)| {
                    matches!(ident(Some(name)), Some("crate" | "self" | "super"))
                        && !tree
                            .get(at + 1)
                            .is_some_and(|next| next.kind == TokenKind::PathSep)
                }))
        {
            findings.push((item.line, "K3"));
        }
    }
    for window in tokens.windows(3) {
        if let [external, krate, name] = window
            && !external.raw
            && ident(Some(external)) == Some("extern")
            && ident(Some(krate)) == Some("crate")
        {
            match ident(Some(name)) {
                Some("ironafs_crypto") => findings.push((name.line, "F3")),
                Some("self") if crypto => findings.push((name.line, "K3")),
                _ => {}
            }
        }
    }
    findings
}

fn visible_use(tokens: &[Token], keyword: usize) -> bool {
    keyword.checked_sub(1).is_some_and(|prev| {
        let previous = tokens.get(prev);
        ident(previous) == Some("pub")
            || punct(previous) == Some(')')
                && opening(tokens, prev)
                    .and_then(|open| open.checked_sub(1))
                    .is_some_and(|at| ident(tokens.get(at)) == Some("pub"))
    })
}

fn root_alias(tree: &[Token]) -> bool {
    let mut branches = vec![(tree, false)];
    while let Some((mut branch, at_crate)) = branches.pop() {
        if !at_crate
            && branch
                .first()
                .is_some_and(|token| token.kind == TokenKind::PathSep)
        {
            branch = branch.get(1..).unwrap_or_default();
        }
        if punct(branch.first()) == Some('{') {
            if let Some(close) = rust_source::closing(branch, 0) {
                branches.extend(grammar::split(branch, 1, close).into_iter().filter_map(
                    |(start, end)| branch.get(start..end).map(|tree| (tree, at_crate)),
                ));
            }
        } else if let Some(segment) = ident(branch.first()) {
            if (segment == "ironafs_crypto" || at_crate && segment == "self")
                && branch
                    .get(1)
                    .is_some_and(|token| !token.raw && ident(Some(token)) == Some("as"))
            {
                return true;
            }
            if branch
                .get(1)
                .is_some_and(|token| token.kind == TokenKind::PathSep)
                && let Some(children) = branch.get(2..)
            {
                branches.push((children, segment == "ironafs_crypto"));
            }
        }
    }
    false
}

/// A Cargo target allowed to name a purpose. All four fields must match.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Grant<'a> {
    pub(crate) manifest: &'a str,
    pub(crate) target: &'a str,
    pub(crate) kind: &'a str,
    pub(crate) root: &'a str,
}

/// One cryptography purpose module and the files allowed to name it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Purpose<'a> {
    pub(crate) module: &'a str,
    pub(crate) file: &'a str,
    pub(crate) algorithms: &'a [&'a str],
    /// Private fields whose types may name those algorithms, by struct and field.
    pub(crate) storage: &'a [(&'a str, &'a str)],
    /// The production caller's repository-relative source file.
    pub(crate) production: Option<&'a str>,
    pub(crate) tests: &'a [Grant<'a>],
}

/// One test target shared by two named purposes.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct JointGrant<'a> {
    pub(crate) members: [&'a str; 2],
    pub(crate) grant: Grant<'a>,
}

/// A private algorithm word and its module's repository-relative file.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Algorithm<'a> {
    pub(crate) module: &'a str,
    pub(crate) file: &'a str,
    /// Other private modules that this algorithm file may name.
    pub(crate) prerequisites: &'a [&'a str],
}

#[derive(Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_field_names,
    reason = "each slice names its table entries"
)]
pub(crate) struct Purposes<'a> {
    pub(crate) purposes: &'a [Purpose<'a>],
    pub(crate) algorithms: &'a [Algorithm<'a>],
    pub(crate) joint_tests: &'a [JointGrant<'a>],
}

impl Purposes<'_> {
    pub(crate) const NONE: Purposes<'static> = Purposes {
        purposes: &[],
        algorithms: &[],
        joint_tests: &[],
    };

    fn grants<'a>(&'a self, purpose: &'a Purpose<'_>) -> impl Iterator<Item = &'a Grant<'a>> {
        purpose.tests.iter().chain(
            self.joint_tests
                .iter()
                .filter(|joint| joint.members.contains(&purpose.module))
                .map(|joint| &joint.grant),
        )
    }
}

pub(super) const PURPOSES: Purposes<'static> = Purposes {
    purposes: &[
        Purpose {
            module: "ipc_schema_sha256",
            file: "crates/ironafs-crypto/src/ipc_schema_sha256.rs",
            algorithms: &["sha256"],
            storage: &[("Hasher", "state")],
            // TODO(#95): the generator's digest file under crates/xtask/src/.
            production: None,
            tests: &[],
        },
        Purpose {
            module: "opaque_reference_hmac",
            file: "crates/ironafs-crypto/src/opaque_reference_hmac.rs",
            algorithms: &["hmac256"],
            storage: &[("Key", "storage"), ("Computation", "core")],
            production: None,
            tests: &[],
        },
    ],
    algorithms: &[
        Algorithm {
            module: "sha256",
            file: "crates/ironafs-crypto/src/sha256.rs",
            prerequisites: &[],
        },
        Algorithm {
            module: "hmac256",
            file: "crates/ironafs-crypto/src/hmac256.rs",
            prerequisites: &["sha256"],
        },
    ],
    joint_tests: &[
        JointGrant {
            members: ["ipc_schema_sha256", "opaque_reference_hmac"],
            grant: Grant {
                manifest: "crates/ironafs-crypto/Cargo.toml",
                target: "it",
                kind: "test",
                root: "crates/ironafs-crypto/tests/it/main.rs",
            },
        },
        JointGrant {
            members: ["ipc_schema_sha256", "opaque_reference_hmac"],
            grant: Grant {
                manifest: "fuzz/Cargo.toml",
                target: "ironafs-crypto_sha256_split",
                kind: "bin",
                root: "fuzz/fuzz_targets/ironafs-crypto_sha256_split.rs",
            },
        },
    ],
};

fn table_names(source: &walk::Source, word: &str) -> bool {
    let tokens = &source.tokens;
    let Some(items) = guarded::items(tokens, 0..tokens.len()) else {
        return false;
    };
    let mut tables = items
        .iter()
        .filter(|item| item.kind == Kind::Const && item.name.as_deref() == Some("PURPOSES"));
    let Some((equals, semicolon)) = tables.next().and_then(|item| item.initializer) else {
        return false;
    };
    let Some(table) = tokens.get(equals + 1..semicolon) else {
        return false;
    };
    if tables.next().is_some() || table.iter().any(|token| punct(Some(token)) == Some('#')) {
        return false;
    }
    let spans: Vec<_> = table
        .iter()
        .filter_map(|token| {
            let TokenKind::Str(contents) = &token.kind else {
                return None;
            };
            let prefix = source
                .text
                .chars()
                .skip(token.start)
                .position(|ch| ch == '"')?;
            let start = token.start + prefix + 1;
            Some(start..start + contents.chars().count())
        })
        .collect();
    occurrences(&source.text, word).all(|offset| {
        let start = source
            .text
            .get(..offset)
            .map_or(0, |prefix| prefix.chars().count());
        spans
            .iter()
            .any(|span| span.contains(&start) && start + word.chars().count() <= span.end)
    })
}

fn stale_allowances<'a>(
    workspace: &Workspace,
    inventory: &walk::Inventory,
    purposes: &Purposes<'a>,
    production: bool,
) -> Vec<Finding> {
    let table = workspace.root.join(TABLE);
    let mut found = Vec::new();
    let mut purpose_files = BTreeSet::new();
    let mut production_files = BTreeSet::new();
    let mut grants = BTreeSet::new();
    let mut check_grant = |grant: &Grant<'a>, found: &mut Vec<Finding>| {
        if !grants.insert((grant.manifest, grant.target, grant.kind, grant.root)) {
            found.push(Finding::new(
                workspace,
                "Z2",
                &table,
                0,
                format!("shared target grant {}", grant.target),
            ));
        }
        if production
            && !inventory
                .targets
                .iter()
                .any(|target| grant.matches(workspace, target))
        {
            found.push(Finding::new(
                workspace,
                "Z1",
                &table,
                0,
                format!("target grant {} has no target", grant.target),
            ));
        }
    };
    for purpose in purposes.purposes {
        if !purpose_files.insert(purpose.file) {
            found.push(Finding::new(
                workspace,
                "Z2",
                &table,
                0,
                format!("shared purpose file {}", purpose.file),
            ));
        }
        if let Some(file) = purpose.production
            && !production_files.insert(file)
        {
            found.push(Finding::new(
                workspace,
                "Z2",
                &table,
                0,
                format!("shared production file {file}"),
            ));
        }
        for grant in purpose.tests {
            check_grant(grant, &mut found);
        }
        if production && let Some(file) = purpose.production {
            let file = workspace.root.join(file);
            if !inventory
                .targets
                .iter()
                .any(|target| owns_file(target, &file))
            {
                found.push(Finding::new(
                    workspace,
                    "Z1",
                    &file,
                    0,
                    "production grant has no package library file",
                ));
            }
        }
    }
    for joint in purposes.joint_tests {
        check_grant(&joint.grant, &mut found);
    }
    if production {
        let files = purposes
            .purposes
            .iter()
            .map(|purpose| purpose.file)
            .chain(purposes.algorithms.iter().map(|algorithm| algorithm.file));
        for file in files.map(|file| workspace.root.join(file)) {
            if !inventory.paths.contains(&file) && !inventory.sources.contains_key(&file) {
                found.push(Finding::new(
                    workspace,
                    "Z1",
                    &file,
                    0,
                    "table entry has no file",
                ));
            }
        }
    }
    check_relationships(workspace, purposes, &table, &mut found);
    found
}

fn check_relationships(
    workspace: &Workspace,
    purposes: &Purposes<'_>,
    table: &Path,
    found: &mut Vec<Finding>,
) {
    for joint in purposes.joint_tests {
        let [first, second] = joint.members;
        if first == second
            || joint.members.iter().any(|member| {
                purposes
                    .purposes
                    .iter()
                    .filter(|purpose| purpose.module == *member)
                    .count()
                    != 1
            })
        {
            found.push(Finding::new(
                workspace,
                "Z2",
                table,
                0,
                format!(
                    "invalid joint target grant {}: members must name two distinct purposes",
                    joint.grant.target
                ),
            ));
        }
    }
    for algorithm in purposes.algorithms {
        let mut seen = BTreeSet::new();
        for &name in algorithm.prerequisites {
            if name == algorithm.module
                || !seen.insert(name)
                || purposes
                    .algorithms
                    .iter()
                    .filter(|row| row.module == name)
                    .count()
                    != 1
            {
                found.push(Finding::new(
                    workspace,
                    "Z2",
                    table,
                    0,
                    format!(
                        "invalid prerequisite {name} for algorithm {}",
                        algorithm.module
                    ),
                ));
            }
        }
    }
}

fn owns_file(target: &walk::TargetWalk, path: &Path) -> bool {
    walk::has_kind(&target.kinds, "lib")
        && target.files.contains(path)
        && target
            .manifest
            .parent()
            .is_some_and(|dir| path.starts_with(dir))
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Finding {
    pub(crate) rule: &'static str,
    pub(crate) file: PathBuf,
    line: usize,
    detail: String,
}

impl Finding {
    fn new(
        workspace: &Workspace,
        rule: &'static str,
        file: &Path,
        line: usize,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            rule,
            file: workspace.shown(file),
            line,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.file.display())?;
        if self.line != 0 {
            write!(formatter, ":{}", self.line)?;
        }
        write!(
            formatter,
            ": {} ({}; ADR 0004, C5, point 1)",
            self.detail, self.rule
        )
    }
}

pub(super) fn check(workspace: &Workspace, purposes: &Purposes<'_>) -> Result<Vec<Finding>, Error> {
    check_table(workspace, purposes, purposes == &PURPOSES)
}

pub(super) fn check_table(
    workspace: &Workspace,
    purposes: &Purposes<'_>,
    production: bool,
) -> Result<Vec<Finding>, Error> {
    if purposes.purposes.is_empty()
        && purposes.algorithms.is_empty()
        && purposes.joint_tests.is_empty()
    {
        return Ok(Vec::new());
    }
    let (inventory, mut findings) = walk::inventory(workspace)?;
    for (path, source) in &inventory.sources {
        let mut words: Vec<_> = purposes
            .purposes
            .iter()
            .map(|purpose| purpose.module)
            .collect();
        if inventory
            .targets
            .iter()
            .any(|target| crypto_library(workspace, target) && target.files.contains(path))
        {
            words.extend(purposes.algorithms.iter().map(|algorithm| algorithm.module));
        }
        findings.extend(
            walk::doc_violations(source, &words)
                .into_iter()
                .map(|site| {
                    Finding::new(
                        workspace,
                        site.rule,
                        path,
                        site.line,
                        "documentation outside the approved boundary",
                    )
                }),
        );
    }
    naming(workspace, purposes, &inventory, &mut findings)?;
    guard_files(workspace, purposes, &inventory, &mut findings);
    findings.extend(stale_allowances(
        workspace, &inventory, purposes, production,
    ));
    let table = workspace.root.join(TABLE);
    if let Some(source) = inventory.sources.get(&table) {
        for purpose in purposes.purposes {
            if !table_names(source, purpose.module) {
                findings.push(Finding::new(
                    workspace,
                    "N4",
                    &table,
                    0,
                    format!("{} outside the table initializer strings", purpose.module),
                ));
            }
        }
    }
    Ok(findings)
}

fn guard_files(
    workspace: &Workspace,
    purposes: &Purposes<'_>,
    inventory: &walk::Inventory,
    findings: &mut Vec<Finding>,
) {
    let mut inspect = |file: &Path, scope: Option<guarded::Scope<'_>>| {
        if let Some(source) = inventory.sources.get(file) {
            findings.extend(guarded::violations(&source.tokens, scope).into_iter().map(
                |(line, rule)| {
                    Finding::new(
                        workspace,
                        rule,
                        file,
                        line,
                        "item outside the guarded-file boundary",
                    )
                },
            ));
        }
    };
    for purpose in purposes.purposes {
        inspect(
            &workspace.root.join(purpose.file),
            Some((purpose.algorithms, purpose.storage)),
        );
        if let Some(file) = purpose.production {
            inspect(&workspace.root.join(file), Some((&[purpose.module], &[])));
        }
    }
    for algorithm in purposes.algorithms {
        for file in descendants(inventory, &workspace.root.join(algorithm.file)) {
            inspect(&file, None);
        }
    }
}

fn crypto_library(workspace: &Workspace, target: &walk::TargetWalk) -> bool {
    target.manifest == workspace.root.join("crates/ironafs-crypto/Cargo.toml")
        && walk::has_kind(&target.kinds, "lib")
}

impl Grant<'_> {
    fn matches(&self, workspace: &Workspace, target: &walk::TargetWalk) -> bool {
        target.manifest == workspace.root.join(self.manifest)
            && target.name == self.target
            && walk::has_kind(&target.kinds, self.kind)
            && target.root == workspace.root.join(self.root)
    }
}

pub(super) const TABLE: &str = "crates/xtask/src/deps/purpose.rs";

#[expect(
    clippy::too_many_lines,
    reason = "the scope checks share the library and target inventory"
)]
fn naming(
    workspace: &Workspace,
    purposes: &Purposes<'_>,
    inventory: &walk::Inventory,
    findings: &mut Vec<Finding>,
) -> Result<(), Error> {
    let crypto = inventory
        .targets
        .iter()
        .find(|target| crypto_library(workspace, target));
    for (path, source) in &inventory.sources {
        let granted = purposes.purposes.iter().any(|purpose| {
            inventory.targets.iter().any(|target| {
                target.files.contains(path)
                    && purposes
                        .grants(purpose)
                        .any(|grant| grant.matches(workspace, target))
            })
        });
        let library_file = crypto.is_some_and(|target| target.files.contains(path));
        findings.extend(
            forwarding(&source.tokens, library_file, granted)
                .into_iter()
                .map(|(line, rule)| {
                    Finding::new(
                        workspace,
                        rule,
                        path,
                        line,
                        "import outside the cryptography purpose boundary",
                    )
                }),
        );
    }
    for purpose in purposes.purposes {
        check_names(workspace, inventory, purposes, purpose, crypto, findings)?;
        let file = workspace.root.join(purpose.file);
        protected(
            workspace,
            inventory,
            crypto,
            &file,
            purpose.module,
            findings,
        );
        if let Some(production) = purpose.production {
            let file = workspace.root.join(production);
            let mut targets = inventory
                .targets
                .iter()
                .filter(|target| target.files.contains(&file));
            let first = targets.next();
            if first.is_none_or(|target| {
                !owns_file(target, &file)
                    || target.edges.iter().filter(|edge| edge.to == file).count() != 1
            }) || targets.next().is_some()
            {
                findings.push(Finding::new(
                    workspace,
                    "N3",
                    &file,
                    0,
                    "production file lacks its single library edge",
                ));
            }
        }
        if let Some(library) = crypto {
            library_word(
                workspace,
                inventory,
                library,
                purpose.module,
                true,
                &BTreeSet::new(),
                findings,
            );
        }
    }
    for algorithm in purposes.algorithms {
        let file = workspace.root.join(algorithm.file);
        protected(
            workspace,
            inventory,
            crypto,
            &file,
            algorithm.module,
            findings,
        );
        let children = descendants(inventory, &file);
        for child in children.iter().filter(|path| **path != file) {
            let foreign_target = inventory
                .targets
                .iter()
                .any(|target| target.files.contains(child) && !crypto_library(workspace, target));
            let foreign_edge = inventory
                .targets
                .iter()
                .flat_map(|target| &target.edges)
                .any(|edge| &edge.to == child && !children.contains(&edge.from));
            if foreign_target || foreign_edge {
                findings.push(Finding::new(
                    workspace,
                    "N5",
                    child,
                    0,
                    "algorithm descendant has an outside edge",
                ));
            }
        }
        if let Some(library) = crypto {
            let mut allowed = children;
            allowed.extend(
                purposes
                    .purposes
                    .iter()
                    .filter(|purpose| purpose.algorithms.contains(&algorithm.module))
                    .map(|purpose| workspace.root.join(purpose.file)),
            );
            allowed.extend(
                purposes
                    .algorithms
                    .iter()
                    .filter(|user| user.prerequisites.contains(&algorithm.module))
                    .map(|user| workspace.root.join(user.file)),
            );
            library_word(
                workspace,
                inventory,
                library,
                algorithm.module,
                false,
                &allowed,
                findings,
            );
        }
    }
    Ok(())
}

fn allowed_word(
    workspace: &Workspace,
    inventory: &walk::Inventory,
    purposes: &Purposes<'_>,
    purpose: &Purpose<'_>,
    crypto: Option<&walk::TargetWalk>,
    path: &Path,
) -> Option<&'static str> {
    if (path == workspace.root.join(TABLE) && inventory.sources.contains_key(path))
        || purpose
            .production
            .is_some_and(|file| path == workspace.root.join(file))
        || crypto.is_some_and(|target| path == target.root)
    {
        return None;
    }
    let mut allowed = false;
    let mut denied = false;
    for target in inventory
        .targets
        .iter()
        .filter(|target| target.files.contains(path))
    {
        if purposes
            .grants(purpose)
            .any(|grant| grant.matches(workspace, target))
        {
            allowed = true;
        } else {
            denied = true;
        }
    }
    match (allowed, denied) {
        (true, false) => None,
        (true, true) => Some("N2"),
        _ => Some("N1"),
    }
}

fn occurrences<'a>(source: &'a str, word: &'a str) -> impl Iterator<Item = usize> + 'a {
    source.match_indices(word).filter_map(move |(at, _)| {
        let before = source.get(..at)?.chars().next_back();
        let after = source.get(at + word.len()..)?.chars().next();
        (!before.is_some_and(identifier_like) && !after.is_some_and(identifier_like)).then_some(at)
    })
}

fn source_mentions(source: &[u8], word: &str) -> bool {
    if let Ok(text) = std::str::from_utf8(source) {
        return occurrences(text, word).next().is_some();
    }
    let word = word.as_bytes();
    let ident_byte = |byte: &u8| byte.is_ascii_alphanumeric() || *byte == b'_';
    !word.is_empty()
        && source.windows(word.len()).enumerate().any(|(at, slice)| {
            slice == word
                && !at
                    .checked_sub(1)
                    .and_then(|before| source.get(before))
                    .is_some_and(ident_byte)
                && !source.get(at + word.len()).is_some_and(ident_byte)
        })
}

fn check_names(
    workspace: &Workspace,
    inventory: &walk::Inventory,
    purposes: &Purposes<'_>,
    purpose: &Purpose<'_>,
    crypto: Option<&walk::TargetWalk>,
    findings: &mut Vec<Finding>,
) -> Result<(), Error> {
    let paths: BTreeSet<_> = inventory
        .paths
        .iter()
        .chain(inventory.sources.keys())
        .collect();
    for path in paths {
        if let Some(rule) = allowed_word(workspace, inventory, purposes, purpose, crypto, path) {
            let bytes = fs::read(path).map_err(Error::path_io("read purpose name scope", path))?;
            if source_mentions(&bytes, purpose.module) {
                findings.push(Finding::new(
                    workspace,
                    rule,
                    path,
                    0,
                    format!("names {} outside its grant", purpose.module),
                ));
            }
        }
    }
    for edge in inventory.targets.iter().flat_map(|target| &target.data) {
        if allowed_word(workspace, inventory, purposes, purpose, crypto, &edge.from).is_some() {
            let bytes =
                fs::read(&edge.to).map_err(Error::path_io("read purpose data", &edge.to))?;
            if source_mentions(&bytes, purpose.module) {
                findings.push(Finding::new(
                    workspace,
                    "E5",
                    &edge.from,
                    edge.line,
                    "data holds a purpose word outside its grant",
                ));
            }
        }
    }
    Ok(())
}

fn protected(
    workspace: &Workspace,
    inventory: &walk::Inventory,
    crypto: Option<&walk::TargetWalk>,
    path: &Path,
    module: &str,
    findings: &mut Vec<Finding>,
) {
    if !inventory.paths.contains(path) && !inventory.sources.contains_key(path) {
        return;
    }
    let mut targets = inventory
        .targets
        .iter()
        .filter(|target| target.files.contains(path));
    let valid = targets.next().is_some_and(|target| {
        crypto.is_some_and(|library| std::ptr::eq(library, target)) && {
            let mut incoming = target.edges.iter().filter(|edge| edge.to == path);
            incoming.next().is_some_and(|edge| {
                edge.from == target.root
                    && inventory.sources.get(&edge.from).is_some_and(|source| {
                        let at = source
                            .tokens
                            .partition_point(|token| token.start < edge.offset);
                        ident(source.tokens.get(at + 1)) == Some(module)
                    })
            }) && incoming.next().is_none()
        }
    }) && targets.next().is_none();
    if !valid {
        findings.push(Finding::new(
            workspace,
            "N5",
            path,
            0,
            "protected file lacks its single cryptography library edge",
        ));
    }
}

fn descendants(inventory: &walk::Inventory, path: &Path) -> BTreeSet<PathBuf> {
    let mut seen = BTreeSet::new();
    let mut pending = vec![path.to_owned()];
    while let Some(path) = pending.pop() {
        if seen.insert(path.clone()) {
            pending.extend(
                inventory
                    .targets
                    .iter()
                    .flat_map(|target| &target.edges)
                    .filter(|edge| edge.from == path)
                    .map(|edge| edge.to.clone()),
            );
        }
    }
    seen
}

fn library_word(
    workspace: &Workspace,
    inventory: &walk::Inventory,
    library: &walk::TargetWalk,
    word: &str,
    public: bool,
    allowed: &BTreeSet<PathBuf>,
    findings: &mut Vec<Finding>,
) {
    let rule = if public { "K1" } else { "K2" };
    if library.root != workspace.root.join("crates/ironafs-crypto/src/lib.rs") {
        findings.push(Finding::new(
            workspace,
            rule,
            &library.root,
            0,
            "cryptography library has a different root file",
        ));
    }
    for file in &library.files {
        let Some(source) = inventory.sources.get(file) else {
            continue;
        };
        let mut mentions = occurrences(&source.text, word);
        if file == &library.root {
            let items = grammar::items(&source.tokens, 0, source.tokens.len());
            let visibility = if public { Vis::Pub } else { Vis::Private };
            if mentions.next().is_none()
                || mentions.next().is_some()
                || !items.items.iter().any(|item| {
                    item.kind == Kind::Mod
                        && item.vis == visibility
                        && item.attrs.is_empty()
                        && item.name.as_deref() == Some(word)
                })
            {
                findings.push(Finding::new(
                    workspace,
                    rule,
                    file,
                    0,
                    format!("expected one unadorned declaration of {word}"),
                ));
            }
        } else if !allowed.contains(file) && mentions.next().is_some() {
            findings.push(Finding::new(
                workspace,
                rule,
                file,
                0,
                format!("mentions {word} outside its library declaration"),
            ));
        }
    }
}
