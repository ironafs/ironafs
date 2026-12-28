// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Replay refusals and the per-name values retained by crossed opens.

use super::*;

fn crossed(rig: &Rig, mount: &mut Runner<'_, '_>) -> NodeId {
    queue_edge(rig, &second_entry(rig, VOLUME + 2));
    let node = entry(lookup(rig, mount, ROOT));
    finish(mount, HeldReply::Answer, ACCEPTED);
    node
}

fn directory_open(rig: &Rig, mount: &mut Runner<'_, '_>, node: NodeId) -> HandleCap {
    queue_edge(rig, &second_entry(rig, VOLUME + 2));
    rig.fs(&rig.directory(31).0);
    open_directory(rig, mount, node)
}

fn file_open(rig: &Rig, mount: &mut Runner<'_, '_>, root: NodeId) -> (NodeId, HandleCap) {
    queue_edge(rig, &second_entry(rig, VOLUME + 2));
    let (status, contents) = rig.directory(31);
    rig.fs(&status);
    rig.fs(&contents);
    rig.fs(&rig.file_status(4));
    let node = entry(lookup(rig, mount, root));
    finish(mount, HeldReply::Answer, ACCEPTED);
    queue_edge(rig, &second_entry(rig, VOLUME + 2));
    let file = rig.file_status(4);
    rig.fs(&file);
    rig.fs(&data_body(b"data", &file));
    (node, rig.open_prepared_file(mount, node))
}

fn information(
    rig: &Rig,
    mount: &mut Runner<'_, '_>,
    handle: &HandleCap,
    node: NodeId,
) -> Completion {
    let env = rig.arrive(mount);
    mount.answer(&env, MountRequest::GetInformation { handle, node })
}

#[test]
fn live_crossed_node_checks_replaced_id_before_site() {
    for unusable_site in [false, true] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        qualified_start(&rig);
        let mut mount = start(&rig, &mut owner).unwrap();
        let node = crossed(&rig, &mut mount);
        let mut changed = second_entry(&rig, VOLUME + 4);
        if unusable_site {
            patch(&mut changed, 1008, 0x5000);
        }
        queue_selection(&rig);
        second_location(&rig, &changed, None);
        let before = rig.calls().len();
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
        assert_eq!(
            &rig.calls()[before..],
            [527, 533, 132, 65537, 132, 65537, 527]
        );
        let handle = directory_open(&rig, &mut mount, node);
        assert_eq!(mount.release(HandleKind::Directory, node, &handle), Ok(()));
    }
}

