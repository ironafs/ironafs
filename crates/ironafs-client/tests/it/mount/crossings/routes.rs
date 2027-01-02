// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use ironafs_budget::Account;

use super::super::idle::root_attributes as attributes;
use crossing::{FRESH, NAMES, ROOM, RX_LIVE_SLOT};

mod admission;
mod fences;
mod identity;
mod lifecycle;
mod replay;
mod retirement;
mod single;

fn owner<'a>(rig: &'a Rig, account: &'a Account) -> Owner<'a, Script> {
    crossing::trial_owner(rig.owner(), &rig.time, account, &UnexpectedCutoff)
}

fn trial<'a, 'r>(rig: &'r Rig, owner: &'a mut Owner<'r, Script>) -> Runner<'a, 'r> {
    trial_for(rig, owner, false)
}

fn trial_for<'a, 'r>(
    rig: &'r Rig,
    owner: &'a mut Owner<'r, Script>,
    single: bool,
) -> Runner<'a, 'r> {
    if single {
        rig.queue(&[&rig.frames.replies[2]]);
    } else {
        qualified_start(rig);
    }
    configured(rig, owner, if single { &NAMES[..1] } else { NAMES }).unwrap()
}

fn configured<'a, 'r>(
    rig: &'r Rig,
    owner: &'a mut Owner<'r, Script>,
    names: &'static [&'static str],
) -> Result<Runner<'a, 'r>, VfsError> {
    MountRunner::start_routes(
        owner,
        crossing::trial_config(rig.frames.name, BINDING),
        names,
        (17, 11),
        Mint::new(),
        &rig.cap_draw,
        Arc::new(Flag::default()),
    )
}

fn warm(rig: &Rig) {
    rig.script.would_block();
    rig.fs(&rig.frames.replies[2]);
}

// Refresh empty-receive evidence while the final file reply is still pending.
fn receive_before_end(rig: &Rig, end: u64) {
    let mut at = rig.time.sample().unwrap().boot.as_nanos();
    while at < end - 500_000_000 {
        at = (at + 500_000_000).min(end - 500_000_000);
        let time = rig.time.clone();
        rig.script.after_queued_reads(move || {
            time.advance(Duration::from_nanos(
                at - time.sample().unwrap().boot.as_nanos(),
            ));
        });
        rig.script.would_block();
        rig.script.would_block();
    }
}

fn claim_at(rig: &Rig, mount: &mut Runner<'_, '_>, at: u64, expected: Result<(), VfsError>) {
    let time = rig.time.clone();
    rig.script.after_queued_reads(move || {
        let delay = Duration::from_nanos(at - time.sample().unwrap().boot.as_nanos());
        // The empty receive's post sample and the last drain check stay live.
        time.samples([Some(Duration::ZERO), Some(Duration::ZERO), Some(delay)]);
    });
    assert_eq!(mount.check(HeldReply::Answer), expected, "claim at {at}");
}

#[test]
fn cold_then_borrow_then_drop_before_end() {
    for single in [true, false] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut owner = owner(&rig, &account);
        let fixed = account.reserved();
        let mut mount = trial_for(&rig, &mut owner, single);
        let before = fixed + 2 * RX_LIVE_SLOT;
        assert_eq!(account.reserved(), before);
        rig.queue(&[&rig.frames.replies[2]]);
        attributes(&rig, &mut mount).outcome.unwrap();
        assert_eq!(account.reserved(), before + FRESH + 240);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(account.reserved(), before + 240);
        warm(&rig);
        attributes(&rig, &mut mount).outcome.unwrap();
        let mut expected = if single {
            vec![527, 533, 132]
        } else {
            vec![527, 533, 527, 533, 132, 132]
        };
        expected.extend([527, 533, 132, 132]);
        assert_eq!(rig.calls(), expected);
        assert_eq!(mount.check(HeldReply::Answer), Ok(()));
        drop(mount);
        assert_eq!(account.reserved(), before);
        drop(owner);
        assert_eq!(account.reserved(), 0);
    }
}

