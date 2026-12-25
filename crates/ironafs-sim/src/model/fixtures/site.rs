// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixture for the model unit tests and the model integration tests.
//! Each parent has the model's `types` module in scope.

use super::types::{Addr, Release, Site, SiteServer, VolumeKind};

/// The released site of the `holds` volume on partition 0 at `server`.
pub(crate) fn site(server: Addr, holds: VolumeKind) -> Site {
    Site {
        server: SiteServer::Addr(server),
        partition: 0,
        holds,
        release: Release::Released,
    }
}
