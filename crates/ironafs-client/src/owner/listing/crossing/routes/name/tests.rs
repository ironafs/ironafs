// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded storage and veto state for held components.

use ironafs_vfs::MAX_NAME_BYTES;

use super::KeptName;

#[test]
fn a_kept_component_uses_inline_storage() {
    fn field_size<T>(_: fn(&KeptName) -> &T) -> usize {
        size_of::<T>()
    }
    assert_eq!(field_size(|kept| &kept.name), MAX_NAME_BYTES);
    let fixture = crate::owner::prepared::TrialFixture::new();
    assert!(!fixture.trial_owner().test_kept_parent_vetoed());
}
