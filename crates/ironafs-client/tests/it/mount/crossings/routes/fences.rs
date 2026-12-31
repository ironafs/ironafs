// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Borrowed file proofs, final drains and published identities.

use super::*;
use crate::script::callback;

#[test]
fn object_refusals_and_read_end_require_the_borrow_through_claim() {
    for single in [true, false] {
        for (event, case) in ["live", "end", "after", "break"]
            .into_iter()
            .flat_map(|event| ["absent", "denied", "eof", "empty"].map(|case| (event, case)))
        {
            let rig = Rig::new();
            let account = Account::new(ROOM);
            let mut service = owner(&rig, &account);
            let mut mount = trial_for(&rig, &mut service, single);
            if case == "eof" {
                let node = rig.add_file(&mut mount);
                let status = rig.file_status(4);
                rig.script.would_block();
                rig.fs(&status);
                let proof = data_body(b"x", &status);
                rig.fs(&proof);
                let file = rig.open_prepared_file(&mut mount, node);
                let before = rig.calls().len();
                rig.time.advance(Duration::from_secs(27));
                rig.script.would_block();
                rig.fs(&status);
                receive_before_end(&rig, 30_000_000_000);
                rig.fs(&proof);
                let Reply::Data(data) = rig.read(&mut mount, &file, node, 4, 1).outcome.unwrap()
                else {
                    panic!("expected EOF");
                };
                assert_eq!(data.as_bytes(), []);
                assert_eq!(&rig.calls()[before..], [132, 65537]);
            } else if case == "empty" {
                let handle = rig.open_directory(&mut mount);
                let cookie = identity::directory_cookie(&rig, &mut mount, &handle, ROOT);
                let (status, data) = rig.directory(21);
                rig.time.advance(Duration::from_secs(27));
                rig.script.would_block();
                rig.fs(&status);
                receive_before_end(&rig, 30_000_000_000);
                rig.fs(&data);
                let before = rig.calls().len();
                assert_eq!(
                    listing(rig.page(&mut mount, &handle, ROOT, cookie)).entries(),
                    []
                );
                assert_eq!(&rig.calls()[before..], [132, 65537]);
            } else {
                fill(&rig, &mut mount);
                let before = rig.calls().len();
                rig.time.advance(Duration::from_secs(27));
                rig.script.would_block();
                receive_before_end(&rig, 30_000_000_000);
                let (status, data) = rig.directory(21);
                if case == "absent" {
                    rig.fs(&status);
                    rig.fs(&data);
                    refused(
                        lookup_name(&rig, &mut mount, ROOT, b"absent"),
                        VfsError::NotFound,
                    );
                    assert_eq!(&rig.calls()[before..], [132, 65537]);
                } else {
                    rig.fs(&status_body(&rig.frames, 2, 2048, [0, 0]));
                    refused(lookup(&rig, &mut mount, ROOT), VfsError::Access);
                    assert_eq!(&rig.calls()[before..], [132]);
                }
            }
            if event == "break" {
                rig.script.read(suspect());
            }
            let (at, expected) = match event {
                "live" => (29_999_999_999, Ok(())),
                "end" => (30_000_000_000, Err(VfsError::Stale)),
                "after" => (30_000_000_001, Err(VfsError::Stale)),
                _ => (29_999_999_999, Err(VfsError::Stale)),
            };
            claim_at(&rig, &mut mount, at, expected);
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
fn final_drain_fences_status_and_listing_without_retiring_bare_pairs() {
    for single in [true, false] {
        for directory in [false, true] {
            for event in ["control", "break", "reset", "loss", "gap", "full"] {
                let rig = Rig::new();
                let account = Account::new(ROOM);
                let mut service = owner(&rig, &account);
                let mut mount = trial_for(&rig, &mut service, single);
                let handle = rig.open_directory(&mut mount);
                let before = rig.calls().len();
                if directory {
                    let (status, data) = rig.directory(21);
                    rig.script.would_block();
                    rig.fs(&status);
                    rig.fs(&data);
                    listing(rig.page(&mut mount, &handle, ROOT, Cookie::START));
                    assert_eq!(&rig.calls()[before..], [132, 65537]);
                } else {
                    warm(&rig);
                    attributes(&rig, &mut mount).outcome.unwrap();
                    assert_eq!(&rig.calls()[before..], [132]);
                }
                let sent = rig.script.writes().len();
                match event {
                    "control" => rig.script.read(callback(1)),
                    "break" => rig.script.read(suspect()),
                    "reset" => rig.script.read(callback(2)),
                    "loss" => rig
                        .script
                        .receive_error(std::io::ErrorKind::ConnectionReset),
                    "gap" => rig.time.advance(Duration::from_secs(1)),
                    _ => {
                        for _ in 0..1024 {
                            rig.script.read(callback(1));
                        }
                    }
                }
                let expected = if event == "control" {
                    Ok(())
                } else {
                    Err(VfsError::Stale)
                };
                assert_eq!(
                    mount.check(HeldReply::Answer),
                    expected,
                    "{event}, single={single}, directory={directory}"
                );
                assert_eq!(rig.script.writes().len(), sent);
                mount.settle(if expected.is_ok() {
                    ACCEPTED
                } else {
                    SettledReply::NotAccepted
                });
                assert!(!mount.end());
                let next = rig.calls().len();
                if event == "break" {
                    rig.script.would_block();
                    rig.abort(-1);
                    refused(attributes(&rig, &mut mount), VfsError::Protocol);
                    finish(&mut mount, HeldReply::Answer, ACCEPTED);
                }
                warm(&rig);
                attributes(&rig, &mut mount).outcome.unwrap();
                finish(&mut mount, HeldReply::Answer, ACCEPTED);
                assert_eq!(
                    &rig.calls()[next..],
                    if event == "break" {
                        &[132, 132][..]
                    } else {
                        &[132][..]
                    },
                    "{event}"
                );
            }
        }
    }
}

#[test]
fn refresh_preserves_published_nodes_handles_and_the_right_ceiling() {
    for single in [true, false] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut service = owner(&rig, &account);
        let mut mount = trial_for(&rig, &mut service, single);
        let node = rig.add_file(&mut mount);
        rig.script.would_block();
        rig.fs(&rig.directory(21).0);
        let handle = rig.open_prepared_directory(&mut mount, ROOT);
        rig.time.advance(Duration::from_secs(30));
        assert_eq!(rig.add_file(&mut mount), node);
        rig.script.would_block();
        rig.fs(&status_body(&rig.frames, 2, 2048, [127, 127]));
        rig.information(&mut mount, &handle, ROOT).outcome.unwrap();
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        let before = rig.calls().len();
        refused(rig.read(&mut mount, &handle, ROOT, 0, 1), VfsError::Access);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(rig.calls().len(), before);
        assert_eq!(mount.release(HandleKind::Directory, ROOT, &handle), Ok(()));
    }
}
