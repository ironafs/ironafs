// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Full-size holders and the longest permitted replay through the runner.

use super::*;

const BLOCK: usize = 262_144;
const BINDING_TEXT: &[u8] = b"%vol.only1.";

use crate::vl_fs::crossing::{DEPTH, component, full_holder};

pub(super) struct Route {
    holder: Vec<u8>,
    directory: Vec<u8>,
    text: Vec<u8>,
    to_second: Vec<u8>,
    to_binding: Vec<u8>,
    second: Vec<u8>,
}

impl Route {
    pub(super) fn new(rig: &Rig) -> Self {
        let (directory, holder) = full_holder(&rig.frames);
        let text = text_status(rig, TARGET, [8; 2]);
        Self {
            holder,
            directory,
            to_second: data_body(TARGET, &text),
            to_binding: data_body(BINDING_TEXT, &text),
            text,
            second: second_entry(rig, VOLUME + 2),
        }
    }

    pub(super) fn prefix(&self, rig: &Rig, depth: usize) {
        rig.queue(&[]);
        for index in 0..depth {
            self.selection(rig, index);
            if index == 0 {
                rig.queue_location(&self.second, Some(&rig.frames.replies[1]));
            }
            rig.fs(&self.holder);
        }
    }

    pub(super) fn selection(&self, rig: &Rig, index: usize) {
        for body in [
            &self.holder,
            &self.directory,
            &self.text,
            if index.is_multiple_of(2) {
                &self.to_second
            } else {
                &self.to_binding
            },
        ] {
            rig.fs(body);
        }
    }

    pub(super) fn build(&self, rig: &Rig, mount: &mut Runner<'_, '_>) -> NodeId {
        let mut node = ROOT;
        for index in 0..DEPTH {
            self.prefix(rig, index + 1);
            let parent = node;
            node = entry(lookup_name(rig, mount, parent, component(index).as_bytes()));
            finish(mount, HeldReply::Answer, ACCEPTED);
            if parent != ROOT {
                mount.forget(parent, 1);
            }
        }
        node
    }
}

#[test]
fn depth_32_uses_170_tickets_for_an_unaligned_mebibyte() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let route = Route::new(&rig);
    let deepest = route.build(&rig, &mut mount);

    let before = rig.calls().len();
    route.prefix(&rig, DEPTH);
    route.selection(&rig, DEPTH);
    refused(
        lookup_name(&rig, &mut mount, deepest, component(DEPTH).as_bytes()),
        VfsError::NotSupported,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.calls().len() - before, 168);

    let length = 5 * BLOCK;
    let status = rig.file_status(u32::try_from(length).unwrap());
    route.prefix(&rig, DEPTH);
    for body in [&route.holder, &route.directory, &status] {
        rig.fs(body);
    }
    let node = entry(lookup_name(&rig, &mut mount, deepest, b"data"));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);

    let pieces: Vec<_> = (1..=5).map(|byte| vec![byte; BLOCK]).collect();
    route.prefix(&rig, DEPTH);
    rig.fs(&status);
    rig.fs(&data_body(&pieces[0], &status));
    let handle = rig.open_prepared_file(&mut mount, node);
    mount.forget(deepest, 1);
    mount.forget(node, 1);

    for _ in 0..2 {
        let before = rig.calls().len();
        route.prefix(&rig, DEPTH);
        rig.fs(&status);
        for piece in &pieces {
            rig.fs(&data_body(piece, &status));
        }
        let Reply::Data(data) = rig
            .read(
                &mut mount,
                &handle,
                node,
                17,
                u32::try_from(4 * BLOCK).unwrap(),
            )
            .outcome
            .unwrap()
        else {
            panic!("expected the five-piece read");
        };
        assert_eq!(data.as_bytes(), &pieces.concat()[17..17 + 4 * BLOCK]);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        let sent = requests_on_wire(&rig.script);
        assert_eq!(sent.len() - before, 170);
        for (index, (packet, _)) in sent[sent.len() - 5..].iter().enumerate() {
            assert_eq!(
                &packet[48..52],
                &u32::try_from(index * BLOCK).unwrap().to_be_bytes()
            );
            assert_eq!(&packet[56..60], &262_144_u32.to_be_bytes());
        }
    }
    assert_eq!(mount.release(HandleKind::File, node, &handle), Ok(()));
}