#[test]
fn each_incarnation_value_in_either_volume_finishes_only_the_used_handle() {
    for second_slot in [false, true] {
        for (word, value) in [(992, VOLUME + 6), (996, VOLUME + 7), (264, 0x1234_5678)] {
            // Reads, handle attributes, first pages and empty final pages all
            // compare the entry before they can make another file call.
            for operation in 0..4 {
                let rig = Rig::new();
                let mut owner = rig.owner();
                qualified_start(&rig);
                let mut mount = start(&rig, &mut owner).unwrap();
                let root = crossed(&rig, &mut mount);
                let sibling = directory_open(&rig, &mut mount, root);
                let (node, handle) = if operation == 0 {
                    file_open(&rig, &mut mount, root)
                } else {
                    (root, directory_open(&rig, &mut mount, root))
                };
                queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
                let (status, contents) = rig.directory(31);
                let file = rig.file_status(4);
                rig.fs(if operation == 0 { &file } else { &status });
                if operation != 0 {
                    rig.fs(&contents);
                }
                let cookie = if operation == 0 {
                    // Consume the queued status as a handle attribute request.
                    assert!(matches!(
                        information(&rig, &mut mount, &handle, node).outcome,
                        Ok(Reply::Attributes(_))
                    ));
                    finish(&mut mount, HeldReply::Answer, ACCEPTED);
                    Cookie::START
                } else {
                    let page = listing(rig.page(&mut mount, &handle, node, Cookie::START));
                    let last = page.entries().last().unwrap().next;
                    finish(
                        &mut mount,
                        HeldReply::Answer,
                        SettledReply::Accepted {
                            entries: page.entries().len(),
                        },
                    );
                    last
                };
                let mut changed = if second_slot {
                    second_entry(&rig, VOLUME + 2)
                } else {
                    rig.frames.replies[0].clone()
                };
                patch(&mut changed, word, value);
                // A known difference precedes missing evidence and bad routing.
                if word != 996 {
                    patch(&mut changed, 996, 0);
                }
                if word != 264 {
                    patch(&mut changed, 1008, 0x5000);
                }
                let before = rig.calls().len();
                if second_slot {
                    queue_selection(&rig);
                    second_location(&rig, &changed, None);
                } else {
                    rig.location(&changed, None);
                }
                let answer = match operation {
                    0 => rig.read(&mut mount, &handle, node, 0, 4),
                    1 => information(&rig, &mut mount, &handle, node),
                    2 => rig.page(&mut mount, &handle, node, Cookie::START),
                    _ => rig.page(&mut mount, &handle, node, cookie),
                };
                refused(answer, VfsError::Stale);
                finish(&mut mount, HeldReply::Answer, ACCEPTED);
                assert_eq!(rig.calls().len() - before, if second_slot { 7 } else { 1 });
                assert_finished(
                    &rig,
                    &mut mount,
                    &handle,
                    node,
                    if operation == 0 { None } else { Some(cookie) },
                );
                // An independent open and the node survive the difference.
                queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
                rig.fs(&status);
                rig.fs(&contents);
                accept_page_with_component(&rig, &mut mount, &sibling, root);
                let replacement = directory_open(&rig, &mut mount, root);
                assert_eq!(
                    mount.release(HandleKind::Directory, root, &replacement),
                    Ok(())
                );
                assert_eq!(mount.release(HandleKind::Directory, root, &sibling), Ok(()));
                assert_eq!(
                    mount.release(
                        if operation == 0 {
                            HandleKind::File
                        } else {
                            HandleKind::Directory
                        },
                        node,
                        &handle
                    ),
                    Ok(())
                );
            }
        }
    }
}

#[test]
fn missing_values_binding_failure_and_rights_recover_with_cookies() {
    for second_slot in [false, true] {
        for missing in [992, 996, 1008] {
            let rig = Rig::new();
            let mut owner = rig.owner();
            qualified_start(&rig);
            let mut mount = start(&rig, &mut owner).unwrap();
            let root = crossed(&rig, &mut mount);
            let handle = directory_open(&rig, &mut mount, root);
            queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
            let (status, contents) = rig.directory(31);
            rig.fs(&status);
            rig.fs(&contents);
            let page = listing(rig.page(&mut mount, &handle, root, Cookie::START));
            let cookie = page.entries().last().unwrap().next;
            finish(
                &mut mount,
                HeldReply::Answer,
                SettledReply::Accepted {
                    entries: page.entries().len(),
                },
            );
            let mut entry = if second_slot {
                second_entry(&rig, VOLUME + 2)
            } else {
                rig.frames.replies[0].clone()
            };
            patch(
                &mut entry,
                missing,
                if missing == 1008 { 0x5000 } else { 0 },
            );
            if second_slot {
                queue_selection(&rig);
                second_location(&rig, &entry, None);
            } else {
                rig.location(&entry, None);
            }
            refused(
                rig.page(&mut mount, &handle, root, cookie),
                VfsError::Offline,
            );
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
            // A binding route refusal never reaches a waiting second difference.
            let mut foreign = rig.frames.replies[1].clone();
            foreign[56..60].copy_from_slice(&NEXT_ADDRESS.octets());
            rig.location(&rig.frames.replies[0], Some(&foreign));
            refused(
                rig.page(&mut mount, &handle, root, cookie),
                VfsError::Offline,
            );
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
            queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
            let mut denied = status.clone();
            patch(&mut denied, 28, 0);
            patch(&mut denied, 32, 0);
            rig.fs(&denied);
            refused(
                rig.page(&mut mount, &handle, root, cookie),
                VfsError::Access,
            );
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
            queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
            rig.fs(&status);
            rig.fs(&contents);
            assert_eq!(
                listing(rig.page(&mut mount, &handle, root, cookie)).entries(),
                []
            );
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
            assert_eq!(mount.release(HandleKind::Directory, root, &handle), Ok(()));
        }
    }
}

