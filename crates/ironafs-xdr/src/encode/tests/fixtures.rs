// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared XDR fixtures used by the encoder unit tests.

use crate as xdr;

#[path = "../../../tests/it/shaded.rs"]
#[expect(dead_code, reason = "rule 15: the encoder case uses one fixture value")]
pub(super) mod shaded;
