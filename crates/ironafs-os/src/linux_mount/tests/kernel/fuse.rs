// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! FUSE exchanges for the mount test. Layouts of the native-endian headers,
//! INIT and GETATTR are from `fuse(4)` and the Linux FUSE UAPI
//! (`<linux/fuse.h>`). This fixture negotiates protocol 7.9, declines an
//! optional STATX and answers one root GETATTR. The namespace launcher
//! bounds blocking device I/O.

use std::fs::File;
use std::io::{Read, Write};

use crate::dump::harness::NOBODY;

const IN_HEADER: usize = 40;
const OUT_HEADER: usize = 16;
// Leave room for a 64 KiB page and headers, above the UAPI minimum.
const REQUEST_BUFFER: usize = 128 * 1024;
const INIT: u32 = 26;
const GETATTR: u32 = 3;
const STATX: u32 = 52;
const ENOSYS: i32 = 38;

/// Answers the mounted device's first request.
pub(super) fn serve_init(mut device: &File) {
    let mut request = vec![0_u8; REQUEST_BUFFER];
    let (opcode, unique) = read_request(&mut device, &mut request, 16);
    assert_eq!(opcode, INIT);
    assert_eq!(u32::from_ne_bytes(request[40..44].try_into().unwrap()), 7);
    assert!(u32::from_ne_bytes(request[44..48].try_into().unwrap()) >= 9);
    // The INIT reply through 7.22 has 24 bytes, including max_write.
    let mut init = [0_u8; 24];
    init[0..4].copy_from_slice(&7_u32.to_ne_bytes());
    init[4..8].copy_from_slice(&9_u32.to_ne_bytes());
    init[20..24].copy_from_slice(&4096_u32.to_ne_bytes());
    reply(&mut device, unique, 0, &init);
}

/// Answers one root GETATTR. If the kernel tries STATX first, the caller
/// can wait again after the refusal before the next read.
pub(super) fn serve_getattr(mut device: &File, uid: u32, gid: u32, after_statx: impl FnOnce()) {
    let mut request = vec![0_u8; REQUEST_BUFFER];
    let (mut opcode, mut unique) = read_request(&mut device, &mut request, 16);
    // Some kernels send STATX before GETATTR. Decline it once and require
    // the actual GETATTR to obtain the attributes checked by the test.
    if opcode == STATX {
        reply(&mut device, unique, -ENOSYS, &[]);
        after_statx();
        (opcode, unique) = read_request(&mut device, &mut request, 16);
    }
    assert_eq!(opcode, GETATTR);
    assert_eq!(u64::from_ne_bytes(request[16..24].try_into().unwrap()), 1);
    let requester = (
        u32::from_ne_bytes(request[24..28].try_into().unwrap()),
        u32::from_ne_bytes(request[28..32].try_into().unwrap()),
    );
    assert_eq!(requester, (NOBODY, NOBODY));
    // Zero cache lifetime followed by the root directory's fuse_attr.
    let mut attr_out = [0_u8; 104];
    let attr = &mut attr_out[16..];
    attr[0..8].copy_from_slice(&1_u64.to_ne_bytes()); // ino
    attr[60..64].copy_from_slice(&0x41e9_u32.to_ne_bytes()); // mode
    attr[64..68].copy_from_slice(&2_u32.to_ne_bytes()); // nlink
    attr[68..72].copy_from_slice(&uid.to_ne_bytes());
    attr[72..76].copy_from_slice(&gid.to_ne_bytes());
    attr[80..84].copy_from_slice(&4096_u32.to_ne_bytes()); // blksize
    reply(&mut device, unique, 0, &attr_out);
}

/// Reads one request and returns its opcode and reply identifier.
fn read_request(device: &mut &File, buffer: &mut [u8], payload_min: usize) -> (u32, [u8; 8]) {
    let count = device.read(buffer).unwrap();
    assert!(
        count >= IN_HEADER + payload_min,
        "short FUSE request: {count}"
    );
    assert_eq!(
        u32::from_ne_bytes(buffer[..4].try_into().unwrap()) as usize,
        count
    );
    let opcode = u32::from_ne_bytes(buffer[4..8].try_into().unwrap());
    (opcode, buffer[8..16].try_into().unwrap())
}

/// Writes one complete reply in one device write.
fn reply(device: &mut &File, unique: [u8; 8], error: i32, payload: &[u8]) {
    let mut reply = Vec::with_capacity(OUT_HEADER + payload.len());
    reply.extend_from_slice(
        &u32::try_from(OUT_HEADER + payload.len())
            .unwrap()
            .to_ne_bytes(),
    );
    reply.extend_from_slice(&error.to_ne_bytes());
    reply.extend_from_slice(&unique);
    reply.extend_from_slice(payload);
    assert_eq!(device.write(&reply).unwrap(), reply.len());
}
