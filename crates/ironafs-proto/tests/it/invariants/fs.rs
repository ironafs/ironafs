// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exercises allocation-free status and fetch decoding, including unaligned tails.

use ironafs_proto::fs::{FetchPlan, FetchStatus};
use ironafs_proto::{FileId, ObjectKind, Uniquifier, Vnode, VolumeId};

const FID: FileId = FileId {
    volume: VolumeId(1),
    vnode: Vnode(1),
    uniquifier: Uniquifier(1),
};

pub(crate) fn check(bytes: &[u8]) {
    if let Ok(reply) = FetchStatus::new(FID).unwrap().decode(bytes) {
        assert_eq!(bytes.len(), 120);
        assert_eq!(reply.fid, FID);
    }
    let count = bytes
        .get(4..8)
        .and_then(|word| word.try_into().ok())
        .map_or(0, u32::from_be_bytes);
    for (kind, length, offset) in [
        (ObjectKind::File, u64::from(count), 0),
        (ObjectKind::Link, u64::from(count).clamp(1, 4096), 0),
        (ObjectKind::Directory, 2048, 0),
        (ObjectKind::File, 4_194_304, 262_144),
    ] {
        if let Ok(plan) = FetchPlan::new(FID, kind, length, offset)
            && let Ok(reply) = plan.decode(bytes)
        {
            let len = u64::try_from(reply.data().len()).unwrap();
            assert_eq!(len, u64::from(count));
            assert!(len <= plan.data_cap());
            assert_eq!(len.checked_add(128), u64::try_from(bytes.len()).ok());
            assert_eq!(
                Some(reply.data().as_ptr()),
                bytes.get(8..).map(<[_]>::as_ptr)
            );
            assert_eq!(reply.status_reply().status.kind(), kind);
            assert_eq!(
                reply.status_reply().status.extent().unwrap().1,
                reply.data_version()
            );
        }
    }
}