#[test]
fn geometry_and_reader_precede_io() {
    for bad in 0..14 {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut owner = owner(&rig, &account);
        let mut cfg = crossing::trial_config(rig.frames.name, BINDING);
        let mut names = NAMES;
        match bad {
            0 => names = &[],
            11 => names = &["vol.only1", "vol.only2", "vol.only3"],
            12 => {
                cfg.volume = b"bad/name";
                names = &["bad/name"];
            }
            13 => names = &["vol.only2"],
            1 => cfg.file_addresses = &FILE_ADDRESSES,
            2 => cfg.context = ContextId(2),
            3 => cfg.generation = CredentialGeneration(2),
            4 => names = &["different", "vol.only2"],
            5 => cfg.file_addresses = &[NEXT_ADDRESS],
            6 => names = &["vol.only1", "vol.only1"],
            7 => names = &["vol.only1", "bad name"],
            8 => {
                owner = rig
                    .owner()
                    .with_idle_service(Arc::new(Flag::default()))
                    .unwrap()
                    .with_safety(&account)
                    .unwrap();
            }
            9 => {
                owner = rig
                    .limited_owner(&UnexpectedCutoff)
                    .with_safety(&account)
                    .unwrap();
            }
            _ => {
                owner = rig
                    .limited_owner(&UnexpectedCutoff)
                    .with_idle_service(Arc::new(Flag::default()))
                    .unwrap();
            }
        }
        let result = MountRunner::start_routes(
            &mut owner,
            cfg,
            names,
            (17, 11),
            Mint::new(),
            &rig.cap_draw,
            Arc::new(Flag::default()),
        );
        assert!(result.is_err());
        assert_eq!(rig.script.writes().len(), 0);
        assert_eq!(rig.script.reads(), 0);
    }
}

fn fill(rig: &Rig, mount: &mut Runner<'_, '_>) {
    rig.queue(&[&rig.frames.replies[2]]);
    attributes(rig, mount).outcome.unwrap();
    finish(mount, HeldReply::Answer, ACCEPTED);
}

fn edge(rig: &Rig, fresh_second: bool) {
    rig.script.would_block();
    queue_holder(rig, TARGET);
    if fresh_second {
        rig.queue_location(&second_entry(rig, VOLUME + 2), Some(&rig.frames.replies[1]));
    }
    rig.fs(&rig.directory(31).0);
}

#[test]
fn binding_hit_second_miss_then_two_hits_and_replay() {
    let rig = Rig::new();
    let account = Account::new(ROOM);
    let mut owner = owner(&rig, &account);
    let base = account.reserved() + 2 * RX_LIVE_SLOT;
    let mut mount = trial(&rig, &mut owner);
    fill(&rig, &mut mount);
    edge(&rig, true);
    let node = entry(lookup(&rig, &mut mount, ROOT));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(account.reserved(), base + 480);
    assert_eq!(&rig.calls()[9..], [132, 65537, 132, 65537, 527, 533, 132]);
    edge(&rig, false);
    assert_eq!(entry(lookup(&rig, &mut mount, ROOT)), node);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    edge(&rig, false);
    rig.fs(&rig.directory(31).0);
    let (env, caller) = rig.caller(&mut mount);
    mount
        .answer(
            &env,
            MountRequest::GetAttributes {
                caller: &caller,
                node,
            },
        )
        .outcome
        .unwrap();
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(
        &rig.calls()[16..],
        [
            132, 65537, 132, 65537, 132, 132, 65537, 132, 65537, 132, 132
        ]
    );
    rig.script.would_block();
    rig.fs(&[0; 4]);
    refused(attributes(&rig, &mut mount), VfsError::Protocol);
    assert_eq!(account.reserved(), base + FRESH);
}

#[test]
fn expiry_on_handoff_or_wait_cancels_and_retires() {
    for single in [true, false] {
        for wait in [false, true] {
            let rig = Rig::new();
            let account = Account::new(ROOM);
            let mut owner = owner(&rig, &account);
            let base = account.reserved() + 2 * RX_LIVE_SLOT;
            let mut mount = trial_for(&rig, &mut owner, single);
            fill(&rig, &mut mount);
            let before = rig.calls().len();
            rig.time.advance(Duration::from_secs(27));
            let time = rig.time.clone();
            let expire = move || time.advance(Duration::from_secs(3));
            if wait {
                rig.time.during_next_clock_wait(expire);
            } else {
                rig.script.after_next_send(expire);
            }
            refused(attributes(&rig, &mut mount), VfsError::Stale);
            assert_eq!(&rig.calls()[before..], [132]);
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
            assert_eq!(account.reserved(), base);
        }
    }
}

#[test]
fn expiry_at_claim_and_original_deadline() {
    for single in [true, false] {
        for offset in [-1_i64, 0, 1, 17_000_000_000] {
            let rig = Rig::new();
            let account = Account::new(ROOM);
            let mut owner = owner(&rig, &account);
            let mut mount = trial_for(&rig, &mut owner, single);
            fill(&rig, &mut mount);
            let before = rig.calls().len();
            rig.time.advance(Duration::from_secs(27));
            rig.script.would_block();
            receive_before_end(&rig, 30_000_000_000);
            rig.fs(&rig.frames.replies[2]);
            attributes(&rig, &mut mount).outcome.unwrap();
            assert_eq!(&rig.calls()[before..], [132]);
            let expected = match offset {
                -1 => Ok(()),
                17_000_000_000 => Err(VfsError::TimedOut),
                _ => Err(VfsError::Stale),
            };
            claim_at(
                &rig,
                &mut mount,
                30_000_000_000_u64.checked_add_signed(offset).unwrap(),
                expected,
            );
            mount.settle(if expected.is_ok() {
                ACCEPTED
            } else {
                SettledReply::NotAccepted
            });
            assert!(!mount.end());
        }
    }
}

