// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixed plumbing for a controller-owned bare Git object store and scratch index.
//!
//! The typed operations supply no worktree, commit, ref update, or arbitrary
//! command. The controller provisions the reviewed executable, serializes
//! access to the store and index, and keeps their files and ancestors outside
//! candidate write access. Candidate bytes enter the store only as Git objects.
//! The controller pins the real Git binary by digest at deployment and owns
//! its ancestors across the path check and spawn. The macOS /usr/bin/git
//! launcher is suitable for fixtures only.
//!
//! The per-child deadline kills the direct Git process. Fixed plumbing has
//! transports disabled, empty hooks and no pager or editor, so it should spawn
//! no helpers. A descendant holding a pipe open could retain a pipe worker.
//! Process-group or job-object termination needs OS facilities outside safe
//! std and a separate ADR.
//!
//! On refusal the controller can discard the scratch index and unreferenced
//! objects. The accepted tree is an immutable object.

mod process;
mod store;

#[cfg(test)]
pub(super) mod tests;

use std::{collections::BTreeSet, fmt::Write, path::Path};

use crate::Error;
use store::Store;

const MAX_BYTES: usize = 16 * 1024 * 1024;
const HEADER: usize = 96;
const MAX_TREE_DEPTH: usize = 64;
const INDEX_IDENTITY: &str = "scratch index does not reproduce the tree";

/// A full nonzero lowercase SHA-1 object ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Oid(String);

impl Oid {
    /// Accepts a full object ID.
    ///
    /// # Errors
    ///
    /// Refuses revision expressions, abbreviated and invalid IDs.
    pub(super) fn parse(text: &str) -> Result<Self, Error> {
        if !super::workflows::is_oid(text) || text.bytes().all(|byte| byte == b'0') {
            return Err(refusal("invalid object id"));
        }
        Ok(Self(text.to_owned()))
    }

    /// Returns the full ID as hexadecimal text.
    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

/// The Git object type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Blob,
    Tree,
    Commit,
    Tag,
}

impl Kind {
    fn parse(bytes: &[u8]) -> Option<Self> {
        match bytes {
            b"blob" => Some(Self::Blob),
            b"tree" => Some(Self::Tree),
            b"commit" => Some(Self::Commit),
            b"tag" => Some(Self::Tag),
            _ => None,
        }
    }
}

/// The canonical mode of a tree entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Regular,
    Executable,
    Directory,
    Symlink,
    Gitlink,
}

/// An immediate entry in a verified tree.
#[derive(Debug)]
pub(super) struct Entry {
    pub(super) id: Oid,
    pub(super) kind: Kind,
    pub(super) mode: Mode,
    /// A literal path component, with no Git quoting or Unicode conversion.
    pub(super) path: Vec<u8>,
}

/// The checked header and raw bytes of an object.
#[derive(Debug)]
pub(super) struct Object {
    pub(super) id: Oid,
    pub(super) kind: Kind,
    pub(super) size: usize,
    pub(super) bytes: Vec<u8>,
}

/// An admitted quarantine store.
#[derive(Debug)]
pub(super) struct Git(Store);

impl Git {
    /// Checks the controller's executable, repository, scratch index and
    /// empty global configuration and home.
    ///
    /// # Errors
    ///
    /// Refuses paths and store settings outside the quarantine contract.
    pub(super) fn open(
        executable: &Path,
        repo: &Path,
        index: &Path,
        global: &Path,
        home: &Path,
    ) -> Result<Self, Error> {
        Ok(Self(Store::open(executable, repo, index, global, home)?))
    }

    /// Keeps the same store and index, with all children sharing an attempt clock.
    pub(super) fn during(&self, clock: &crate::intake::Clock) -> Self {
        let mut store = self.0.clone();
        store.clock = Some(clock.clone());
        Self(store)
    }

    /// Applies reconstructed patch bytes to the controller-serialized scratch index.
    ///
    /// # Errors
    ///
    /// Refuses failed or timed-out plumbing. Discard the scratch index on refusal.
    pub(super) fn apply_patch(
        &self,
        patch: &crate::patch::Reconstructed<'_>,
    ) -> Result<Oid, Error> {
        self.0.with_index_lock(|| {
            self.0.run(
                "git apply",
                &["apply", "--cached", "--whitespace=nowarn", "-"],
                Some(patch.bytes().to_vec()),
                0,
            )?;
            self.write_index_tree(&["write-tree", "--ignore-cache-tree"])
        })
    }

    /// Discards the scratch index after a refused attempt without running Git.
    pub(super) fn discard_index(&self) -> Result<(), Error> {
        self.0.discard_index()
    }

    /// Writes bytes as a regular Git blob, with no path or conversion.
    ///
    /// # Errors
    ///
    /// Refuses oversized input, inadmissible store state or failed plumbing.
    pub(super) fn hash_blob(&self, bytes: &[u8]) -> Result<Oid, Error> {
        byte_limit(bytes.len())?;
        let output = self.0.run(
            "git hash-object",
            &["hash-object", "-w", "--no-filters", "--stdin"],
            Some(bytes.to_vec()),
            HEADER,
        )?;
        let id = oid_line(&output)?;
        self.verify(&id, Kind::Blob)?;
        Ok(id)
    }

