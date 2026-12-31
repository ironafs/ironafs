// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Run stops, clock cutoffs and the original READ deadline.

use super::*;
use ironafs_client::{Io, OwnerStop, WaitMount};
use ironafs_time::ClockKind;
use std::panic::{AssertUnwindSafe, catch_unwind};

#[test]
fn an_owed_reply_uses_the_stop_cause_and_claimed_replies_can_settle() {
    for single in [true, false] {
        for (cause, seconds, claimed, error) in [
            (OwnerStop::Signal, 0, false, Some(VfsError::Interrupted)),
            (OwnerStop::Signal, 20, false, Some(VfsError::TimedOut)),
            (OwnerStop::OwnerRefusal, 0, false, Some(VfsError::Stale)),
            (OwnerStop::Signal, 30, true, None),
            (OwnerStop::Rebind, 0, false, None),
            (OwnerStop::CountExhausted, 0, false, None),
            (OwnerStop::PeriodExhausted, 0, false, None),
            (OwnerStop::NetworkExhausted, 0, false, None),
        ] {
            let rig = Rig::new();
            let account = Account::new(ROOM);
            let mut service = owner(&rig, &account);
            let base = account.reserved();
            let mut mount = trial_for(&rig, &mut service, single);
            let handle = rig.open_directory(&mut mount);
            let before = rig.calls().len();
            warm(&rig);
            rig.information(&mut mount, &handle, ROOT).outcome.unwrap();
            assert_eq!(&rig.calls()[before..], [132]);
            if claimed {
                assert_eq!(mount.check_idle(HeldReply::Answer), Ok(None));
            }
            rig.time.advance(Duration::from_secs(seconds));
            let writes = rig.script.writes().len();
            let stopped = mount.stop(cause, |_| {
                assert_eq!(account.reserved(), base + FRESH);
            });
            assert_eq!(stopped.cause, Some(cause));
            assert_eq!(stopped.error, error);
            assert_eq!(rig.script.writes().len(), writes);
            assert_eq!(
                mount.stop(OwnerStop::Shutdown, |_| panic!("closed twice")),
                stopped
            );
            if claimed {
                mount.settle(ACCEPTED);
                assert!(!mount.settlement_failed());
            }
            assert_eq!(mount.arrive(RequestId(20)).unwrap_err(), VfsError::Stale);
            mount.release(HandleKind::Directory, ROOT, &handle).unwrap();
            drop(mount);
            assert_eq!(account.reserved(), base);
            drop(service);
            assert_eq!(account.reserved(), 0);
        }
    }
}

#[test]
fn kept_routes_use_the_clock_cutoff_at_claim_and_during_pause() {
    for single in [true, false] {
        for (clock, pause, recover) in [
            (ClockKind::Boot, false, false),
            (ClockKind::Awake, false, false),
            (ClockKind::Wall, false, false),
            (ClockKind::Boot, true, false),
            (ClockKind::Awake, true, false),
            (ClockKind::Wall, true, false),
            (ClockKind::Awake, true, true),
        ] {
            let rig = Rig::new();
            let account = Account::new(ROOM);
            let signal = Arc::new(Flag::default());
            let mut service = crossing::sending_owner(rig.owner(), &rig.time, &PanicCutoff)
                .with_idle_service(signal.clone())
                .unwrap()
                .with_safety(&account)
                .unwrap();
            let mut mount = trial_for(&rig, &mut service, single);
            fill(&rig, &mut mount);
            let before = rig.script.writes().len();
            let cutoff = if pause {
                rig.script.push_mount_wait(Ok(WaitMount::Interrupted));
                let time = rig.time.clone();
                rig.time.during_next_clock_wait(move || {
                    time.set_failing(clock, true);
                    if recover {
                        assert!(time.sample().is_err());
                        time.set_failing(clock, false);
                    }
                });
                catch_unwind(AssertUnwindSafe(|| {
                    let _ = mount.idle_step(false);
                }))
            } else {
                warm(&rig);
                attributes(&rig, &mut mount).outcome.unwrap();
                rig.time.set_failing(clock, true);
                signal.fire();
                catch_unwind(AssertUnwindSafe(|| {
                    let _ = mount.check_idle(HeldReply::Answer);
                }))
            };
            assert_eq!(
                *cutoff.unwrap_err().downcast::<SendCutoff>().unwrap(),
                SendCutoff::Clock
            );
            if pause {
                assert_eq!(rig.script.mount_wait_timeouts(), [250]);
                assert_eq!(rig.script.writes().len(), before);
            }
        }
    }
}

#[test]
fn blocked_read_data_keeps_the_device_arrival_deadline() {
    for single in [true, false] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut service = owner(&rig, &account);
        let mut mount = trial_for(&rig, &mut service, single);
        let node = rig.add_file(&mut mount);
        let status = rig.file_status(4);
        let proof = data_body(b"x", &status);
        rig.script.would_block();
        rig.fs(&status);
        rig.fs(&proof);
        let file = rig.open_prepared_file(&mut mount, node);
        rig.script.would_block();
        rig.fs(&status);
        let before = rig.calls().len();
        for result in [Io::Accepted(()), Io::Accepted(()), Io::WouldBlock] {
            rig.script.send_result(result);
        }
        let time = rig.time.clone();
        let io = rig.script.clone();
        let late = data_body(b"data", &status);
        let call = rig.fs_call.get() + 1;
        after_data_send(&rig.script, move || {
            time.advance(Duration::from_millis(100));
            let wire = io.clone();
            after_data_send(&io, move || {
                time.advance(Duration::from_millis(19_901));
                queue_body(&wire, call, endpoint(2), &late);
            });
        });
        let outcome = rig.read(&mut mount, &file, node, 0, 4).outcome;
        assert_eq!(
            outcome.unwrap_err(),
            VfsError::TimedOut,
            "single={single}, calls={:?}, unread={}",
            &rig.calls()[before..],
            rig.script.unread()
        );
        assert_eq!(&rig.calls()[before..], [132, 65537, 65537]);
        assert_eq!(rig.data_requests(before), [(VOLUME, 0, 4); 2]);
        assert_eq!(rig.script.unread(), 1);
    }
}

fn after_data_send(script: &Script, effect: impl FnOnce() + 'static) {
    after_request_send(script, 65_537, effect);
}

pub(super) fn after_request_send(script: &Script, opcode: u32, effect: impl FnOnce() + 'static) {
    let wire = script.clone();
    script.after_next_send(move || {
        let writes = wire.writes();
        let packet = writes.last().unwrap();
        if packet[20] == 1 && packet[28..32] == opcode.to_be_bytes() {
            effect();
        } else {
            after_request_send(&wire, opcode, effect);
        }
    });
}
