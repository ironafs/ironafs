// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Repository paths and byte-exact Rust sources for the two inputs.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::Error;
use crate::fixture::{self, write_file};
use crate::fuzz::{git_in, git_ls_files, is_git_id};
use crate::metadata;
use crate::repository::{self, Sources, git_text, records};

use super::{CHECK, Inventory, diff, refusal};

pub(super) fn checked(path: &str) -> Result<&str, Error> {
    repository::checked(CHECK, path)
}

pub(crate) fn resolve(root: &Path, revision: &str) -> Result<String, Error> {
    let output = git_text(
        root,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{revision}^{{commit}}"),
        ],
    )?;
    let id = output.trim_end();
    if !is_git_id(id) {
        return Err(Error::UnexpectedOutput("git rev-parse"));
    }
    Ok(id.to_owned())
}

pub(super) fn scoped(path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path);
    !matches!(
        file,
        "LICENSE" | "package-lock.json" | "npm-shrinkwrap.json" | "pnpm-lock.yaml"
    ) && !["LICENSES/", "fuzz/seeds/", "fuzz/corpus/"]
        .iter()
        .any(|prefix| path.starts_with(prefix))
        && ![".lock", ".md", ".mdx", ".rst", ".adoc"]
            .iter()
            .any(|suffix| path.ends_with(suffix))
}

pub(super) fn rust(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|ext| ext == "rs")
}

fn source_or_manifest(path: &str) -> bool {
    rust(path) || path == "Cargo.toml" || path.ends_with("/Cargo.toml")
}

fn paths(text: &str) -> Result<BTreeSet<String>, Error> {
    records(text)?
        .filter(|path| scoped(path))
        .map(|path| checked(path).map(str::to_owned))
        .collect()
}

/// A complete path inventory and the subset needed by the two readers.
pub(crate) struct Snapshot {
    paths: BTreeSet<String>,
    pub(crate) files: Sources,
}

fn committed(root: &Path, dir: &Path, commit: &str) -> Result<Snapshot, Error> {
    snapshot(root, dir, commit, scoped, source_or_manifest)
}

/// Read just the requested review files. A missing path or a symlink
/// cannot stand in for a record at the named commit.
pub(super) fn reviews(
    root: &Path,
    dir: &Path,
    head: &str,
    paths: &BTreeSet<String>,
) -> Result<Sources, Error> {
    let found = snapshot(root, dir, head, |path| paths.contains(path), |_| true)?;
    if let Some(path) = paths.difference(&found.paths).next() {
        return Err(refusal(format!("missing review record {path}")));
    }
    Ok(found.files)
}

/// The paths of `commit` that `keep` names, and the text of those that
/// `read` names too. `dir` is scratch space.
pub(crate) fn snapshot(
    root: &Path,
    dir: &Path,
    commit: &str,
    keep: impl Fn(&str) -> bool,
    read: impl Fn(&str) -> bool,
) -> Result<Snapshot, Error> {
    let listing = git_text(root, &["ls-tree", "--full-tree", "-rz", commit])?;
    let mut paths = BTreeSet::new();
    let mut blobs = BTreeMap::new();
    for row in records(&listing)? {
        let (info, path) = row
            .split_once('\t')
            .ok_or(Error::UnexpectedOutput("git ls-tree"))?;
        if !keep(path) {
            continue;
        }
        let path = checked(path)?;
        if !paths.insert(path.to_owned()) {
            return Err(Error::UnexpectedOutput("git ls-tree"));
        }
        if read(path) {
            let fields: Vec<_> = info.split(' ').collect();
            let ["100644" | "100755", "blob", id] = fields.as_slice() else {
                return Err(refusal(format!("{path}: expected a regular blob")));
            };
            if !is_git_id(id) {
                return Err(Error::UnexpectedOutput("git ls-tree"));
            }
            blobs.insert(path, *id);
        }
    }
    let files = repository::read_blobs(root, dir, &blobs, |path| {
        refusal(format!("{path}: cannot read committed blob"))
    })?;
    Ok(Snapshot { paths, files })
}

fn worktree(root: &Path, changed: &mut BTreeSet<String>) -> Result<Snapshot, Error> {
    let list = |options: &[&str]| {
        let bytes = git_ls_files(root, options, Path::new("."))?;
        paths(std::str::from_utf8(&bytes).map_err(|_| Error::UnexpectedOutput("git ls-files"))?)
    };
    let mut paths = list(&["--cached"])?;
    for deleted in list(&["--deleted"])? {
        paths.remove(&deleted);
    }
    let new = list(&["--others", "--exclude-standard"])?;
    changed.extend(new.iter().cloned());
    paths.extend(new);
    let mut files = Sources::new();
    for path in paths.iter().filter(|path| source_or_manifest(path)) {
        let file = repository::working_file(CHECK, root, path)?;
        files.insert(
            path.clone(),
            fs::read_to_string(&file).map_err(Error::path_io("read source", &file))?,
        );
    }
    Ok(Snapshot { paths, files })
}

