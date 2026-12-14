// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Linux name codec assertions shared by the property tests, seed replay,
//! and `ironafs-vfs_name_linux`.

use ironafs_vfs::{NameError, linux};

/// One Linux path component, stated without the crate's code or its
/// constants: 1 to 255 bytes (Linux's `NAME_MAX`), no `/`, no NUL, and
/// neither `.` nor `..`.
fn is_component(bytes: &[u8]) -> bool {
    (1..=255).contains(&bytes.len())
        && bytes != b"."
        && bytes != b".."
        && !bytes.iter().any(|byte| *byte == b'/' || *byte == 0)
}

/// Checks acceptance, byte preservation, and repeatability.
///
/// # Errors
///
/// Returns the decoder's error for a refused input.
///
/// # Panics
///
/// Panics if the codec violates a Linux name rule or gives a different
/// result for the same input.
#[track_caller]
pub(super) fn assert_codec(bytes: &[u8]) -> Result<(), NameError> {
    let decoded = linux::decode(bytes);
    assert_eq!(
        linux::decode(bytes),
        decoded,
        "the same bytes decoded differently"
    );
    match decoded {
        Ok(name) => {
            assert!(is_component(bytes), "accepted {bytes:?}");
            assert_eq!(name.as_bytes(), bytes);
            assert_eq!(linux::encode(&name), bytes);
            Ok(())
        }
        Err(error) => {
            assert!(!is_component(bytes), "refused {bytes:?}");
            Err(error)
        }
    }
}
