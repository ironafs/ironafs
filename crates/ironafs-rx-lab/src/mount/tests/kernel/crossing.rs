// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Two-volume kernel observations with the models in the serving child.

use std::collections::BTreeMap;

use super::{
    acceptance::{assert_success, boot, launch, shutdown},
    *,
};

const MODEL: &str = "model-crossing";

fn condition(fixture: &Fixture, state: &str) {
    let path = fixture.signals.join("crossing-condition");
    fs::write(&path, state).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o666)).unwrap();
}

fn start(action: &str) -> (Fixture, Child) {
    let fixture = Fixture::new();
    condition(&fixture, "");
    let parent = boot(&fixture, action);
    (fixture, parent)
}

fn python(fixture: &Fixture, script: &str, words: &[&str]) -> Child {
    let mut args = vec![
        OsStr::new("-c"),
        OsStr::new(script),
        fixture.mount.as_os_str(),
        fixture.signals.as_os_str(),
    ];
    args.extend(words.iter().map(OsStr::new));
    launch(UID, GID, "/usr/bin/python3", &args)
}

/// Checks the returned directory, its contents, and ordinary link semantics.
#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn crossed_model_lists_reads_and_keeps_links() {
    let (fixture, parent) = start(MODEL);
    let output = request_output(python(
        &fixture,
        r##"
import errno, hashlib, os, stat, sys

root = sys.argv[1]
crossed = root + "/left/enter"
assert stat.S_ISDIR(os.lstat(crossed).st_mode), "crossing did not return a directory"
assert os.listdir(crossed) == ["one", "sub", "back", "empty", "many"]
with open(crossed + "/one", "rb") as data:
    assert hashlib.sha256(data.read()).hexdigest() == hashlib.sha256(b"second-volume\n").hexdigest()

def error(expected, operation, name):
    try:
        operation(root + "/" + name)
    except OSError as failure:
        assert failure.errno == expected, (name, failure)
    else:
        raise AssertionError(f"{name}: expected errno {expected}")

error(errno.EINVAL, os.readlink, "left/enter")
error(errno.EOPNOTSUPP, os.lstat, "mount")
error(errno.ENOENT, os.stat, "dangling")
error(errno.ELOOP, os.stat, "loop")
assert stat.S_ISLNK(os.lstat(root + "/dangling").st_mode)
assert os.readlink(root + "/percent-link") == "%vol.only2."
assert os.readlink(root + "/link-shaped-mount") == "#vol.only1."
assert os.readlink(root + "/relative") == "./one"
with open(root + "/relative", "rb") as data:
    assert data.read() == b"\0"
"##,
        &[],
    ));
    assert_success(&output);
    let rpc = trace(&fixture, MODEL, "rpc");
    assert!(rpc.contains("fetch 20000009 32 0 999999999 "), "{rpc}");
    assert!(rpc.contains("fetch 2000000c 4 0 262144 "), "{rpc}");
    shutdown(&fixture, parent, MODEL);
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn crossed_entrances_keep_linux_parents() {
    let (fixture, parent) = start(MODEL);
    let output = request_output(python(
        &fixture,
        r#"
import errno, os, sys

root = sys.argv[1]
left, right = (root + "/" + holder + "/enter" for holder in ("left", "right"))
flags = os.O_RDONLY | os.O_DIRECTORY
base = os.stat(root)

def identity(info):
    return (info.st_dev, info.st_ino)

def check(path, expected_parent, fd):
    assert identity(os.stat(path + "/..")) == identity(os.stat(expected_parent)), path
    up = os.open("..", flags, dir_fd=fd)
    try:
        assert identity(os.fstat(up)) == identity(os.stat(expected_parent)), path
    finally:
        os.close(up)
    descriptor_path = os.readlink(f"/proc/self/fd/{fd}")
    assert descriptor_path == path, (path, descriptor_path)

a, b = os.open(left, flags), os.open(right, flags)
try:
    first, second = os.fstat(a), os.fstat(b)
    assert first.st_dev == second.st_dev == base.st_dev
    assert first.st_ino != second.st_ino, "crossed entrances share an inode"
    for sub in ("/one", "/sub", "/sub/one"):
        l, r = os.stat(left + sub), os.stat(right + sub)
        assert l.st_dev == r.st_dev == base.st_dev
        assert l.st_ino != r.st_ino, f"crossed descendants share an inode: {sub}"
    assert os.stat(root + "/one").st_ino != os.stat(left + "/one").st_ino

    # Exercise a long set of other names while both entrance descriptors stay live.
    for name in os.listdir(left + "/many"):
        os.stat(left + "/many/" + name)
    assert identity(os.stat(left)) == identity(first)
    assert identity(os.stat(right)) == identity(second)
    check(left, root + "/left", a)
    check(right, root + "/right", b)
    for path, parent in ((left + "/sub", left), (right + "/sub", right),
                         (root + "/self", root), (left + "/back", left),
                         (root + "/self/left/enter", root + "/self/left")):
        fd = os.open(path, flags)
        try:
            check(path, parent, fd)
        finally:
            os.close(fd)
    assert os.stat(root + "/self").st_ino != base.st_ino
    assert identity(os.stat("../enter", dir_fd=a)) == identity(first)
    for path, holder, fd in ((left, root + "/left", a), (right, root + "/right", b)):
        os.chdir(path)
        assert os.getcwd() == path, "crossed chdir did not reach its entrance"
        os.chdir("..")
        assert os.getcwd() == holder, "crossed chdir ascent reached the wrong holder"
        os.fchdir(fd)
        assert os.getcwd() == path, "crossed fchdir did not reach its entrance"
        os.chdir("..")
        assert os.getcwd() == holder, "crossed fchdir ascent reached the wrong holder"
        os.chdir("enter")
        assert os.getcwd() == path, "relative re-entry reached the wrong entrance"
    assert os.path.isdir(root + "/self/../self/left/enter")
    for path in (root + "/self/self", root + "/self/self-alias", left + "/back/left/enter"):
        try:
            os.stat(path)
        except OSError as failure:
            assert failure.errno == errno.EOPNOTSUPP, (path, failure)
        else:
            raise AssertionError("repeated crossing was admitted")
finally:
    os.close(b)
    os.close(a)
"#,
        &[],
    ));
    assert_success(&output);
    super::acceptance::wait_for_releases(&fixture, MODEL);
    let fuse = trace(&fixture, MODEL, "fuse");
    assert_lookup_inodes(&fuse);
    assert!(super::acceptance::trace_access(&fuse, &trace(&fixture, MODEL, "rpc")) > 0);
    super::acceptance::trace_probes(&fixture, MODEL, &fixture.mount.join("left/enter"));
    shutdown(&fixture, parent, MODEL);
}