impl Snapshot {
    /// Ask Cargo about the pinned manifests, including every separate crate,
    /// and prove that its members and target roots were actually read. The
    /// inventory includes all .rs files, even unregistered test support.
    fn discover(mut self, dir: &Path) -> Result<Sources, Error> {
        let workspace = dir.join("workspace");
        for (path, text) in &self.files {
            write_file(&workspace.join(path), text)?;
        }
        let root = workspace.join("Cargo.toml");
        if !self.files.contains_key("Cargo.toml") {
            return Err(refusal("missing workspace manifest"));
        }
        let mut seen = BTreeSet::new();
        let manifests = self
            .files
            .keys()
            .filter(|p| p.ends_with("/Cargo.toml"))
            .map(|p| workspace.join(p));
        for manifest in std::iter::once(root).chain(manifests) {
            if seen.contains(&manifest) {
                continue;
            }
            let members = metadata::source_roots(&manifest)?;
            if members.is_empty() {
                return Err(refusal("empty workspace"));
            }
            for member in members {
                for path in std::iter::once(&member.manifest)
                    .chain(member.targets.iter().map(|target| &target.root))
                {
                    let relative = path
                        .strip_prefix(&workspace)
                        .ok()
                        .and_then(Path::to_str)
                        .ok_or_else(|| refusal("workspace path outside snapshot"))?
                        .replace('\\', "/");
                    if !self.files.contains_key(&relative) {
                        return Err(refusal(format!("missing workspace input {relative}")));
                    }
                }
                seen.insert(member.manifest);
            }
        }
        self.files.retain(|path, _| rust(path));
        if self.files.is_empty() {
            return Err(refusal("empty workspace source inventory"));
        }
        Ok(self.files)
    }
}

/// Resolve names once. Neither revision lookup nor the comparison reads
/// working files in range mode.
pub(super) fn report(
    root: &Path,
    scratch: &Path,
    base: &str,
    head: Option<&str>,
) -> Result<String, Error> {
    let base = resolve(root, base)?;
    let head = head.map(|name| resolve(root, name)).transpose()?;
    let inputs = load(root, scratch, &base, head.as_deref())?;
    Ok(inputs
        .render(&base, head.as_deref().unwrap_or("WORKTREE"))?
        .text)
}

/// The exit status for a non-ancestor is distinct from a failed lookup.
pub(super) fn ancestor(root: &Path, base: &str, head: &str) -> Result<(), Error> {
    let status = git_in(root)
        .args(["merge-base", "--is-ancestor", base, head])
        .status()
        .map_err(Error::io("git merge-base"))?;
    if status.code() == Some(1) {
        return Err(refusal(format!("{base} is not an ancestor of head {head}")));
    }
    Error::check_status("git merge-base", status)
}

/// Read both trees at the resolved pins before classifying any changes.
pub(super) fn load(
    root: &Path,
    scratch: &Path,
    base: &str,
    head: Option<&str>,
) -> Result<Inventory, Error> {
    if let Some(end) = head {
        ancestor(root, base, end)?;
    }
    fixture::remove_dir(scratch)?;
    let mut args = vec![
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--name-only",
        "--no-renames",
        "-z",
        base,
    ];
    args.extend(head);
    args.push("--");
    let mut changed = paths(&git_text(root, &args)?)?;
    let old = scratch.join("base");
    let new = scratch.join("head");
    let after = match head {
        Some(id) => committed(root, &new, id)?,
        None => worktree(root, &mut changed)?,
    };
    let before = committed(root, &old, base)?;
    for path in before.paths.symmetric_difference(&after.paths) {
        if !changed.contains(path) {
            return Err(refusal(format!("missing changed path {path}")));
        }
    }
    for path in &changed {
        if !before.paths.contains(path) && !after.paths.contains(path) {
            return Err(refusal(format!("missing input {path}")));
        }
    }
    for (path, source) in &before.files {
        if after.files.get(path) != Some(source) {
            changed.insert(path.clone());
        }
    }
    let before = before.discover(&old)?;
    let after = after.discover(&new)?;
    let mut inputs = Inventory::read(&before, &after, &changed, head.is_none())?;
    if let Some(head) = head {
        for path in changed.iter().filter(|path| rust(path)) {
            let hunks = diff::hunks(root, base, head, path, before.get(path), after.get(path))?;
            inputs.hunks.insert(path.clone(), hunks);
        }
    }
    Ok(inputs)
}
