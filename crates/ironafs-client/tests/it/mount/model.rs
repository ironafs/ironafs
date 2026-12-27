// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A seeded history of delivered references, directory cookies and refusals.

use super::*;

const SEED: u64 = 0x5160_448e_027c;
const STEPS: usize = 6000;

#[derive(Default)]
struct Model {
    live_file: Option<NodeId>,
    references: u64,
    last_node: u64,
    page: Option<(u32, Vec<Cookie>)>,
    directory: Option<HandleCap>,
}

#[test]
fn mixed_requests_match_model_after_every_step() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let mut model = Model {
        last_node: 1,
        ..Model::default()
    };
    let random = SeededRng::new(SEED);
    let mut exercised = [0_usize; 10];
    for step in 0..STEPS {
        let mut draw = [0; 4];
        random.fill(&mut draw).unwrap();
        let action = usize::from(draw[0] % 10);
        exercised[action] += 1;
        let version = 21 + u32::from(draw[1] % 2);
        let progress = format!("seed {SEED:#x}, step {step}, action {action}");
        match action {
            0..=2 => {
                let expected = model.live_file.unwrap_or_else(|| {
                    model.last_node += 1;
                    NodeId(model.last_node)
                });
                let answer = rig.lookup(&mut mount, b"small.txt", version);
                assert_eq!(entry(answer), expected, "{progress}");
                match action {
                    0 => {
                        finish(&mut mount, HeldReply::Answer, ACCEPTED);
                        model.live_file = Some(expected);
                        model.references += 1;
                    }
                    1 => finish(&mut mount, HeldReply::Error, SettledReply::NotAccepted),
                    _ => {
                        rig.script.read(suspect());
                        assert_eq!(
                            mount.check(HeldReply::Answer),
                            Err(VfsError::Stale),
                            "{progress}"
                        );
                        mount.settle(SettledReply::NotAccepted);
                        assert!(!mount.end(), "{progress}");
                    }
                }
            }
            3 => {
                let count = 1 + u64::from(draw[2] % 4);
                let node = model.live_file.unwrap_or(NodeId(model.last_node));
                mount.forget(node, count);
                assert!(!mount.end(), "{progress}");
                model.references = model.references.saturating_sub(count);
                if model.references == 0 {
                    model.live_file = None;
                }
            }
            4 => {
                let (envelope, caller) = rig.caller(&mut mount);
                refused(
                    mount.answer(
                        &envelope,
                        MountRequest::Access {
                            caller: &caller,
                            node: ROOT,
                            mask: AccessMask::from_bits(2).unwrap(),
                        },
                    ),
                    VfsError::ReadOnly,
                );
                finish(&mut mount, HeldReply::Answer, ACCEPTED);
            }
            _ => {
                if model.directory.is_none() {
                    model.directory = Some(rig.open_directory(&mut mount));
                }
                directory_step(
                    &rig, &mut mount, &mut model, action, version, draw[2], &progress,
                );
            }
        }
        assert_reference(&rig, &mut mount, &model, &progress);
    }
    assert!(
        exercised.iter().all(|&count| count > 100),
        "seed {SEED:#x}: {exercised:?}"
    );
    assert_eq!(rig.wire_draw.calls(), 2);
}

#[track_caller]
fn assert_reference(rig: &Rig, mount: &mut Runner<'_, '_>, model: &Model, progress: &str) {
    let (envelope, caller) = rig.caller(mount);
    let node = model.live_file.unwrap_or(NodeId(model.last_node.max(2)));
    if model.references > 0 {
        rig.queue(&[&rig.file_status(4)]);
    }
    let answer = mount.answer(
        &envelope,
        MountRequest::GetAttributes {
            caller: &caller,
            node,
        },
    );
    if model.references == 0 {
        assert_eq!(answer.outcome.unwrap_err(), VfsError::Stale, "{progress}");
    } else {
        let Reply::Attributes(attrs) = answer.outcome.unwrap() else {
            panic!("{progress}: expected visible reference");
        };
        assert_eq!((attrs.node, attrs.size.bytes()), (node, 4), "{progress}");
    }
    finish(mount, HeldReply::Answer, ACCEPTED);
}

fn directory_step(
    rig: &Rig,
    mount: &mut Runner<'_, '_>,
    model: &mut Model,
    action: usize,
    version: u32,
    sample: u8,
    progress: &str,
) {
    let dir = model.directory.as_ref().unwrap();
    let (status, contents) = rig.directory(version);
    match action {
        5 | 6 => {
            rig.queue(&[&status, &contents]);
            let new = listing(rig.page(mount, dir, ROOT, Cookie::START));
            let entries = usize::from(sample % 4);
            assert_eq!(new.entries().len(), 3, "{progress}");
            if action == 5 {
                let cookies = new
                    .entries()
                    .iter()
                    .take(entries)
                    .map(|entry| entry.next)
                    .collect();
                finish(mount, HeldReply::Answer, SettledReply::Accepted { entries });
                model.page = Some((version, cookies));
            } else {
                finish(mount, HeldReply::Error, SettledReply::NotAccepted);
            }
        }
        7 | 8 => {
            let known = model
                .page
                .as_ref()
                .and_then(|(version, cookies)| cookies.first().map(|&cookie| (*version, cookie)));
            let cookie = known.map_or(Cookie(1), |(_, cookie)| cookie);
            if known.is_some() {
                rig.queue(&[&status, &contents]);
            }
            let result = rig.page(mount, dir, ROOT, cookie);
            if known.is_some_and(|(seen, _)| seen == version) {
                let page = listing(result);
                assert_eq!(page.entries()[0].name.as_bytes(), b"mid.bin", "{progress}");
                assert_eq!(page.entries().len(), 2, "{progress}");
            } else {
                assert_eq!(result.outcome.unwrap_err(), VfsError::Stale, "{progress}");
            }
            finish(mount, HeldReply::Answer, ACCEPTED);
        }
        _ => {
            let mut moved = rig.frames.replies[0].clone();
            patch(&mut moved, 996, VOLUME + 2);
            rig.location(&moved, None);
            assert_eq!(
                rig.page(mount, dir, ROOT, Cookie::START)
                    .outcome
                    .unwrap_err(),
                VfsError::Stale,
                "{progress}"
            );
            finish(mount, HeldReply::Answer, ACCEPTED);
            assert_eq!(
                rig.page(mount, dir, ROOT, Cookie::START)
                    .outcome
                    .unwrap_err(),
                VfsError::Stale,
                "{progress}"
            );
            finish(mount, HeldReply::Answer, ACCEPTED);
            assert_eq!(
                mount.release(HandleKind::Directory, ROOT, dir),
                Ok(()),
                "{progress}"
            );
            model.directory = None;
            model.page = None;
        }
    }
}

#[test]
fn connections_are_kept() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    for count in 0..5000 {
        rig.queue(&[&rig.frames.replies[2]]);
        let (envelope, caller) = rig.caller(&mut mount);
        let outcome = mount
            .answer(
                &envelope,
                MountRequest::GetAttributes {
                    caller: &caller,
                    node: ROOT,
                },
            )
            .outcome;
        assert!(
            matches!(outcome, Ok(Reply::Attributes(_))),
            "request {count}: {outcome:?}"
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    assert_eq!(rig.wire_draw.calls(), 2);
    assert_eq!(rig.calls().len(), 15_003);
}
