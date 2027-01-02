// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A fixed identity draw for the machine tests.

pub(crate) fn draw_pair(epoch: u32, id: u32) -> impl FnMut(&mut [u8; 8]) -> bool {
    move |bytes| {
        let (first, second) = bytes.split_at_mut(4);
        first.copy_from_slice(&epoch.to_be_bytes());
        second.copy_from_slice(&id.to_be_bytes());
        true
    }
}
