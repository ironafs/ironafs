// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compare a stopped image export with the reviewed native comparison records.

mod apt_input;

use super::*;
use crate::cell::measurement::first_push::{
    Refusal,
    inputs::base::{self, Entry as Expected, Tool},
};

const APT_MAIN: &str = "etc/apt/apt.conf";
const APT_PARTS: &str = "etc/apt/apt.conf.d";
const UPDATES: &str = "var/lib/dpkg/updates";
const TRIGGERS: &str = "var/lib/dpkg/triggers";
const PRELOAD: &str = "etc/ld.so.preload";
pub(in crate::cell::measurement) const METHODS: &str = "usr/lib/apt/methods";
pub(in crate::cell::measurement) const REVIEWED_PATH: &str =
    "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";

type Checked<T> = Result<T, Refusal>;

pub(in crate::cell::measurement) struct Fresh<'a> {
    expected: &'a base::Base,
    archive: Inventory,
}

impl Fresh<'_> {
    pub(in crate::cell::measurement) fn tool(&self, role: &str) -> Checked<&Tool> {
        self.expected
            .tools
            .get(role)
            .ok_or(Refusal::Reject("base tool role"))
    }

    pub(in crate::cell::measurement) fn https(&self, methods: &str) -> Checked<()> {
        self.selection("apt-https", &format!("{methods}/https"))
    }

    pub(in crate::cell::measurement) fn take_status(&mut self) -> Checked<Vec<u8>> {
        self.archive
            .entries
            .remove(STATUS)
            .map(|entry| entry.bytes)
            .ok_or(Refusal::Reject("base status"))
    }

    fn selection(&self, role: &str, path: &str) -> Checked<()> {
        if self.resolve(path, &mut 0)?.as_deref() != Some(self.tool(role)?.path.as_str()) {
            return Err(Refusal::Reject("base command selection"));
        }
        Ok(())
    }

    fn search(&self, role: &str) -> Checked<()> {
        let mut first = None;
        for component in REVIEWED_PATH.split(':') {
            let dir = component.trim_start_matches('/');
            let candidate = self.resolve(&format!("{dir}/{role}"), &mut 0)?;
            if first.is_none() {
                first = candidate;
            }
        }
        if first.as_deref() != Some(self.tool(role)?.path.as_str()) {
            return Err(Refusal::Reject("base command selection"));
        }
        Ok(())
    }

    // Resolve one component at a time. A link's target must exist in its
    // own right before looking up any suffix of the original path.
    fn resolve(&self, path: &str, links: &mut u8) -> Checked<Option<String>> {
        let refused = Refusal::Reject("base lookup resolution");
        let mut parent = String::new();
        let mut parts = path.split('/').peekable();
        while let Some(part) = parts.next() {
            match part {
                "" => return Err(refused),
                "." => continue,
                ".." => {
                    if parent.is_empty() {
                        return Err(refused);
                    }
                    parent.truncate(parent.rfind('/').unwrap_or(0));
                    continue;
                }
                _ => (),
            }
            let name = if parent.is_empty() {
                part.to_owned()
            } else {
                format!("{parent}/{part}")
            };
            let have_suffix = parts.peek().is_some();
            match self.archive.entries.get(&name) {
                Some(entry) if entry.kind == b'5' => parent = name,
                Some(entry) if entry.kind == b'0' && !have_suffix => return Ok(Some(name)),
                Some(entry) if entry.kind == b'2' => {
                    let target = entry
                        .link
                        .as_deref()
                        .ok_or(Refusal::Reject("base lookup link"))?;
                    if target.starts_with('/') {
                        return Err(Refusal::Reject("base lookup absolute target"));
                    }
                    if *links == 16 {
                        return Err(Refusal::Reject("base lookup link limit"));
                    }
                    *links += 1;
                    let target = if parent.is_empty() {
                        target.to_owned()
                    } else {
                        format!("{parent}/{target}")
                    };
                    let resolved = self
                        .resolve(&target, links)?
                        .ok_or(Refusal::Reject("base lookup target"))?;
                    if !have_suffix {
                        return Ok(Some(resolved));
                    }
                    if self
                        .archive
                        .entries
                        .get(&resolved)
                        .is_none_or(|entry| entry.kind != b'5')
                    {
                        return Err(refused);
                    }
                    parent = resolved;
                }
                None if self.expected.lookups.get(&name) == Some(&Expected::Absent) => {
                    return Ok(None);
                }
                _ => return Err(refused),
            }
        }
        Ok(Some(parent))
    }

    fn commands(&self) -> Checked<()> {
        for role in self
            .expected
            .tools
            .keys()
            .filter(|&&role| !matches!(role, "apt-https" | "apt-helper"))
        {
            self.search(role)?;
        }
        self.selection("sh", "usr/bin/dash")?;
        self.selection("apt-helper", "usr/lib/apt/apt-helper")?;
        self.https(METHODS)
    }
}

