// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for recognition, installation, backup and removal of managed hooks.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::{Error, HOOK_HEADER, install_in, uninstall_in};
use crate::files;
use crate::files::tests::entries;

/// The staged name a write for `tag` gets now, as the text before its
/// number and that number: taken from a staged write in `directory` that
/// publishes nothing ([`files::write_staged`] gives the scheme).
fn staged_name(directory: &Path, tag: &str) -> (String, u64) {
    let mut staged_at = None;
    files::write_staged(
        directory,
        tag,
        |_| Ok(()),
        |staged| {
            staged_at = Some(staged.to_path_buf());
            Ok(())
        },
        |operation, path, error| Error::path_io(operation, path)(error),
    )
    .unwrap();
    let name = staged_at
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let (prefix, number) = name.rsplit_once('-').unwrap();
    (prefix.to_owned(), number.parse().unwrap())
}

/// What [`Obstructing`] puts at a staged name.
#[derive(Clone, Copy)]
enum Obstacle {
    /// A directory holding a file: it cannot be removed as a file.
    Directory,
    /// A file: removing the staged name removes it.
    File,
}

/// A report writer that acts as another writer in the hooks directory
/// would: when the first report reaches it, which is after that hook's
/// rename, it puts an [`Obstacle`] at the staged name the hook was written
/// under. It cannot see that name, so it takes every name numbered after
/// `before`, a number [`staged_name`] gave before the install, and before
/// the one a staged write gets now; the hook's is among them.
struct Obstructing {
    directory: PathBuf,
    tag: &'static str,
    before: u64,
    obstacle: Obstacle,
    placed: Vec<PathBuf>,
    report: Vec<u8>,
}

impl Obstructing {
    fn new(directory: &Path, tag: &'static str, obstacle: Obstacle) -> Self {
        let (_, before) = staged_name(directory, tag);
        Self {
            directory: directory.to_path_buf(),
            tag,
            before,
            obstacle,
            placed: Vec::new(),
            report: Vec::new(),
        }
    }
}

