// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synthetic object-store and subprocess boundary tests.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use super::{Git, Kind, Mode, Oid};
use crate::{Command, Error, files, fixture};

const PUBLIC: &[u8] = b"public fixture\n";
const TEST: &str = "quarantine::tests::quarantine_git_uses_only_the_approved_environment";
const PROBE: &str = "IRONAFS_QUARANTINE_TEST_ROOT";

struct Fixture {
    root: PathBuf,
    git: PathBuf,
    blob: Oid,
    tree: Oid,
}

impl Fixture {
    fn new() -> Self {
        let mut fixture = Self {
            root: fixture::test_dir("quarantine")
                .unwrap()
                .canonicalize()
                .unwrap(),
            git: test_git(),
            blob: Oid::parse("1111111111111111111111111111111111111111").unwrap(),
            tree: Oid::parse("2222222222222222222222222222222222222222").unwrap(),
        };
        fs::create_dir(fixture.home()).unwrap();
        fs::write(fixture.global(), []).unwrap();
        fixture.raw(
            &["init", "--bare", "--template=", "--object-format=sha1"],
            &[],
        );
        let blob = fixture.raw(&["hash-object", "-w", "--no-filters", "--stdin"], PUBLIC);
        fixture.blob = Oid::parse(blob.trim_end()).unwrap();
        let entry = format!("100644 blob {}\tpublic.txt\n", fixture.blob.as_str());
        let tree = fixture.raw(&["mktree"], entry.as_bytes());
        fixture.tree = Oid::parse(tree.trim_end()).unwrap();
        fixture.raw(&["read-tree", fixture.tree.as_str()], &[]);
        fs::write(fixture.repo().join("refs/tags/accepted"), tree).unwrap();
        fixture
    }

    fn raw(&self, args: &[&str], input: &[u8]) -> String {
        let mut child = Command::new(&self.git)
            .env_clear()
            .env("GIT_DIR", self.repo())
            .env("GIT_INDEX_FILE", self.index())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.global())
            .env("HOME", self.home())
            .env("LC_ALL", "C")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input).unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{args:?}: {:?}", output.stderr);
        String::from_utf8(output.stdout).unwrap()
    }

    fn repo(&self) -> PathBuf {
        self.root.join("store.git")
    }

    fn index(&self) -> PathBuf {
        self.root.join("scratch.index")
    }

    fn home(&self) -> PathBuf {
        self.root.join("empty-home")
    }

    fn global(&self) -> PathBuf {
        self.root.join("empty-config")
    }

    fn open(&self, git: &Path) -> Result<Git, Error> {
        Git::open(
            git,
            &self.repo(),
            &self.index(),
            &self.global(),
            &self.home(),
        )
    }

    fn accepted(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let mut state = Vec::new();
        snapshot(&self.repo().join("refs"), &mut state);
        for path in [
            self.repo().join("HEAD"),
            self.repo().join("packed-refs"),
            self.loose_tree(),
        ] {
            if path.exists() {
                snapshot(&path, &mut state);
            }
        }
        state.sort();
        state
    }

    fn loose_tree(&self) -> PathBuf {
        let (prefix, suffix) = self.tree.as_str().split_at(2);
        self.repo().join("objects").join(prefix).join(suffix)
    }

    #[track_caller]
    fn refuse<T: std::fmt::Debug>(
        &self,
        diagnostic: &str,
        attempt: impl FnOnce() -> Result<T, Error>,
    ) {
        let before = self.accepted();
        let index = fs::read(self.index()).unwrap();
        let error = attempt().expect_err("planted input must be refused");
        assert!(
            error.to_string().contains(diagnostic),
            "expected {diagnostic:?}, got {error}"
        );
        assert_eq!(self.accepted(), before, "accepted tree and refs");
        assert_eq!(fs::read(self.index()).unwrap(), index, "scratch index");
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        files::remove_dir(&self.root, Error::io("remove quarantine fixture")).unwrap();
    }
}

fn snapshot(path: &Path, state: &mut Vec<(PathBuf, Vec<u8>)>) {
    if path.is_dir() {
        for entry in fs::read_dir(path).unwrap() {
            snapshot(&entry.unwrap().path(), state);
        }
    } else {
        state.push((path.to_owned(), fs::read(path).unwrap()));
    }
}

/// Prefer the system Git. On other hosts resolve a test Git once, before the
/// environment is cleared. A missing Git is a fixture failure.
fn test_git() -> PathBuf {
    let name = if cfg!(windows) { "git.exe" } else { "git" };
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::iter::once(PathBuf::from("/usr/bin/git"))
        .chain(std::env::split_paths(&path).map(|dir| dir.join(name)))
        .find_map(|candidate| candidate.canonicalize().ok().filter(|path| path.is_file()))
        .expect("install Git to run the quarantine tests")
}

