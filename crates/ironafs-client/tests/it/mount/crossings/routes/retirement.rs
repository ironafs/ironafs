// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! File-call failures and retained route retirement.

use super::*;

#[test]
fn file_failure_keeps_pair_only_on_matched_abort() {
    for single in [true, false] {
        for hit in [false, true] {
            for fault in ["abort", "bad reply", "loss"] {
                let rig = Rig::new();
                let account = Account::new(ROOM);
                let mut service = owner(&rig, &account);
                let mut mount = trial_for(&rig, &mut service, single);
                let base = account.reserved();
                fill(&rig, &mut mount);
                if !single {
                    edge(&rig, true);
                    entry(lookup(&rig, &mut mount, ROOT));
                    finish(&mut mount, HeldReply::Answer, ACCEPTED);
                }
                if hit {
                    rig.script.would_block();
                } else {
                    rig.time.advance(Duration::from_secs(28));
                    rig.location(&rig.frames.replies[0], Some(&rig.frames.replies[1]));
                }
                let before = rig.calls().len();
                match fault {
                    "abort" => rig.abort(-1),
                    "bad reply" => rig.fs(&[0; 4]),
                    _ => {
                        let time = rig.time.clone();
                        rig.script
                            .after_queued_reads(move || time.advance(Duration::from_secs(20)));
                    }
                }
                refused(
                    attributes(&rig, &mut mount),
                    if fault == "loss" {
                        VfsError::TimedOut
                    } else {
                        VfsError::Protocol
                    },
                );
                assert_eq!(
                    &rig.calls()[before..],
                    if hit { &[132][..] } else { &[527, 533, 132] }
                );
                let kept = fault == "abort";
                assert_eq!(
                    account.reserved(),
                    base + FRESH_HELD
                        + if kept {
                            240 * if single { 1 } else { 2 }
                        } else {
                            0
                        },
                    "{fault}, hit={hit}, single={single}"
                );
                let checked = mount.check(HeldReply::Answer);
                mount.settle(if checked.is_ok() {
                    ACCEPTED
                } else {
                    SettledReply::NotAccepted
                });
                assert!(!mount.end());
                let before = rig.calls().len();
                if kept {
                    warm(&rig);
                    attributes(&rig, &mut mount).outcome.unwrap();
                    finish(&mut mount, HeldReply::Answer, ACCEPTED);
                    assert_eq!(&rig.calls()[before..], [132]);
                } else {
                    rig.fs_connection.set(rig.fs_connection.get() + 4);
                    rig.fs_call.set(0);
                    fill(&rig, &mut mount);
                    assert_eq!(&rig.calls()[before..], [527, 533, 132]);
                    if !single {
                        let before = rig.calls().len();
                        edge(&rig, true);
                        entry(lookup(&rig, &mut mount, ROOT));
                        finish(&mut mount, HeldReply::Answer, ACCEPTED);
                        assert_eq!(
                            &rig.calls()[before..],
                            [132, 65537, 132, 65537, 527, 533, 132]
                        );
                    }
                }
            }
        }
    }
}
