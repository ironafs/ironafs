// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synthetic files and directory pages for the model volume.

use std::{collections::BTreeMap, io};

use super::{Contents, Object, ObjectKind, PIECE, RANGE_FILE_MAX};

const ROOT: u32 = 1;
pub(super) const SET_ID: u32 = 14;
const PAGE: usize = 2048;
const RECORD: usize = 32;
const CAP: usize = 25 * PAGE;

pub(super) fn mount_tree() -> io::Result<BTreeMap<u32, Object>> {
    let mut tree = BTreeMap::new();
    let root = [
        ("empty", 3),
        ("many", 5),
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
    for (node, names) in [(ROOT, root.as_slice()), (3, &[][..]), (5, many.as_slice())] {
        tree.insert(
            node,
            Object {
                kind: ObjectKind::Directory,
                mode: 0o755,
                version: 21,
                data: Contents::Stored(directory(node, names)?),
            },
        );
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