#[test]
fn repeat_rechecks_route_margin() {
    for single in [false, true] {
        for remaining in [49, 50] {
            let rig = Rig::new();
            let account = Account::new(ROOM);
            let mut owner = owner(&rig, &account);
            let mut mount = trial_for(&rig, &mut owner, single);
            fill(&rig, &mut mount);
            let before = rig.calls().len();
            rig.time.advance(Duration::from_secs(27));
            rig.script
                .send_result(ironafs_client::Io::Error(std::io::ErrorKind::Interrupted));
            let time = rig.time.clone();
            rig.script
                .after_next_send(move || time.advance(Duration::from_millis(3000 - remaining)));
            warm(&rig);
            let _ = attributes(&rig, &mut mount);
            let trace = requests_on_wire(&rig.script);
            let attempts = &trace[before..];
            let first = &attempts[0].0;
            assert_eq!(
                (
                    rig.calls().len() - before,
                    attempts
                        .iter()
                        .filter(|(p, _)| p[4..12] == first[4..12])
                        .count()
                ),
                (
                    if remaining == 49 {
                        1
                    } else if single {
                        3
                    } else {
                        2
                    },
                    if remaining == 49 { 1 } else { 2 }
                ),
                "single={single}, {remaining} ms left: {:?}",
                &rig.calls()[before..]
            );
        }
    }
}

#[test]
fn old_starts_keep_their_traces() {
    use ironafs_time::ClockKind::{Awake, Boot};
    for (two, mode, samples, room, clock) in [
        (false, "plain", 103, 0, Awake),
        (true, "plain", 139, 0, Awake),
        (false, "silent", 158, 1_719_296, Boot),
        (true, "silent", 212, 1_719_296, Boot),
        (false, "idle", 189, 1_620_992, Boot),
        (true, "idle", 249, 1_620_992, Boot),
    ] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut owner = match mode {
            "plain" => rig.owner(),
            "silent" => rig
                .limited_owner(&UnexpectedCutoff)
                .with_safety(&account)
                .unwrap(),
            _ => owner(&rig, &account),
        };
        let base = account.reserved();
        rig.time
            .samples(std::iter::repeat_n(Some(Duration::from_nanos(1)), 1024));
        let mut mount = if two {
            qualified_start(&rig);
            start(&rig, &mut owner).unwrap()
        } else {
            rig.mount(&mut owner)
        };
        let handle = rig.open_directory(&mut mount);
        rig.script.would_block();
        rig.queue(&[&rig.directory(21).0]);
        rig.information(&mut mount, &handle, ROOT).outcome.unwrap();
        assert_eq!(
            account.reserved(),
            base + if mode == "plain" { 0 } else { 2 * RX_LIVE_SLOT }
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(mount.release(HandleKind::Directory, ROOT, &handle), Ok(()));
        refused(rig.information(&mut mount, &handle, ROOT), VfsError::Stale);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        drop(mount);
        let fresh = [527, 533, 132];
        let mut expected_calls = if two {
            vec![527, 533, 527, 533, 132, 132]
        } else {
            fresh.to_vec()
        };
        expected_calls.extend(fresh.repeat(2));
        assert_eq!(rig.calls(), expected_calls);
        // Pin the datagram stream and elapsed time with one nanosecond per sample.
        let trace = rig
            .script
            .writes()
            .iter()
            .flatten()
            .fold(0u64, |n, b| n.wrapping_mul(257).wrapping_add(u64::from(*b)));
        assert_eq!(
            trace,
            if two {
                3_338_408_565_613_412_823
            } else {
                4_075_147_154_843_579_762
            }
        );
        assert_eq!(
            rig.time.sample().unwrap().boot.as_nanos(),
            1_000_000_u64 + samples
        );
        assert_eq!(rig.time.last_wait_kind(), Some(clock));
        assert_eq!(base, room);
        assert_eq!(
            account.reserved(),
            base + if mode == "plain" { 0 } else { 2 * RX_LIVE_SLOT }
        );
    }
}