#[test]
fn holder_grant_cannot_authorize_a_target_file_fetch() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let root = crossed(&rig, &mut mount);
    let (node, handle) = file_open(&rig, &mut mount, root);
    let status = rig.file_status(4);

    queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
    rig.fs(&status);
    rig.abort(13);
    let before = rig.calls().len();
    // Read permission is decided by the target FetchData64 call. Its
    // unmapped abort uses the generic call failure for this mount.
    refused(
        rig.read(&mut mount, &handle, node, 0, 4),
        VfsError::Protocol,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(&rig.calls()[before + 9..], [132, 65537]);

    queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
    rig.fs(&status);
    rig.fs(&data_body(b"data", &status));
    let Reply::Data(data) = rig.read(&mut mount, &handle, node, 0, 4).outcome.unwrap() else {
        panic!("target grant did not restore the read");
    };
    assert_eq!(data.as_bytes(), b"data");
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(mount.release(HandleKind::File, node, &handle), Ok(()));
}

#[test]
fn denied_holder_stops_before_silent_or_aborting_target() {
    for abort in [false, true] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        qualified_start(&rig);
        let mut mount = start(&rig, &mut owner).unwrap();
        let root = crossed(&rig, &mut mount);
        let (node, handle) = file_open(&rig, &mut mount, root);

        let (mut holder, _) = rig.directory(21);
        patch(&mut holder, 28, 0);
        patch(&mut holder, 32, 0);
        rig.queue(&[&holder]);
        if abort {
            let (peer, service, _) = endpoint(0);
            rig.script.read_at(
                peer,
                LOCAL,
                false,
                packet(
                    [42, rig.vl_connection.get(), rig.vl_call.get() + 1, 0, 1],
                    4,
                    0,
                    service,
                    &1_i32.to_be_bytes(),
                ),
            );
        }
        let before = rig.calls().len();
        refused(rig.read(&mut mount, &handle, node, 0, 4), VfsError::Access);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(&rig.calls()[before..], [527, 533, 132]);
        assert_eq!(rig.script.unread(), 0);
        assert!(!mount.end());
        assert_eq!(mount.release(HandleKind::File, node, &handle), Ok(()));
    }
}

#[test]
fn mount_text_lengths_grants_and_root_kinds_stop_at_the_deciding_call() {
    for length in [0, 4096] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        qualified_start(&rig);
        let mut mount = start(&rig, &mut owner).unwrap();
        let (holder, directory) = rig.directory(21);
        let status = status_body(&rig.frames, 3, length, [8; 2]);
        let mut status = status;
        patch(&mut status, 36, 0o644);
        rig.queue(&[&holder, &directory, &status]);
        let before = rig.calls().len();
        refused(lookup(&rig, &mut mount, ROOT), VfsError::Protocol);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(rig.calls().len() - before, 5);
    }
    for length in [1, 4095] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        qualified_start(&rig);
        let mut mount = start(&rig, &mut owner).unwrap();
        let (holder, directory) = rig.directory(21);
        let bytes = vec![b'x'; length];
        let text = text_status(&rig, &bytes, [8; 2]);
        rig.queue(&[&holder, &directory, &text, &data_body(&bytes, &text)]);
        refused(lookup(&rig, &mut mount, ROOT), VfsError::NotSupported);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        let sent = requests_on_wire(&rig.script);
        assert_eq!(
            &sent.last().unwrap().0[56..60],
            &999_999_999_u32.to_be_bytes()
        );
    }
    for (planning, fetched, error) in [
        ([0, 0], [8, 8], Some(VfsError::Access)),
        ([8, 0], [8, 8], None),
        ([8, 8], [0, 0], Some(VfsError::Access)),
        ([8, 0], [8, 0], None),
    ] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        qualified_start(&rig);
        let mut mount = start(&rig, &mut owner).unwrap();
        let (holder, directory) = rig.directory(21);
        let text = text_status(&rig, TARGET, planning);
        let data = text_status(&rig, TARGET, fetched);
        rig.queue(&[&holder, &directory, &text]);
        if planning != [0, 0] {
            rig.fs(&data_body(TARGET, &data));
            if error.is_none() {
                second_location(
                    &rig,
                    &second_entry(&rig, VOLUME + 2),
                    Some(&rig.frames.replies[1]),
                );
                rig.fs(&rig.directory(31).0);
            }
        }
        let answer = lookup(&rig, &mut mount, ROOT);
        if let Some(error) = error {
            refused(answer, error);
        } else {
            entry(answer);
        }
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    for kind in [1, 3, 9] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        qualified_start(&rig);
        let mut mount = start(&rig, &mut owner).unwrap();
        queue_selection(&rig);
        second_location(
            &rig,
            &second_entry(&rig, VOLUME + 2),
            Some(&rig.frames.replies[1]),
        );
        rig.fs(&status_body(&rig.frames, kind, 2048, [8; 2]));
        refused(
            lookup(&rig, &mut mount, ROOT),
            if kind == 1 {
                VfsError::NotADirectory
            } else {
                VfsError::NotSupported
            },
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
}

