// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Attribute qualification independent of the directory's kind hints.

use ironafs_proto::{Uniquifier, Vnode, VolumeId, fs::FetchStatus};
use ironafs_test_support::wire;

use super::*;

#[test]
fn f83_fresh_attributes_refuse_unqualified_length_or_time() {
    let request = FetchStatus::new(FileId {
        volume: VolumeId(19),
        vnode: Vnode(4),
        uniquifier: Uniquifier(12),
    })
    .unwrap();
    let mixed = wire::read_fixture(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ironafs-proto/tests/fixtures"),
        "fs/fs-inline-bulk-mixed.reply.hex",
    );
    for word in [3, 13] {
        let mut reply = [0_u8; 120];
        reply[..84].copy_from_slice(&mixed[4..88]);
        reply[word * 4] = 0x80;
        let status = request.decode(&reply).unwrap().status;
        assert_eq!(attributes(NodeId(2), status), Err(VfsError::Protocol));
    }
}
