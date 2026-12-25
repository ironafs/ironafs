// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fault and crash-point entry points. No build without debug
//! assertions compiles them (fault gate specification, 5.1, point 3).

use super::{Fired, Site};

#[cfg(not(debug_assertions))]
::core::compile_error!("ironafs-disk: `fault` is compiled without debug assertions");

pub(super) fn fire(site: Site) -> Option<Fired> {
    match site {
        #[cfg(test)]
        Site::Probe => Some(Fired::Probe),
    }
}
