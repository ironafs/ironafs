// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Attribute qualification independent of the directory's kind hints.

use ironafs_proto::{Uniquifier, Vnode, VolumeId, fs::FetchStatus};
use ironafs_test_support::wire;

use super::*;

const FILE: FileId = FileId {
    volume: VolumeId(19),
    vnode: Vnode(4),
    uniquifier: Uniquifier(12),
};

fn encoded_status() -> [u8; 120] {
    let mixed = wire::proto_fixture("fs/fs-inline-bulk-mixed.reply.hex");
    let mut reply = [0_u8; 120];
    reply[..84].copy_from_slice(&mixed[4..88]);
    reply
}

#[test]
fn f83_fresh_attributes_refuse_unqualified_length_or_time() {
    let request = FetchStatus::new(FILE).unwrap();
    for word in [3, 13] {
        let mut reply = encoded_status();
        reply[word * 4] = 0x80;
        let status = request.decode(&reply).unwrap().status;
        assert_eq!(attributes(NodeId(2), status), Err(VfsError::Protocol));
    }
}

#[test]
fn the_lookup_reply_matches_the_reserved_node() {
    use ironafs_vfs::{BindingId, ContextId, CredentialGeneration};

    let mut tables = MountTables::attach(
        BindingId(1),
        ContextId(2),
        CredentialGeneration(3),
        FILE,
        1000,
    );
    let node = tables.prepare_lookup(FILE).unwrap();
    let status = FetchStatus::new(FILE)
        .unwrap()
        .decode(&encoded_status())
        .unwrap()
        .status;
    let mut entry = attributes(node, status).unwrap();
    assert!(
        tables
            .reserve_reply(&Ok(Reply::Entry(entry.clone())))
            .unwrap()
            .is_some()
    );
    entry.node = NodeId(node.0 + 1);
    assert_eq!(
        tables.reserve_reply(&Ok(Reply::Entry(entry))).err(),
        Some(VfsError::Protocol)
    );
}