#[test]
fn failed_open_nonce_needs_only_the_deadline() {
    for directory in [false, true] {
        for expired in [false, true] {
            let rig = Rig::new();
            let mut owner = rig.owner();
            qualified_start(&rig);
            let mut mount = start(&rig, &mut owner).unwrap();
            let root = crossed(&rig, &mut mount);
            let node = if directory {
                queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
                rig.fs(&rig.directory(31).0);
                root
            } else {
                let (status, contents) = rig.directory(31);
                let file = rig.file_status(4);
                queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
                for body in [&status, &contents, &file] {
                    rig.fs(body);
                }
                let node = entry(lookup(&rig, &mut mount, root));
                finish(&mut mount, HeldReply::Answer, ACCEPTED);
                queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
                rig.fs(&file);
                rig.fs(&data_body(b"data", &file));
                node
            };
            let (env, caller) = rig.caller(&mut mount);
            rig.cap_draw.set_failing(true);
            let operation = if directory {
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
            refused(mount.answer(&env, operation), VfsError::Protocol);
            assert_eq!(rig.script.unread(), 0);
            rig.script.read(suspect());
            if expired {
                rig.time.suspend(Duration::from_secs(20));
                assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::TimedOut));
                mount.settle(SettledReply::NotAccepted);
            } else {
                finish(&mut mount, HeldReply::Answer, ACCEPTED);
            }
            assert!(!mount.end());
        }
    }
}

#[test]
fn crossed_open_and_page_settlement_leave_no_ghost_capability_or_cookie() {
    for page_case in [false, true] {
        for uncertain in [false, true] {
            let rig = Rig::new();
            let mut owner = rig.owner();
            qualified_start(&rig);
            let mut mount = start(&rig, &mut owner).unwrap();
            let node = crossed(&rig, &mut mount);
            let (status, contents) = rig.directory(31);
            let (handle, cookie) = if page_case {
                let handle = directory_open(&rig, &mut mount, node);
                queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
                rig.fs(&status);
                rig.fs(&contents);
                let page = listing(rig.page(&mut mount, &handle, node, Cookie::START));
                (handle, page.entries().last().unwrap().next)
            } else {
                queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
                rig.fs(&status);
                let (env, caller) = rig.caller(&mut mount);
                let Reply::DirectoryOpened(handle) = mount
                    .answer(
                        &env,
                        MountRequest::OpenDirectory {
                            caller: &caller,
                            node,
                        },
                    )
                    .outcome
                    .unwrap()
                else {
                    panic!("open")
                };
                (handle, Cookie::START)
            };
            assert_eq!(
                mount.check(if uncertain {
                    HeldReply::Answer
                } else {
                    HeldReply::Error
                }),
                Ok(())
            );
            mount.settle(SettledReply::NotAccepted);
            assert_eq!(mount.end(), uncertain);
            if uncertain {
                assert_eq!(mount.arrive(RequestId(999)).unwrap_err(), VfsError::Stale);
            } else {
                let before = rig.calls();
                refused(rig.page(&mut mount, &handle, node, cookie), VfsError::Stale);
                finish(&mut mount, HeldReply::Answer, ACCEPTED);
                assert_eq!(rig.calls(), before);
                let sibling = directory_open(&rig, &mut mount, node);
                assert_eq!(mount.release(HandleKind::Directory, node, &sibling), Ok(()));
                assert_eq!(mount.release(HandleKind::Directory, node, &handle), Ok(()));
            }
        }
    }
}

