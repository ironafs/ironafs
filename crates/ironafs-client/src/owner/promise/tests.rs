// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The ordinary client test target has no promise factory.

use crate::owner::listing::prepared::TrialFixture;

#[test]
fn an_ordinary_owner_starts_without_scripted_promises() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    assert!(owner.model_promises.is_none());
    owner.test_supply_promises(|_| None, Vec::new());
    assert!(owner.model_promises.as_ref().unwrap().replies.is_empty());
}