#[test]
fn later_edge_obeys_the_original_deadline() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let route = Route::new(&rig);
    let node = route.build(&rig, &mut mount);

    let before = rig.calls().len();
    route.prefix(&rig, 30);
    let time = rig.time.clone();
    rig.script
        .after_queued_reads(move || time.suspend(Duration::from_secs(20)));
    refused(
        lookup_name(&rig, &mut mount, node, b"data"),
        VfsError::TimedOut,
    );
    assert_eq!(rig.calls().len() - before, 155);
    assert_eq!(rig.time.boot().unwrap().as_nanos(), 20_000_000_000);
    assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::TimedOut));
    mount.settle(SettledReply::NotAccepted);
    assert!(!mount.end());
}

#[test]
fn cancellation_while_a_deep_prefix_is_live_refuses_publication() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let cancel = Arc::new(Flag::default());
    qualified_start(&rig);
    let mut mount = MountRunner::start_two_volumes(
        &mut owner,
        rig.mount_config(&[FILE]),
        SECOND,
        Mint::new(),
        &rig.cap_draw,
        cancel.clone(),
    )
    .unwrap();
    let route = Route::new(&rig);
    let node = route.build(&rig, &mut mount);
    route.prefix(&rig, 30);
    rig.script.after_queued_reads(move || cancel.fire());
    refused(
        lookup_name(&rig, &mut mount, node, b"data"),
        VfsError::Interrupted,
    );
    assert_eq!(mount.check(HeldReply::Answer), Ok(()));
    mount.settle(ACCEPTED);
    assert!(!mount.end());
}

struct Stop;

impl ironafs_client::Cutoff for Stop {
    fn stop(&self, reason: ironafs_client::SendCutoff) -> ! {
        std::panic::panic_any(reason)
    }
}

#[test]
fn process_cutoff_wins_while_a_deep_prefix_is_live() {
    use ironafs_time::BootInstant;
    let rig = Rig::new();
    let limit = ironafs_client::SendLimit::new(
        std::net::SocketAddrV4::new(VL, 7003),
        std::net::SocketAddrV4::new(FILE, 7000),
        BootInstant::from_nanos(90_000_000_000),
        BootInstant::from_nanos(120_000_000_000),
        rig.time.sample().unwrap(),
        &Stop,
    )
    .unwrap();
    let mut owner = rig.owner().with_send_limit(limit);
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let route = Route::new(&rig);
    let node = route.build(&rig, &mut mount);
    route.prefix(&rig, 30);
    let time = rig.time.clone();
    rig.script
        .after_queued_reads(move || time.suspend(Duration::from_secs(90)));
    let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        lookup_name(&rig, &mut mount, node, b"data");
    }))
    .unwrap_err();
    assert_eq!(
        *stopped.downcast::<ironafs_client::SendCutoff>().unwrap(),
        ironafs_client::SendCutoff::Mark
    );
}