#[test]
fn page_after_replay_checks_version_before_grant_or_invalid_contents() {
    for grant in [0, 8] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        qualified_start(&rig);
        let mut mount = start(&rig, &mut owner).unwrap();
        let node = crossed(&rig, &mut mount);
        let handle = directory_open(&rig, &mut mount, node);
        queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
        let (status, mut contents) = rig.directory(31);
        patch(&mut contents, STATUS_START + 16, 32);
        patch(&mut contents, STATUS_START + 28, grant);
        patch(&mut contents, STATUS_START + 32, grant);
        contents[8..STATUS_START].fill(0);
        rig.fs(&status);
        rig.fs(&contents);
        refused(
            rig.page(&mut mount, &handle, node, Cookie::START),
            VfsError::Stale,
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
        let (_, mut ungranted) = rig.directory(31);
        patch(&mut ungranted, STATUS_START + 28, grant);
        patch(&mut ungranted, STATUS_START + 32, 0);
        rig.fs(&status);
        rig.fs(&ungranted);
        refused(
            rig.page(&mut mount, &handle, node, Cookie::START),
            VfsError::Access,
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
        let (_, good) = rig.directory(31);
        rig.fs(&status);
        rig.fs(&good);
        accept_page_with_component(&rig, &mut mount, &handle, node);
    }
}

#[test]
fn text_fetch_checks_kind_execute_extent_and_version_and_keeps_ordinary_links() {
    for (word, value, expected) in [
        (4, 1, VfsError::Stale),
        (36, 0o755, VfsError::Stale),
        (12, 12, VfsError::Protocol),
        (16, 49, VfsError::Stale),
    ] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        qualified_start(&rig);
        let mut mount = start(&rig, &mut owner).unwrap();
        let (holder, directory) = rig.directory(21);
        let text = text_status(&rig, TARGET, [8; 2]);
        let mut fetched = text.clone();
        patch(&mut fetched, word, value);
        rig.queue(&[&holder, &directory, &text, &data_body(TARGET, &fetched)]);
        let before = rig.calls().len();
        refused(lookup(&rig, &mut mount, ROOT), expected);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(rig.calls().len() - before, 6);
    }
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let (holder, directory) = rig.directory(21);
    let mut symbolic = text_status(&rig, TARGET, [8; 2]);
    patch(&mut symbolic, 36, 0o755);
    rig.queue(&[&holder, &directory, &symbolic]);
    let answer = lookup(&rig, &mut mount, ROOT);
    let Reply::Entry(attributes) = answer.outcome.unwrap() else {
        panic!("symbolic entry")
    };
    assert_eq!(attributes.kind, NodeKind::SymbolicLink);
    assert_eq!(
        attributes.size.bytes(),
        u64::try_from(TARGET.len()).unwrap()
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    rig.queue(&[&symbolic, &data_body(TARGET, &symbolic)]);
    let (env, caller) = rig.caller(&mut mount);
    let answer = mount.answer(
        &env,
        MountRequest::ReadLink {
            caller: &caller,
            node: attributes.node,
        },
    );
    let Reply::LinkTarget(target) = answer.outcome.unwrap() else {
        panic!("link target")
    };
    assert_eq!(target.as_bytes(), TARGET);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
}

fn assert_finished(
    rig: &Rig,
    mount: &mut Runner<'_, '_>,
    handle: &HandleCap,
    node: NodeId,
    cookie: Option<Cookie>,
) {
    let before = rig.calls();
    refused(information(rig, mount, handle, node), VfsError::Stale);
    finish(mount, HeldReply::Answer, ACCEPTED);
    if let Some(cookie) = cookie {
        for old in [cookie, Cookie::START] {
            refused(rig.page(mount, handle, node, old), VfsError::Stale);
            finish(mount, HeldReply::Answer, ACCEPTED);
        }
    }
    assert_eq!(rig.calls(), before);
}

#[test]
fn crossed_opens_stop_at_each_missing_entry_value() {
    for second_slot in [false, true] {
        for missing in [992, 996, 1008] {
            let rig = Rig::new();
            let mut owner = rig.owner();
            qualified_start(&rig);
            let mut mount = start(&rig, &mut owner).unwrap();
            let node = crossed(&rig, &mut mount);
            let mut entry = if second_slot {
                second_entry(&rig, VOLUME + 2)
            } else {
                rig.frames.replies[0].clone()
            };
            patch(
                &mut entry,
                missing,
                if missing == 1008 { 0x5000 } else { 0 },
            );
            if second_slot {
                queue_selection(&rig);
                second_location(&rig, &entry, None);
            } else {
                rig.location(&entry, None);
            }
            let before = rig.calls().len();
            let (env, caller) = rig.caller(&mut mount);
            refused(
                mount.answer(
                    &env,
                    MountRequest::OpenDirectory {
                        caller: &caller,
                        node,
                    },
                ),
                VfsError::Offline,
            );
            assert_eq!(rig.calls().len() - before, if second_slot { 7 } else { 1 });
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
        }
    }
}

#[test]
fn earlier_tickets_outrank_target_entry_and_address_refusals() {
    for address in [false, true] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        qualified_start(&rig);
        let mut mount = start(&rig, &mut owner).unwrap();
        queue_selection(&rig);
        let mut target = second_entry(&rig, VOLUME + 2);
        let mut foreign = rig.frames.replies[1].clone();
        foreign[56..60].copy_from_slice(&NEXT_ADDRESS.octets());
        if address {
            second_location(&rig, &target, None);
            rig.script.read(suspect());
            let (peer, service, _) = endpoint(0);
            let call = rig.vl_call.get() + 1;
            queue_body(
                &rig.script,
                call,
                (peer, service, rig.vl_connection.get()),
                &foreign,
            );
            rig.vl_call.set(call);
        } else {
            patch(&mut target, 1008, 0x5000);
            rig.script.read(suspect());
            second_location(&rig, &target, None);
        }
        let before = rig.calls().len();
        refused(lookup(&rig, &mut mount, ROOT), VfsError::Stale);
        assert_eq!(rig.calls().len() - before, if address { 8 } else { 7 });
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
}

#[test]
fn broken_prefix_stops_before_target_root_contact() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    queue_selection(&rig);
    rig.script.read(suspect());
    second_location(
        &rig,
        &second_entry(&rig, VOLUME + 2),
        Some(&rig.frames.replies[1]),
    );
    rig.fs(&rig.directory(31).0);
    let before = rig.calls().len();
    refused(lookup(&rig, &mut mount, ROOT), VfsError::Stale);
    assert_eq!(rig.calls().len() - before, 7);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
}