fn page_at(rig: &Rig, mount: &mut Runner<'_, '_>, handle: &HandleCap, ms: u64) {
    rig.time.advance(Duration::from_secs(27));
    let (status, data) = rig.directory(21);
    rig.script.would_block();
    for body in [&status, &data] {
        let time = rig.time.clone();
        rig.script
            .after_queued_reads(move || time.advance(Duration::from_millis(ms / 2 - 2)));
        rig.script.would_block();
        rig.script.would_block();
        rig.fs(body);
    }
    listing(rig.page(mount, handle, ROOT, Cookie::START));
}

#[test]
fn kinds_reserve_a_second_of_the_borrow() {
    for single in [true, false] {
        for (delay, replies, hint) in [
            (1250, true, None),
            (1100, true, Some(NodeKind::File)),
            (1502, false, None),
        ] {
            let rig = Rig::new();
            let account = Account::new(ROOM);
            let mut owner = owner(&rig, &account);
            let mut mount = trial_for(&rig, &mut owner, single);
            let handle = rig.open_directory(&mut mount);
            page_at(&rig, &mut mount, &handle, delay);
            let before = rig.calls().len();
            if replies {
                rig.script.would_block();
                let time = rig.time.clone();
                rig.script
                    .after_queued_reads(move || time.advance(Duration::from_millis(800)));
                rig.fs(&crate::vl_fs::one_reply());
            }
            assert_eq!(mount.directory_kinds(1), Ok(vec![hint]));
            assert_eq!(rig.calls().len(), before + usize::from(replies));
            finish(
                &mut mount,
                HeldReply::Answer,
                SettledReply::Accepted { entries: 1 },
            );
        }
    }
}

#[test]
fn receipt_stage_slot_and_bypass_are_independent() {
    for single in [true, false] {
        for extra in [0, 240, 480] {
            let rig = Rig::new();
            let account = Account::new(ROOM);
            let mut owner = owner(&rig, &account);
            let mut mount = trial_for(&rig, &mut owner, single);
            let base = account.reserved();
            let pressure = account.reserve(ROOM - base - FRESH - extra).unwrap();
            fill(&rig, &mut mount);
            let before = rig.calls().len();
            drop(pressure);
            let slot = if extra == 480 { 240 } else { 0 };
            assert_eq!(account.reserved(), base + slot);
            let pressure = account.reserve(ROOM - base - slot - FRESH + 1).unwrap();
            fill(&rig, &mut mount);
            assert_eq!(&rig.calls()[before..], [527, 533, 132]);
            drop(pressure);
            assert_eq!(account.reserved(), base + slot);
            if slot != 0 {
                warm(&rig);
                attributes(&rig, &mut mount).outcome.unwrap();
                assert_eq!(&rig.calls()[before + 3..], [132]);
            }
        }
    }
}

#[test]
fn no_room_held_on_local_refusal_failed_start_or_stopped_drop() {
    for single in [true, false] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut service = owner(&rig, &account);
        let base = account.reserved() + 2 * RX_LIVE_SLOT;
        let mut mount = trial_for(&rig, &mut service, single);
        let (env, caller) = rig.caller(&mut mount);
        refused(
            mount.answer(
                &env,
                MountRequest::Open {
                    caller: &caller,
                    open: regular_open(NodeId(99)),
                },
            ),
            VfsError::Stale,
        );
        assert_eq!(account.reserved(), base);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        let handle = rig.open_directory(&mut mount);
        rig.script.would_block();
        let (status, data) = rig.directory(21);
        rig.fs(&status);
        rig.fs(&data);
        listing(rig.page(&mut mount, &handle, ROOT, Cookie::START));
        mount.stop(ironafs_client::OwnerStop::Shutdown, |_| {});
        assert_eq!(account.reserved(), base + FRESH);
        drop(mount);
        assert_eq!(account.reserved(), base);

        let other = Rig::new();
        let mut service = owner(&other, &account);
        let base = account.reserved() + 2 * RX_LIVE_SLOT;
        if single {
            other.queue(&[&other.file_status(4)]);
        } else {
            queue_start_locations(&other);
            other.fs(&other.file_status(4));
        }
        assert!(
            configured(
                &other,
                &mut service,
                if single { &NAMES[..1] } else { NAMES }
            )
            .is_err()
        );
        assert_eq!(account.reserved(), base);
    }
}

#[test]
fn deferred_kind_loss_survives_until_replacement_write() {
    for single in [true, false] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut owner = owner(&rig, &account);
        let base = account.reserved() + 2 * RX_LIVE_SLOT;
        let mut mount = trial_for(&rig, &mut owner, single);
        let handle = rig.open_directory(&mut mount);
        page_at(&rig, &mut mount, &handle, 1100);
        assert_eq!(mount.directory_kinds(1), Ok(vec![None]));
        assert_eq!(mount.check(HeldReply::Error), Ok(()));
        assert_eq!(account.reserved(), base + FRESH + 240);
        mount.settle(SettledReply::NotAccepted);
        assert_eq!(account.reserved(), base + FRESH);
        assert!(!mount.end());
        assert_eq!(account.reserved(), base);
    }
}

