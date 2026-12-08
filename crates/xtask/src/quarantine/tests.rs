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
const FRESH: &[u8] = b"fresh public fixture\n";
const CONFIG: &str = "[core]\nrepositoryformatversion = 0\nbare = true\nignorecase = false\nprecomposeunicode = false\n";
const SEPARATE: &str = "repository, scratch index and empty inputs must be separate";
const TEST: &str = "quarantine::tests::quarantine_git_uses_only_the_approved_environment";
const PROBE: &str = "IRONAFS_QUARANTINE_TEST_ROOT";

pub(crate) struct Fixture {
    root: PathBuf,
    git: PathBuf,
    blob: Oid,
    tree: Oid,
}

impl Fixture {
    pub(crate) fn new(name: &str) -> Self {
        let mut fixture = Self {
            root: fixture::test_dir(&format!("quarantine-{name}"))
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
        fs::write(fixture.repo().join("config"), CONFIG).unwrap();
        let blob = fixture.raw(&["hash-object", "-w", "--no-filters", "--stdin"], PUBLIC);
        fixture.blob = Oid::parse(blob.trim_end()).unwrap();
        let entry = format!("100644 blob {}\tpublic.txt\n", fixture.blob.as_str());
        let tree = fixture.raw(&["mktree"], entry.as_bytes());
        fixture.tree = Oid::parse(tree.trim_end()).unwrap();
        fixture.raw(&["read-tree", fixture.tree.as_str()], &[]);
        fs::write(fixture.repo().join("refs/tags/accepted"), tree).unwrap();
        fixture
    }

    pub(crate) fn apply_bytes(&self, bytes: &[u8]) {
        self.raw(&["apply", "--cached", "--whitespace=nowarn", "-"], bytes);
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

    pub(crate) fn index(&self) -> PathBuf {
        self.root.join("scratch.index")
    }

    fn home(&self) -> PathBuf {
        self.root.join("empty-home")
    }

    fn global(&self) -> PathBuf {
        self.root.join("empty-config")
    }

    pub(crate) fn store(&self) -> Git {
        self.open(&self.git).unwrap()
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

    pub(crate) fn accepted(&self) -> Vec<(PathBuf, Vec<u8>)> {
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
        self.loose(&self.tree)
    }

    fn loose(&self, id: &Oid) -> PathBuf {
        let (prefix, suffix) = id.as_str().split_at(2);
        self.repo().join("objects").join(prefix).join(suffix)
    }

    fn hash(&self, bytes: &[u8]) -> Oid {
        Oid::parse(
            self.raw(&["hash-object", "--no-filters", "--stdin"], bytes)
                .trim_end(),
        )
        .unwrap()
    }

    fn tree(&self, bytes: &[u8]) -> Oid {
        let text = self.raw(
            &["hash-object", "-w", "--literally", "-t", "tree", "--stdin"],
            bytes,
        );
        Oid::parse(text.trim_end()).unwrap()
    }

    pub(crate) fn missing_tree(&self, path: &str, id: &Oid) -> Oid {
        let row = format!("100644 blob {}\t{path}\n", id.as_str());
        Oid::parse(
            self.raw(&["mktree", "--missing"], row.as_bytes())
                .trim_end(),
        )
        .unwrap()
    }

    pub(crate) fn mktree(&self, text: &str) -> Oid {
        Oid::parse(self.raw(&["mktree"], text.as_bytes()).trim_end()).unwrap()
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
        .map(|canonical| super::store::executable_spelling(&canonical).into_owned())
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
        .and_then(|store| {
            let command = store.0.command();
            assert!(
                command.get_envs().any(|(key, value)| {
                    key == "GIT_CONFIG_GLOBAL"
                        && value == Some(root.join("empty-config").as_os_str())
                }),
                "child explicitly pins global configuration"
            );
            store.hash_blob(FRESH)
        });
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
    let fixture = Fixture::new("git-uses-only-the-approved-environment");
    let expected = fixture.hash(FRESH);
    let loose = fixture.loose(&expected);
    assert!(!loose.exists(), "fresh object absent before hashing");
    let before = fixture.accepted();
    let index = fs::read(fixture.index()).unwrap();
    let outside = fixture.root.join("parent-objects");
    fs::create_dir(&outside).unwrap();
    let ambient = fixture.root.join("ambient");
    let xdg = ambient.join("xdg");
    fs::create_dir_all(xdg.join("git")).unwrap();
    for file in [
        ambient.join(".gitconfig"),
        xdg.join("git/config"),
        ambient.join("gitconfig"),
    ] {
        fs::write(file, b"[invalid config\n").unwrap();
    }
    let mut probe = Command::new(std::env::current_exe().unwrap());
    probe
        .env_clear()
        .env(PROBE, &fixture.root)
        .env("IRONAFS_QUARANTINE_TEST_GIT", &fixture.git)
        .env("IRONAFS_QUARANTINE_TEST_BLOB", expected.as_str())
        .env("XDG_CONFIG_HOME", &xdg)
        .env("HOME", &ambient)
        .env("GIT_CONFIG", ambient.join("gitconfig"))
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "invalid")
        .env("GIT_CONFIG_VALUE_0", "synthetic")
        .env("GIT_OBJECT_DIRECTORY", &outside)
        .args(["--exact", TEST, "--nocapture"]);
    // Each poison is tested separately so a config failure cannot mask an
    // object write redirected outside the store.
    let poisoned = probe
        .env("GIT_CONFIG_PARAMETERS", "malformed")
        .output()
        .unwrap();
    // Keep the object-location control fresh for the second subprocess.
    if poisoned.status.success() {
        assert!(
            loose.is_file(),
            "fresh blob was written to the quarantine store"
        );
        fs::remove_file(&loose).unwrap();
    }
    let redirected = probe
        .env_remove("GIT_CONFIG_PARAMETERS")
        .env_remove("GIT_CONFIG_COUNT")
        .output()
        .unwrap();
    assert_eq!(fixture.accepted(), before, "accepted tree and refs");
    assert_eq!(fs::read(fixture.index()).unwrap(), index, "scratch index");
    for run in [poisoned, redirected] {
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
    }
    assert!(
        loose.is_file(),
        "fresh blob was written to the quarantine store"
    );
    assert_eq!(
        fs::read_dir(outside).unwrap().count(),
        0,
        "parent object directory"
    );
}

#[test]
fn quarantine_regular_blob_and_index_round_trip() {
    let fixture = Fixture::new("regular-blob-and-index-round-trip");
    let store = fixture.open(&fixture.git).unwrap();
    let fresh = fixture.hash(FRESH);
    assert!(!fixture.loose(&fresh).exists());
    assert_eq!(store.hash_blob(FRESH).unwrap(), fresh);
    assert!(fixture.loose(&fresh).is_file());
    let object = store.read_object(&fresh, FRESH.len()).unwrap();
    assert_eq!(object.id, fresh);
    assert_eq!(object.kind, Kind::Blob);
    assert_eq!(object.size, FRESH.len());
    assert_eq!(object.bytes, FRESH);
    let entries = store.tree_entries(&fixture.tree, 4096).unwrap();
    let [entry] = entries.as_slice() else {
        panic!("expected one public entry");
    };
    assert_eq!(entry.path, b"public.txt");
    assert_eq!(entry.mode, Mode::Regular);
    assert_eq!(entry.kind, Kind::Blob);
    assert_eq!(entry.id, fixture.blob);
    let accepted = fixture.accepted();
    fs::remove_file(fixture.index()).unwrap();
    assert_eq!(store.read_tree(&fixture.tree, 100).unwrap(), fixture.tree);
    assert_eq!(
        fixture.accepted(),
        accepted,
        "read_tree preserved accepted tree and refs"
    );
    assert_eq!(store.write_tree().unwrap(), fixture.tree);
    assert_eq!(
        fixture.accepted(),
        accepted,
        "write_tree preserved accepted tree and refs"
    );
}

#[test]
fn quarantine_refuses_relative_or_substituted_executable() {
    let fixture = Fixture::new("refuses-relative-or-substituted-executable");
    for executable in [Path::new("git"), fixture.home().as_path()] {
        fixture.refuse("git executable must be an absolute regular file", || {
            fixture.open(executable)
        });
    }
}

#[test]
fn quarantine_refuses_alternates_hooks_and_attributes() {
    let fixture = Fixture::new("refuses-alternates-hooks-and-attributes");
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
        ("shallow", "shallow history is forbidden"),
        ("info/grafts", "grafted history is forbidden"),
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
fn quarantine_reads_original_object_with_replacement_ref_present() {
    let fixture = Fixture::new("original-object");
    let store = fixture.store();
    let original = store.hash_blob(PUBLIC).unwrap();
    let replacement = store.hash_blob(FRESH).unwrap();
    let refs = fixture.repo().join("refs/replace");
    fs::create_dir_all(&refs).unwrap();
    fs::write(
        refs.join(original.as_str()),
        format!("{}\n", replacement.as_str()),
    )
    .unwrap();
    assert_eq!(
        store.read_object(&original, PUBLIC.len()).unwrap().bytes,
        PUBLIC
    );
}

#[test]
fn quarantine_refuses_forbidden_local_config() {
    let fixture = Fixture::new("refuses-forbidden-local-config");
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
    let fixture = Fixture::new("refuses-over-limit-wrong-role-and-failed-git");
    let store = fixture.open(&fixture.git).unwrap();
    fixture.refuse("git stdout exceeds the byte limit", || {
        store.batch(&fixture.tree, "--batch-check", 1)
    });
    fixture.refuse("object exceeds the byte limit", || {
        store.read_object(&fixture.blob, PUBLIC.len() - 1)
    });
    fixture.refuse("object has the wrong type", || {
        store.read_tree(&fixture.blob, 100)
    });
    let absent = Oid::parse("1111111111111111111111111111111111111111").unwrap();
    fixture.refuse("object is missing", || store.verify(&absent, Kind::Blob));
    let lock = fixture.root.join("scratch.index.lock");
    fs::write(&lock, b"preexisting").unwrap();
    fixture.refuse("git read-tree failed with", || {
        store.read_tree(&fixture.tree, 100)
    });
    assert_eq!(fs::read(lock).unwrap(), b"preexisting");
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
    let fixture = Fixture::new("refuses-parent-alternates-stderr-overflow-and-timeout");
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
        super::process::run(&mut probe, "test quarantine stderr", None, 4096, None)
    });
    fixture.refuse("git operation exceeded its wall time limit", || {
        let budget = std::cell::Cell::new(std::time::Duration::from_secs(1));
        super::process::run_until(&mut probe, "test quarantine deadline", None, 4096, || {
            budget.replace(std::time::Duration::ZERO)
        })
    });
}

#[test]
fn quarantine_tree_records_preserve_literal_paths_and_refuse_missing_delimiters() {
    use ironafs_test_support::Property;

    Property::new("literal git tree entry paths").check(
        |source| {
            let mut path: Vec<_> = (0..source.usize_in(1..=80))
                .map(|_| match u8::try_from(source.usize_in(1..=255)).unwrap() {
                    b'/' => b'_',
                    byte => byte,
                })
                .collect();
            if matches!(path.as_slice(), b"." | b"..") {
                path.push(b'_');
            }
            path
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
    let fixture = Fixture::new("noncanonical-stored-tree-mode");
    let malformed = fixture.tree(&records(&[b"100664 public.txt"]));
    let store = fixture.open(&fixture.git).unwrap();
    fixture.refuse("noncanonical git tree mode", || {
        store.tree_entries(&malformed, 4096)
    });
    fixture.refuse("noncanonical git tree mode", || {
        store.read_tree(&malformed, 100)
    });
}

#[test]
fn quarantine_refuses_relative_and_missing_global() {
    let fixture = Fixture::new("global-path");
    let cwd = std::env::current_dir().unwrap().canonicalize().unwrap();
    let global = fixture.global();
    let common = cwd
        .ancestors()
        .find(|ancestor| global.starts_with(ancestor))
        .unwrap();
    let mut relative = PathBuf::new();
    for _ in cwd.strip_prefix(common).unwrap().components() {
        relative.push("..");
    }
    relative.push(global.strip_prefix(common).unwrap());
    assert!(relative.is_file());
    for global in [relative, fixture.root.join("missing-global")] {
        fixture.refuse(
            "global config must be an absolute empty regular file",
            || {
                Git::open(
                    &fixture.git,
                    &fixture.repo(),
                    &fixture.index(),
                    &global,
                    &fixture.home(),
                )
            },
        );
    }
}

#[cfg(unix)]
#[test]
fn quarantine_refuses_symlink_global() {
    let fixture = Fixture::new("global-symlink");
    let global = fixture.repo().join("global-link");
    std::os::unix::fs::symlink(fixture.global(), &global).unwrap();
    fixture.refuse(
        "global config must be an absolute empty regular file",
        || {
            Git::open(
                &fixture.git,
                &fixture.repo(),
                &fixture.index(),
                &global,
                &fixture.home(),
            )
        },
    );
}

#[cfg(unix)]
#[test]
fn quarantine_refuses_symlink_executable_or_parent() {
    use std::os::unix::fs::symlink;

    let fixture = Fixture::new("executable-symlinks");
    let link = fixture.root.join("git-link");
    symlink(&fixture.git, &link).unwrap();
    fixture.refuse("git executable must be an absolute regular file", || {
        fixture.open(&link)
    });
    let parent = fixture.root.join("git-parent");
    symlink(fixture.git.parent().unwrap(), &parent).unwrap();
    let linked_git = parent.join(fixture.git.file_name().unwrap());
    fixture.refuse("git executable path must be canonical", || {
        fixture.open(&linked_git)
    });
}

#[cfg(unix)]
#[test]
fn quarantine_rechecks_repository_index_parent_and_fanout() {
    use std::os::unix::fs::symlink;

    let fixture = Fixture::new("directory-swaps");
    let store = fixture.open(&fixture.git).unwrap();
    let outside = fixture.root.join("outside");
    fs::create_dir(&outside).unwrap();
    let fanout = fixture.repo().join("objects/ab");
    symlink(&outside, &fanout).unwrap();
    fixture.refuse("invalid object store directory entry", || {
        store.write_tree()
    });
    fs::remove_file(fanout).unwrap();

    let repo = fixture.repo();
    let moved = fixture.root.join("moved-repository");
    fs::rename(&repo, &moved).unwrap();
    symlink(&moved, &repo).unwrap();
    fixture.refuse(
        "quarantine directory must be an absolute regular directory",
        || store.write_tree(),
    );
    fs::remove_file(&repo).unwrap();
    fs::rename(moved, repo).unwrap();

    let parent = fixture.root.join("index-parent");
    fs::create_dir(&parent).unwrap();
    let index = parent.join("index");
    let store = Git::open(
        &fixture.git,
        &fixture.repo(),
        &index,
        &fixture.global(),
        &fixture.home(),
    )
    .unwrap();
    fs::remove_dir(&parent).unwrap();
    symlink(&outside, parent).unwrap();
    fixture.refuse(
        "quarantine directory must be an absolute regular directory",
        || store.write_tree(),
    );
    assert_eq!(fs::read_dir(outside).unwrap().count(), 0);
}

#[test]
fn quarantine_refuses_invalid_fanout_names_and_kinds() {
    let fixture = Fixture::new("fanout-layout");
    let store = fixture.open(&fixture.git).unwrap();
    let objects = fixture.repo().join("objects");
    for name in ["AB", "abc", "extra"] {
        let path = objects.join(name);
        fs::create_dir(&path).unwrap();
        fixture.refuse("invalid object store directory entry", || {
            store.write_tree()
        });
        fs::remove_dir(path).unwrap();
    }
    fs::write(objects.join("aa"), []).unwrap();
    fixture.refuse("invalid object store directory entry", || {
        store.write_tree()
    });
}

#[test]
fn quarantine_refuses_overlapping_store_paths() {
    let fixture = Fixture::new("overlapping-paths");
    let (repo, index, global, home) = (
        fixture.repo(),
        fixture.index(),
        fixture.global(),
        fixture.home(),
    );
    let exec = &fixture.git;
    let repo_home = repo.join("home");
    let repo_global = repo.join("empty");
    let lock = fixture.root.join("new-index.lock");
    let other_index = fixture.root.join("new-index");
    fs::create_dir(&repo_home).unwrap();
    fs::write(&repo_global, []).unwrap();
    fs::write(&lock, []).unwrap();
    let inside = repo.join(if cfg!(windows) { "tool.exe" } else { "tool" });
    fs::write(&inside, []).unwrap();
    let inside = super::store::executable_spelling(&inside).into_owned();
    let name = inside.file_name().unwrap();
    let in_home = home.join(name);
    fs::write(&in_home, []).unwrap();
    let in_home = super::store::executable_spelling(&in_home).into_owned();
    let as_global = fixture.root.join(name);
    fs::write(&as_global, []).unwrap();
    let as_global = super::store::executable_spelling(&as_global).into_owned();
    for (executable, index, global, home) in [
        (exec, &repo.join("index"), &global, &home),
        (exec, &index, &global, &repo_home),
        (exec, &index, &global, &repo),
        (exec, &index, &repo_global, &home),
        (exec, &home.join("index"), &global, &home),
        (exec, &global, &global, &home),
        (&inside, &index, &global, &home),
        (&in_home, &index, &global, &home),
        (&as_global, &index, &as_global, &home),
        (exec, exec, &global, &home),
        (exec, &other_index, &lock, &home),
    ] {
        fixture.refuse(SEPARATE, || {
            Git::open(executable, &repo, index, global, home)
        });
    }
    #[cfg(unix)]
    fixture.refuse(SEPARATE, || {
        Git::open(&lock, &repo, &other_index, &global, &home)
    });
    // An existing directory may be offered as HOME, even at the lock name.
    fs::remove_file(&lock).unwrap();
    fs::create_dir(&lock).unwrap();
    fixture.refuse(SEPARATE, || {
        Git::open(exec, &repo, &other_index, &global, &lock)
    });
}

#[test]
fn quarantine_refuses_nonempty_inputs_and_nonregular_index() {
    let fixture = Fixture::new("nonempty-inputs");
    let (repo, index, global, home) = (
        fixture.repo(),
        fixture.index(),
        fixture.global(),
        fixture.home(),
    );
    let store = fixture.open(&fixture.git).unwrap();
    fs::write(home.join("file"), []).unwrap();
    fixture.refuse("home directory is not empty", || store.write_tree());
    fs::remove_file(home.join("file")).unwrap();
    fs::write(&global, b"nonempty").unwrap();
    fixture.refuse(
        "global config must be an absolute empty regular file",
        || fixture.open(&fixture.git),
    );
    fs::write(&global, []).unwrap();
    let directory_index = fixture.root.join("not-an-index");
    fs::create_dir(&directory_index).unwrap();
    fixture.refuse("scratch index is not a regular file", || {
        Git::open(&fixture.git, &repo, &directory_index, &global, &home)
    });
    fixture.refuse(
        "requested byte limit exceeds the quarantine maximum",
        || store.read_object(&fixture.blob, super::MAX_BYTES + 1),
    );
    assert!(index.is_file());
}

#[test]
fn quarantine_refuses_bare_config_guard_failures() {
    let fixture = Fixture::new("config-guards");
    let path = fixture.repo().join("config");
    for (key, replacement, diagnostic) in [
        (
            "bare = true",
            "bare = false",
            "worktree configuration is forbidden",
        ),
        (
            "repositoryformatversion = 0",
            "repositoryformatversion = 1",
            "forbidden local config",
        ),
        (
            "bare = true",
            "bare = true\nbare = true",
            "forbidden local config",
        ),
        (
            "bare = true",
            "",
            "repository must have bare sha-1 configuration",
        ),
        (
            "repositoryformatversion = 0",
            "",
            "repository must have bare sha-1 configuration",
        ),
        (
            "ignorecase = false",
            "ignorecase = true",
            "forbidden local config",
        ),
        (
            "precomposeunicode = false",
            "precomposeunicode = true",
            "forbidden local config",
        ),
    ] {
        fs::write(&path, CONFIG.replace(key, replacement)).unwrap();
        fixture.refuse(diagnostic, || fixture.open(&fixture.git));
    }
    fs::write(&path, format!("{CONFIG}{}", " ".repeat(4096))).unwrap();
    fixture.refuse("local config exceeds the byte limit", || {
        fixture.open(&fixture.git)
    });
}

#[test]
fn quarantine_refuses_object_id_and_batch_header_guard_failures() {
    const ID: &str = "112233445566778899aabbccddeeff0011223344";
    for invalid in [
        "0000000000000000000000000000000000000000",
        "1122334",
        &ID.to_ascii_uppercase(),
        &ID.replace('a', "g"),
    ] {
        assert!(
            Oid::parse(invalid)
                .unwrap_err()
                .to_string()
                .contains("invalid object id")
        );
    }
    let requested = Oid::parse(ID).unwrap();
    for suffix in [
        "",
        " blob",
        " unknown 2",
        " blob -1",
        " blob 999999999999999999999999",
        " blob 1 extra",
    ] {
        let header = format!("{ID}{suffix}");
        assert_eq!(
            super::object_header(header.as_bytes(), &requested)
                .unwrap_err()
                .to_string(),
            "unexpected output from git cat-file header"
        );
    }
    let header = b"2222222222222222222222222222222222222222 blob 1";
    assert!(
        super::object_header(header, &requested)
            .unwrap_err()
            .to_string()
            .contains("git resolved a different object id")
    );
}

#[test]
fn quarantine_checks_tree_type_before_body_size() {
    let fixture = Fixture::new("type-before-size");
    let store = fixture.open(&fixture.git).unwrap();
    fixture.refuse("object has the wrong type", || {
        store.tree_entries(&fixture.blob, 0)
    });
}

fn records(names: &[&[u8]]) -> Vec<u8> {
    let mut raw = Vec::new();
    for name in names {
        raw.extend_from_slice(name);
        raw.push(0);
        raw.extend([0x11; 20]);
    }
    raw
}

#[test]
fn quarantine_refuses_dot_tree_paths() {
    for name in [b"100644 .".as_slice(), b"40000 .."] {
        let error = super::tree_entries(&records(&[name])).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("invalid git tree path component")
        );
    }
}

#[test]
fn quarantine_refuses_duplicate_tree_names() {
    for entries in [
        [b"100644 a".as_slice(), b"100644 a", b"100644 b"],
        [b"100644 a".as_slice(), b"100644 a.", b"40000 a"],
    ] {
        let error = super::tree_entries(&records(&entries)).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("duplicate git tree path component")
        );
    }
}

#[test]
fn quarantine_checks_git_tree_sort_order() {
    let good = records(&[b"100644 a.", b"40000 a", b"100644 a0"]);
    assert_eq!(super::tree_entries(&good).unwrap().len(), 3);
    for entries in [
        [b"100644 z".as_slice(), b"100644 a"],
        [b"40000 a".as_slice(), b"100644 a."],
    ] {
        let error = super::tree_entries(&records(&entries)).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("git tree entries are out of order")
        );
    }
}

#[test]
fn quarantine_refuses_recursive_tree_cap_plus_one() {
    let fixture = Fixture::new("recursive-cap");
    let store = fixture.open(&fixture.git).unwrap();
    let tree = fixture.mktree(&format!(
        "040000 tree {0}\ta\n040000 tree {0}\tb\n",
        fixture.tree.as_str()
    ));
    fixture.refuse("recursive git tree exceeds the entry limit", || {
        store.read_tree(&tree, 3)
    });
    assert_eq!(store.read_tree(&tree, 4).unwrap(), tree);
}

#[test]
fn quarantine_refuses_recursion_beyond_tree_depth_bound() {
    let fixture = Fixture::new("tree-depth");
    let store = fixture.open(&fixture.git).unwrap();
    let mut tree = fixture.tree.clone();
    for _ in 0..65 {
        tree = fixture.mktree(&format!("040000 tree {}\td\n", tree.as_str()));
    }
    fixture.refuse("recursive git tree exceeds the depth limit", || {
        store.read_tree(&tree, 100)
    });
}

#[test]
fn quarantine_refuses_trees_the_index_cannot_reproduce() {
    let fixture = Fixture::new("index-identity");
    let store = fixture.open(&fixture.git).unwrap();
    let accepted = fixture.accepted();
    let empty = fixture.mktree("");
    let with_empty_subtree = fixture.mktree(&format!("040000 tree {}\tempty\n", empty.as_str()));
    let error = store.read_tree(&with_empty_subtree, 100).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("scratch index does not reproduce the tree"),
        "{error}"
    );
    assert_eq!(fixture.accepted(), accepted);
}

