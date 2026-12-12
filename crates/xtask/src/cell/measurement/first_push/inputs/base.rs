// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shape checks for the comparison records consumed by stopped readback.

use std::collections::BTreeMap;

use crate::cell::measurement::readback::Rows;

use super::{
    Arch, Digest, Field, Value, array, definition, digest, fields, member, number, path, safe_text,
    string,
};

const TOOLS: [&str; 13] = [
    "sh",
    "sqv",
    "sha256sum",
    "prlimit",
    "apt-get",
    "apt-helper",
    "apt-config",
    "apt-https",
    "cp",
    "dpkg",
    "dpkg-deb",
    "dpkg-query",
    "tar",
];
const HELPERS: [&str; 4] = ["env", "mktemp", "cat", "rm"];
pub(in crate::cell::measurement) const KEYRINGS: [(&str, &str); 4] = [
    ("usr/share/keyrings", "directory"),
    ("etc/apt/keyrings", "directory"),
    ("etc/apt/trusted.gpg", "absent"),
    ("etc/apt/trusted.gpg.d", "directory"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::cell::measurement) struct Base {
    pub(in crate::cell::measurement) incomplete: bool,
    pub(in crate::cell::measurement) tools: BTreeMap<&'static str, Tool>,
    pub(in crate::cell::measurement) lookups: Inventory,
    pub(in crate::cell::measurement) apt: Inventory,
    pub(in crate::cell::measurement) keyrings: Inventory,
    pub(in crate::cell::measurement) status: File,
    pub(in crate::cell::measurement) pending: BTreeMap<String, Option<File>>,
    pub(in crate::cell::measurement) rows: Rows,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::cell::measurement) struct Tool {
    pub(in crate::cell::measurement) path: String,
    pub(in crate::cell::measurement) digest: Digest,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(in crate::cell::measurement) struct File {
    pub(in crate::cell::measurement) bytes: u64,
    pub(in crate::cell::measurement) digest: Option<Digest>,
}

pub(in crate::cell::measurement) type Inventory = BTreeMap<String, Entry>;

pub(super) fn parse(value: &Value, arch: Arch) -> Field<Base> {
    let mut endpoints = BTreeMap::new();
    let mut tools = BTreeMap::new();
    check_tools(member(value, "tools")?, &TOOLS, &mut endpoints, &mut tools)?;
    let helpers = member(value, "helpers")?;
    let missing_helpers = helpers.as_str() == Some("MISSING");
    if !missing_helpers {
        check_tools(helpers, &HELPERS, &mut endpoints, &mut tools)?;
    }
    let lookup_rows = array(member(value, "lookups")?, 1, 256, "inventory count")?;
    let (lookup_rows, missing_lookups) = match lookup_rows.split_last() {
        Some((marker, rows)) if marker.as_str() == Some("MISSING") && !rows.is_empty() => {
            (rows, true)
        }
        _ => (lookup_rows, false),
    };
    let lookups = inventory_rows(lookup_rows, Scope::Lookup)?;
    for (name, record) in &lookups {
        if endpoints
            .get(name.as_str())
            .is_some_and(|expected| *record != Entry::File(*expected))
        {
            return Err("tool endpoint identity");
        }
    }
    let apt = member(value, "apt_inputs")?;
    let missing_apt = apt.as_str() == Some("MISSING");
    let apt = if missing_apt {
        Inventory::new()
    } else {
        inventory(apt, 1, 256, Scope::Apt)?
    };
    directory_ancestors(&lookups, &lookups, "lookup ancestor")?;
    directory_ancestors(&apt, &apt, "APT input ancestor")?;
    directory_ancestors(&apt, &lookups, "APT input ancestor")?;
    directory_ancestors(&lookups, &apt, "APT input ancestor")?;
    for (name, entry) in &apt {
        if lookups.get(name).is_some_and(|lookup| lookup != entry) {
            return Err("APT input identity");
        }
    }
    let keyrings = check_keyrings(member(value, "keyrings")?)?;
    let status = member(value, "status")?;
    fields(status, &["bytes", "sha256"])?;
    let hash = digest(member(status, "sha256")?)?;
    let bytes = number(member(status, "bytes")?)?;
    if !(1..=16 << 20).contains(&bytes) {
        return Err("status length");
    }
    Ok(Base {
        incomplete: missing_helpers || missing_lookups || missing_apt,
        tools,
        lookups,
        apt,
        keyrings,
        status: File {
            bytes,
            digest: Some(hash),
        },
        pending: check_pending(member(value, "pending")?)?,
        rows: check_packages(member(value, "base_rows")?, arch)?,
    })
}

/// Published paths must survive single-line evidence escaping byte for byte.
fn published_path(value: &str) -> Field<&str> {
    if !value.is_ascii() {
        return Err("manifest path");
    }
    path(value)
}

fn check_tools<'a>(
    tools: &'a Value,
    roles: &[&'static str],
    endpoints: &mut BTreeMap<&'a str, Digest>,
    found: &mut BTreeMap<&'static str, Tool>,
) -> Field<()> {
    for tool in array(tools, roles.len(), roles.len(), "tool count")? {
        fields(tool, &["role", "path", "sha256"])?;
        let role = string(tool, "role")?;
        let role = roles
            .iter()
            .copied()
            .find(|name| *name == role)
            .ok_or("tool role")?;
        let name = published_path(string(tool, "path")?)?;
        let hash = digest(member(tool, "sha256")?)?;
        if found
            .insert(
                role,
                Tool {
                    path: name.to_owned(),
                    digest: hash,
                },
            )
            .is_some()
        {
            return Err("duplicate tool role");
        }
        if endpoints.insert(name, hash).is_some_and(|old| old != hash) {
            return Err("tool endpoint identity");
        }
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Lookup,
    Apt,
    Keyring,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::cell::measurement) enum Entry {
    File(Digest),
    Directory,
    Absent,
    Symlink(String),
}

fn inventory(value: &Value, min: usize, max: usize, scope: Scope) -> Field<Inventory> {
    inventory_rows(array(value, min, max, "inventory count")?, scope)
}

fn inventory_rows(rows: &[Value], scope: Scope) -> Field<Inventory> {
    let mut found = BTreeMap::new();
    for row in rows {
        let name = string(row, "path")?;
        let name = match scope {
            Scope::Keyring => published_path(name)?,
            Scope::Lookup | Scope::Apt => path(name)?,
        };
        let kind = string(row, "kind")?;
        let fields_for_kind: &[&str] = match kind {
            "file" => &["path", "kind", "sha256"],
            "symlink" => &["path", "kind", "target"],
            "absent" | "directory" => &["path", "kind"],
            _ => return Err("inventory kind"),
        };
        fields(row, fields_for_kind)?;
        let record = match kind {
            "file" => Entry::File(digest(member(row, "sha256")?)?),
            "directory" => Entry::Directory,
            "absent" => Entry::Absent,
            "symlink" if scope == Scope::Apt => return Err("APT input symlink"),
            "symlink" => {
                let target = string(row, "target")?;
                if !safe_text(target, 1, 4096)
                    || target.starts_with('/')
                    || target.contains('\\')
                    || target
                        .split('/')
                        .any(|part| part.is_empty() || part.len() > 255)
                {
                    return Err("inventory target");
                }
                if scope == Scope::Lookup && !target_within_root(name, target) {
                    return Err("inventory target");
                }
                Entry::Symlink(target.to_owned())
            }
            _ => return Err("inventory kind"),
        };
        if found.insert(name.to_owned(), record).is_some() {
            return Err("duplicate inventory path");
        }
    }
    Ok(found)
}

fn directory_ancestors(
    entries: &Inventory,
    parents: &Inventory,
    reason: &'static str,
) -> Field<()> {
    for name in entries.keys() {
        let mut current = name.as_str();
        while let Some((parent, _)) = current.rsplit_once('/') {
            if parents
                .get(parent)
                .is_some_and(|entry| *entry != Entry::Directory)
            {
                return Err(reason);
            }
            current = parent;
        }
    }
    Ok(())
}

fn target_within_root(name: &str, target: &str) -> bool {
    let mut depth = name.bytes().filter(|&byte| byte == b'/').count();
    for component in target.split('/') {
        match component {
            "." => (),
            ".." => {
                let Some(parent) = depth.checked_sub(1) else {
                    return false;
                };
                depth = parent;
            }
            _ => depth += 1,
        }
    }
    depth != 0
}

fn check_keyrings(value: &Value) -> Field<Inventory> {
    let found = inventory(value, 35, 35, Scope::Keyring)?;
    for (root, kind) in KEYRINGS {
        let expected = if kind == "directory" {
            Entry::Directory
        } else {
            Entry::Absent
        };
        if found.get(root) != Some(&expected) {
            return Err("keyring root");
        }
    }
    for (name, record) in &found {
        if KEYRINGS.iter().any(|(root, _)| root == name) {
            continue;
        }
        let mut current = name.as_str();
        loop {
            let (parent, _) = current.rsplit_once('/').ok_or("keyring parent")?;
            if found.get(parent) != Some(&Entry::Directory) {
                return Err("keyring parent");
            }
            if KEYRINGS.iter().any(|(root, _)| *root == parent) {
                break;
            }
            current = parent;
        }
        match record {
            Entry::Absent => return Err("keyring descendant absence"),
            Entry::Symlink(target)
                if name.rsplit_once('/').map(|(parent, _)| parent)
                    != Some("usr/share/keyrings")
                    || target.contains('/')
                    || published_path(target).is_err()
                    || !matches!(
                        found.get(format!("usr/share/keyrings/{target}").as_str()),
                        Some(Entry::File(_))
                    ) =>
            {
                return Err("keyring sibling");
            }
            _ => (),
        }
    }
    Ok(found)
}

fn check_pending(value: &Value) -> Field<BTreeMap<String, Option<File>>> {
    let mut found = BTreeMap::new();
    for row in array(value, 6, 6, "pending count")? {
        let name = string(row, "path")?;
        let expected_kind = match name {
            "var/lib/dpkg/updates" | "var/lib/dpkg/triggers" => "directory",
            "var/lib/dpkg/triggers/File"
            | "var/lib/dpkg/triggers/Lock"
            | "var/lib/dpkg/triggers/Unincorp"
            | "var/lib/dpkg/triggers/ldconfig" => "file",
            _ => return Err("pending path"),
        };
        let kind = string(row, "kind")?;
        if kind != expected_kind {
            return Err("pending kind");
        }
        if kind == "directory" {
            fields(row, &["path", "kind"])?;
            if found.insert(name.to_owned(), None).is_some() {
                return Err("duplicate pending path");
            }
            continue;
        }
        let unincorp = name == "var/lib/dpkg/triggers/Unincorp";
        let hash = if unincorp {
            fields(row, &["path", "kind", "bytes", "sha256"])?;
            let hash = digest(member(row, "sha256")?)?;
            let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
            if Some(hash) != Digest::parse_hex(empty) {
                return Err("pending digest");
            }
            Some(hash)
        } else {
            fields(row, &["path", "kind", "bytes"])?;
            None
        };
        let bytes = number(member(row, "bytes")?)?;
        if bytes > 16 << 20 || (unincorp && bytes != 0) {
            return Err("pending size");
        }
        if found
            .insert(
                name.to_owned(),
                Some(File {
                    bytes,
                    digest: hash,
                }),
            )
            .is_some()
        {
            return Err("duplicate pending path");
        }
    }
    Ok(found)
}

fn check_packages(value: &Value, arch: Arch) -> Field<Rows> {
    let mut rows = BTreeMap::new();
    for row in array(value, 78, 78, "package count")? {
        fields(row, &["name", "architecture", "version", "status"])?;
        let name = string(row, "name")?;
        let architecture = string(row, "architecture")?;
        let version = string(row, "version")?;
        let status = string(row, "status")?;
        if !(2..=128).contains(&name.len())
            || !definition::is_package_name(name)
            || (architecture != "all" && architecture != arch.debian())
            || version.len() > 256
            || !definition::exact_version(version)
            || !package_status(status)
        {
            return Err("package row");
        }
        if rows
            .insert(
                (name.to_owned(), architecture.to_owned()),
                (version.to_owned(), status.to_owned()),
            )
            .is_some()
        {
            return Err("duplicate package row");
        }
    }
    Ok(rows)
}

fn package_status(value: &str) -> bool {
    let mut parts = value.split(' ');
    matches!(
        parts.next(),
        Some("unknown" | "install" | "hold" | "deinstall" | "purge")
    ) && matches!(parts.next(), Some("ok" | "reinstreq"))
        && matches!(
            parts.next(),
            Some(
                "not-installed"
                    | "config-files"
                    | "half-installed"
                    | "unpacked"
                    | "half-configured"
                    | "triggers-awaited"
                    | "triggers-pending"
                    | "installed"
            )
        )
        && parts.next().is_none()
}