#[test]
fn replay_after_a_completed_prefix_rejects_removed_replaced_and_retargeted_edges() {
    for (change, kind, deciding_calls) in [
        (0, 2, 2),
        (1, 2, 2),
        (2, 2, 4),
        (3, 1, 1),
        (3, 3, 1),
        (3, 9, 1),
        (4, 1, 5),
        (4, 3, 5),
        (4, 9, 5),
        (5, 9, 3),
    ] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        qualified_start(&rig);
        let mut mount = start(&rig, &mut owner).unwrap();
        let route = Route::new(&rig);
        let node = route.build(&rig, &mut mount);
        route.prefix(&rig, 1);
        let before = rig.calls().len();
        let mut directory = route.directory.clone();
        // The selected record is the second component in the full holder.
        let offset = 8 + 14 * 32;
        match change {
            0 => {
                // Unlink this record from its bucket without changing the
                // holder's extent or version, or any other component.
                let record = 14_u16.to_be_bytes();
                let next: [u8; 2] = directory[offset + 2..offset + 4].try_into().unwrap();
                for at in (8 + 160..8 + 416).step_by(2) {
                    if directory[at..at + 2] == record {
                        directory[at..at + 2].copy_from_slice(&next);
                    }
                }
                for slot in 13..47 {
                    let at = 8 + slot * 32 + 2;
                    if directory[at..at + 2] == record {
                        directory[at..at + 2].copy_from_slice(&next);
                    }
                }
                rig.fs(&route.holder);
                rig.fs(&directory);
            }
            1 => {
                patch(&mut directory, offset + 8, 99);
                rig.fs(&route.holder);
                rig.fs(&directory);
            }
            2 => {
                rig.fs(&route.holder);
                rig.fs(&directory);
                rig.fs(&route.text);
                rig.fs(&route.to_second);
            }
            3 => {
                let mut wrong = route.holder.clone();
                patch(&mut wrong, 4, kind);
                rig.fs(&wrong);
            }
            5 => {
                rig.fs(&route.holder);
                rig.fs(&directory);
                let mut wrong = route.text.clone();
                patch(&mut wrong, 4, kind);
                rig.fs(&wrong);
            }
            _ => {
                route.selection(&rig, 1);
                let mut wrong = route.holder.clone();
                patch(&mut wrong, 4, kind);
                rig.fs(&wrong);
            }
        }
        refused(
            lookup_name(&rig, &mut mount, node, b"data"),
            VfsError::Stale,
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(rig.calls().len() - before, 9 + deciding_calls);
        route.prefix(&rig, 32);
        rig.fs(&route.holder);
        let handle = rig.open_prepared_directory(&mut mount, node);
        assert_eq!(mount.release(HandleKind::Directory, node, &handle), Ok(()));
    }
}

#[test]
fn replay_compares_the_binding_root_across_edges() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let route = Route::new(&rig);
    let node = route.build(&rig, &mut mount);

    // Edge 1 returns to the full FileId that held edge 0.
    for (word, value) in [(12, 2048), (16, 99)] {
        route.prefix(&rig, 1);
        route.selection(&rig, 1);
        let mut root = route.holder.clone();
        patch(&mut root, word, value);
        rig.fs(&root);
        let before = rig.calls().len();
        refused(
            lookup_name(&rig, &mut mount, node, b"data"),
            VfsError::Stale,
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(rig.calls().len() - before, 14);
    }
    route.prefix(&rig, DEPTH);
    rig.fs(&route.holder);
    let handle = rig.open_prepared_directory(&mut mount, node);
    assert_eq!(mount.release(HandleKind::Directory, node, &handle), Ok(()));
}