#[test]
fn open_difference_finishes_one_handle_and_keeps_the_pair() {
    for (single, borrowed, field, usable) in [
        (true, false, 996, true),
        (true, false, 264, true),
        (true, true, 996, true),
        (true, true, 264, true),
        (false, false, 996, true),
        (false, false, 264, true),
        (false, true, 996, true),
        (true, false, 996, false),
        (false, false, 996, false),
    ] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut owner = owner(&rig, &account);
        let mut mount = trial_for(&rig, &mut owner, single);
        let old = rig.open_directory(&mut mount);
        let cookie = identity::directory_cookie(&rig, &mut mount, &old, ROOT);
        rig.time.advance(Duration::from_secs(28));
        let mut changed = rig.frames.replies[0].clone();
        patch(&mut changed, field, VOLUME + 7);
        if !usable {
            patch(&mut changed, 1008, 0);
        }
        let mut addresses = rig.frames.replies[1].clone();
        if field == 264 {
            patch(&mut addresses, 0, VOLUME + 7);
            if borrowed {
                rig.fs_connection.set(rig.fs_connection.get() + 4);
                rig.fs_call.set(0);
            }
        }
        let refresh = rig.calls().len();
        rig.location(&changed, borrowed.then_some(&addresses));
        let sibling = if borrowed {
            rig.fs(&rig.directory(21).0);
            let sibling = rig.open_prepared_directory(&mut mount, ROOT);
            assert_eq!(&rig.calls()[refresh..], [527, 533, 132]);
            Some(sibling)
        } else {
            None
        };
        let before = rig.calls().len();
        refused(rig.page(&mut mount, &old, ROOT, cookie), VfsError::Stale);
        assert_eq!(rig.calls().len(), before + usize::from(!borrowed));
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        matrix::assert_finished(&rig, &mut mount, &old, ROOT, Some(cookie));
        if let Some(sibling) = sibling {
            warm(&rig);
            rig.information(&mut mount, &sibling, ROOT).outcome.unwrap();
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
            assert_eq!(&rig.calls()[before..], [132]);
            let cookie = identity::directory_cookie(&rig, &mut mount, &sibling, ROOT);
            let (status, data) = rig.directory(21);
            rig.script.would_block();
            rig.fs(&status);
            rig.fs(&data);
            assert_eq!(
                listing(rig.page(&mut mount, &sibling, ROOT, cookie)).entries(),
                []
            );
            finish(
                &mut mount,
                HeldReply::Answer,
                SettledReply::Accepted { entries: 0 },
            );
        }
        drop(mount);
        // One socket gap and one identity difference.
        assert_eq!(owner.suspect_count(), 2);
    }
}

#[test]
fn model_768_names_from_measured_operations() {
    let rig = Rig::new();
    let account = Account::new(ROOM);
    let mut owner = owner(&rig, &account);
    let mut mount = trial(&rig, &mut owner);
    model(&rig, &mut mount, false);
}

fn model(rig: &Rig, mount: &mut Runner<'_, '_>, plain: bool) {
    let queue = |bodies: &[&[u8]]| {
        if plain {
            rig.queue(bodies);
        } else {
            rig.script.would_block();
            for body in bodies {
                rig.fs(body);
            }
        }
    };
    let mut previous = rig.calls().len();
    let mut count = || {
        let n = rig.calls().len();
        let delta = n - previous;
        previous = n;
        delta
    };
    let node = rig.add_file(mount);
    let cold = count();
    let (status, data) = rig.directory(21);
    queue(&[&status, &data, &rig.file_status(4)]);
    entry(lookup(rig, mount, ROOT));
    finish(mount, HeldReply::Answer, ACCEPTED);
    let lookup = count();
    queue(&[&status]);
    let handle = rig.open_prepared_directory(mount, ROOT);
    let stat = count();
    queue(&[&status, &data]);
    listing(rig.page(mount, &handle, ROOT, Cookie::START));
    let page = count();
    rig.script.would_block();
    rig.fs(&crate::vl_fs::one_reply());
    assert_eq!(mount.directory_kinds(1), Ok(vec![Some(NodeKind::File)]));
    finish(
        mount,
        HeldReply::Answer,
        SettledReply::Accepted { entries: 1 },
    );
    let kinds = count();
    let repeat = 1543 * lookup + 771 * stat + 7 * page + 24 * kinds;
    let listing = (repeat + cold - lookup, repeat);
    assert_eq!(listing, if plain { (10080, 10080) } else { (5440, 5438) });
    for size in [4_u32, 4_500_000] {
        let file = rig.file_status(size);
        let proof = data_body(b"x", &file);
        queue(&[&file, &proof]);
        let handle = rig.open_prepared_file(mount, node);
        let open = count();
        let read = |mount: &mut Runner<'_, '_>, offset| {
            rig.read(mount, &handle, node, offset, 4096)
                .outcome
                .unwrap();
            finish(mount, HeldReply::Answer, ACCEPTED);
        };
        queue(&[&file, &data_body(&vec![0; size.min(4096) as usize], &file)]);
        read(mount, 0);
        let data = count();
        queue(&[&file, &proof]);
        read(mount, u64::from(size));
        let eof = count();
        let files = if size == 4 { 64 } else { 1 };
        let repeat = files * (2 * lookup + open + size.div_ceil(4096) as usize * data + eof);
        let expected = match (plain, files) {
            (true, 64) => (1408, 1408),
            (true, _) => (4414, 4414),
            (false, 64) => (770, 768),
            (false, _) => (2210, 2208),
        };
        assert_eq!((repeat + cold - lookup, repeat), expected);
    }
}