    /// Reads the raw object's type, size and bytes by full ID.
    ///
    /// # Errors
    ///
    /// Refuses missing or inconsistent objects and reads over the byte limit.
    pub(super) fn read_object(&self, id: &Oid, cap: usize) -> Result<Object, Error> {
        let cap = byte_limit(cap)?;
        self.read_body(id, self.object_info(id)?, cap)
    }

    fn read_body(
        &self,
        id: &Oid,
        (kind, size): (Kind, usize),
        cap: usize,
    ) -> Result<Object, Error> {
        if size > cap {
            return Err(Error::QuarantineObjectLimit);
        }
        let limit = size
            .checked_add(HEADER)
            .ok_or(Error::QuarantineObjectLimit)?;
        let output = self.batch(id, "--batch", limit)?;
        let (header, bytes) =
            split_at_byte(&output, b'\n').ok_or(Error::UnexpectedOutput("git cat-file body"))?;
        let bytes = bytes
            .strip_suffix(b"\n")
            .filter(|bytes| bytes.len() == size)
            .ok_or(Error::UnexpectedOutput("git cat-file body"))?;
        if object_header(header, id)? != (kind, size) {
            return Err(Error::UnexpectedOutput("git cat-file body"));
        }
        Ok(Object {
            id: id.clone(),
            kind,
            size,
            bytes: bytes.to_vec(),
        })
    }

    /// Lists immediate entries of the verified tree, within a byte cap.
    ///
    /// # Errors
    ///
    /// Refuses a missing or wrong-role tree, malformed entries and excess
    /// output. Entry IDs identify the links in the tree object. Use
    /// [`Self::verify`] to require a linked object in this store.
    pub(super) fn tree_entries(&self, tree: &Oid, cap: usize) -> Result<Vec<Entry>, Error> {
        let info = self.object_info(tree)?;
        if info.0 != Kind::Tree {
            return Err(refusal("object has the wrong type"));
        }
        let object = self.read_body(tree, info, byte_limit(cap)?)?;
        tree_entries(&object.bytes)
    }

    /// Writes the scratch index as a tree and verifies its identity.
    ///
    /// # Errors
    ///
    /// Refuses failed plumbing or an invalid tree identity.
    pub(super) fn write_tree(&self) -> Result<Oid, Error> {
        self.0
            .with_index_lock(|| self.write_index_tree(&["write-tree"]))
    }

    fn write_index_tree(&self, args: &[&str]) -> Result<Oid, Error> {
        let output = self.0.run("git write-tree", args, None, HEADER)?;
        let tree = oid_line(&output)?;
        self.verify(&tree, Kind::Tree)?;
        Ok(tree)
    }

    /// Replaces the scratch index after bounding recursive entries and depth.
    ///
    /// # Errors
    ///
    /// Refuses a wrong-role or missing tree, budget exhaustion, failed plumbing,
    /// or an index that cannot reproduce the tree. Discard the index on refusal.
    pub(super) fn read_tree(&self, tree: &Oid, entry_cap: usize) -> Result<Oid, Error> {
        self.check_expansion(tree, entry_cap)?;
        self.0.with_index_lock(|| {
            self.0.run(
                "git read-tree",
                &["read-tree", "--no-sparse-checkout", tree.as_str()],
                None,
                0,
            )?;
            // read-tree can put the supplied tree ID in the cache even when
            // rebuilding from the actual index entries would change it.
            let actual = self.write_index_tree(&["write-tree", "--ignore-cache-tree"])?;
            if actual != *tree {
                return Err(refusal(INDEX_IDENTITY));
            }
            Ok(actual)
        })
    }

    fn check_expansion(&self, root: &Oid, mut remaining: usize) -> Result<(), Error> {
        let mut pending = vec![(root.clone(), 0)];
        while let Some((tree, depth)) = pending.pop() {
            if depth > MAX_TREE_DEPTH {
                return Err(refusal("recursive git tree exceeds the depth limit"));
            }
            let entries = self.tree_entries(&tree, MAX_BYTES)?;
            remaining = remaining
                .checked_sub(entries.len())
                .ok_or_else(|| refusal("recursive git tree exceeds the entry limit"))?;
            for entry in entries {
                if entry.mode == Mode::Directory {
                    pending.push((entry.id, depth + 1));
                }
            }
        }
        Ok(())
    }

    /// Verifies existence under the full ID and the expected object type.
    ///
    /// # Errors
    ///
    /// Refuses a missing, substituted or wrong-role object.
    pub(super) fn verify(&self, id: &Oid, expected: Kind) -> Result<(), Error> {
        if self.object_info(id)?.0 != expected {
            return Err(refusal("object has the wrong type"));
        }
        Ok(())
    }

