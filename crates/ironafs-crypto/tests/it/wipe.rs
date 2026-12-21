// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The production eraser on live, synthetic integration-test buffers.

use ironafs_crypto::opaque_reference_hmac::{KEY_LEN, Key, Wipe};
use ironafs_test_support::wipe::{Scope, check};

#[test]
fn production_wipe_clears_nonzero_slices_for_the_checking_wiper() {
    let scope = Scope::checking(3, ironafs_os::wipe).unwrap();
    let mut bytes = [0xa5; 66];
    for (ordinal, len) in [8, 32, 64].into_iter().enumerate() {
        bytes.fill(0xa5);
        check(&mut bytes[1..=len]);
        assert_eq!(scope.count(), Ok(ordinal + 1));
        assert!(
            bytes[1..=len].iter().all(|&byte| byte == 0),
            "wipe {ordinal}"
        );
        assert_eq!(bytes[0], 0xa5);
        assert_eq!(bytes[len + 1], 0xa5);
    }
    let report = scope.report().unwrap();
    assert_eq!(
        report
            .events
            .iter()
            .map(|event| event.length)
            .collect::<Vec<_>>(),
        [8, 32, 64]
    );
    assert_eq!(report.nonzero, []);
}

#[test]
fn production_wipe_can_be_supplied_directly_at_key_handover() {
    let mut bytes = [0x5a; KEY_LEN];
    let _key = Key::new(&mut bytes, Wipe::new(ironafs_os::wipe)).unwrap();
    assert_eq!(bytes, [0; KEY_LEN]);
}