// Move the clock inside the selected hand-off, before the socket's post sample.
fn expire_on(rig: &Rig, opcode: u32, ordinal: usize) {
    let time = rig.time.clone();
    after_request_send(&rig.script, opcode, ordinal, move || {
        time.advance(Duration::from_secs(3));
    });
}

fn after_request_send(
    script: &Script,
    opcode: u32,
    ordinal: usize,
    effect: impl FnOnce() + 'static,
) {
    let wire = script.clone();
    script.after_next_send(move || {
        let writes = wire.writes();
        let packet = writes.last().unwrap();
        let hit = packet[20] == 1 && packet[28..32] == opcode.to_be_bytes();
        if hit && ordinal == 1 {
            effect();
        } else {
            after_request_send(&wire, opcode, ordinal - usize::from(hit), effect);
        }
    });
}

#[test]
fn every_later_chunk_and_target_location_call_observes_the_end() {
    for single in [true, false] {
        for chunk in 2..=4 {
            let rig = Rig::new();
            let account = Account::new(ROOM);
            let mut owner = owner(&rig, &account);
            let mut mount = trial_for(&rig, &mut owner, single);
            let base = account.reserved();
            let node = rig.add_file(&mut mount);
            let status = rig.file_status(1_310_720);
            rig.script.would_block();
            rig.fs(&status);
            rig.fs(&data_body(b"x", &status));
            let file = rig.open_prepared_file(&mut mount, node);
            rig.time.advance(Duration::from_secs(27));
            let before = rig.calls().len();
            rig.script.would_block();
            rig.fs(&status);
            for _ in 1..chunk {
                rig.fs(&data_body(&vec![0; BLOCK], &status));
            }
            expire_on(&rig, 65_537, chunk);
            refused(
                rig.read(&mut mount, &file, node, 17, 1_048_576),
                VfsError::Stale,
            );
            assert_eq!(rig.calls().len() - before, chunk + 1);
            assert_eq!(account.reserved(), base + FRESH);
        }
    }
    for call in [527, 533] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut owner = owner(&rig, &account);
        let mut mount = trial(&rig, &mut owner);
        fill(&rig, &mut mount);
        rig.time.advance(Duration::from_secs(27));
        edge(&rig, true);
        expire_on(&rig, call, 1);
        refused(lookup(&rig, &mut mount, ROOT), VfsError::Stale);
        assert_eq!(rig.calls().last(), Some(&call));
    }
}

