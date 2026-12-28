// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Byte helpers for the test device (fuse-codec.md, §5.1 and §5.3).

use std::io;

pub(super) const REQUEST_HEADER: usize = 40;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub(super) const REPLY_HEADER: usize = 16;
pub(super) const ENTRY_SIZE: usize = 128;
const READ_BODY: usize = 40;
const DIRENT_HEADER: usize = 24;
const REGULAR_TYPE: u32 = 8;
const INIT_EXT: u32 = 1 << 30;
pub(super) const DO_PLUS: u32 = 1 << 13;
pub(super) const PLUS_AUTO: u32 = 1 << 14;

pub(super) fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid listing probe frame")
}

pub(super) fn u32_at(bytes: &[u8], at: usize) -> io::Result<u32> {
    Ok(u32::from_le_bytes(field(bytes, at)?))
}

pub(super) fn u64_at(bytes: &[u8], at: usize) -> io::Result<u64> {
    Ok(u64::from_le_bytes(field(bytes, at)?))
}

fn field<const N: usize>(bytes: &[u8], at: usize) -> io::Result<[u8; N]> {
    bytes
        .get(at..)
        .and_then(<[u8]>::first_chunk::<N>)
        .copied()
        .ok_or_else(invalid)
}

pub(super) fn put_u32(bytes: &mut [u8], at: usize, value: u32) -> io::Result<()> {
    bytes
        .get_mut(at..)
        .and_then(<[u8]>::first_chunk_mut::<4>)
        .ok_or_else(invalid)?
        .copy_from_slice(&value.to_le_bytes());
    Ok(())
}

pub(super) fn init_flags(body: &[u8], high_offset: usize) -> io::Result<u64> {
    let flags = u32_at(body, 12)?;
    let high = if flags & INIT_EXT != 0 {
        u32_at(body, high_offset)?
    } else {
        0
    };
    Ok(u64::from(flags) | (u64::from(high) << 32))
}

pub(super) fn add_init_flags(body: &mut [u8], offered: u64, wanted: u32) -> io::Result<()> {
    let flags = u32_at(body, 12)?;
    let extra = offered & u64::from(wanted);
    let selected = if u32_at(body, 4)? >= 21 && extra & u64::from(DO_PLUS) != 0 {
        u32::try_from(extra).map_err(|_| invalid())?
    } else {
        0
    };
    put_u32(body, 12, flags | selected)
}

pub(super) fn read_body(frame: &[u8]) -> io::Result<Option<(u32, u64)>> {
    if frame.len() != REQUEST_HEADER + READ_BODY
        || u32_at(frame, 0)? as usize != frame.len()
        || u32_at(frame, 36)? & 0xffff != 0
    {
        return Ok(None);
    }
    Ok(Some((u32_at(frame, 56)?, u64_at(frame, 48)?)))
}

pub(super) fn dirents(bytes: &[u8]) -> impl Iterator<Item = io::Result<(&[u8], &[u8])>> {
    let mut remaining = bytes;
    std::iter::from_fn(move || {
        if remaining.is_empty() {
            return None;
        }
        let result = (|| {
            let name_end = DIRENT_HEADER + u32_at(remaining, 16)? as usize;
            let length = name_end.next_multiple_of(8);
            let (record, tail) = remaining.split_at_checked(length).ok_or_else(invalid)?;
            let name = record.get(DIRENT_HEADER..name_end).ok_or_else(invalid)?;
            remaining = tail;
            Ok((record, name))
        })();
        if result.is_err() {
            remaining = &[];
        }
        Some(result)
    })
}

/// The fixture contains only regular files and the two dot entries.
pub(super) fn regular_types(body: &[u8]) -> io::Result<Vec<u8>> {
    let mut typed = Vec::with_capacity(body.len());
    for item in dirents(body) {
        let (record, name) = item?;
        let start = typed.len();
        typed.extend_from_slice(record);
        if !matches!(name, b"." | b"..") {
            put_u32(&mut typed, start + 20, REGULAR_TYPE)?;
        }
    }
    Ok(typed)
}

/// The LOOKUP reply supplies the node, generation and attributes.
pub(super) fn entry_template(body: &[u8], seconds: u64) -> io::Result<[u8; ENTRY_SIZE]> {
    let mut entry: [u8; ENTRY_SIZE] = body.try_into().map_err(|_| invalid())?;
    if u64_at(&entry, 0)? <= 1 {
        return Err(invalid());
    }
    entry[16..24].copy_from_slice(&seconds.to_le_bytes());
    entry[24..32].copy_from_slice(&seconds.to_le_bytes());
    entry[32..40].fill(0);
    Ok(entry)
}

/// Return the expanded payload and its count of nonzero node ids.
pub(super) fn plus_payload(
    body: &[u8],
    template: &[u8; ENTRY_SIZE],
    budget: usize,
) -> io::Result<(Vec<u8>, usize)> {
    let mut payload = Vec::new();
    let mut possible = 0;
    for item in dirents(body) {
        let (record, name) = item?;
        if payload.len() + ENTRY_SIZE + record.len() > budget {
            return Err(invalid());
        }
        if matches!(name, b"." | b"..") {
            payload.extend_from_slice(&[0; ENTRY_SIZE]);
            payload.extend_from_slice(record);
        } else {
            payload.extend_from_slice(template);
            let start = payload.len();
            payload.extend_from_slice(record);
            put_u32(&mut payload, start + 20, REGULAR_TYPE)?;
            possible += 1;
        }
    }
    Ok((payload, possible))
}

pub(super) fn forget_records(body: &[u8]) -> io::Result<&[u8]> {
    let records = body.get(8..).ok_or_else(invalid)?;
    if records.len() != (u32_at(body, 0)? as usize) * 16 {
        return Err(invalid());
    }
    Ok(records)
}

/// Rewrite a batch after removing the records for the node held by the fixture.
pub(super) fn filter_batch(frame: &mut [u8], held: u64) -> io::Result<usize> {
    let original = forget_records(frame.get(REQUEST_HEADER..).ok_or_else(invalid)?)?.len();
    let first = REQUEST_HEADER + 8;
    let mut end = first;
    for at in (first..first + original).step_by(16) {
        if u64_at(frame, at)? != held {
            frame.copy_within(at..at + 16, end);
            end += 16;
        }
    }
    if end == first {
        return Ok(0);
    }
    put_u32(
        frame,
        REQUEST_HEADER,
        u32::try_from((end - first) / 16).map_err(|_| invalid())?,
    )?;
    put_u32(frame, 0, u32::try_from(end).map_err(|_| invalid())?)?;
    Ok(end)
}

#[cfg(test)]
#[path = "wire/tests.rs"]
mod tests;