#[test]
fn quarantine_cleans_only_index_locks_created_by_failed_operations() {
    let fixture = Fixture::new("index-lock-cleanup");
    let store = fixture.open(&fixture.git).unwrap();
    let lock = fixture.root.join("scratch.index.lock");
    let failing_operation = || {
        fs::write(&lock, b"child lock").unwrap();
        Err::<(), _>(super::refusal("git operation exceeded its wall time limit"))
    };
    fixture.refuse("git operation exceeded its wall time limit", || {
        store.0.with_index_lock(failing_operation)
    });
    assert!(!lock.exists(), "failed operation left its own index lock");

    fs::write(&lock, b"preexisting").unwrap();
    fixture.refuse("failed index operation", || {
        store
            .0
            .with_index_lock(|| Err::<(), _>(super::refusal("failed index operation")))
    });
    assert_eq!(fs::read(&lock).unwrap(), b"preexisting");
}

#[cfg(unix)]
#[test]
fn quarantine_leaves_index_locks_when_parent_becomes_a_symlink() {
    let fixture = Fixture::new("index-lock-parent-swap");
    let parent = fixture.root.join("index-parent");
    let moved = fixture.root.join("moved-index-parent");
    let outside = fixture.root.join("outside");
    fs::create_dir(&parent).unwrap();
    fs::create_dir(&outside).unwrap();
    let index = parent.join("index");
    let lock = "index.lock";
    let unrelated = outside.join(lock);
    fs::write(&unrelated, b"unrelated lock").unwrap();
    let store = Git::open(
        &fixture.git,
        &fixture.repo(),
        &index,
        &fixture.global(),
        &fixture.home(),
    )
    .unwrap();
    let result = store.0.with_index_lock(|| {
        fs::write(parent.join(lock), b"operation lock").unwrap();
        fs::rename(&parent, &moved).unwrap();
        std::os::unix::fs::symlink(&outside, &parent).unwrap();
        Err::<(), _>(super::refusal("failed index operation"))
    });
    assert_eq!(
        fs::read(&unrelated).as_deref().ok(),
        Some(b"unrelated lock".as_slice())
    );
    assert_eq!(fs::read(moved.join(lock)).unwrap(), b"operation lock");
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("quarantine directory must be an absolute regular directory")
    );
}