fn assert_lookup_inodes(trace: &str) {
    let mut lookups = BTreeMap::new();
    let mut entrances = BTreeMap::<_, Vec<_>>::new();
    let mut order = Vec::new();
    for line in trace.lines() {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        match fields.as_slice() {
            ["lookup", id, parent, name] => {
                assert_ne!(*name, "..", "kernel issued LOOKUP for ..");
                if *name == "enter" {
                    lookups.insert(*id, *parent);
                    if !order.contains(parent) {
                        order.push(*parent);
                    }
                }
            }
            ["payload", id, inode] if lookups.contains_key(id) => {
                entrances.entry(lookups[id]).or_default().push(*inode);
            }
            _ => {}
        }
    }
    assert!(entrances.len() >= 2, "{entrances:?}");
    let first_two: Vec<_> = order
        .iter()
        .take(2)
        .map(|parent| &entrances[parent])
        .collect();
    assert!(
        first_two
            .iter()
            .all(|ids| ids.len() >= 2 && ids.iter().all(|id| *id == ids[0])),
        "{entrances:?}"
    );
    assert_ne!(
        first_two[0][0], first_two[1][0],
        "entrance LOOKUP replies were merged"
    );
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn both_locations_precede_roots_and_replacements_are_requalified() {
    let fixture = Fixture::new();
    refused_starts(&fixture);
    condition(&fixture, "");
    let parent = boot(&fixture, MODEL);
    let rpc = trace(&fixture, MODEL, "rpc");
    let startup: Vec<_> = rpc
        .lines()
        .take(6)
        .map(|line| line.rsplit_once(' ').unwrap().0)
        .collect();
    assert_eq!(
        startup,
        [
            "entry vol.only1",
            "address",
            "entry vol.only2",
            "address",
            "status 20000009 1",
            "status 2000000c 1"
        ]
    );
    let output = request_output(python(
        &fixture,
        r#"
import errno, os, pathlib, sys

root, signals = sys.argv[1:3]
state = pathlib.Path(signals) / "crossing-condition"
state.write_text("second-replaced")
path = root + "/left/enter/one"
with open(path, "rb", buffering=0) as live:
    assert live.read(1) == b"s", "first crossing did not qualify the replacement"
    state.write_text("")
    try:
        live.read(1)
    except OSError as failure:
        assert failure.errno == errno.ESTALE, failure
    else:
        raise AssertionError("live handle accepted a different volume")
"#,
        &[],
    ));
    assert_success(&output);
    let rpc = trace(&fixture, MODEL, "rpc");
    assert!(rpc.contains("status 20000020 1 "), "{rpc}");
    assert!(
        rpc.lines().last().unwrap().starts_with("entry vol.only2 "),
        "{rpc}"
    );
    shutdown(&fixture, parent, MODEL);
}

fn refused_starts(fixture: &Fixture) {
    for (state, expected) in [
        (
            "second-duplicate-offline",
            &["entry vol.only1", "address", "entry vol.only2"][..],
        ),
        (
            "second-uuid",
            &["entry vol.only1", "address", "entry vol.only2"],
        ),
        (
            "second-foreign",
            &["entry vol.only1", "address", "entry vol.only2", "address"],
        ),
        (
            "binding-root-missing",
            &[
                "entry vol.only1",
                "address",
                "entry vol.only2",
                "address",
                "status 20000009 1",
            ],
        ),
        (
            "second-root-missing",
            &[
                "entry vol.only1",
                "address",
                "entry vol.only2",
                "address",
                "status 20000009 1",
                "status 2000000c 1",
            ],
        ),
    ] {
        condition(fixture, state);
        let output = output_for(Fixture::parent(MODEL), PARENT_WAIT);
        assert_eq!(
            output.status.code(),
            Some(1),
            "startup admitted {state}: {output:?}"
        );
        assert!(!is_mounted(&fixture.mount).unwrap());
        let mut calls = Vec::new();
        let rpc = trace(fixture, MODEL, "rpc");
        for line in rpc.lines() {
            let (call, _) = line.rsplit_once(' ').unwrap();
            if calls.last() != Some(&call) {
                calls.push(call);
            }
        }
        assert_eq!(calls, expected, "startup call order for {state}");
        assert!(
            trace(fixture, MODEL, "fuse").is_empty(),
            "device read before startup"
        );
    }
}

const PROBE: &str = r#"
import os, sys

root, _, op, name = sys.argv[1:]
path = root + "/" + name
try:
    if op == "list":
        os.listdir(path)
    else:
        os.lstat(path)
except OSError as failure:
    print(failure.errno)
else:
    print(0)
"#;

fn probe(fixture: &Fixture, op: &str, name: &str, expected: i32, message: &str) {
    let output = request_output(python(fixture, PROBE, &[op, name]));
    assert_success(&output);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        expected.to_string(),
        "{message}"
    );
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn crossing_rights_and_text_refuse_before_the_target() {
    let (fixture, parent) = start(MODEL);
    for (state, path, errno, fetch, width, target) in [
        (
            "holder-status-denied",
            "left/enter",
            13,
            false,
            false,
            false,
        ),
        ("holder-fetch-denied", "left/enter", 13, true, false, false),
        (
            "holder-fetch-undecided",
            "left/enter",
            13,
            true,
            false,
            false,
        ),
        (
            "holder-fetch-denied",
            "self/left/enter",
            13,
            true,
            false,
            false,
        ),
        (
            "holder-fetch-changed",
            "left/enter",
            116,
            true,
            false,
            false,
        ),
        ("text-status-denied", "left/enter", 13, true, false, false),
        ("text-fetch-denied", "left/enter", 13, true, true, false),
        ("text-fetch-changed", "left/enter", 116, true, true, false),
        ("holder-unequal", "left/enter", 0, true, true, true),
        ("holder-lookup-only", "left/enter", 0, true, true, true),
        ("text-unequal", "left/enter", 0, true, true, true),
        ("text-kind", "left/enter", 116, true, true, false),
        ("text-execute", "left/enter", 116, true, true, false),
        ("text-extent", "left/enter", 5, true, true, false),
        ("second-root-file", "left/enter", 20, true, true, true),
        ("second-root-link", "left/enter", 95, true, true, true),
        ("second-root-unknown", "left/enter", 95, true, true, true),
    ] {
        let before = trace(&fixture, MODEL, "rpc").len();
        condition(&fixture, state);
        probe(&fixture, "stat", path, errno, state);
        let rpc = trace(&fixture, MODEL, "rpc");
        let calls = rpc.get(before..).unwrap();
        assert_eq!(
            calls.contains("fetch 20000009 31 0 999999999 "),
            fetch,
            "{state}: {calls}"
        );
        assert_eq!(
            calls.contains("fetch 20000009 32 0 999999999 "),
            width,
            "{state}: {calls}"
        );
        assert_eq!(
            calls.contains("entry vol.only2 "),
            target,
            "{state}: {calls}"
        );
    }
    refused_mount_texts(&fixture);
    condition(&fixture, "target-denied");
    target_search_is_refused(&fixture);
    probe(
        &fixture,
        "list",
        "left/enter",
        13,
        "holder rights did not authorize the target",
    );
    condition(&fixture, "");
    probe(&fixture, "list", "left/enter", 0, "restored target rights");
    shutdown(&fixture, parent, MODEL);
}

fn target_search_is_refused(fixture: &Fixture) {
    let before = trace(fixture, MODEL, "fuse").len();
    assert_success(&request_output(python(
        fixture,
        r#"
import errno, os, stat, sys

path = sys.argv[1] + "/left/enter"
assert stat.S_ISDIR(os.lstat(path).st_mode), "lookup did not return the target directory"
try:
    os.chdir(path)
except OSError as failure:
    assert failure.errno == errno.EACCES, failure
else:
    raise AssertionError("chdir admitted on target without lookup permission")
"#,
        &[],
    )));
    let fuse = trace(fixture, MODEL, "fuse");
    let rpc = trace(fixture, MODEL, "rpc");
    let new = fuse.get(before..).unwrap();
    super::acceptance::trace_access(new, &rpc);
    assert!(
        new.lines().any(|line| {
            let words: Vec<_> = line.split_ascii_whitespace().collect();
            let ["access", _, _, "1", "-13", start, end] = words.as_slice() else {
                return false;
            };
            let calls = rpc
                .get(start.parse::<usize>().unwrap()..end.parse::<usize>().unwrap())
                .unwrap();
            calls
                .lines()
                .filter(|line| line.starts_with("status 2000000c 1 "))
                .count()
                == 2
                && calls.contains("fetch 20000009 32 ")
        }),
        "target chdir lacked a checked ACCESS refusal: {new}"
    );
}

fn refused_mount_texts(fixture: &Fixture) {
    condition(fixture, "");
    for (path, node, errno, fetched) in [
        ("mount", 26, 95, true),
        ("cell-qualified", 44, 95, true),
        ("unconfigured", 46, 95, true),
        ("malformed", 48, 95, true),
        ("nul", 50, 5, true),
        ("zero-text", 52, 5, false),
        ("long-text", 54, 5, false),
    ] {
        let before = trace(fixture, MODEL, "rpc").len();
        probe(fixture, "stat", path, errno, path);
        let rpc = trace(fixture, MODEL, "rpc");
        let calls = rpc.get(before..).unwrap();
        assert!(!calls.contains("entry vol.only2 "), "{path}: {calls}");
        assert_eq!(
            calls.contains(&format!("fetch 20000009 {node} ")),
            fetched,
            "{path}: {calls}"
        );
    }
}

fn connection(rpc: &str, prefix: &str) -> u32 {
    rpc.lines()
        .rev()
        .find(|line| line.starts_with(prefix))
        .unwrap()
        .rsplit_once(' ')
        .unwrap()
        .1
        .parse()
        .unwrap()
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn checked_refusals_and_call_failures_settle_their_own_links() {
    let (fixture, parent) = start(MODEL);
    for (state, path, error, reached, retire_location, retire_file) in [
        (
            "holder-status-denied",
            "left/enter",
            13,
            false,
            false,
            false,
        ),
        ("binding-foreign", "left/enter", 100, false, false, false),
        ("second-offline", "left/enter", 100, true, false, false),
        ("second-foreign", "left/enter", 100, true, false, false),
        (
            "second-break-foreign",
            "left/enter",
            116,
            true,
            false,
            false,
        ),
        (
            "second-break-foreign",
            "self/left/enter",
            116,
            true,
            false,
            false,
        ),
        ("second-malformed", "left/enter", 5, true, true, false),
        ("second-break-malformed", "left/enter", 5, true, true, false),
        ("second-bad-address", "left/enter", 5, true, true, false),
        ("second-abort", "left/enter", 5, true, false, false),
        ("second-silent", "left/enter", 110, true, true, false),
        ("text-frame", "left/enter", 5, false, false, true),
    ] {
        let before = trace(&fixture, MODEL, "rpc");
        condition(&fixture, state);
        probe(&fixture, "stat", path, error, state);
        let failed = trace(&fixture, MODEL, "rpc");
        assert_eq!(
            failed
                .get(before.len()..)
                .unwrap()
                .contains("entry vol.only2 "),
            reached,
            "{state}: {failed}"
        );
        assert!(
            !failed
                .get(before.len()..)
                .unwrap()
                .contains("status 2000000c "),
            "{state}: {failed}"
        );
        condition(&fixture, "");
        probe(
            &fixture,
            "stat",
            path,
            0,
            "next eligible request reconnects",
        );
        let recovered = trace(&fixture, MODEL, "rpc");
        assert_eq!(
            connection(&recovered, "entry vol.only1 ") != connection(&before, "entry vol.only1 "),
            retire_location,
            "{state}: location connection retirement",
        );
        assert_eq!(
            connection(&recovered, "status 20000009 ") != connection(&before, "status 20000009 "),
            retire_file,
            "{state}: file connection retirement",
        );
    }
    checked_write(&fixture);
    shutdown(&fixture, parent, MODEL);
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn full_holders_replay_thirty_two_edges_and_refuse_the_next() {
    let action = "model-crossing-depth";
    let (fixture, parent) = start(action);
    let output = output_for(
        python(
            &fixture,
            r#"
import errno, os, sys

root = sys.argv[1]
deep = root + "".join(f"/edge{i:02d}" for i in range(32))
assert os.path.isdir(deep), "depth 32 was refused"
try:
    os.stat(deep + "/edge32")
except OSError as failure:
    assert failure.errno == errno.EOPNOTSUPP, failure
else:
    raise AssertionError("edge 33 was admitted")

# Traverse the same edges again after ascent, with no depth inherited from the prior path.
flags = os.O_RDONLY | os.O_DIRECTORY
fd = os.open(deep, flags)
try:
    assert os.readlink(f"/proc/self/fd/{fd}") == deep
    os.chdir(deep)
    assert os.getcwd() == deep, "chdir at depth 32 did not reach the directory"
    ascent = "/".join([".."] * 32)
    os.chdir(ascent)
    assert os.getcwd() == root, "chdir ascent at depth 32 did not reach the root"
    os.fchdir(fd)
    assert os.getcwd() == deep, "fchdir at depth 32 did not reach the directory"
    up = os.open(ascent, flags, dir_fd=fd)
    try:
        assert os.readlink(f"/proc/self/fd/{up}") == root
        base, reached = os.stat(root), os.fstat(up)
        assert (base.st_dev, base.st_ino) == (reached.st_dev, reached.st_ino)
    finally:
        os.close(up)
finally:
    os.close(fd)
with open(deep + "/large", "rb", buffering=0) as data:
    seen = os.pread(data.fileno(), 1048576, 17)
    cycle = bytes(range(251))
    assert seen == (cycle * (1048576 // 251 + 2))[17:1048593], "deep unaligned read differs"
"#,
            &[],
        ),
        PARENT_WAIT,
    );
    assert_success(&output);
    let rpc = trace(&fixture, action, "rpc");
    assert!(
        rpc.contains("fetch 20000009 16 1048576 262144 "),
        "missing fifth piece"
    );
    shutdown(&fixture, parent, action);
}

fn checked_write(fixture: &Fixture) {
    condition(fixture, "hold-nul");
    let refused = python(fixture, PROBE, &["stat", "nul"]);
    fixture.wait_for("held-crossing-write");
    let before = trace(fixture, MODEL, "rpc");
    let queued = python(fixture, PROBE, &["stat", "left/enter"]);
    assert!(
        !poll_awake(Duration::from_millis(100), || {
            trace(fixture, MODEL, "rpc").len() != before.len()
        }),
        "an RPC escaped while the checked refusal was held"
    );
    condition(fixture, "");
    fixture.mark("release-crossing-write");
    let refused = request_output(refused);
    assert_success(&refused);
    assert_eq!(refused.stdout, b"5\n", "held NUL refusal changed");
    let queued = request_output(queued);
    assert_success(&queued);
    assert_eq!(queued.stdout, b"0\n", "queued crossing did not reconnect");
    let after = trace(fixture, MODEL, "rpc");
    assert_ne!(
        connection(&before, "status 20000009 "),
        connection(&after, "status 20000009 "),
        "checked refusal kept its retiring file link"
    );
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn crossed_handles_replay_and_release_independently() {
    let (fixture, parent) = start(MODEL);
    let output = request_output(python(
        &fixture,
        r#"
import errno, os, pathlib, sys

root, signals = sys.argv[1:3]
state = pathlib.Path(signals) / "crossing-condition"
left = root + "/left/enter"
right = root + "/right/enter"
with open(left + "/one", "rb", buffering=0) as first, open(right + "/one", "rb", buffering=0) as sibling:
    directory = os.open(left, os.O_RDONLY | os.O_DIRECTORY)
    try:
        for change in ("holder-removed", "holder-replaced", "text-retarget", "holder-replay-file", "second-root-file"):
            state.write_text(change)
            for request in (lambda: os.pread(first.fileno(), 1, 0), lambda: os.listdir(directory)):
                try:
                    request()
                except OSError as failure:
                    assert failure.errno == errno.ESTALE, (change, failure)
                else:
                    raise AssertionError(f"{change}: handle skipped its crossing replay")
            if change != "second-root-file":
                assert os.pread(sibling.fileno(), 1, 0) == b"s"
            state.write_text("")
            assert os.pread(sibling.fileno(), 1, 0) == b"s"
            assert os.pread(first.fileno(), 1, 0) == b"s"
            assert "one" in os.listdir(directory)
        for state_change, expected in (
            ("holder-status-denied,second-offline", errno.EACCES),
            ("holder-status-denied,second-malformed", errno.EACCES),
            ("holder-status-denied,second-silent", errno.EACCES),
            ("holder-status-denied,second-abort", errno.EACCES),
            ("second-offline", errno.ENETDOWN),
            ("second-malformed", errno.EIO),
            ("second-abort", errno.EIO),
        ):
            rpc = pathlib.Path(signals) / "model-crossing-rpc.log"
            before = rpc.stat().st_size
            state.write_text(state_change)
            try:
                os.pread(first.fileno(), 1, 0)
            except OSError as failure:
                assert failure.errno == expected, (state_change, failure)
            else:
                raise AssertionError(f"{state_change}: live handle accepted a failed replay")
            if state_change.startswith("holder"):
                assert "entry vol.only2 " not in rpc.read_text()[before:], state_change
            state.write_text("")
            assert os.pread(first.fileno(), 1, 0) == b"s", state_change
        first.close()
        assert os.pread(sibling.fileno(), 1, 0) == b"s"
        assert "one" in os.listdir(directory)
    finally:
        os.close(directory)
    assert os.pread(sibling.fileno(), 1, 0) == b"s"
"#,
        &[],
    ));
    assert_success(&output);
    let fuse = trace(&fixture, MODEL, "fuse");
    assert!(
        fuse.lines().any(|line| line.starts_with("request 18 ")),
        "no file release"
    );
    shutdown(&fixture, parent, MODEL);
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn an_uncertain_crossed_open_write_ends_the_mount() {
    let (fixture, mut parent) = start(MODEL);
    condition(&fixture, "short-open");
    let request = python(
        &fixture,
        r#"
import os, sys
try:
    fd = os.open(sys.argv[1] + "/left/enter/one", os.O_RDONLY)
except OSError:
    pass
else:
    os.close(fd)
    raise AssertionError("an uncertain crossed OPEN was delivered")
"#,
        &[],
    );
    fixture.wait_for("short-crossing-write");
    assert!(
        poll_awake(WITNESS_WAIT, || parent.try_wait().unwrap().is_some()),
        "uncertain crossed OPEN did not stop serving"
    );
    assert_success(&request_output(request));
    assert_eq!(
        parent_status(parent),
        1,
        "uncertain crossed OPEN did not stop serving"
    );
    assert!(!is_mounted(&fixture.mount).unwrap());
    let fuse = trace(&fixture, MODEL, "fuse");
    let id = fuse
        .lines()
        .find_map(|line| line.strip_prefix("short "))
        .expect("short OPEN was not reached");
    assert!(
        !fuse.lines().any(|line| line == format!("sent {id}")),
        "short OPEN was delivered"
    );
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn a_reached_incarnation_difference_finishes_only_its_handle() {
    let (fixture, parent) = start(MODEL);
    let output = output_for(
        python(
            &fixture,
            r#"
import ctypes, errno, os, pathlib, sys

root, signals = sys.argv[1:3]
state = pathlib.Path(signals) / "crossing-condition"
rpc = pathlib.Path(signals) / "model-crossing-rpc.log"
one = root + "/left/enter/one"
other = root + "/right/enter/one"

def expects(expected, operation, label):
    try:
        operation()
    except OSError as failure:
        assert failure.errno == expected, (label, failure)
    else:
        raise AssertionError(f"{label}: expected errno {expected}")

def read(file):
    return os.pread(file.fileno(), 1, 0)

for volume in ("binding", "second"):
    for value in ("rw", "ro", "uuid", "ro-offline"):
        with open(one, "rb", buffering=0) as left, open(other, "rb", buffering=0) as right:
            state.write_text(f"{volume}-{value}")
            expects(errno.ESTALE, lambda: read(left), f"{volume}-{value}")
            state.write_text("")
            expects(errno.ESTALE, lambda: read(left), "restoration revived a finished handle")
            assert read(right) == b"s", "an independent handle was finished"
            assert os.stat(one).st_size == 14

with open(one, "rb", buffering=0) as left:
    for setting in ("binding-missing", "second-missing", "binding-offline,second-ro"):
        before = rpc.stat().st_size
        state.write_text(setting)
        expects(errno.ENETDOWN, lambda: read(left), setting)
        if setting.startswith("binding"):
            assert "entry vol.only2 " not in rpc.read_text()[before:], setting
        state.write_text("")
        assert read(left) == b"s", f"{setting} finished a recoverable handle"

# getdents64 exposes each kernel directory read and its actual offset, including EOF.
libc = ctypes.CDLL(None, use_errno=True)
getdents = libc.getdents64
getdents.argtypes = (ctypes.c_int, ctypes.c_void_p, ctypes.c_size_t)
getdents.restype = ctypes.c_ssize_t
buf = ctypes.create_string_buffer(4096)

def page(directory):
    count = getdents(directory, buf, len(buf))
    if count < 0:
        raise OSError(ctypes.get_errno(), "getdents64")
    return count

directory = os.open(root + "/left/enter", os.O_RDONLY | os.O_DIRECTORY)
try:
    assert page(directory) > 0
    cookie = os.lseek(directory, 0, os.SEEK_CUR)
    assert cookie & 0xffff == 5, f"expected the final cookie, received {cookie}"
    assert page(directory) == 0

    state.write_text("target-denied")
    expects(errno.EACCES, lambda: page(directory), "empty page bypassed target rights")
    state.write_text("")
    os.lseek(directory, cookie, os.SEEK_SET)
    assert page(directory) == 0, "a rights refusal destroyed a live cookie"

    state.write_text("target-page-version")
    expects(errno.ESTALE, lambda: page(directory), "page grant was checked before its version")
    state.write_text("")
    os.lseek(directory, cookie, os.SEEK_SET)
    assert page(directory) == 0, "a data version refusal destroyed a live cookie"

    state.write_text("second-ro")
    expects(errno.ESTALE, lambda: page(directory), "empty page skipped its incarnation check")
    state.write_text("")
    os.lseek(directory, cookie, os.SEEK_SET)
    expects(errno.ESTALE, lambda: page(directory), "restoration revived a finished cookie")
finally:
    os.close(directory)
"#,
            &[],
        ),
        PARENT_WAIT,
    );
    assert_success(&output);
    let fuse = trace(&fixture, MODEL, "fuse");
    assert!(
        fuse.lines()
            .any(|line| line.starts_with("page ") && !line.ends_with(" 0")),
        "no nonzero kernel page cookie"
    );
    shutdown(&fixture, parent, MODEL);
}
