// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Kept-route identity comparisons and handle-local cookies.

use super::*;
use ironafs_time::Watch;

use crate::script::Sample;

pub(super) fn directory_cookie(
    rig: &Rig,
    mount: &mut Runner<'_, '_>,
    handle: &HandleCap,
    node: NodeId,
) -> Cookie {
    let root = node == ROOT;
    let (status, data) = rig.directory(if root { 21 } else { 31 });
    if root {
        rig.script.would_block();
    } else {
        edge(rig, false);
    }
    rig.fs(&status);
    rig.fs(&data);
    accept_cookie(rig, mount, handle, node)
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
            queue_holder(&rig, TARGET);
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
                rig.abort_location();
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
        let cookie = directory_cookie(&rig, &mut mount, &old, node);

        rig.time.advance(Duration::from_secs(28));
        rig.location(&rig.frames.replies[0], Some(&rig.frames.replies[1]));
        queue_holder(&rig, TARGET);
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
        queue_holder(&rig, TARGET);
        refused(rig.page(&mut mount, &old, node, cookie), VfsError::Stale);
        assert_eq!(&rig.calls()[before..], [132, 65537, 132, 65537]);
        assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
        mount.settle(SettledReply::NotAccepted);
        assert!(!mount.end());

        let before = rig.calls().len();
        matrix::assert_finished(&rig, &mut mount, &old, node, Some(cookie));

        edge(&rig, false);
        rig.fs(&rig.directory(31).0);
        rig.information(&mut mount, &sibling, current)
            .outcome
            .unwrap();
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(&rig.calls()[before..], [132, 65537, 132, 65537, 132, 132]);
    }
}

#[test]
fn ordinary_crossed_prefix_finishes_the_handle_on_a_changed_entry() {
    for sample in 1..=6 {
        crossed_prefix_at_entry((false, false), sample, EntryAtLoss::Changed);
    }
}

#[test]
fn routes_crossed_prefix_finishes_the_handle_on_a_changed_entry() {
    for borrowed in [false, true] {
        for sample in 1..=10 {
            crossed_prefix_at_entry((true, borrowed), sample, EntryAtLoss::Changed);
        }
    }
}

#[test]
fn crossed_prefix_keeps_the_handle_on_an_unchanged_entry() {
    for (routes, borrowed) in [(false, false), (true, false), (true, true)] {
        for sample in 1..=if routes { 10 } else { 6 } {
            crossed_prefix_at_entry((routes, borrowed), sample, EntryAtLoss::Unchanged);
        }
    }
}