#[test]
fn review_child_deadline_clamps_to_attempt_with_injected_time() {
    use crate::intake::Clock;
    use std::{cell::Cell, rc::Rc, time::Duration};

    let fixture = Fixture::new("quarantine-child-deadlines");
    for (attempt_elapsed, limit) in [(0, 10), (118, 2)] {
        let attempt = Clock::Elapsed(Rc::new(Cell::new(Duration::from_secs(attempt_elapsed))));
        assert_eq!(
            super::process::remaining(Duration::ZERO, Some(&attempt)),
            Duration::from_secs(limit)
        );
        let child_clock = Cell::new(Duration::ZERO);
        let mut command = Command::new(&fixture.git);
        command.arg("--version");
        fixture.refuse("git operation exceeded its wall time limit", || {
            super::process::run_bounded(
                &mut command,
                "test git deadline",
                None,
                4096,
                Some(&attempt),
                || child_clock.replace(Duration::from_secs(10)),
            )
        });
    }
}

#[test]
fn discard_refuses_to_remove_an_index_with_a_held_lock() {
    let fixture = Fixture::new("discard-held-index");
    let git = fixture.store();
    let index = fixture.index();
    let before = fs::read(&index).unwrap();
    let lock = index.with_extension("index.lock");
    fs::write(&lock, b"holder").unwrap();

    let result = git.discard_index();
    assert_eq!(
        fs::read(index).as_deref().ok(),
        Some(before.as_slice()),
        "discard removed the holder's index"
    );
    assert_eq!(fs::read(lock).unwrap(), b"holder");
    assert!(
        matches!(result, Err(Error::PathIo { source, .. }) if source.kind() == std::io::ErrorKind::AlreadyExists)
    );
}