impl Write for Obstructing {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        if self.placed.is_empty() {
            let (prefix, now) = staged_name(&self.directory, self.tag);
            for number in self.before + 1..now {
                let path = self.directory.join(format!("{prefix}-{number}"));
                match self.obstacle {
                    Obstacle::Directory => {
                        fs::create_dir(&path)?;
                        fs::write(path.join("kept"), b"kept")?;
                    }
                    Obstacle::File => fs::write(&path, b"kept")?,
                }
                self.placed.push(path);
            }
        }
        self.report.extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A report writer that cannot be written to.
struct Unwritable;

impl Write for Unwritable {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("planted report failure"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn uninstall_removes_only_the_exact_text_of_a_version() {
    let directory = crate::fixture::test_dir("hook-exact").unwrap();
    let path = directory.join("pre-push");
    for command in ["exec cargo xtask pre-push\n", "exec cargo xtask check\n"] {
        fs::write(&path, format!("{HOOK_HEADER}{command}")).unwrap();
        uninstall_in(&directory).unwrap();
        assert_eq!(entries(&directory), [] as [&str; 0]);
    }
    for foreign in [
        "#!/bin/sh\nexec cargo xtask pre-push\n".to_owned(),
        format!("#!/bin/sh\n{HOOK_HEADER}exec cargo xtask pre-push\n"),
        HOOK_HEADER.to_owned(),
    ] {
        fs::write(&path, &foreign).unwrap();
        assert!(matches!(
            uninstall_in(&directory),
            Err(Error::ForeignHook(refused)) if refused == path
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), foreign);
    }
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn install_adds_commit_msg_alongside_an_existing_managed_pre_push() {
    let directory = crate::fixture::test_dir("hook-install").unwrap();
    let pre_push = directory.join("pre-push");
    let commit_msg = directory.join("commit-msg");
    let existing = format!("{HOOK_HEADER}exec cargo xtask pre-push\n");
    fs::write(&pre_push, &existing).unwrap();

    let mut output = Vec::new();
    install_in(&directory, false, &mut output).unwrap();
    install_in(&directory, false, &mut output).unwrap();
    assert_eq!(fs::read_to_string(&pre_push).unwrap(), existing);
    assert_eq!(
        fs::read_to_string(&commit_msg).unwrap(),
        format!("{HOOK_HEADER}exec cargo xtask trailers commit \"$1\"\n")
    );
    assert_eq!(output, [] as [u8; 0]);

    uninstall_in(&directory).unwrap();
    uninstall_in(&directory).unwrap();
    for path in [pre_push, commit_msg] {
        assert_eq!(
            path.symlink_metadata().unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
    }
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn install_brings_a_managed_hook_with_old_contents_up_to_date() {
    let directory = crate::fixture::test_dir("hook-old").unwrap();
    let pre_push = directory.join("pre-push");
    fs::write(&pre_push, format!("{HOOK_HEADER}exec cargo xtask check\n")).unwrap();

    let mut output = Vec::new();
    install_in(&directory, false, &mut output).unwrap();

    assert_eq!(
        fs::read_to_string(&pre_push).unwrap(),
        format!("{HOOK_HEADER}exec cargo xtask pre-push\n")
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        assert_eq!(
            pre_push.metadata().unwrap().permissions().mode() & 0o777,
            0o755
        );
    }
    assert_eq!(entries(&directory), ["commit-msg", "pre-push"]);
    assert_eq!(output, [] as [u8; 0]);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn install_and_uninstall_treat_an_edited_managed_hook_as_foreign() {
    let directory = crate::fixture::test_dir("hook-edited").unwrap();
    for (name, command) in [
        ("pre-push", "exec cargo xtask check\n"),
        ("commit-msg", "exec cargo xtask trailers commit \"$1\"\n"),
    ] {
        let path = directory.join(name);
        let edited = format!("{HOOK_HEADER}./own-check || exit 1\n{command}");
        fs::write(&path, &edited).unwrap();

        let mut output = Vec::new();
        assert!(matches!(
            install_in(&directory, false, &mut output),
            Err(Error::ForeignHook(foreign)) if foreign == path
        ));
        assert!(matches!(
            uninstall_in(&directory),
            Err(Error::ForeignHook(foreign)) if foreign == path
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), edited);

        install_in(&directory, true, &mut output).unwrap();
        let backup = directory.join(format!("{name}.xtask-backup"));
        assert_eq!(fs::read_to_string(&backup).unwrap(), edited);
        assert_eq!(
            String::from_utf8(output).unwrap(),
            format!("moved existing hook to {}\n", backup.display())
        );
    }
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn foreign_hook_blocks_install_and_uninstall_without_overwriting_either_hook() {
    let directory = crate::fixture::test_dir("hook-foreign").unwrap();
    let pre_push = directory.join("pre-push");
    let commit_msg = directory.join("commit-msg");
    fs::write(&commit_msg, b"foreign hook").unwrap();

    let mut output = Vec::new();
    assert!(matches!(
        install_in(&directory, false, &mut output),
        Err(Error::ForeignHook(path)) if path == commit_msg
    ));
    assert_eq!(
        pre_push.symlink_metadata().unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    let managed = format!("{HOOK_HEADER}exec cargo xtask pre-push\n");
    fs::write(&pre_push, &managed).unwrap();
    assert!(matches!(
        uninstall_in(&directory),
        Err(Error::ForeignHook(path)) if path == commit_msg
    ));
    assert_eq!(fs::read_to_string(&pre_push).unwrap(), managed);
    assert_eq!(fs::read(&commit_msg).unwrap(), b"foreign hook");
    assert_eq!(output, [] as [u8; 0]);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn forced_install_moves_both_foreign_hooks_and_refuses_an_existing_backup() {
    let directory = crate::fixture::test_dir("hook-backup").unwrap();
    let pre_push = directory.join("pre-push");
    let commit_msg = directory.join("commit-msg");
    let pre_push_backup = directory.join("pre-push.xtask-backup");
    let commit_msg_backup = directory.join("commit-msg.xtask-backup");
    fs::write(&pre_push, b"original pre-push").unwrap();
    fs::write(&commit_msg, b"original commit-msg").unwrap();
    fs::write(&commit_msg_backup, b"existing backup").unwrap();

    let mut output = Vec::new();
    assert!(matches!(
        install_in(&directory, true, &mut output),
        Err(Error::PathIo { path, source, .. })
            if path == commit_msg_backup && source.kind() == io::ErrorKind::AlreadyExists
    ));
    assert_eq!(fs::read(&pre_push).unwrap(), b"original pre-push");
    assert_eq!(fs::read(&commit_msg).unwrap(), b"original commit-msg");
    assert_eq!(fs::read(&commit_msg_backup).unwrap(), b"existing backup");
    assert_eq!(output, [] as [u8; 0]);

    fs::remove_file(&commit_msg_backup).unwrap();
    install_in(&directory, true, &mut output).unwrap();
    for (path, backup, original, command) in [
        (
            pre_push,
            pre_push_backup,
            "original pre-push",
            "exec cargo xtask pre-push\n",
        ),
        (
            commit_msg,
            commit_msg_backup,
            "original commit-msg",
            "exec cargo xtask trailers commit \"$1\"\n",
        ),
    ] {
        let report = String::from_utf8_lossy(&output);
        assert!(report.contains(&format!("moved existing hook to {}", backup.display())));
        assert_eq!(fs::read_to_string(&backup).unwrap(), original);
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!("{HOOK_HEADER}{command}")
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o755);
        }
    }
    uninstall_in(&directory).unwrap();
    assert_eq!(fs::read_dir(&directory).unwrap().count(), 2);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn install_links_both_hooks_and_leaves_nothing_staged() {
    let directory = crate::fixture::test_dir("hook-link").unwrap();

    let mut output = Vec::new();
    install_in(&directory, false, &mut output).unwrap();

    assert_eq!(entries(&directory), ["commit-msg", "pre-push"]);
    assert_eq!(output, [] as [u8; 0]);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn forced_install_succeeds_when_a_directory_then_holds_its_staged_name() {
    let directory = crate::fixture::test_dir("hook-staged-directory").unwrap();
    let pre_push = directory.join("pre-push");
    let backup = directory.join("pre-push.xtask-backup");
    fs::write(&pre_push, b"original pre-push").unwrap();

    let mut output = Obstructing::new(&directory, "pre-push", Obstacle::Directory);
    let installed = install_in(&directory, true, &mut output);

    assert!(matches!(installed, Ok(())), "{installed:?}");
    assert_ne!(output.placed, [] as [PathBuf; 0]);
    for obstacle in &output.placed {
        assert_eq!(fs::read(obstacle.join("kept")).unwrap(), b"kept");
    }
    assert_eq!(
        String::from_utf8(output.report).unwrap(),
        format!("moved existing hook to {}\n", backup.display())
    );
    assert_eq!(fs::read(&backup).unwrap(), b"original pre-push");
    assert_eq!(
        fs::read_to_string(&pre_push).unwrap(),
        format!("{HOOK_HEADER}exec cargo xtask pre-push\n")
    );
    assert_eq!(
        fs::read_to_string(directory.join("commit-msg")).unwrap(),
        format!("{HOOK_HEADER}exec cargo xtask trailers commit \"$1\"\n")
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn forced_install_leaves_a_file_that_then_holds_its_staged_name() {
    let directory = crate::fixture::test_dir("hook-staged-file").unwrap();
    let commit_msg = directory.join("commit-msg");
    fs::write(&commit_msg, b"original commit-msg").unwrap();

    let mut output = Obstructing::new(&directory, "commit-msg", Obstacle::File);
    install_in(&directory, true, &mut output).unwrap();

    assert_ne!(output.placed, [] as [PathBuf; 0]);
    for obstacle in &output.placed {
        assert!(obstacle.is_file(), "{} was removed", obstacle.display());
        assert_eq!(fs::read(obstacle).unwrap(), b"kept");
    }
    assert_eq!(
        fs::read_to_string(&commit_msg).unwrap(),
        format!("{HOOK_HEADER}exec cargo xtask trailers commit \"$1\"\n")
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn forced_install_reports_a_failed_backup_report_and_leaves_nothing_staged() {
    let directory = crate::fixture::test_dir("hook-report").unwrap();
    let pre_push = directory.join("pre-push");
    fs::write(&pre_push, b"original pre-push").unwrap();

    assert!(matches!(
        install_in(&directory, true, &mut Unwritable),
        Err(Error::Io {
            operation: "report hook backup",
            ..
        })
    ));
    assert_eq!(
        fs::read_to_string(&pre_push).unwrap(),
        format!("{HOOK_HEADER}exec cargo xtask pre-push\n")
    );
    assert_eq!(
        fs::read(directory.join("pre-push.xtask-backup")).unwrap(),
        b"original pre-push"
    );
    assert_eq!(entries(&directory), ["pre-push", "pre-push.xtask-backup"]);
    fs::remove_dir_all(directory).unwrap();
}
