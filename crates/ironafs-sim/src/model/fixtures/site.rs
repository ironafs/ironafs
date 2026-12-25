// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixtures for the model unit tests and the model integration tests.
//! Each parent has the model's `cell`, `fs` and `types` modules in scope.

use super::cell::Cell;
use super::fs::FileSpec;
use super::types::{
    Addr, Fid, Release, Site, SiteServer, VlEntry, VolumeId, VolumeIds, VolumeKind,
};

/// The released site of the `holds` volume on partition 0 at `server`.
pub(crate) fn site(server: Addr, holds: VolumeKind) -> Site {
    Site {
        server: SiteServer::Addr(server),
        partition: 0,
        holds,
        release: Release::Released,
    }
}

/// Lists volume `user.a` (100) at `sites` with the read-only volume 101,
/// and adds that volume, holding one file of 20 bytes, to the fileserver
/// at `server`. Returns the volume and its file.
pub(crate) fn add_read_only_sibling(
    cell: &mut Cell,
    server: Addr,
    sites: Vec<Site>,
) -> (VolumeId, Fid) {
    let volume = VolumeId(101);
    let file = Fid::new(101, 2, 1);
    cell.vldb().add_volume(VlEntry {
        name: b"user.a".to_vec(),
        ids: VolumeIds {
            read_write: Some(VolumeId(100)),
            read_only: Some(volume),
            backup: None,
        },
        sites,
    });
    let server = cell.file_server(server).unwrap();
    server.add_volume(volume, b"user.a.readonly");
    assert!(server.add_file(file, FileSpec::file(20)));
    (volume, file)
}
