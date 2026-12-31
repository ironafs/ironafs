// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Kept-route identity comparisons and handle-local cookies.

use super::*;

pub(super) fn directory_cookie(
    rig: &Rig,
    mount: &mut Runner<'_, '_>,
    handle: &HandleCap,
    node: NodeId,
) -> Cookie {
    let (status, data) = rig.directory(if node == ROOT { 21 } else { 31 });
    rig.script.would_block();
    rig.fs(&status);
    rig.fs(&data);
    let page = listing(rig.page(mount, handle, node, Cookie::START));
    let cookie = page.entries().last().unwrap().next;
    finish(
        mount,
        HeldReply::Answer,
        SettledReply::Accepted {
            entries: page.entries().len(),
        },
    );
    cookie
}

#[test]
fn known_ids_and_site_uuid_refuse_before_address_resolution() {
    for (single, binding, offset, value) in [
        (true, true, 992, VOLUME + 7),
        (false, true, 992, VOLUME + 7),
        (false, false, 992, VOLUME),
        (false, false, 264, VOLUME + 7),
    ] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut service = owner(&rig, &account);
        let mut mount = trial_for(&rig, &mut service, single);
        if !binding {
            fill(&rig, &mut mount);
        }
        let before = rig.calls().len();
        let mut entry = if binding {
            rig.frames.replies[0].clone()
        } else {
            second_entry(&rig, VOLUME + 2)
        };
        patch(&mut entry, offset, value);
        if offset == 992 {
            patch(&mut entry, 1008, 0);
        }
        if binding {
            rig.location(&entry, None);
            refused(attributes(&rig, &mut mount), VfsError::Stale);
            assert_eq!(&rig.calls()[before..], [527]);
        } else {
            rig.script.would_block();
            replay::queue_holder(&rig, TARGET);
            rig.queue_location(&entry, None);
            refused(lookup(&rig, &mut mount, ROOT), VfsError::Stale);
            assert_eq!(&rig.calls()[before..], [132, 65537, 132, 65537, 527]);
        }
    }
}

#[test]
fn no_entry_evidence_does_not_finish_the_open() {
    for single in [true, false] {
        for malformed in [false, true] {
            let rig = Rig::new();
            let account = Account::new(ROOM);
            let mut service = owner(&rig, &account);
            let mut mount = trial_for(&rig, &mut service, single);
            let handle = rig.open_directory(&mut mount);
            let cookie = directory_cookie(&rig, &mut mount, &handle, ROOT);
            rig.time.advance(Duration::from_secs(28));
            rig.script.would_block();
            if malformed {
                rig.queue_location(&[0; 4], None);
            } else {
                admission::abort_location(&rig);
            }
            let before = rig.calls().len();
            refused(
                rig.page(&mut mount, &handle, ROOT, cookie),
                VfsError::Protocol,
            );
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
            assert_eq!(&rig.calls()[before..], [527]);
            if malformed {
                rig.vl_connection.set(12);
                rig.vl_call.set(0);
            }
            let (status, data) = rig.directory(21);
            rig.queue(&[&status, &data]);
            listing(rig.page(&mut mount, &handle, ROOT, cookie));
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
            assert_eq!(&rig.calls()[before + 1..], [527, 533, 132, 65537]);
        }
    }
}

#[test]
fn second_name_hit_finishes_only_the_open_with_old_values() {
    for field in [992, 996] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut service = owner(&rig, &account);
        let mut mount = trial_for(&rig, &mut service, false);
        fill(&rig, &mut mount);
        edge(&rig, true);
        let node = entry(lookup(&rig, &mut mount, ROOT));
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        edge(&rig, false);
        rig.fs(&rig.directory(31).0);
        let old = rig.open_prepared_directory(&mut mount, node);
        rig.script.would_block();
        replay::queue_holder(&rig, TARGET);
        rig.fs(&rig.directory(31).0);
        rig.fs(&rig.directory(31).0);
        rig.fs(&rig.directory(31).1);
        let page = listing(rig.page(&mut mount, &old, node, Cookie::START));
        let cookie = page.entries().last().unwrap().next;
        finish(
            &mut mount,
            HeldReply::Answer,
            SettledReply::Accepted {
                entries: page.entries().len(),
            },
        );

        rig.time.advance(Duration::from_secs(28));
        rig.location(&rig.frames.replies[0], Some(&rig.frames.replies[1]));
        replay::queue_holder(&rig, TARGET);
        let mut changed = second_entry(&rig, VOLUME + 2);
        patch(&mut changed, field, VOLUME + 7);
        rig.queue_location(&changed, Some(&rig.frames.replies[1]));
        rig.fs(&rig.directory(31).0);
        let current = entry(lookup(&rig, &mut mount, ROOT));
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        edge(&rig, false);
        rig.fs(&rig.directory(31).0);
        let sibling = rig.open_prepared_directory(&mut mount, current);

        let before = rig.calls().len();
        rig.script.would_block();
        replay::queue_holder(&rig, TARGET);
        refused(rig.page(&mut mount, &old, node, cookie), VfsError::Stale);
        assert_eq!(&rig.calls()[before..], [132, 65537, 132, 65537]);
        assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
        mount.settle(SettledReply::NotAccepted);
        assert!(!mount.end());

        let before = rig.calls().len();
        refused(rig.page(&mut mount, &old, node, cookie), VfsError::Stale);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(rig.calls().len(), before);
        assert_eq!(
            (
                rig.page(&mut mount, &old, node, Cookie::START)
                    .outcome
                    .err(),
                rig.calls().len()
            ),
            (Some(VfsError::Stale), before),
            "finished handle refuses START without a call",
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);

        edge(&rig, false);
        rig.fs(&rig.directory(31).0);
        rig.information(&mut mount, &sibling, current)
            .outcome
            .unwrap();
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(&rig.calls()[before..], [132, 65537, 132, 65537, 132, 132]);
    }
}
