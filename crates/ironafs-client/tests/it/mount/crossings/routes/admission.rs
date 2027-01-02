// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Route qualification refusals and selection cleanup.

use super::*;

#[test]
fn only_qualified_complete_entries_leave_a_slot() {
    for single in [true, false] {
        for (offset, value, serves_fresh) in [(996, 0, true), (1008, 0, false), (940, 0x34, false)]
        {
            let rig = Rig::new();
            let account = Account::new(ROOM);
            let mut service = owner(&rig, &account);
            let mut mount = trial_for(&rig, &mut service, single);
            let base = account.reserved();
            let before = rig.calls().len();
            let mut entry = rig.frames.replies[0].clone();
            patch(&mut entry, offset, value);
            rig.location(&entry, serves_fresh.then_some(&rig.frames.replies[1]));
            let calls: &[u32] = if serves_fresh {
                rig.fs(&rig.frames.replies[2]);
                attributes(&rig, &mut mount).outcome.unwrap();
                &[527, 533, 132]
            } else {
                refused(attributes(&rig, &mut mount), VfsError::Offline);
                &[527]
            };
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
            assert_eq!(account.reserved(), base, "{offset}");
            assert_eq!(&rig.calls()[before..], calls);
        }
    }
}

#[test]
fn ended_storage_funds_the_fresh_receipt_even_when_the_new_entry_aborts() {
    for single in [true, false] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut service = owner(&rig, &account);
        let base = account.reserved();
        let mut mount = trial_for(&rig, &mut service, single);
        fill(&rig, &mut mount);
        assert_eq!(account.reserved(), base + 240);
        let request = ironafs_proto::vl::Lookup::new(
            rig.frames.name,
            rig.frames.name,
            ironafs_proto::vl::Version::ReadWrite,
        )
        .unwrap()
        .encode()
        .unwrap()
        .len();
        let pressure = account
            .reserve(ROOM - base - FRESH - 240 - request)
            .unwrap();
        assert_eq!(ROOM - account.reserved(), FRESH + request);
        rig.time.advance(Duration::from_secs(30));
        rig.script.would_block();
        rig.abort_location();
        let before = rig.calls().len();
        refused(attributes(&rig, &mut mount), VfsError::Protocol);
        assert_eq!(&rig.calls()[before..], [527]);
        assert_eq!(account.reserved(), ROOM - 240 - request);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        drop(pressure);
        assert_eq!(account.reserved(), base);
    }
}
