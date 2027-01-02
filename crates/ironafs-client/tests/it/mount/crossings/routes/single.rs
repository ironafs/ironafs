// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn configured_name_keeps_spaces_and_colons() {
    const NAME: &str = "vol: one1";
    let mut rig = Rig::new();
    rig.frames.name = NAME.as_bytes();
    for (word, byte) in rig.frames.replies[0]
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(NAME.bytes())
    {
        word[3] = byte;
    }
    let account = Account::new(ROOM);
    let mut service = owner(&rig, &account);
    let base = account.reserved();
    rig.queue(&[&rig.frames.replies[2]]);
    let mut mount = configured(&rig, &mut service, &[NAME]).unwrap();
    assert_eq!(account.reserved(), base + 2 * RX_LIVE_SLOT);
    fill(&rig, &mut mount);
    assert_eq!(account.reserved(), base + 2 * RX_LIVE_SLOT + 240);
    warm(&rig);
    attributes(&rig, &mut mount).outcome.unwrap();
    assert_eq!(rig.calls(), [527, 533, 132, 527, 533, 132, 132]);
    drop(mount);
    assert_eq!(account.reserved(), base + 2 * RX_LIVE_SLOT);
}

#[test]
fn startup_claim_precedes_kind() {
    for broken in [true, false] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut service = owner(&rig, &account);
        let base = account.reserved();
        rig.queue(&[&rig.file_status(4)]);
        if broken {
            rig.script.read(suspect());
        }
        let error = configured(&rig, &mut service, &NAMES[..1]).unwrap_err();
        assert_eq!(
            error,
            if broken {
                VfsError::Stale
            } else {
                VfsError::NotADirectory
            }
        );
        assert_eq!(rig.calls(), [527, 533, 132]);
        assert_eq!(account.reserved(), base + 2 * RX_LIVE_SLOT);
    }
}

fn single<'a, 'r>(rig: &'r Rig, owner: &'a mut Owner<'r, Script>) -> Runner<'a, 'r> {
    trial_for(rig, owner, true)
}

fn open(rig: &Rig, mount: &mut Runner<'_, '_>, node: NodeId, directory: bool) -> Completion {
    let (env, caller) = rig.caller(mount);
    let request = if directory {
        MountRequest::OpenDirectory {
            caller: &caller,
            node,
        }
    } else {
        MountRequest::Open {
            caller: &caller,
            open: regular_open(node),
        }
    };
    mount.answer(&env, request)
}

#[test]
fn opening_needs_lookup_and_complete_values_even_on_bypass() {
    // The first two live links grow the table from one slot to two.
    for room in [ROOM, 1_620_992 + 3 * RX_LIVE_SLOT] {
        let rig = Rig::new();
        let account = Account::new(room);
        let mut service = owner(&rig, &account);
        let mut mount = single(&rig, &mut service);
        refused(open(&rig, &mut mount, ROOT, false), VfsError::Stale);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(rig.calls().len(), 3);
        let node = rig.add_file(&mut mount);
        rig.time.advance(Duration::from_secs(28));
        let mut missing = rig.frames.replies[0].clone();
        patch(&mut missing, 996, 0);
        for (node, dir) in [(node, false), (ROOT, true)] {
            let before = rig.calls().len();
            rig.location(&missing, None);
            refused(open(&rig, &mut mount, node, dir), VfsError::Offline);
            assert_eq!(&rig.calls()[before..], [527]);
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
        }
    }
}

#[test]
fn lookup_never_fetches_mount_text() {
    let rig = Rig::new();
    let account = Account::new(ROOM);
    let mut service = owner(&rig, &account);
    let mut mount = single(&rig, &mut service);
    let (status, data) = rig.directory(21);
    rig.queue(&[&status, &data, &text_status(&rig, TARGET, [8; 2])]);
    refused(lookup(&rig, &mut mount, ROOT), VfsError::NotSupported);
    assert_eq!(&rig.calls()[3..], [527, 533, 132, 65_537, 132]);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
}

#[test]
fn size_before_kind_is_replayed_on_file_and_directory_paths() {
    let rig = Rig::new();
    let account = Account::new(ROOM);
    let mut service = owner(&rig, &account);
    let mut mount = single(&rig, &mut service);
    let node = rig.add_file(&mut mount);
    let big_file = rig.file_status(2_147_221_505);
    let big_dir = status_body(&rig.frames, 2, 51_201, [127; 2]);
    for (status, error, dir) in [
        (&big_dir, VfsError::Protocol, false),
        (&big_file, VfsError::NotSupported, true),
    ] {
        rig.script.would_block();
        rig.fs(status);
        refused(open(&rig, &mut mount, node, dir), error);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    rig.script.would_block();
    rig.fs(&big_file);
    refused(lookup(&rig, &mut mount, ROOT), VfsError::NotSupported);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
}

#[test]
fn retry_own_crossing_once_but_never_a_crossed_parent() {
    for parent in [false, true] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut service = owner(&rig, &account);
        let mut mount = single(&rig, &mut service);
        fill(&rig, &mut mount);
        rig.script.would_block();
        let (status, data) = rig.directory(21);
        if parent {
            rig.fs(&status);
            rig.fs(&data);
        }
        rig.script.read(suspect());
        rig.fs(&rig.file_status(4));
        rig.fs(&status);
        if parent {
            refused(lookup(&rig, &mut mount, ROOT), VfsError::Stale);
            assert_eq!(&rig.calls()[6..], [132, 65_537, 132]);
        } else {
            attributes(&rig, &mut mount).outcome.unwrap();
            assert_eq!(&rig.calls()[6..], [132, 132]);
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
        }
    }
}

#[test]
fn crossed_status_needs_a_decodable_reply_and_has_only_one_retry() {
    for malformed in [true, false] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut service = owner(&rig, &account);
        let mut mount = single(&rig, &mut service);
        fill(&rig, &mut mount);
        rig.script.would_block();
        rig.script.read(suspect());
        if malformed {
            rig.fs(&[0; 4]);
        } else {
            rig.fs(&rig.frames.replies[2]);
            rig.script.read(suspect());
            rig.fs(&rig.frames.replies[2]);
        }
        rig.fs(&rig.frames.replies[2]);
        refused(attributes(&rig, &mut mount), VfsError::Stale);
        assert_eq!(rig.calls().len(), if malformed { 7 } else { 8 });
    }
}

#[test]
fn invalid_time_still_holds_the_open_proof_through_claim() {
    let rig = Rig::new();
    let account = Account::new(ROOM);
    let mut service = owner(&rig, &account);
    let mut mount = single(&rig, &mut service);
    let node = rig.add_file(&mut mount);
    let mut status = rig.file_status(4);
    patch(&mut status, 52, 1 << 31);
    rig.script.would_block();
    rig.fs(&status);
    rig.fs(&data_body(b"x", &status));
    refused(open(&rig, &mut mount, node, false), VfsError::Protocol);
    assert_eq!(&rig.calls()[8..], [132, 65_537]);
    rig.script.read(suspect());
    assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
}

#[test]
fn compare_one_name_models_with_fresh_calls() {
    for plain in [true, false] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut service = if plain {
            rig.owner()
        } else {
            owner(&rig, &account)
        };
        let mut mount = if plain {
            rig.mount(&mut service)
        } else {
            single(&rig, &mut service)
        };
        model(&rig, &mut mount, plain);
    }
}