fn apt_scope(expected: &base::Base, name: &str) -> bool {
    [APT_MAIN, APT_PARTS]
        .into_iter()
        .any(|root| within(name, root))
        || expected.apt.keys().any(|root| {
            name == root || (!matches!(root.as_str(), "etc" | "etc/apt") && within(name, root))
        })
}

fn keyring_scope(name: &str) -> bool {
    base::KEYRINGS
        .into_iter()
        .any(|(root, _)| within(name, root))
}

fn selected(expected: &base::Base, name: &str) -> bool {
    matches!(name, STATUS | "tmp")
        || within(name, PRELOAD)
        || within(name, UPDATES)
        || within(name, TRIGGERS)
        || expected.tools.values().any(|tool| name == tool.path)
        || expected
            .lookups
            .iter()
            .any(|(path, entry)| name == path || (*entry == Expected::Absent && within(name, path)))
        || keyring_scope(name)
        || apt_scope(expected, name)
}

pub(in crate::cell::measurement) fn check_apt_roots(expected: &base::Base) -> Checked<()> {
    if expected.incomplete {
        return Err(Refusal::Missing("approved fresh-base inputs"));
    }
    let expected = &expected.apt;
    if !matches!(
        expected.get(APT_MAIN),
        Some(Expected::Absent | Expected::File(_))
    ) || !matches!(
        expected.get(APT_PARTS),
        Some(Expected::Absent | Expected::Directory)
    ) {
        return Err(Refusal::Reject("base APT roots"));
    }
    Ok(())
}

pub(in crate::cell::measurement) fn export<'a>(
    run: &mut Trace<impl Run>,
    id: &str,
    expected: &'a base::Base,
    hash: &impl Fn(&[u8]) -> identity::Field<Digest>,
) -> Checked<Fresh<'a>> {
    check_apt_roots(expected)?;
    // Exact descendants are selected for the protected trees. Other paths
    // enter the capture only as explicit names or structural ancestors.
    let protected = expected
        .tools
        .values()
        .map(|tool| tool.path.as_str())
        .chain(expected.lookups.keys().map(String::as_str))
        .chain(expected.apt.keys().map(String::as_str))
        .chain(base::KEYRINGS.into_iter().map(|(root, _)| root))
        .chain([STATUS, PRELOAD, UPDATES, TRIGGERS, APT_MAIN, APT_PARTS]);
    let mut ancestors = std::collections::BTreeSet::new();
    for name in protected {
        let mut path = name;
        while let Some((parent, _)) = path.rsplit_once('/') {
            ancestors.insert(parent);
            path = parent;
        }
    }
    let mut invalid = false;
    let step = Step::new("export checked stopped base", ["export", id]);
    let archive = archive_stream(
        run,
        &step,
        |input| {
            read_inventory(
                input,
                |name, _| selected(expected, name),
                |name| ancestors.contains(name),
                |_| false,
                false,
                |name| {
                    !apt_scope(expected, name)
                        && matches!(expected.lookups.get(name), Some(Expected::Symlink(_)))
                },
            )
            .inspect_err(|err| invalid = err.kind() == io::ErrorKind::InvalidData)
        },
        true,
    )
    .map_err(|_| {
        if invalid {
            Refusal::Reject("base export")
        } else {
            Refusal::Missing("base export")
        }
    })?;
    let fresh = Fresh { expected, archive };
    fresh.compare(hash)?;
    fresh.commands()?;
    Ok(fresh)
}

