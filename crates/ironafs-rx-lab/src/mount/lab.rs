// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fixed anonymous volume names and two socket destinations of a lab mount.

use std::{ffi::OsStr, net::SocketAddrV4};

use ironafs_config::CellName;
use ironafs_proto::fs::valid_mount_volume_name;

use crate::listing::{BadArgument, cell, individual_address, volume};

#[cfg(test)]
mod tests;

/// The validated server and volume arguments of a lab mount.
#[derive(Debug)]
pub struct LabMount<'a> {
    cell: CellName,
    volume: &'a [u8],
    second: Option<&'a [u8]>,
    location: SocketAddrV4,
    file: SocketAddrV4,
}

impl<'a> LabMount<'a> {
    /// Reads the cell, one or two base volumes, and the location and file endpoints.
    ///
    /// # Errors
    ///
    /// Refuses missing or invalid arguments, duplicate names and identical endpoints.
    pub fn parse(words: &'a [impl AsRef<OsStr>]) -> Result<Self, BadArgument> {
        let (cell_name, volume_name, second, location, file) = match words {
            [cell, volume, location, file] => (cell, volume, None, location, file),
            [cell, volume, second, location, file] => (cell, volume, Some(second), location, file),
            _ => {
                return Err(BadArgument(
                    "CELL VOLUME [SECOND-VOLUME] LOCATION-IP:PORT FILE-IP:PORT",
                ));
            }
        };
        let cell = cell(cell_name.as_ref())?;
        let first = volume(volume_name.as_ref())?;
        let second = second.map(|name| volume(name.as_ref())).transpose()?;
        if let Some(second) = second {
            if !valid_mount_volume_name(first) || !valid_mount_volume_name(second) {
                return Err(BadArgument("VOLUME"));
            }
            if first == second {
                return Err(BadArgument("distinct volume names"));
            }
        }
        let lab = Self {
            cell,
            volume: first,
            second,
            location: endpoint(location.as_ref(), "LOCATION-IP:PORT")?,
            file: endpoint(file.as_ref(), "FILE-IP:PORT")?,
        };
        if lab.location == lab.file {
            return Err(BadArgument("distinct LOCATION-IP:PORT and FILE-IP:PORT"));
        }
        Ok(lab)
    }

    /// Reads the single-volume lab geometry.
    ///
    /// # Errors
    ///
    /// Refuses a missing argument, a second volume or an invalid endpoint or name.
    #[cfg(any(target_os = "linux", test))]
    pub(super) fn parse_one(words: &'a [impl AsRef<OsStr>]) -> Result<Self, BadArgument> {
        if words.len() != 4 {
            return Err(BadArgument("CELL VOLUME LOCATION-IP:PORT FILE-IP:PORT"));
        }
        Self::parse(words)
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

    /// The second base name when crossing is enabled.
    #[must_use]
    pub fn second_volume(&self) -> Option<&[u8]> {
        self.second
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