#[test]
fn quarantine_git_uses_only_the_approved_environment() {
    if let Some(root) = std::env::var_os(PROBE) {
        let root = PathBuf::from(root);
        let git = PathBuf::from(std::env::var_os("IRONAFS_QUARANTINE_TEST_GIT").unwrap());
        let result = Git::open(
            &git,
            &root.join("store.git"),
            &root.join("scratch.index"),
            &root.join("empty-config"),
            &root.join("empty-home"),
        )
        .and_then(|store| store.hash_blob(PUBLIC));
        assert_eq!(
            result
                .as_ref()
                .map(Oid::as_str)
                .map_err(ToString::to_string),
            Ok(std::env::var("IRONAFS_QUARANTINE_TEST_BLOB")
                .unwrap()
                .as_str()),
            "quarantine Git must ignore inherited config and object locations"
        );
        return;
    }
    let fixture = Fixture::new();
    let before = fixture.accepted();
    let index = fs::read(fixture.index()).unwrap();
    let outside = fixture.root.join("parent-objects");
    fs::create_dir(&outside).unwrap();
    let mut probe = Command::new(std::env::current_exe().unwrap());
    probe
        .env_clear()
        .env(PROBE, &fixture.root)
        .env("IRONAFS_QUARANTINE_TEST_GIT", &fixture.git)
        .env("IRONAFS_QUARANTINE_TEST_BLOB", fixture.blob.as_str())
        .env("GIT_OBJECT_DIRECTORY", &outside)
        .args(["--exact", TEST, "--nocapture"]);
    // Each poison is tested separately so a config failure cannot mask an
    // object write redirected outside the store.
    let poisoned = probe
        .env("GIT_CONFIG_PARAMETERS", "malformed")
        .output()
        .unwrap();
    let redirected = probe.env_remove("GIT_CONFIG_PARAMETERS").output().unwrap();
    assert_eq!(fixture.accepted(), before, "accepted tree and refs");
    assert_eq!(fs::read(fixture.index()).unwrap(), index, "scratch index");
    for run in [poisoned, redirected] {
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
    }
    assert_eq!(
        fs::read_dir(outside).unwrap().count(),
        0,
        "parent object directory"
    );
}

#[test]
fn quarantine_regular_blob_and_index_round_trip() {
    let fixture = Fixture::new();
    let store = fixture.open(&fixture.git).unwrap();
    assert_eq!(store.hash_blob(PUBLIC).unwrap(), fixture.blob);
    let object = store.read_object(&fixture.blob, PUBLIC.len()).unwrap();
    assert_eq!(object.id, fixture.blob);
    assert_eq!(object.kind, Kind::Blob);
    assert_eq!(object.size, PUBLIC.len());
    assert_eq!(object.bytes, PUBLIC);
    let entries = store.tree_entries(&fixture.tree, 4096).unwrap();
    let [entry] = entries.as_slice() else {
        panic!("expected one public entry");
    };
    assert_eq!(entry.path, b"public.txt");
    assert_eq!(entry.mode, Mode::Regular);
    assert_eq!(entry.kind, Kind::Blob);
    assert_eq!(entry.id, fixture.blob);
    fs::remove_file(fixture.index()).unwrap();
    assert_eq!(store.read_tree(&fixture.tree).unwrap(), fixture.tree);
    assert_eq!(store.write_tree().unwrap(), fixture.tree);
}

#[test]
fn quarantine_refuses_relative_or_substituted_executable() {
    let fixture = Fixture::new();
    for executable in [Path::new("git"), fixture.home().as_path()] {
        fixture.refuse("git executable must be an absolute regular file", || {
            fixture.open(executable)
        });
    }
}

#[test]
fn quarantine_refuses_alternates_hooks_and_attributes() {
    let fixture = Fixture::new();
    let store = fixture.open(&fixture.git).unwrap();
    let hooks = fixture.repo().join("hooks");
    fs::create_dir_all(&hooks).unwrap();
    fs::create_dir_all(fixture.repo().join("info")).unwrap();
    for (name, diagnostic) in [
        ("objects/info/alternates", "alternate objects are forbidden"),
        (
            "objects/info/http-alternates",
            "alternate objects are forbidden",
        ),
        ("hooks/post-index-change", "hooks directory is not empty"),
        ("info/attributes", "repository attributes are forbidden"),
        ("config.worktree", "worktree configuration is forbidden"),
    ] {
        let path = fixture.repo().join(name);
        fs::write(&path, b"synthetic\n").unwrap();
        fixture.refuse(diagnostic, || store.write_tree());
        fs::remove_file(path).unwrap();
    }
}

