// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Assertions on the names of a store's directory, shared by the property
//! tests, seed replay, and `ironafs-cache_store_name`.

use ironafs_cache::StoreName;

/// One valid name, stated without the crate's code or its constants: 1 to
/// 255 bytes of `a` to `z`, `0` to `9`, `.`, `_` and `-`, and neither `.`
/// nor `..`.
fn is_store_name(name: &[u8]) -> bool {
    (1..=255).contains(&name.len())
        && name != b"."
        && name != b".."
        && name
            .iter()
            .all(|byte| b"abcdefghijklmnopqrstuvwxyz0123456789._-".contains(byte))
}

/// Checks acceptance, byte preservation and repeatability for a name as a
/// directory listing gives it, and returns the valid name. A name that is
/// not UTF-8 never reaches the constructor, and must not be valid.
///
/// # Panics
///
/// Panics if the constructor takes a name outside the rules, refuses one
/// inside them, changes a name, or gives a different result for the same
/// input.
#[track_caller]
pub(super) fn assert_name(name: &[u8]) -> Option<StoreName> {
    let made = str::from_utf8(name).ok().and_then(|text| {
        let made = StoreName::new(text);
        assert_eq!(
            StoreName::new(text),
            made,
            "the same name was judged differently"
        );
        made
    });
    assert_eq!(made.is_some(), is_store_name(name), "{name:?}");
    if let Some(made) = &made {
        assert_eq!(made.as_str().as_bytes(), name);
    }
    made
}
