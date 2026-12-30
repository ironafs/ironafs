// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Mount identity checks before and during detach.

use super::*;

#[test]
fn f98d_replaced_mount_id_refuses_detach() {
    for (replacement, cutoff) in [
        (vec![TableRow::ironafs(MOUNT_ID + 1, TARGET)], true),
        (
            vec![
                TableRow::ironafs(MOUNT_ID, TARGET),
                TableRow::tmpfs(MOUNT_ID + 1, ROOT_ID, TARGET),
            ],
            true,
        ),
        (vec![TableRow::ironafs(MOUNT_ID + 1, TARGET)], false),
    ] {
        let clock = new_clock();
        let times = custom_times(&clock, Duration::from_millis(20), Duration::from_secs(30));
        let log = Rc::new(RefCell::new(Vec::new()));
        let elapsed = Rc::new(RefCell::new(Duration::ZERO));
        let mut child = if cutoff {
            StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed))
        } else {
            StubProcess::child_exits_after(
                Rc::clone(&log),
                Rc::clone(&elapsed),
                Duration::from_millis(10),
                ChildEnd::Success,
            )
        };
        let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed)).with_sibling();
        ops.on_sleep(move |count, step, clock, rows, _| {
            clock.advance(step).unwrap();
            if count == 1 {
                rows.retain(|row| row.path != TARGET);
                rows.extend(replacement.clone());
            }
        });

        let report = supervise_timed_parent(
            Path::new(TARGET),
            MOUNT_ID,
            times,
            RunMode::Lab.detach_wait(),
            &clock,
            &mut child,
            &mut ops,
        );

        assert_eq!(
            report.verdict,
            if cutoff {
                RunVerdict::CutOff
            } else {
                RunVerdict::Failed
            }
        );
        assert_eq!(exit_status(&report), 1);
        assert_eq!(report.detach.status, DetachStatus::Refused);
        assert!(
            !log.borrow()
                .iter()
                .any(|e| matches!(e, Event::SpawnDetach(_, _))),
            "must not start umount when mount ID changed"
        );
        assert!(
            ops.rows
                .borrow()
                .iter()
                .any(|row| row.id == SIBLING_ID && row.path == SIBLING)
        );
        let diag = diagnostics(&report.detach);
        assert!(diag.contains("detach refused and is unconfirmed"), "{diag}");
    }
}

#[test]
fn f98d_moved_mount_id_refuses_detach_and_names_path() {
    for cutoff in [true, false] {
        let clock = new_clock();
        let times = custom_times(&clock, Duration::from_millis(20), Duration::from_secs(30));
        let log = Rc::new(RefCell::new(Vec::new()));
        let elapsed = Rc::new(RefCell::new(Duration::ZERO));
        let mut child = if cutoff {
            StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed))
        } else {
            StubProcess::child_exits_after(
                Rc::clone(&log),
                Rc::clone(&elapsed),
                Duration::from_millis(10),
                ChildEnd::Success,
            )
        };
        let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed)).with_sibling();
        ops.on_sleep(|count, step, clock, rows, _| {
            clock.advance(step).unwrap();
            if count == 1 {
                for row in rows.iter_mut() {
                    if row.id == MOUNT_ID {
                        row.path = MOVED.into();
                    }
                }
            }
        });

        let report = supervise_timed_parent(
            Path::new(TARGET),
            MOUNT_ID,
            times,
            RunMode::Lab.detach_wait(),
            &clock,
            &mut child,
            &mut ops,
        );

        assert_eq!(
            report.verdict,
            if cutoff {
                RunVerdict::CutOff
            } else {
                RunVerdict::Failed
            }
        );
        assert_eq!(report.detach.status, DetachStatus::Refused);
        assert!(
            !log.borrow()
                .iter()
                .any(|e| matches!(e, Event::SpawnDetach(_, _))),
            "must not spawn umount when recorded ID moved"
        );
        let diag = diagnostics(&report.detach);
        assert!(diag.contains(MOVED), "must name moved path: {diag}");
        assert!(diag.contains("detach refused and is unconfirmed"), "{diag}");
    }
}