#[test]
fn quarantine_refuses_forbidden_local_config() {
    let fixture = Fixture::new();
    let store = fixture.open(&fixture.git).unwrap();
    let path = fixture.repo().join("config");
    let original = fs::read_to_string(&path).unwrap();
    for (extra, diagnostic) in [
        (
            "[include]\npath = absent\n",
            "config includes are forbidden",
        ),
        (
            "[includeIf \"gitdir:never\"]\npath = absent\n",
            "config includes are forbidden",
        ),
        (
            "[core]\nworktree = nowhere\n",
            "worktree configuration is forbidden",
        ),
        (
            "[core]\nfsmonitor = false\n",
            "fsmonitor configuration is forbidden",
        ),
        (
            "[filter \"stand-in\"]\nclean = false\n",
            "forbidden local config",
        ),
        ("[diff]\nexternal = false\n", "forbidden local config"),
    ] {
        fs::write(&path, format!("{original}{extra}")).unwrap();
        fixture.refuse(diagnostic, || store.write_tree());
    }
}

#[test]
fn quarantine_refuses_over_limit_wrong_role_and_failed_git() {
    let fixture = Fixture::new();
    let store = fixture.open(&fixture.git).unwrap();
    fixture.refuse("git stdout exceeds the byte limit", || {
        store.batch(&fixture.tree, "--batch-check", 1)
    });
    fixture.refuse("object exceeds the byte limit", || {
        store.read_object(&fixture.blob, PUBLIC.len() - 1)
    });
    fixture.refuse("object has the wrong type", || {
        store.read_tree(&fixture.blob)
    });
    let absent = Oid::parse("1111111111111111111111111111111111111111").unwrap();
    fixture.refuse("object is missing", || store.verify(&absent, Kind::Blob));
    fs::write(fixture.root.join("scratch.index.lock"), []).unwrap();
    fixture.refuse("git read-tree failed with", || {
        store.read_tree(&fixture.tree)
    });
}

#[test]
fn quarantine_refuses_parent_alternates_stderr_overflow_and_timeout() {
    const MARKER: &str = "IRONAFS_QUARANTINE_LIMIT_TEST_GIT";
    const NAME: &str =
        "quarantine::tests::quarantine_refuses_parent_alternates_stderr_overflow_and_timeout";
    if let Some(git) = std::env::var_os(MARKER) {
        let root = std::env::current_dir().unwrap();
        let refused = Git::open(
            Path::new(&git),
            &root.join("store.git"),
            &root.join("scratch.index"),
            &root.join("empty-config"),
            &root.join("empty-home"),
        )
        .unwrap_err();
        assert!(
            refused
                .to_string()
                .contains("alternate objects are forbidden in the parent environment")
        );
        std::io::stderr()
            .write_all(&vec![b'x'; 16 * 1024 + 1])
            .unwrap();
        return;
    }
    let fixture = Fixture::new();
    let mut probe = Command::new(std::env::current_exe().unwrap());
    probe
        .env_clear()
        .current_dir(&fixture.root)
        .env(MARKER, &fixture.git)
        .env(
            "GIT_ALTERNATE_OBJECT_DIRECTORIES",
            fixture.repo().join("objects"),
        )
        .args(["--exact", NAME, "--nocapture"]);
    let before = fixture.accepted();
    let result = probe.output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fixture.accepted(), before, "accepted tree and refs");
    fixture.refuse("git stderr exceeds the byte limit", || {
        super::process::run(&mut probe, "test quarantine stderr", None, 4096)
    });
    fixture.refuse("git operation exceeded its wall time limit", || {
        super::process::run_until(&mut probe, "test quarantine deadline", None, 4096, || {
            std::time::Duration::ZERO
        })
    });
}

#[test]
fn quarantine_tree_records_preserve_literal_paths_and_refuse_missing_delimiters() {
    use ironafs_test_support::Property;

    Property::new("literal git tree entry paths").check(
        |source| {
            (0..source.usize_in(1..=80))
                .map(|_| match u8::try_from(source.usize_in(1..=255)).unwrap() {
                    b'/' => b'_',
                    byte => byte,
                })
                .collect::<Vec<_>>()
        },
        |path| {
            let mut record = b"100644 ".to_vec();
            record.extend_from_slice(path);
            assert_eq!(
                super::tree_entries(&record).unwrap_err().to_string(),
                "unexpected output from git tree entry"
            );
            record.push(0);
            record.extend([0x11; 20]);
            let entries = super::tree_entries(&record).unwrap();
            assert_eq!(entries.first().unwrap().path.as_slice(), path.as_slice());
        },
    );
}

#[test]
fn quarantine_refuses_noncanonical_stored_tree_modes() {
    let fixture = Fixture::new();
    let mut raw = b"100664 public.txt\0".to_vec();
    raw.extend([0x11; 20]);
    let text = fixture.raw(
        &["hash-object", "-w", "--literally", "-t", "tree", "--stdin"],
        &raw,
    );
    let malformed = Oid::parse(text.trim_end()).unwrap();
    let store = fixture.open(&fixture.git).unwrap();
    fixture.refuse("noncanonical git tree mode", || {
        store.tree_entries(&malformed, 4096)
    });
}