#[test]
fn handles_replay_after_forgetting_the_non_root_holder_and_open_nodes() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let route = Route::new(&rig);
    route.prefix(&rig, 1);
    let holder = entry(lookup_name(&rig, &mut mount, ROOT, component(0).as_bytes()));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    route.prefix(&rig, 2);
    let crossed = entry(lookup_name(
        &rig,
        &mut mount,
        holder,
        component(1).as_bytes(),
    ));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    route.prefix(&rig, 2);
    rig.fs(&route.holder);
    let directory = rig.open_prepared_directory(&mut mount, crossed);
    let status = rig.file_status(4);
    route.prefix(&rig, 2);
    for body in [&route.holder, &route.directory, &status] {
        rig.fs(body);
    }
    let file = entry(lookup_name(&rig, &mut mount, crossed, b"data"));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    route.prefix(&rig, 2);
    rig.fs(&status);
    rig.fs(&data_body(b"data", &status));
    let handle = rig.open_prepared_file(&mut mount, file);

    let before = rig.calls();
    for node in [holder, crossed, file] {
        mount.forget(node, 1);
        let (env, caller) = rig.caller(&mut mount);
        refused(
            mount.answer(
                &env,
                MountRequest::GetAttributes {
                    caller: &caller,
                    node,
                },
            ),
            VfsError::Stale,
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    let (env, caller) = rig.caller(&mut mount);
    refused(
        mount.answer(
            &env,
            MountRequest::OpenDirectory {
                caller: &caller,
                node: crossed,
            },
        ),
        VfsError::Stale,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.calls(), before);

    route.prefix(&rig, 2);
    rig.fs(&route.holder);
    rig.fs(&route.directory);
    let page = listing(rig.page(&mut mount, &directory, crossed, Cookie::START));
    assert_ne!(page.entries(), []);
    finish(
        &mut mount,
        HeldReply::Answer,
        SettledReply::Accepted {
            entries: page.entries().len(),
        },
    );
    route.prefix(&rig, 2);
    rig.fs(&status);
    rig.fs(&data_body(b"data", &status));
    let Reply::Data(data) = rig.read(&mut mount, &handle, file, 1, 2).outcome.unwrap() else {
        panic!("expected file data after FORGET");
    };
    assert_eq!(data.as_bytes(), b"at");
    finish(&mut mount, HeldReply::Answer, ACCEPTED);

    route.prefix(&rig, 1);
    let new_holder = entry(lookup_name(&rig, &mut mount, ROOT, component(0).as_bytes()));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_ne!(new_holder, holder);
    route.prefix(&rig, 2);
    let new_crossed = entry(lookup_name(
        &rig,
        &mut mount,
        new_holder,
        component(1).as_bytes(),
    ));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_ne!(new_crossed, crossed);

    let before = rig.calls();
    assert_eq!(
        mount.release(HandleKind::Directory, crossed, &directory),
        Ok(())
    );
    assert_eq!(mount.release(HandleKind::File, file, &handle), Ok(()));
    assert_eq!(rig.calls(), before);
}

#[test]
fn checked_refusals_after_a_prefix_still_need_its_tickets() {
    for broken in [false, true] {
        target_refusal_after_self_prefix(broken);
    }
    for case in 0..4 {
        for broken in [false, true] {
            let rig = Rig::new();
            let mut owner = rig.owner();
            qualified_start(&rig);
            let mut mount = start(&rig, &mut owner).unwrap();
            let route = Route::new(&rig);
            let node = route.build(&rig, &mut mount);
            route.prefix(&rig, 1);
            let mut holder = route.holder.clone();
            let mut contents = route.directory.clone();
            let mut text = route.text.clone();
            match case {
                0 => {
                    patch(&mut holder, 28, 0);
                    patch(&mut holder, 32, 0);
                }
                1 => {
                    patch(&mut contents, 8 + 51_200 + 28, 0);
                    patch(&mut contents, 8 + 51_200 + 32, 0);
                }
                2 => {
                    patch(&mut text, 28, 0);
                    patch(&mut text, 32, 0);
                }
                _ => (),
            }
            rig.fs(&holder);
            if case > 0 {
                rig.fs(&contents);
            }
            if case > 1 {
                rig.fs(&text);
            }
            if case == 3 {
                rig.fs(&data_body(b"%elsewhere.", &text));
            }
            refused(
                lookup_name(&rig, &mut mount, node, b"data"),
                if case == 3 {
                    VfsError::Stale
                } else {
                    VfsError::Access
                },
            );
            if broken {
                rig.script.read(suspect());
            }
            assert_eq!(
                mount.check(HeldReply::Answer),
                if broken { Err(VfsError::Stale) } else { Ok(()) }
            );
            mount.settle(if broken {
                SettledReply::NotAccepted
            } else {
                ACCEPTED
            });
            assert!(!mount.end());
        }
    }
}

fn target_refusal_after_self_prefix(broken: bool) {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let route = Route::new(&rig);
    // First return to the binding volume by a distinct edge. This delays
    // qualification of the second name until after a completed prefix.
    rig.queue(&[]);
    route.selection(&rig, 1);
    rig.fs(&route.holder);
    let node = entry(lookup_name(&rig, &mut mount, ROOT, component(0).as_bytes()));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);

    rig.queue(&[]);
    route.selection(&rig, 1);
    rig.fs(&route.holder);
    route.selection(&rig, 0);
    let mut foreign = rig.frames.replies[1].clone();
    foreign[56..60].copy_from_slice(&NEXT_ADDRESS.octets());
    rig.queue_location(&route.second, Some(&foreign));
    let before = rig.calls().len();
    refused(
        lookup_name(&rig, &mut mount, node, component(1).as_bytes()),
        VfsError::Offline,
    );
    assert_eq!(rig.calls().len() - before, 13);
    if broken {
        rig.script.read(suspect());
    }
    assert_eq!(
        mount.check(HeldReply::Answer),
        if broken { Err(VfsError::Stale) } else { Ok(()) }
    );
    mount.settle(if broken {
        SettledReply::NotAccepted
    } else {
        ACCEPTED
    });
    assert!(!mount.end());
}
