// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synthetic files and directory pages for the model volume.

use std::{collections::BTreeMap, io};

use super::{Contents, Object, ObjectKind, PIECE, RANGE_FILE_MAX};

const ROOT: u32 = 1;
pub(super) const MANY: u32 = 5;
pub(super) const SET_ID: u32 = 14;
const PAGE: usize = 2048;
const RECORD: usize = 32;
const CAP: usize = 25 * PAGE;

pub(super) fn mount_tree() -> io::Result<BTreeMap<u32, Object>> {
    let mut tree = BTreeMap::new();
    let root = [
        ("empty", 3),
        ("many", MANY),
        ("zero", 2),
        ("one", 4),
        ("piece", 6),
        ("pieces", 8),
        ("max", 10),
        ("oversized", 12),
        ("set-id", SET_ID),
        ("large", 16),
    ];
    let names: Vec<_> = (0..768)
        .map(|index| format!("entry-{index:04}-abcdefghijklmnopqrstuvwxyz"))
        .collect();
    let many: Vec<_> = names.iter().map(|name| (name.as_str(), 4)).collect();
    for (node, names) in [
        (ROOT, root.as_slice()),
        (3, &[][..]),
        (MANY, many.as_slice()),
    ] {
        insert_directory(&mut tree, node, names)?;
    }
    for (node, length, mode) in [
        (2, 0, 0o644),
        (4, 1, 0o644),
        (6, PIECE, 0o644),
        (8, 3 * PIECE + 9, 0o644),
        (10, 4_194_304, 0o644),
        (16, 8_388_617, 0o644),
        (12, RANGE_FILE_MAX + 1, 0o644),
        (SET_ID, 19, 0o6755),
    ] {
        let data = if node == SET_ID {
            Contents::Stored(b"#!/bin/sh\nid -u;id\n".to_vec())
        } else {
            Contents::Pattern(length)
        };
        tree.insert(
            node,
            Object {
                kind: ObjectKind::File,
                mode,
                version: 21,
                data,
            },
        );
    }
    Ok(tree)
}

const LINKS: [(&str, u32, u32, &[u8]); 6] = [
    ("relative", 18, 0o755, b"./one"),
    ("dangling", 20, 0o755, b"absent"),
    ("loop", 22, 0o755, b"loop"),
    ("link-shaped-mount", 24, 0o641, b"#vol.only1."),
    ("mount", 26, 0o644, b"#vol.only1."),
    ("no-execute", 28, 0o644, b"./one"),
];

fn link(mode: u32, text: &[u8]) -> Object {
    Object {
        kind: ObjectKind::Link,
        mode,
        version: 21,
        data: Contents::Stored(text.to_vec()),
    }
}

fn insert_directory(
    tree: &mut BTreeMap<u32, Object>,
    vnode: u32,
    names: &[(&str, u32)],
) -> io::Result<()> {
    tree.insert(
        vnode,
        Object {
            kind: ObjectKind::Directory,
            mode: 0o755,
            version: 21,
            data: Contents::Stored(directory(vnode, names)?),
        },
    );
    Ok(())
}

pub(super) fn add_links(tree: &mut BTreeMap<u32, Object>, extra: &[(&str, u32)]) -> io::Result<()> {
    let entries: Vec<_> = [("one", 4)]
        .into_iter()
        .chain(LINKS.iter().map(|&(name, vnode, ..)| (name, vnode)))
        .chain(extra.iter().copied())
        .collect();
    let root = tree.get_mut(&ROOT).ok_or(io::ErrorKind::NotFound)?;
    root.replace(ObjectKind::Directory, directory(ROOT, &entries)?, CAP)?;
    for (_, vnode, mode, target) in LINKS {
        tree.insert(vnode, link(mode, target));
    }
    Ok(())
}

pub(super) const TARGET_BYTES: &[u8] = b"second-volume\n";

pub(super) fn add_entrances(tree: &mut BTreeMap<u32, Object>) -> io::Result<()> {
    add_links(
        tree,
        &[
            ("left", 31),
            ("right", 33),
            ("self", 40),
            ("self-alias", 40),
            ("percent-link", 42),
            ("cell-qualified", 44),
            ("unconfigured", 46),
            ("malformed", 48),
            ("nul", 50),
            ("zero-text", 52),
            ("long-text", 54),
        ],
    )?;
    for (holder, point) in [(31, 32), (33, 34)] {
        insert_directory(tree, holder, &[("enter", point)])?;
        tree.insert(point, link(0o644, b"%vol.only2."));
    }
    for (vnode, mode, text) in [
        (40, 0o644, b"%vol.only1.".as_slice()),
        (42, 0o755, b"%vol.only2."),
        (44, 0o644, b"%model.invalid:vol.only2."),
        (46, 0o644, b"%another."),
        (48, 0o644, b"%vol.only2"),
        (50, 0o644, b"%vol\0only2."),
        (52, 0o644, b""),
        (54, 0o644, &[b'x'; 4096]),
    ] {
        tree.insert(vnode, link(mode, text));
    }
    Ok(())
}

pub(super) fn crossing_target() -> io::Result<BTreeMap<u32, Object>> {
    let mut tree = mount_tree()?;
    insert_directory(
        &mut tree,
        ROOT,
        &[
            ("one", 4),
            ("sub", 31),
            ("back", 32),
            ("empty", 3),
            ("many", MANY),
        ],
    )?;
    insert_directory(&mut tree, 31, &[("one", 4)])?;
    tree.insert(32, link(0o644, b"%vol.only1."));
    if let Some(file) = tree.get_mut(&4) {
        file.data = Contents::Stored(TARGET_BYTES.to_vec());
    }
    Ok(tree)
}

