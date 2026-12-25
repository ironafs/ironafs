// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Assertions on the grammar of the root's temporaries, shared by the
//! property tests, seed replay, and `ironafs-cache_root_temp`.

use ironafs_cache::{MAX_NAME_BYTES, RootTemp};

/// One temporary's name, stated without the crate's code: the prefix of
/// the one family, 32 lower-case hex digits, a hyphen, and 16 more.
fn is_temp_name(name: &[u8]) -> bool {
    let is_hex = |digits: &[u8]| {
        digits
            .iter()
            .all(|digit| b"0123456789abcdef".contains(digit))
    };
    name.strip_prefix(b"cfggen-t-")
        .and_then(|rest| rest.split_at_checked(32))
        .is_some_and(|(instance, rest)| {
            is_hex(instance)
                && rest
                    .strip_prefix(b"-")
                    .is_some_and(|attempt| attempt.len() == 16 && is_hex(attempt))
        })
}

/// Checks acceptance, the round trip and repeatability for a name as a
/// directory listing gives it, and returns the temporary it names. A name
/// that is not UTF-8 never reaches the parser, and must name none.
///
/// # Panics
///
/// Panics if the parser takes a name outside the grammar, refuses one
/// inside it, does not write a name back, or gives a different result for
/// the same input.
#[track_caller]
pub(super) fn assert_parse(name: &[u8]) -> Option<RootTemp> {
    let parsed = str::from_utf8(name).ok().and_then(|text| {
        let parsed = RootTemp::parse(text);
        assert_eq!(
            RootTemp::parse(text),
            parsed,
            "the same name parsed differently"
        );
        parsed
    });
    assert_eq!(parsed.is_some(), is_temp_name(name), "{name:?}");
    if let Some(temp) = parsed {
        assert_eq!(temp.name().as_bytes(), name);
        assert!(name.len() <= MAX_NAME_BYTES);
    }
    parsed
}
