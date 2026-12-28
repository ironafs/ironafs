// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Addresses, clients, file identifiers and requests shared by model unit tests.

use super::types::{
    Addr, ClientId, Fid, Procedure, Release, Site, SiteServer, VlEntry, VolumeId, VolumeIds,
    VolumeKind,
};

/// The volume location server's address, also used by a standalone fileserver.
pub(crate) const VL: Addr = Addr([10, 0, 0, 1]);
/// The fileserver that initially holds volume 100.
pub(crate) const FS1: Addr = Addr([10, 0, 0, 2]);
/// The destination of the volume move.
pub(crate) const FS2: Addr = Addr([10, 0, 0, 3]);
/// An address absent from the cell.
pub(crate) const ABSENT: Addr = Addr([192, 0, 2, 9]);
/// Two GiB in bytes.
pub(crate) const GIB2: u64 = 1 << 31;
/// Four GiB in bytes.
pub(crate) const GIB4: u64 = 1 << 32;
/// The client under test.
pub(crate) const ME: ClientId = ClientId(0);
/// The other client that writes to the same files.
pub(crate) const PEER: ClientId = ClientId(1);

/// The ten-byte file on volume 100.
pub(crate) fn small() -> Fid {
    Fid::new(100, 2, 1)
}

/// The larger file on volume 100.
pub(crate) fn big() -> Fid {
    Fid::new(100, 4, 1)
}

/// The released site of the `holds` volume on partition 0 at `server`.
pub(crate) fn site(server: Addr, holds: VolumeKind) -> Site {
    Site {
        server: SiteServer::Addr(server),
        partition: 0,
        holds,
        release: Release::Released,
    }
}

/// The entry of `user.a`: volume 100 and its read-only volume 101, at
/// `sites`.
pub(crate) fn entry(sites: Vec<Site>) -> VlEntry {
    VlEntry {
        name: b"user.a".to_vec(),
        ids: VolumeIds {
            read_write: Some(VolumeId(100)),
            read_only: Some(VolumeId(101)),
            backup: None,
        },
        sites,
    }
}

/// Looks up volume 100 by name.
pub(crate) fn lookup() -> Procedure {
    Procedure::VlGetEntryByName {
        name: b"user.a".to_vec(),
    }
}

/// Requests the status of the ten-byte file.
pub(crate) fn status_call() -> Procedure {
    Procedure::FsFetchStatus { fid: small() }
}