#[test]
fn a_break_during_each_later_file_call_stops_at_that_call() {
    for broken_call in 0..5 {
        let rig = Rig::new();
        let mut owner = rig.owner();
        qualified_start(&rig);
        let mut mount = start(&rig, &mut owner).unwrap();
        let (holder, directory) = rig.directory(21);
        let text = text_status(&rig, TARGET, [8; 2]);
        rig.queue(&[]);
        for (index, body) in [&holder, &directory, &text, &data_body(TARGET, &text)]
            .into_iter()
            .enumerate()
        {
            if index == broken_call {
                rig.script.read(suspect());
            }
            rig.fs(body);
        }
        second_location(
            &rig,
            &second_entry(&rig, VOLUME + 2),
            Some(&rig.frames.replies[1]),
        );
        if broken_call == 4 {
            rig.script.read(suspect());
        }
        rig.fs(&rig.directory(31).0);
        let before = rig.calls().len();
        refused(lookup(&rig, &mut mount, ROOT), VfsError::Stale);
        assert_eq!(
            rig.calls().len() - before,
            if broken_call == 4 { 9 } else { 3 + broken_call }
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
}

#[test]
fn a_broken_prefix_cannot_finish_a_handle_on_the_target_entry() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let node = crossed(&rig, &mut mount);
    let handle = directory_open(&rig, &mut mount, node);
    queue_selection(&rig);
    rig.script.read(suspect());
    second_location(&rig, &second_entry(&rig, VOLUME + 4), None);
    let before = rig.calls().len();
    refused(
        information(&rig, &mut mount, &handle, node),
        VfsError::Stale,
    );
    assert_eq!(rig.calls().len() - before, 7);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
    rig.fs(&rig.directory(31).0);
    assert!(matches!(
        information(&rig, &mut mount, &handle, node).outcome,
        Ok(Reply::Attributes(_))
    ));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(mount.release(HandleKind::Directory, node, &handle), Ok(()));
}