#[test]
fn earliest_of_two_borrows_wins_in_both_orders() {
    for (renew, offset) in [false, true]
        .into_iter()
        .flat_map(|renew| [-1_i64, 0, 1].map(|offset| (renew, Some(offset))))
        .chain([(true, None)])
    {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut owner = owner(&rig, &account);
        let mut mount = trial(&rig, &mut owner);
        fill(&rig, &mut mount);
        rig.time.advance(Duration::from_secs(5));
        edge(&rig, true);
        entry(lookup(&rig, &mut mount, ROOT));
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        rig.time
            .advance(Duration::from_secs(if renew { 23 } else { 22 }));
        if renew {
            fill(&rig, &mut mount);
        }
        let end = if renew {
            35_000_000_000
        } else {
            30_000_000_000
        };
        if offset.is_none() {
            // Align the blocked attempts so one reaches 34.5 s.
            rig.time.advance(Duration::from_millis(2_500));
        }
        let before = rig.calls().len();
        rig.script.would_block();
        queue_holder(&rig, TARGET);
        if let Some(offset) = offset {
            receive_before_end(&rig, end);
            rig.fs(&rig.directory(31).0);
            entry(lookup(&rig, &mut mount, ROOT));
            claim_at(
                &rig,
                &mut mount,
                end.checked_add_signed(offset).unwrap(),
                if offset < 0 {
                    Ok(())
                } else {
                    Err(VfsError::Stale)
                },
            );
        } else {
            // Keep refreshing receive evidence while FetchStatus is blocked.
            // Then interrupt an attempt and leave 49 ms on the earlier pair.
            fn interrupt_at_margin(
                io: &Script,
                time: Arc<Time>,
                end: u64,
                interrupted: std::rc::Rc<Cell<Option<usize>>>,
            ) {
                let trace = io.clone();
                io.during_next_send(move || {
                    let now = time.sample().unwrap().boot.as_nanos();
                    if now < end - 500_000_000 {
                        trace.send_result(ironafs_client::Io::WouldBlock);
                        interrupt_at_margin(&trace, time, end, interrupted);
                    } else {
                        trace.send_result(ironafs_client::Io::Error(
                            std::io::ErrorKind::Interrupted,
                        ));
                        let next = trace.clone();
                        trace.after_next_send(move || {
                            interrupted.set(Some(requests_on_wire(&next).len()));
                            time.advance(Duration::from_nanos(end - 49_000_000 - now));
                        });
                    }
                });
            }
            let io = rig.script.clone();
            let time = rig.time.clone();
            let interrupted = std::rc::Rc::new(Cell::new(None));
            let witness = interrupted.clone();
            rig.script
                .before_read(rig.script.reads() + rig.script.unread(), move || {
                    let next = io.clone();
                    // Start blocking only after the mount-text ACK.
                    io.after_next_send(move || interrupt_at_margin(&next, time, end, witness));
                });
            receive_before_end(&rig, end);
            rig.fs(&rig.directory(31).0);
            refused(lookup(&rig, &mut mount, ROOT), VfsError::Stale);
            let calls = rig.calls();
            assert_eq!(
                calls.len(),
                interrupted
                    .get()
                    .expect("interrupted target-root FetchStatus"),
                "retried inside the earlier route's send margin"
            );
            assert_eq!(&calls[before..before + 4], [132, 65537, 132, 65537]);
            assert!(calls[before + 4..].iter().all(|&call| call == 132));
            continue;
        }
        assert_eq!(&rig.calls()[before..], [132, 65537, 132, 65537, 132]);
    }
}

#[test]
fn blocked_entry_does_not_start_the_age_clock() {
    for single in [true, false] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut owner = owner(&rig, &account);
        let mut mount = trial_for(&rig, &mut owner, single);
        let before = rig.calls().len();
        let entry_call = rig.vl_call.get() + 1;
        let file_call = rig.fs_call.get() + 1;
        rig.script.send_result(ironafs_client::Io::WouldBlock);
        let handed = std::rc::Rc::new(Cell::new(None));
        let stamp = handed.clone();
        let time = rig.time.clone();
        let io = rig.script.clone();
        let frames = rig.frames.replies.clone();
        rig.script.after_next_send(move || {
            time.advance(Duration::from_millis(500));
            let send = io.clone();
            io.after_next_send(move || {
                stamp.set(Some(time.sample().unwrap().boot));
                time.advance(Duration::from_millis(300));
                queue_body(&send, entry_call, endpoint(0), &frames[0]);
                let address = send.clone();
                after_request_send(&send, 533, 1, move || {
                    time.advance(Duration::from_millis(200));
                    queue_body(&address, entry_call + 1, endpoint(0), &frames[1]);
                    queue_body(&address, file_call, endpoint(2), &frames[2]);
                });
            });
        });
        let outcome = attributes(&rig, &mut mount).outcome;
        assert!(
            outcome.is_ok(),
            "{outcome:?}, single={single}, sent: {:?}, unread: {}, at: {:?}",
            rig.calls(),
            rig.script.unread(),
            rig.time.sample().unwrap().boot
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        rig.fs_call.set(file_call);
        rig.vl_call.set(entry_call + 1);
        assert_eq!(&rig.calls()[before..], [527, 527, 533, 132]);
        let trace = requests_on_wire(&rig.script);
        assert_eq!(trace[before].0[4..12], trace[before + 1].0[4..12]);
        let handed = handed.get().unwrap().as_nanos();
        let now = rig.time.sample().unwrap().boot.as_nanos();
        rig.time
            .advance(Duration::from_nanos(handed + 26_000_000_000 - now));
        warm(&rig);
        attributes(&rig, &mut mount).outcome.unwrap();
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        rig.time.advance(Duration::from_secs(1));
        warm(&rig);
        attributes(&rig, &mut mount).outcome.unwrap();
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(&rig.calls()[before + 4..], [132, 132]);
        rig.time.advance(Duration::from_nanos(1));
        fill(&rig, &mut mount);
        assert_eq!(&rig.calls()[before + 6..], [527, 533, 132]);
    }
}