impl Fresh<'_> {
    fn compare(&self, hash: &impl Fn(&[u8]) -> identity::Field<Digest>) -> Checked<()> {
        let entries = &self.archive.entries;
        if entries.keys().any(|name| within(name, PRELOAD))
            || entries.get("tmp").is_none_or(|entry| entry.kind != b'5')
        {
            return Err(Refusal::Reject("base verifier filesystem"));
        }
        for tool in self.expected.tools.values() {
            let entry = entries
                .get(&tool.path)
                .ok_or(Refusal::Reject("base tool"))?;
            if entry.kind != b'0'
                || entry.bytes.is_empty()
                || entry.mode & 0o100 == 0
                || entry.mode & 0o6022 != 0
            {
                return Err(Refusal::Reject("base tool executable"));
            }
            check_hash(&entry.bytes, tool.digest, "base tool digest", hash)?;
        }
        compare_inventory(entries, &self.expected.lookups, "base lookup", hash)?;
        compare_inventory(entries, &self.expected.keyrings, "base keyrings", hash)?;
        if entries
            .keys()
            .any(|name| keyring_scope(name) && !self.expected.keyrings.contains_key(name))
        {
            return Err(Refusal::Reject("base keyring inventory"));
        }
        self.compare_apt(hash)?;
        compare_file(
            entries.get(STATUS),
            self.expected.status,
            "base status",
            hash,
        )?;
        self.compare_pending(hash)
    }

    fn compare_apt(&self, hash: &impl Fn(&[u8]) -> identity::Field<Digest>) -> Checked<()> {
        let expected = &self.expected.apt;
        let entries = &self.archive.entries;
        for name in expected.keys() {
            let mut path = name.as_str();
            while let Some((parent, _)) = path.rsplit_once('/') {
                if entries.get(parent).is_none_or(|entry| entry.kind != b'5') {
                    return Err(Refusal::Reject("base APT ancestor"));
                }
                path = parent;
            }
        }
        compare_inventory(entries, expected, "base APT input", hash)?;
        if entries.iter().any(|(name, entry)| {
            apt_scope(self.expected, name)
                && (!expected.contains_key(name) || !matches!(entry.kind, b'0' | b'5'))
        }) {
            return Err(Refusal::Reject("base APT inventory"));
        }
        apt_input::check(expected, entries)
    }

    fn compare_pending(&self, hash: &impl Fn(&[u8]) -> identity::Field<Digest>) -> Checked<()> {
        let expected = &self.expected.pending;
        let entries = &self.archive.entries;
        let reason = "base pending inventory";
        for (path, file) in expected {
            if let Some(file) = file {
                compare_file(entries.get(path), *file, reason, hash)?;
            } else if entries.get(path).is_none_or(|entry| entry.kind != b'5') {
                return Err(Refusal::Reject(reason));
            }
        }
        if entries.keys().any(|name| {
            (within(name, UPDATES) || within(name, TRIGGERS)) && !expected.contains_key(name)
        }) {
            return Err(Refusal::Reject(reason));
        }
        Ok(())
    }
}

fn compare_inventory(
    entries: &BTreeMap<String, Entry>,
    expected: &base::Inventory,
    reason: &'static str,
    hash: &impl Fn(&[u8]) -> identity::Field<Digest>,
) -> Checked<()> {
    for (path, want) in expected {
        match (want, entries.get(path)) {
            (Expected::Absent, None) => (),
            (Expected::Directory, Some(entry)) if entry.kind == b'5' => (),
            (Expected::Symlink(target), Some(entry))
                if entry.kind == b'2' && entry.link.as_ref() == Some(target) => {}
            (Expected::File(digest), Some(entry)) if entry.kind == b'0' => {
                check_hash(&entry.bytes, *digest, reason, hash)?;
            }
            _ => return Err(Refusal::Reject(reason)),
        }
    }
    Ok(())
}

fn compare_file(
    actual: Option<&Entry>,
    expected: base::File,
    reason: &'static str,
    hash: &impl Fn(&[u8]) -> identity::Field<Digest>,
) -> Checked<()> {
    let entry = actual
        .filter(|entry| entry.kind == b'0' && entry.bytes.len() as u64 == expected.bytes)
        .ok_or(Refusal::Reject(reason))?;
    if let Some(digest) = expected.digest {
        check_hash(&entry.bytes, digest, reason, hash)?;
    }
    Ok(())
}

fn check_hash(
    bytes: &[u8],
    expected: Digest,
    reason: &'static str,
    hash: &impl Fn(&[u8]) -> identity::Field<Digest>,
) -> Checked<()> {
    let actual = hash(bytes).map_err(|err| {
        if err == "malformed" {
            Refusal::Reject("base host hash")
        } else {
            Refusal::Missing("base host hash")
        }
    })?;
    if actual != expected {
        return Err(Refusal::Reject(reason));
    }
    Ok(())
}
