// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Holder, mount-text and target-root replay on kept routes.

use super::*;

pub(super) fn queue_holder(rig: &Rig, target: &[u8]) {
    let (holder, directory) = rig.directory(21);
    let text = text_status(rig, target, [8; 2]);
    for body in [&holder, &directory, &text, &data_body(target, &text)] {
        rig.fs(body);
    }
}

#[test]
fn kept_routes_replay_holder_text_root_and_search() {
    for (case, error, calls) in [
        ("holder kind", VfsError::Stale, &[132][..]),
        ("holder rights", VfsError::Access, &[132]),
        ("text rights", VfsError::Access, &[132, 65537, 132]),
        ("changed text", VfsError::Stale, &[132, 65537, 132, 65537]),
        ("root kind", VfsError::Stale, &[132, 65537, 132, 65537, 132]),
        (
            "search rights",
            VfsError::Access,
            &[132, 65537, 132, 65537, 132, 132],
        ),
    ] {
        let rig = Rig::new();
        let account = Account::new(ROOM);
        let mut service = owner(&rig, &account);
        let mut mount = trial_for(&rig, &mut service, false);
        fill(&rig, &mut mount);
        edge(&rig, true);
        let node = entry(lookup(&rig, &mut mount, ROOT));
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        let before = rig.calls().len();
        rig.script.would_block();
        match case {
            "holder kind" => rig.fs(&rig.file_status(1)),
            "holder rights" => rig.fs(&status_body(&rig.frames, 2, 2048, [0, 0])),
            "text rights" => {
                let (holder, directory) = rig.directory(21);
                rig.fs(&holder);
                rig.fs(&directory);
                rig.fs(&text_status(&rig, TARGET, [0, 0]));
            }
            "changed text" => queue_holder(&rig, b"%elsewhere."),
            "root kind" => {
                queue_holder(&rig, TARGET);
                rig.fs(&rig.file_status(1));
            }
            _ => {
                queue_holder(&rig, TARGET);
                rig.fs(&rig.directory(31).0);
                let mut denied = rig.directory(31).0;
                patch(&mut denied, 28, 0);
                patch(&mut denied, 32, 0);
                rig.fs(&denied);
            }
        }
        crossed_status(
            &rig,
            &mut mount,
            node,
            Some(AccessMask::EXECUTE),
            Err(error),
            false,
        );
        assert_eq!(&rig.calls()[before..], calls, "{case}");
    }
}
