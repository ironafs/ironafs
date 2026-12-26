// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synthetic objects built from directory-format.md, section 5.1.

use ironafs_proto::directory::layout::{
    COUNT_OFFSET, HEADS_OFFSET, NAME_OFFSET, NEXT_OFFSET, PAGE_SIZE, RECORD_SIZE, TAG, TAG_OFFSET,
    UNIQUE_OFFSET, VNODE_OFFSET,
};
use ironafs_proto::{FileId, Uniquifier, Vnode, VolumeId};

pub(super) const OWN: FileId = fid(17, 1, 1);

pub(super) const fn fid(volume: u32, vnode: u32, unique: u32) -> FileId {
    FileId {
        volume: VolumeId(volume),
        vnode: Vnode(vnode),
        uniquifier: Uniquifier(unique),
    }
}

pub(super) fn pages(count: usize) -> Vec<u8> {
    let mut bytes = vec![0; count * PAGE_SIZE];
    word(&mut bytes, COUNT_OFFSET, count);
    for page in bytes.as_chunks_mut::<PAGE_SIZE>().0 {
        word(page, TAG_OFFSET, usize::from(TAG));
    }
    bytes
}

pub(super) fn word(bytes: &mut [u8], offset: usize, value: usize) {
    bytes[offset..offset + 2].copy_from_slice(&u16::try_from(value).unwrap().to_be_bytes());
}

pub(super) const fn head(bucket: usize) -> usize {
    HEADS_OFFSET + 2 * bucket
}

pub(super) const fn next(record: usize) -> usize {
    record * RECORD_SIZE + NEXT_OFFSET
}

pub(super) const fn name_at(record: usize) -> usize {
    record * RECORD_SIZE + NAME_OFFSET
}

pub(super) fn put(
    bytes: &mut [u8],
    record: usize,
    following: usize,
    name: &[u8],
    vnode: u32,
    unique: u32,
) {
    word(bytes, next(record), following);
    let offset = record * RECORD_SIZE;
    bytes[offset + VNODE_OFFSET..offset + VNODE_OFFSET + 4].copy_from_slice(&vnode.to_be_bytes());
    bytes[offset + UNIQUE_OFFSET..offset + UNIQUE_OFFSET + 4]
        .copy_from_slice(&unique.to_be_bytes());
    let start = name_at(record);
    bytes[start..start + name.len()].copy_from_slice(name);
    bytes[start + name.len()] = 0;
}

pub(super) fn entry(bytes: &mut [u8], record: usize, name: &[u8], vnode: u32, unique: u32) {
    let offset = head(bucket(name));
    let following = usize::from(u16::from_be_bytes(
        bytes[offset..offset + 2].try_into().unwrap(),
    ));
    put(bytes, record, following, name, vnode, unique);
    word(bytes, offset, record);
}

pub(super) fn bucket(name: &[u8]) -> usize {
    super::invariants::bucket(name, i64::from)
}