#[test]
fn f98d_child_mount_below_recorded_id_refuses_detach() {
    for cutoff in [true, false] {
        let clock = new_clock();
        let times = custom_times(&clock, Duration::from_millis(20), Duration::from_secs(30));
        let log = Rc::new(RefCell::new(Vec::new()));
        let elapsed = Rc::new(RefCell::new(Duration::ZERO));
        let mut child = if cutoff {
            StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed))
        } else {
            StubProcess::child_exits_after(
                Rc::clone(&log),
                Rc::clone(&elapsed),
                Duration::from_millis(10),
                ChildEnd::Success,
            )
        };
        let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed)).with_sibling();
        ops.rows
            .borrow_mut()
            .push(TableRow::tmpfs(200, MOUNT_ID, CHILD_SUB));

        let report = supervise_timed_parent(
            Path::new(TARGET),
            MOUNT_ID,
            times,
            RunMode::Lab.detach_wait(),
            &clock,
            &mut child,
            &mut ops,
        );

        assert_eq!(
            report.verdict,
            if cutoff {
                RunVerdict::CutOff
            } else {
                RunVerdict::Failed
            }
        );
        assert_eq!(report.detach.status, DetachStatus::Refused);
        assert!(
            !log.borrow()
                .iter()
                .any(|e| matches!(e, Event::SpawnDetach(_, _))),
            "must refuse before any detach command when child mount exists"
        );
        let diag = diagnostics(&report.detach);
        assert!(diag.contains(CHILD_SUB), "must name child mount: {diag}");
        assert!(diag.contains("detach refused and is unconfirmed"), "{diag}");
    }
}

#[test]
fn f98d_original_mount_id_detaches_only_its_own_target_path() {
    for cutoff in [true, false] {
        let clock = new_clock();
        let times = custom_times(&clock, Duration::from_millis(20), Duration::from_secs(30));
        let log = Rc::new(RefCell::new(Vec::new()));
        let elapsed = Rc::new(RefCell::new(Duration::ZERO));
        let mut child = if cutoff {
            StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed))
        } else {
            StubProcess::child_exits_after(
                Rc::clone(&log),
                Rc::clone(&elapsed),
                Duration::from_millis(10),
                ChildEnd::Success,
            )
        };
        let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed)).with_sibling();
        let expected_kind = if cutoff {
            DetachKind::ForcedLazy
        } else {
            DetachKind::Ordinary
        };
        ops.push_command(CommandSpec::exits(
            expected_kind,
            Duration::from_millis(10),
            true,
        ));

        let report = supervise_timed_parent(
            Path::new(TARGET),
            MOUNT_ID,
            times,
            RunMode::Lab.detach_wait(),
            &clock,
            &mut child,
            &mut ops,
        );

        assert_eq!(report.detach.status, DetachStatus::Confirmed);
        let spawned_targets: Vec<_> = log
            .borrow()
            .iter()
            .filter_map(|e| match e {
                Event::SpawnDetach(kind, path) => Some((*kind, path.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(spawned_targets, [(expected_kind, PathBuf::from(TARGET))]);
        assert!(
            !ops.rows.borrow().iter().any(|row| row.id == MOUNT_ID),
            "recorded mount must be absent"
        );
        assert!(
            ops.rows
                .borrow()
                .iter()
                .any(|row| row.id == SIBLING_ID && row.path == SIBLING),
            "sibling mount must stay untouched"
        );
    }
}

#[test]
fn post_mount_identify_failure_names_target_and_reports_unconfirmed() {
    let target = Path::new(TARGET);
    let good = format_table(&[TableRow::root(), TableRow::ironafs(MOUNT_ID, TARGET)]);
    let mut out = Vec::new();
    assert_eq!(
        identify_new_mount(Ok(good), target, &mut out).unwrap(),
        MOUNT_ID
    );
    assert_eq!(out, [] as [u8; 0]);

    let empty = format_table(&[TableRow::root()]);
    let wrong = format_table(&[TableRow::root(), TableRow::tmpfs(55, ROOT_ID, TARGET)]);
    for (label, table, expected_kind) in [
        (
            "read error (EMFILE)",
            Err(io::Error::from_raw_os_error(24)),
            io::ErrorKind::Other,
        ),
        (
            "malformed table",
            Ok(b"bad line\n".to_vec()),
            io::ErrorKind::InvalidData,
        ),
        ("mount missing", Ok(empty), io::ErrorKind::Other),
        ("other mount at target", Ok(wrong), io::ErrorKind::Other),
    ] {
        let mut out = Vec::new();
        let error = identify_new_mount(table, target, &mut out).unwrap_err();
        if label == "read error (EMFILE)" {
            assert_eq!(error.raw_os_error(), Some(24));
        } else {
            assert_eq!(error.kind(), expected_kind, "{label}: {error}");
        }
        let diag = String::from_utf8(out).unwrap();
        assert!(diag.contains(TARGET), "{label}: must name target: {diag}");
        assert!(
            diag.contains("detach is unconfirmed"),
            "{label}: must report unconfirmed detach: {diag}"
        );
    }
}