#[test]
fn aborted_entry_releases_candidate_before_error_write() {
    for single in [true, false] {
        for at_address in [false, true] {
            let rig = Rig::new();
            let account = Account::new(ROOM);
            let mut owner = owner(&rig, &account);
            let base = account.reserved() + 2 * RX_LIVE_SLOT;
            let mut mount = trial_for(&rig, &mut owner, single);
            rig.script.would_block();
            if at_address {
                rig.queue_location(&rig.frames.replies[0], None);
            }
            rig.abort_location();
            refused(attributes(&rig, &mut mount), VfsError::Protocol);
            assert_eq!(account.reserved(), base + FRESH);
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
            assert_eq!(account.reserved(), base);
            let before = rig.calls().len();
            fill(&rig, &mut mount);
            assert_eq!(&rig.calls()[before..], [527, 533, 132]);
        }
    }
}

#[test]
fn failed_write_after_a_successful_claim_discards_the_request() {
    for single in [true, false] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut owner = owner(&rig, &account);
        let base = account.reserved() + 2 * RX_LIVE_SLOT;
        let mut mount = trial_for(&rig, &mut owner, single);
        rig.queue(&[&rig.frames.replies[2]]);
        attributes(&rig, &mut mount).outcome.unwrap();
        assert_eq!(mount.check(HeldReply::Answer), Ok(()));
        mount.settle(SettledReply::NotAccepted);
        assert_eq!(account.reserved(), base + 240);
        assert!(mount.end());
        drop(mount);
        assert_eq!(account.reserved(), base);
    }
}

#[test]
fn both_starts_refuse_a_missing_directory_extent_before_kind() {
    for routes in [false, true] {
        for kind in [3, 9] {
            let rig = Rig::new();
            let account = Account::new(ROOM);
            let mut owner = if routes {
                owner(&rig, &account)
            } else {
                rig.owner()
            };
            let mut mount = if routes {
                trial_for(&rig, &mut owner, true)
            } else {
                rig.mount(&mut owner)
            };
            let mut malformed = status_body(&rig.frames, kind, 2048, [8; 2]);
            patch(&mut malformed, 64, 1);
            let calls = rig.calls().len();
            rig.queue(&[&malformed]);
            refused(
                lookup_name(&rig, &mut mount, ROOT, b"small.txt"),
                VfsError::Protocol,
            );
            assert_eq!(&rig.calls()[calls..], &[527, 533, 132]);
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
        }
    }
}

#[test]
fn full_range_at_fresh_pressure_keeps_room_through_settlement() {
    const LENGTH: usize = 4 * BLOCK;

    let rig = Rig::new();
    let account = std::rc::Rc::new(Account::new(ROOM));
    let mut owner = owner(&rig, &account);
    let mut mount = trial(&rig, &mut owner);
    let status = rig.file_status(u32::try_from(LENGTH + 17).unwrap());
    let node = entry(rig.lookup_with_status(&mut mount, b"small.txt", 21, &status));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    rig.script.would_block();
    rig.fs(&status);
    rig.fs(&data_body(b"x", &status));
    let handle = rig.open_prepared_file(&mut mount, node);
    let pressure = account.reserve(ROOM - account.reserved() - FRESH).unwrap();
    let base = account.reserved();
    let before = rig.calls().len();
    let observed = account.clone();
    rig.script
        .during_next_send(move || assert_eq!(observed.reserved(), ROOM));
    rig.script.would_block();
    rig.fs(&status);
    let piece = vec![b'x'; BLOCK];
    for _ in 0..4 {
        rig.fs(&data_body(&piece, &status));
    }
    let Reply::Data(data) = rig
        .read(&mut mount, &handle, node, 17, LENGTH.try_into().unwrap())
        .outcome
        .unwrap()
    else {
        panic!("expected a full range");
    };
    assert_eq!(&rig.calls()[before..], [132, 65537, 65537, 65537, 65537]);
    assert_eq!(data.as_bytes().len(), LENGTH);
    assert!(data.as_bytes().iter().all(|&byte| byte == b'x'));
    assert_eq!(account.reserved(), ROOM);
    assert_eq!(mount.check(HeldReply::Answer), Ok(()));
    assert_eq!(account.reserved(), ROOM);
    drop(data);
    mount.settle(ACCEPTED);
    assert_eq!(account.reserved(), ROOM);
    assert!(!mount.end());
    assert_eq!(account.reserved(), base);
    drop(pressure);
    drop(mount);
    drop(owner);
    assert_eq!(account.reserved(), 0);
}