    fn object_info(&self, id: &Oid) -> Result<(Kind, usize), Error> {
        let output = self.batch(id, "--batch-check", HEADER)?;
        let header = output
            .strip_suffix(b"\n")
            .ok_or(Error::UnexpectedOutput("git cat-file header"))?;
        object_header(header, id)
    }

    fn batch(&self, id: &Oid, flag: &'static str, cap: usize) -> Result<Vec<u8>, Error> {
        let mut input = id.as_str().as_bytes().to_vec();
        input.push(b'\n');
        self.0
            .run("git cat-file", &["cat-file", flag], Some(input), cap)
    }
}

fn byte_limit(cap: usize) -> Result<usize, Error> {
    if cap > MAX_BYTES {
        return Err(refusal(
            "requested byte limit exceeds the quarantine maximum",
        ));
    }
    Ok(cap)
}

fn split_at_byte(bytes: &[u8], separator: u8) -> Option<(&[u8], &[u8])> {
    let index = bytes.iter().position(|byte| *byte == separator)?;
    let (before, tail) = bytes.split_at_checked(index)?;
    let (_, after) = tail.split_first()?;
    Some((before, after))
}

fn oid_line(output: &[u8]) -> Result<Oid, Error> {
    oid_field(
        output
            .strip_suffix(b"\n")
            .ok_or(Error::UnexpectedOutput("git object id"))?,
    )
}

fn oid_field(field: &[u8]) -> Result<Oid, Error> {
    Oid::parse(std::str::from_utf8(field).map_err(|_| refusal("invalid object id"))?)
}

/// Parses Git's batch header, checking that resolution returned the requested
/// ID even if a ref whose name is a hex ID exists.
fn object_header(header: &[u8], requested: &Oid) -> Result<(Kind, usize), Error> {
    let mut fields = header.split(|byte| *byte == b' ');
    let id = fields.next();
    let kind = fields.next();
    let size = fields.next();
    if id != Some(requested.as_str().as_bytes()) {
        return Err(refusal("git resolved a different object id"));
    }
    if kind == Some(b"missing") && size.is_none() {
        return Err(refusal("object is missing"));
    }
    let size = size
        .filter(|size| size.iter().all(u8::is_ascii_digit))
        .and_then(|size| std::str::from_utf8(size).ok())
        .and_then(|size| size.parse().ok());
    match (kind.and_then(Kind::parse), size, fields.next()) {
        (Some(kind), Some(size), None) => Ok((kind, size)),
        _ => Err(Error::UnexpectedOutput("git cat-file header")),
    }
}

/// Reads the stored modes. Git's ls-tree can normalize a noncanonical mode
/// such as 100664 to 100644, hiding a change in the tree bytes.
fn tree_entries(mut bytes: &[u8]) -> Result<Vec<Entry>, Error> {
    let bad = || Error::UnexpectedOutput("git tree entry");
    let mut entries = Vec::new();
    while !bytes.is_empty() {
        let (mode, rest) = split_at_byte(bytes, b' ').ok_or_else(bad)?;
        let (path, rest) = split_at_byte(rest, 0).ok_or_else(bad)?;
        let (id, remaining) = rest.split_at_checked(20).ok_or_else(bad)?;
        entries.push(tree_entry(mode, path, id)?);
        bytes = remaining;
    }
    let mut names = BTreeSet::new();
    for entry in &entries {
        if !names.insert(entry.path.as_slice()) {
            return Err(refusal("duplicate git tree path component"));
        }
    }
    if !entries.is_sorted_by(|left, right| tree_sort_key(left).lt(tree_sort_key(right))) {
        return Err(refusal("git tree entries are out of order"));
    }
    Ok(entries)
}

fn tree_sort_key(entry: &Entry) -> impl Iterator<Item = u8> + '_ {
    entry
        .path
        .iter()
        .copied()
        .chain((entry.mode == Mode::Directory).then_some(b'/'))
}

fn tree_entry(mode: &[u8], path: &[u8], id: &[u8]) -> Result<Entry, Error> {
    let (mode, kind) = match mode {
        b"100644" => (Mode::Regular, Kind::Blob),
        b"100755" => (Mode::Executable, Kind::Blob),
        b"40000" => (Mode::Directory, Kind::Tree),
        b"120000" => (Mode::Symlink, Kind::Blob),
        b"160000" => (Mode::Gitlink, Kind::Commit),
        _ => return Err(refusal("noncanonical git tree mode")),
    };
    if matches!(path, b"" | b"." | b"..") || path.contains(&b'/') {
        return Err(refusal("invalid git tree path component"));
    }
    let mut hex = String::with_capacity(40);
    for byte in id {
        write!(hex, "{byte:02x}").map_err(|_| Error::UnexpectedOutput("git tree id"))?;
    }
    Ok(Entry {
        id: Oid::parse(&hex)?,
        kind,
        mode,
        path: path.to_vec(),
    })
}

fn refusal(reason: &'static str) -> Error {
    Error::Rules {
        check: "quarantine",
        violations: vec![reason.into()],
    }
}