/// The model's names are ASCII. Every entry and its terminator fit one page.
pub(super) fn directory(vnode: u32, entries: &[(&str, u32)]) -> io::Result<Vec<u8>> {
    let invalid = io::ErrorKind::InvalidInput;
    if entries.len() > CAP / RECORD {
        return Err(invalid.into());
    }
    let mut bytes = vec![0; CAP];
    let mut slot = 13;
    let mut seen = std::collections::BTreeSet::new();
    for (name, id) in [(".", vnode), ("..", ROOT)]
        .into_iter()
        .chain(entries.iter().copied())
    {
        if !name.is_ascii()
            || name.is_empty()
            || name.len() > 255
            || name.as_bytes().iter().any(|byte| matches!(byte, 0 | b'/'))
            || !seen.insert(name)
        {
            return Err(invalid.into());
        }
        // Leave a spare byte if the terminator would land at the end of a page.
        let needed = (12 + name.len() + 1).div_ceil(RECORD);
        if slot % 64 + needed > 64 || (slot % 64) * RECORD + 12 + name.len() == PAGE - 1 {
            slot = (slot / 64 + 1) * 64 + 1;
        }
        let at = slot * RECORD;
        let bucket = 160 + 2 * bucket(name);
        let previous = *bytes
            .get(bucket..)
            .and_then(<[u8]>::first_chunk::<2>)
            .ok_or(invalid)?;
        bytes
            .get_mut(bucket..bucket + 2)
            .ok_or(invalid)?
            .copy_from_slice(&u16::try_from(slot).map_err(|_| invalid)?.to_be_bytes());
        bytes
            .get_mut(at + 2..at + 4)
            .ok_or(invalid)?
            .copy_from_slice(&previous);
        bytes
            .get_mut(at + 4..at + 8)
            .ok_or(invalid)?
            .copy_from_slice(&id.to_be_bytes());
        bytes
            .get_mut(at + 8..at + 12)
            .ok_or(invalid)?
            .copy_from_slice(&1_u32.to_be_bytes());
        bytes
            .get_mut(at + 12..at + 12 + name.len())
            .ok_or(invalid)?
            .copy_from_slice(name.as_bytes());
        slot += needed;
        if slot % 64 == 0 {
            slot += 1;
        }
    }
    let pages = (slot - 2) / 64 + 1;
    bytes.truncate(pages * PAGE);
    for page in bytes.as_chunks_mut::<PAGE>().0 {
        page.get_mut(2..4)
            .ok_or(invalid)?
            .copy_from_slice(&1234_u16.to_be_bytes());
    }
    bytes
        .first_chunk_mut::<2>()
        .ok_or(invalid)?
        .copy_from_slice(&u16::try_from(pages).map_err(|_| invalid)?.to_be_bytes());
    Ok(bytes)
}

fn bucket(name: &str) -> usize {
    // The prescribed hash wraps at 32 bits and uses the magnitude of its
    // signed interpretation. The model accepts only ASCII names.
    let hash = name.bytes().fold(0_i32, |hash, byte| {
        hash.wrapping_mul(173).wrapping_add(i32::from(byte))
    });
    (hash.unsigned_abs() % 128) as usize
}

/// Installs 32 distinct alternating edges and one extra edge on the two roots.
#[cfg(test)]
pub(super) fn add_depth_edges(tree: &mut BTreeMap<u32, Object>, binding: bool) -> io::Result<()> {
    let names: Vec<_> = (0..750)
        .map(|index| format!("entry-{index:04}-abcdefghijklmnopqrstuvwxyz"))
        .collect();
    let edges: Vec<_> = (0..33_u32)
        .filter(|index| index.is_multiple_of(2) == binding)
        .map(|index| (format!("edge{index:02}"), 100 + index))
        .collect();
    let mut entries = vec![("large", 16)];
    entries.extend(edges.iter().map(|(name, vnode)| (name.as_str(), *vnode)));
    entries.extend(names.iter().map(|name| (name.as_str(), 4)));
    let target = if binding {
        b"%vol.only2."
    } else {
        b"%vol.only1."
    };
    for (_, vnode) in &edges {
        tree.insert(*vnode, link(0o644, target));
    }
    insert_directory(tree, ROOT, &entries)
}

#[cfg(test)]
pub(super) fn add_kind_workload(tree: &mut BTreeMap<u32, Object>) -> io::Result<()> {
    const KIND_DIR: u32 = 101;
    let names: Vec<_> = (0..128).map(|index| format!("kind{index:03}")).collect();
    let ids = (0..128).map(|index| 200 + 2 * index);
    let entries = names
        .iter()
        .map(String::as_str)
        .zip(ids.clone())
        .collect::<Vec<_>>();
    insert_directory(tree, ROOT, &[("kinds", KIND_DIR)])?;
    insert_directory(tree, KIND_DIR, &entries)?;
    for (index, id) in (0..128).zip(ids) {
        tree.insert(
            id,
            Object {
                kind: ObjectKind::File,
                mode: 0o644,
                version: id,
                data: Contents::Pattern(index),
            },
        );
    }
    Ok(())
}
