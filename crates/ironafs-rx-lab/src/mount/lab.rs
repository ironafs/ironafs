// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fixed anonymous volume and two socket destinations of a lab mount.

use std::{ffi::OsStr, net::SocketAddrV4};

use ironafs_config::CellName;

use crate::listing::{BadArgument, cell, individual_address, volume};

#[cfg(test)]
mod tests;

/// The validated server and volume arguments of a lab mount.
#[derive(Debug)]
pub struct LabMount<'a> {
    cell: CellName,
    volume: &'a [u8],
    location: SocketAddrV4,
    file: SocketAddrV4,
}

impl<'a> LabMount<'a> {
    /// Reads the cell, base volume, location endpoint and file endpoint in order.
    ///
    /// # Errors
    ///
    /// Refuses missing or invalid arguments and identical server endpoints.
    pub fn parse(words: &'a [impl AsRef<OsStr>]) -> Result<Self, BadArgument> {
        let [cell_name, volume_name, location, file] = words else {
            return Err(BadArgument("CELL VOLUME LOCATION-IP:PORT FILE-IP:PORT"));
        };
        let lab = Self {
            cell: cell(cell_name.as_ref())?,
            volume: volume(volume_name.as_ref())?,
            location: endpoint(location.as_ref(), "LOCATION-IP:PORT")?,
            file: endpoint(file.as_ref(), "FILE-IP:PORT")?,
        };
        if lab.location == lab.file {
            return Err(BadArgument("distinct LOCATION-IP:PORT and FILE-IP:PORT"));
        }
        Ok(lab)
    }

    /// Returns the fixed endpoints in location-service and file-service order.
    #[must_use]
    pub fn endpoints(&self) -> [SocketAddrV4; 2] {
        [self.location, self.file]
    }

    /// The cell name used by the anonymous policy.
    #[must_use]
    pub fn cell(&self) -> &CellName {
        &self.cell
    }

    /// The base volume name in wire octets.
    #[must_use]
    pub fn volume(&self) -> &[u8] {
        self.volume
    }
}

fn endpoint(text: &OsStr, name: &'static str) -> Result<SocketAddrV4, BadArgument> {
    text.to_str()
        .and_then(|text| text.parse().ok())
        .filter(|endpoint: &SocketAddrV4| {
            individual_address(*endpoint.ip()) && endpoint.port() != 0
        })
        .ok_or(BadArgument(name))
}
