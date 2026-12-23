// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for reading the tree's revision, running the host's tools, and
//! printing each step as it ends.

use std::fs;
use std::io::{self, Write};

#[cfg(unix)]
use super::HostRun;
use super::{Recorder, source_revision};
use crate::cell::Failure;
use crate::cell::archive::tests::fixture_definition;
use crate::cell::definition::Arch;
use crate::cell::runtime::tests::{FakeRun, failed, ok};
use crate::cell::runtime::{Ran, Run, Step};

const COMMIT: &str = "40cc7203a4cd2e272ee785aab847cd1d0535f875";

/// A host whose clock always shows one time.
pub(in crate::cell) fn host() -> FakeRun {
    let mut host = FakeRun::strict();
    host.respond("time", |_| ok(b"2026-12-22T07:59:34.000Z\n"));
    host
}

#[test]
fn source_revision_reads_a_checkout_a_branch_and_a_linked_worktree() {
    let root = crate::fixture::test_dir("cell-revision").unwrap();
    let git = root.join(".git");
    let line = format!("{COMMIT}\n");
    assert_eq!(source_revision(&root), None);

    fs::create_dir_all(git.join("refs/heads")).unwrap();
    fs::write(git.join("HEAD"), &line).unwrap();
    assert_eq!(source_revision(&root).as_deref(), Some(COMMIT));

    fs::write(git.join("HEAD"), "ref: refs/heads/topic\n").unwrap();
    assert_eq!(source_revision(&root), None);
    let packed = format!("# pack-refs with: peeled\n{COMMIT} refs/heads/topic\n");
    fs::write(git.join("packed-refs"), packed).unwrap();
    assert_eq!(source_revision(&root).as_deref(), Some(COMMIT));
    fs::write(git.join("refs/heads/topic"), "not a commit\n").unwrap();
    assert_eq!(source_revision(&root), None);
    fs::write(git.join("refs/heads/topic"), line.replace('4', "5")).unwrap();
    assert_eq!(source_revision(&root), Some(COMMIT.replace('4', "5")));

    let (tree, linked) = (root.join("tree"), git.join("worktrees/tree"));
    fs::create_dir_all(&tree).unwrap();
    fs::create_dir_all(&linked).unwrap();
    fs::write(tree.join(".git"), format!("gitdir: {}\n", linked.display())).unwrap();
    fs::write(linked.join("commondir"), "../..\n").unwrap();
    fs::write(linked.join("HEAD"), "ref: refs/heads/topic\n").unwrap();
    assert_eq!(source_revision(&tree), Some(COMMIT.replace('4', "5")));
    fs::remove_dir_all(&root).unwrap();
}

#[cfg(unix)]
#[test]
fn host_run_gives_the_tool_its_input_and_caps_its_output() {
    let step = Step {
        stdin: Some(b"four".to_vec()),
        limit: 4,
        ..Step::new("tool", ["cat"])
    };
    assert_eq!(HostRun.run(&step), Ok(ok(b"four")));
    let over = Step { limit: 3, ..step };
    assert_eq!(
        HostRun.run(&over),
        Err(Failure::OutputLimit {
            step: "tool",
            limit: 3
        })
    );
}

/// What a recorder that shows answers prints for `step` on `run`.
fn printed(mut run: FakeRun, step: &Step, ran: Ran) -> String {
    run.script(step.name, ran);
    let mut output = Vec::new();
    let mut recorder = Recorder::new(run, host(), &mut output);
    recorder.answers = true;
    recorder.run(step).unwrap();
    String::from_utf8(output).unwrap()
}

#[test]
fn recorder_shows_a_containers_text_only_escaped_and_cut() {
    let hostile = "\u{1b}[2J\r\u{9b}\u{202e}";
    let ran = Ran {
        stderr: hostile.into(),
        ..ok(format!("{hostile}\n{}\n\u{ff}\n", "x".repeat(5000)).as_bytes())
    };

    let shown = printed(FakeRun::strict(), &Step::new("ask", ["exec", "a\nb"]), ran);

    assert!(
        shown.starts_with(
            "step ask\n  docker \"exec\" \"a\\nb\"\n  2026-12-22T07:59:34.000Z to \
         2026-12-22T07:59:34.000Z: exit 0\n  output:\n  | \\u{1b}[2J\\r\\u{9b}\\u{202e}\n  | xxx"
        ),
        "{shown}"
    );
    assert!(
        shown.contains("x (cut: the first 4096 of 5000 bytes)\n"),
        "{shown}"
    );
    assert!(
        shown.ends_with("  error output:\n  | \\u{1b}[2J\\r\\u{9b}\\u{202e}\n"),
        "{shown}"
    );
    assert!(
        shown.chars().all(|ch| ch == '\n' || !ch.is_control()),
        "{shown}"
    );
}

#[test]
fn recorder_shows_nothing_of_a_secret_step() {
    let step = Step {
        secret: true,
        ..Step::new("add key", ["exec", "KEY"])
    };
    let shown = printed(FakeRun::strict(), &step, ok(b"KEY\n"));

    assert!(!shown.contains("KEY"), "{shown}");
    assert!(
        shown.ends_with("  (output withheld: secret step)\n"),
        "{shown}"
    );
}

/// A job log that cannot be written to.
struct Unwritable;

impl Write for Unwritable {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("planted"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn recorder_that_cannot_write_or_tell_the_time_stops_no_step_but_fails_the_run() {
    let lost = Failure::Io {
        operation: "write the run's record",
        path: "standard output".into(),
        error: "planted".to_owned(),
    };
    let mut output = Unwritable;
    let mut recorder = Recorder::new(FakeRun::default(), host(), &mut output);
    assert_eq!(recorder.run(&Step::new("remove", ["rm"])), Ok(ok(b"")));
    assert_eq!(recorder.close(Ok(())), Err(lost));

    let mut clock = FakeRun::strict();
    clock.respond("time", |_| failed(1, b"no clock\n"));
    let mut output = Vec::new();
    let mut recorder = Recorder::new(FakeRun::default(), clock, &mut output);
    assert_eq!(recorder.run(&Step::new("remove", ["rm"])), Ok(ok(b"")));
    let failure = recorder.close(Err(Failure::Deadline("ask"))).unwrap_err();
    assert!(
        matches!(&failure, Failure::AndTeardown { failure, .. } if **failure == Failure::Deadline("ask")),
        "{failure:?}"
    );
}

#[test]
fn describe_refuses_a_digest_that_is_not_one() {
    for answer in ["", "x\n", "  -\n", &format!("{}\n", "0".repeat(64))] {
        let mut host = host();
        host.script("pin file's digest", ok(answer.as_bytes()));
        let mut output = Vec::new();
        let mut recorder = Recorder::new(FakeRun::strict(), host, &mut output);
        let missing = std::path::Path::new("no such tree");

        assert_eq!(
            recorder.describe(missing, "pins", &fixture_definition(), Arch::Amd64),
            Err(Failure::UnexpectedOutput {
                step: "pin file's digest",
                line: 1
            })
        );
        let shown = String::from_utf8(output).unwrap();
        assert!(
            shown.contains("source revision: none can be read here\n"),
            "{shown}"
        );
    }
}
