// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for reading the tree's revision, running the host's tools, and
//! printing each step as it ends.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

#[cfg(unix)]
use super::HostRun;
use super::{Recorder, source_revision};
use crate::cell::Failure;
use crate::cell::archive::tests::{fixture_definition, sha256sum};
use crate::cell::definition::{Arch, DefinitionError};
use crate::cell::owned::tests::owned;
use crate::cell::runtime::tests::{FakeRun, failed, ok};
use crate::cell::runtime::{Ran, Run, Step};

/// The commit a test's tree has checked out.
pub(in crate::cell) const COMMIT: &str = "40cc7203a4cd2e272ee785aab847cd1d0535f875";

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
    let failed = |path: &Path, error: String| Failure::Io {
        operation: "read the source revision",
        path: path.to_path_buf(),
        error,
    };
    let none = failed(&git, "it gives no commit".to_owned());
    assert_eq!(source_revision(&root).as_ref(), Err(&none));

    fs::create_dir_all(git.join("refs/heads")).unwrap();
    fs::write(git.join("HEAD"), &line).unwrap();
    assert_eq!(source_revision(&root).as_deref(), Ok(COMMIT));

    fs::write(git.join("HEAD"), "ref: refs/heads/topic\n").unwrap();
    assert_eq!(source_revision(&root).as_ref(), Err(&none));
    let packed = format!("# pack-refs with: peeled\n{COMMIT} refs/heads/topic\n");
    fs::write(git.join("packed-refs"), packed).unwrap();
    assert_eq!(source_revision(&root).as_deref(), Ok(COMMIT));
    // A branch whose own file is there never has the packed commit, which
    // may be an older one.
    let loose = git.join("refs/heads/topic");
    fs::write(&loose, "not a commit\n").unwrap();
    assert_eq!(source_revision(&root), Err(none));
    fs::write(&loose, [0xff]).unwrap();
    let unread = fs::read_to_string(&loose).unwrap_err().to_string();
    assert_eq!(source_revision(&root), Err(failed(&loose, unread)));
    fs::write(&loose, line.replace('4', "5")).unwrap();
    assert_eq!(source_revision(&root), Ok(COMMIT.replace('4', "5")));

    let (tree, linked) = (root.join("tree"), git.join("worktrees/tree"));
    fs::create_dir_all(&tree).unwrap();
    fs::create_dir_all(&linked).unwrap();
    fs::write(tree.join(".git"), format!("gitdir: {}\n", linked.display())).unwrap();
    fs::write(linked.join("commondir"), "../..\n").unwrap();
    fs::write(linked.join("HEAD"), "ref: refs/heads/topic\n").unwrap();
    assert_eq!(source_revision(&tree), Ok(COMMIT.replace('4', "5")));
    fs::remove_dir_all(&root).unwrap();
}

#[cfg(unix)]
#[test]
fn host_run_gives_the_tool_its_input_and_returns_what_it_printed() {
    let step = Step {
        stdin: Some(b"four".to_vec()),
        ..Step::new("tool", ["cat"])
    };
    assert_eq!(HostRun.run(&step), Ok(ok(b"four")));
}

/// What a recorder that shows answers prints for `step` on `run`.
fn printed(mut run: FakeRun, step: &Step, ran: Ran) -> String {
    run.script(step.name, ran);
    let mut log = Log::new(usize::MAX);
    let mut recorder = Recorder::new(run, host(), &mut log);
    recorder.answers = true;
    recorder.run(step).unwrap();
    log.shown()
}

/// A job log that shows only what was flushed, and has room for `room`
/// entries.
struct Log {
    room: usize,
    held: Vec<u8>,
    flushed: Vec<u8>,
}

impl Log {
    fn new(room: usize) -> Self {
        Self {
            room,
            held: Vec::new(),
            flushed: Vec::new(),
        }
    }

    fn shown(self) -> String {
        String::from_utf8(self.flushed).unwrap()
    }
}

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let room = self.room.checked_sub(1);
        self.room = room.ok_or_else(|| io::Error::other("planted"))?;
        self.held.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flushed.append(&mut self.held);
        Ok(())
    }
}