#[test]
fn expired_entry_ticket_cannot_finish_the_handle() {
    for sample in 6..=10 {
        crossed_prefix_at_entry((true, false), sample, EntryAtLoss::Expired);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EntryAtLoss {
    Changed,
    Unchanged,
    Expired,
}

fn crossed_prefix_at_entry((routes, borrowed): (bool, bool), sample: usize, case: EntryAtLoss) {
    let rig = Rig::new();
    let account = Account::new(ROOM);
    let mut service = owner(&rig, &account);
    let mut mount = if routes {
        trial_for(&rig, &mut service, false)
    } else {
        qualified_start(&rig);
        start(&rig, &mut service).unwrap()
    };
    let second = second_entry(&rig, VOLUME + 2);
    let (status, data) = rig.directory(31);
    let (node, handle, cookie) =
        second_directory_cookie(&rig, &mut mount, routes, &second, (&status, &data));

    if routes {
        rig.time.advance(Duration::from_secs(28));
    }
    if borrowed {
        // Only the binding is renewed. The target needs a fresh entry
        // while the earlier borrowed binding comes to its end.
        fill(&rig, &mut mount);
        rig.time.advance(Duration::from_secs(27));
        rig.script.would_block();
        queue_holder(&rig, TARGET);
    } else {
        queue_selection(&rig);
    }
    let mut reply = second.clone();
    if case != EntryAtLoss::Unchanged {
        patch(&mut reply, 996, VOLUME + 7);
    }
    rig.queue_location(&reply, None);
    let (seconds, error) = match (case, borrowed) {
        (EntryAtLoss::Expired, _) => (20, VfsError::TimedOut),
        (_, true) => (3, VfsError::Stale),
        (_, false) => (1, VfsError::Stale),
    };
    let fired = advance_after_completed_entry(&rig, sample, Duration::from_secs(seconds));
    let before = rig.calls().len();
    let completion = rig.page(&mut mount, &handle, node, cookie);
    assert_eq!(
        completion.outcome.unwrap_err(),
        error,
        "{case:?} at sample {sample}"
    );
    assert!(
        fired.is_set(),
        "routes={routes}, borrowed={borrowed}, sample={sample}"
    );
    let prefix = [527, 533, 132, 65537, 132, 65537, 527];
    assert_eq!(
        &rig.calls()[before..],
        &prefix[if borrowed { 2 } else { 0 }..],
        "routes={routes}, borrowed={borrowed}, sample={sample}, {case:?}"
    );
    rig.time.clear();
    // If the selecting edge was part of the held proof, its crossed ticket
    // makes the driver write its Stale replacement instead.
    if case == EntryAtLoss::Expired
        || routes && !borrowed && sample == 10 && case == EntryAtLoss::Changed
    {
        assert_eq!(mount.check(HeldReply::Answer), Err(error));
        mount.settle(SettledReply::NotAccepted);
        assert!(!mount.end());
    } else {
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }

    let before = rig.calls().len();
    if routes && !borrowed {
        edge(&rig, true);
    } else {
        queue_edge(&rig, &second);
    }
    rig.fs(&status);
    rig.fs(&data);
    if case == EntryAtLoss::Changed {
        refused(rig.page(&mut mount, &handle, node, cookie), VfsError::Stale);
        assert_eq!(
            rig.calls().len(),
            before,
            "routes={routes}, sample={sample}"
        );
    } else {
        assert_eq!(
            listing(rig.page(&mut mount, &handle, node, cookie)).entries(),
            []
        );
        let recovery = [527, 533, 132, 65537, 132, 65537, 527, 533, 132, 132, 65537];
        assert_eq!(
            &rig.calls()[before..],
            &recovery[if routes && !borrowed { 2 } else { 0 }..]
        );
    }
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    drop(mount);
    let gaps = 1 + u64::from(routes) + u64::from(borrowed);
    assert_eq!(
        service.suspect_count(),
        gaps + u64::from(case == EntryAtLoss::Changed),
        "{case:?} at sample {sample}"
    );
}

fn second_directory_cookie(
    rig: &Rig,
    mount: &mut Runner<'_, '_>,
    routes: bool,
    second: &[u8],
    (status, data): (&[u8], &[u8]),
) -> (NodeId, HandleCap, Cookie) {
    let node = crossed(rig, mount);
    let handle = if routes {
        edge(rig, false);
        rig.fs(status);
        rig.open_prepared_directory(mount, node)
    } else {
        directory_open(rig, mount, node)
    };
    let cookie = if routes {
        directory_cookie(rig, mount, &handle, node)
    } else {
        queue_edge(rig, second);
        rig.fs(status);
        rig.fs(data);
        accept_cookie(rig, mount, &handle, node)
    };
    (node, handle, cookie)
}

fn advance_after_completed_entry(rig: &Rig, sample: usize, delay: Duration) -> Arc<Flag> {
    let time = rig.time.clone();
    let fired = Arc::new(Flag::default());
    let effect = fired.clone();
    // Sample zero stamps the datagram before dispatch. Start the loss
    // one sample later, after completion, and cover the ACK brackets.
    rig.script
        .before_read(rig.script.reads() + rig.script.unread(), move || {
            time.scripted(
                core::iter::repeat_with(|| Sample::Advance(Duration::ZERO))
                    .take(sample)
                    .chain([Sample::Fire(delay, effect)]),
            );
        });
    fired
}