#[test]
fn recorder_shows_a_containers_text_only_escaped() {
    let hostile = "\u{1b}[2J\r\u{9b}\u{202e}";
    let ran = Ran {
        stderr: hostile.into(),
        ..ok(format!("{hostile}\n").as_bytes())
    };

    let shown = printed(FakeRun::strict(), &Step::new("ask", ["exec", "a\nb"]), ran);

    assert!(
        shown.starts_with(
            "step ask\n  docker \"exec\" \"a\\nb\"\n  2026-12-22T07:59:34.000Z to \
         2026-12-22T07:59:34.000Z: exit 0\n  output:\n  | \\u{1b}[2J\\r\\u{9b}\\u{202e}\n"
        ),
        "{shown}"
    );
    assert!(
        shown.ends_with("  error output:\n  | \\u{1b}[2J\\r\\u{9b}\\u{202e}\n"),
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

#[test]
fn recorder_that_cannot_write_or_tell_the_time_stops_no_step_but_fails_the_run() {
    let lost = || Failure::Io {
        operation: "write the run's record",
        path: "standard output".into(),
        error: "planted".to_owned(),
    };
    // Neither the step's entry nor the last line; then only the last line.
    for room in [0, 1] {
        let mut output = Log::new(room);
        let mut recorder = Recorder::new(FakeRun::default(), host(), &mut output);
        assert_eq!(recorder.run(&Step::new("remove", ["rm"])), Ok(ok(b"")));
        assert_eq!(recorder.close(Ok(())), Err(lost()));
    }

    let mut clock = FakeRun::strict();
    clock.respond("time", |_| failed(1, b"no clock\n"));
    let mut output = Vec::new();
    let mut recorder = Recorder::new(FakeRun::default(), clock, &mut output);
    assert_eq!(recorder.run(&Step::new("remove", ["rm"])), Ok(ok(b"")));
    let failure = recorder.close(Ok(())).unwrap_err();
    assert!(
        matches!(&failure, Failure::Step { name: "time", .. }),
        "{failure:?}"
    );
    // The one line about the end says what is returned.
    let shown = String::from_utf8(output).unwrap();
    assert!(shown.ends_with(&format!("failed: {failure}\n")), "{shown}");
    assert!(!shown.contains("passed"), "{shown}");
}

#[test]
fn describe_and_diagnose_show_no_control_character() {
    let root = crate::fixture::test_dir("cell-describe").unwrap();
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::write(root.join(".git/HEAD"), COMMIT).unwrap();
    let hostile = "\u{1b}[2J\u{202e}";
    let mut host = host();
    host.respond("pin file's digest", sha256sum);
    let mut engine = FakeRun::strict();
    engine.script("machine", ok(format!("{hostile}\n").as_bytes()));
    engine.script("machine", ok(b"Ubuntu\n"));
    let mut log = Log::new(usize::MAX);
    let mut recorder = Recorder::new(engine, host, &mut log);
    let mut definition = fixture_definition();
    let mut describe = || recorder.describe(&root, "", &definition, Arch::Amd64, hostile);
    let refused = Failure::UnexpectedOutput {
        step: "machine",
        line: 1,
    };
    assert_eq!(describe(), Err(refused));
    assert_eq!(describe(), Ok(()));
    let failure = Failure::NotStopped(hostile.to_owned());
    // As the install refuses it.
    definition
        .image
        .platforms
        .retain(|(arch, _)| *arch != Arch::Amd64);
    let unpinned = DefinitionError::MissingArch { arch: "amd64" };
    assert_eq!(
        recorder.describe(&root, "", &definition, Arch::Amd64, ""),
        Err(Failure::Definition(vec![unpinned]))
    );
    let failed = Err(failure);
    recorder.diagnose(&failed, &owned());
    recorder.close(failed).unwrap_err();
    fs::remove_dir_all(&root).unwrap();

    let shown = log.shown();
    assert_eq!(shown.matches(r"\u{1b}[2J\u{202e}").count(), 3, "{shown}");
    assert!(
        shown
            .chars()
            .all(|ch| ch == '\n' || !(ch.is_control() || ch == '\u{202e}')),
        "{shown}"
    );
}
