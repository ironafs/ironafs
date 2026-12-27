// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Real-kernel Linux FUSE mount tests for the `/dev/fuse` driver against
//! [`ScriptedCore`]. Each test runs as PID 1 in a private mount and PID
//! namespace under a launcher that owns the mountpoint directory and
//! enforces an outer timeout.

use core::num::NonZeroU32;
use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::fd::AsFd as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use ironafs_os::mount_fuse;
use ironafs_test_support::{ScriptedCore, lock};
use ironafs_time::WallTime;
use ironafs_vfs::{
    AccessMask, Attestation, Attributes, BindingId, ContextId, Displayed, LinkTarget, Name, NodeId,
    NodeKind,
};

use super::driver_support::{ServeHandle, TestAttachment, make_attrs, reply_header};
use super::{Attachment as _, Device, EndReason, Ended, RECEIVE_BUFFER_SIZE, UNIX_ENODEV};
use crate::init::{DIRECT_IO_ALLOW_MMAP, MAJOR, MIN_MINOR, NEVER, select_flags};
use crate::request::peek_header;
use crate::wire::Reader;
use crate::{Errno, Opcode};

#[expect(
    clippy::disallowed_types,
    reason = "rule 7: real-kernel FUSE mount tests run system utilities against the mountpoint; \
              their clocks and randomness are not inputs to any assertion"
)]
type Command = std::process::Command;

/// `CAP_SYS_ADMIN` bit in `/proc/self/status`'s effective capability mask.
const CAP_SYS_ADMIN: u64 = 1 << 21;
/// Directory mode passed in FUSE's `rootmode` mount option.
const ROOT_MODE: u32 = 0o40755;

/// Unmapped numeric owner and group so `ls -la` prints deterministic IDs.
const OWNER_UID: u32 = 12_345;
const OWNER_GID: u32 = 23_456;
/// Second user (`nobody`), denied read access to `secret.txt`.
const OTHER_UID: u32 = 65_534;

const ROOT: NodeId = NodeId(100);
const HELLO: NodeId = NodeId(2);
const LARGE: NodeId = NodeId(3);
const SUB: NodeId = NodeId(4);
const NESTED: NodeId = NodeId(5);
const LINK: NodeId = NodeId(6);
const SECRET: NodeId = NodeId(7);
const SPECIAL: NodeId = NodeId(8);

const HELLO_BYTES: &[u8] = b"hello from ironafs\n";
const SECRET_BYTES: &[u8] = b"owner only\n";
const LINK_TARGET: &str = "hello.txt";
/// 520 bytes: two 512-byte blocks.
const NESTED_LINE: &[u8] = b"nested file in sub!\n";
const NESTED_REPEATS: usize = 26;
/// 1,053,184 bytes (`MAX_DATA + 4608`, 2,057 blocks): strictly larger than
/// one 1 MiB or 128 KiB `READ` request.
const LARGE_SIZE: usize = RECEIVE_BUFFER_SIZE + 512;

/// Polling interval and step budget for bounded child execution (5 s).
const CHILD_POLL_STEP: Duration = Duration::from_millis(5);
const CHILD_MAX_POLLS: usize = 1_000;
const CLEANUP_MAX_POLLS: usize = 600;

const STAT_FORMAT: &str = "%F|%s|%b|%B|%o|%i|%h|%a|%A|%u|%g|%X|%Y|%Z|%w";

const EXPECTED_ROOT_ENTRIES: &[&str] = &[
    "-rw-r--r-- 1 12345 23456 19 Nov 14 2023 hello.txt",
    "-rw-r--r-- 1 12345 23456 1053184 Nov 14 2023 large.bin",
    "lrwxrwxrwx 1 12345 23456 9 Nov 14 2023 link -> hello.txt",
    "-rw------- 1 12345 23456 11 Nov 14 2023 secret.txt",
    "drwxr-xr-x 2 12345 23456 0 Nov 14 2023 sub",
];

const EXPECTED_SUB_ENTRIES: &[&str] = &["-rw-r--r-- 1 12345 23456 520 Nov 14 2023 nested.txt"];

fn expected_stat(kind: &str, size: usize, blocks: u64, ino: u64, links: u32, mode: &str) -> String {
    format!(
        "{kind}|{size}|{blocks}|512|4096|{ino}|{links}|{mode}|\
         12345|23456|1700000000|1700000000|1700000000|-\n"
    )
}

fn expected_stat_hello() -> String {
    expected_stat("regular file", HELLO_BYTES.len(), 1, 2, 1, "644|-rw-r--r--")
}

const MAP_SHARED_SCRIPT: &str = "\
import mmap, os, sys
fd = os.open(sys.argv[1], os.O_RDONLY)
try:
    try:
        mapping = mmap.mmap(fd, 1, flags=mmap.MAP_SHARED, prot=mmap.PROT_READ)
    except OSError as err:
        print(err.errno)
        sys.exit(0)
    mapping.close()
    sys.exit(1)
finally:
    os.close(fd)
";

const SETXATTR_SCRIPT: &str = "\
import os, sys
try:
    os.setxattr(sys.argv[1], b'user.ironafs_probe', b'x' * 65536)
except OSError as err:
    print(err.errno)
    sys.exit(0)
sys.exit(1)
";

fn tree_attrs(node: NodeId, kind: NodeKind, mode_bits: u32) -> Attributes {
    let mut attrs = make_attrs(node, kind, mode_bits);
    attrs.owner = Displayed::Posix(NonZeroU32::new(OWNER_UID).unwrap());
    attrs.group = Displayed::Posix(NonZeroU32::new(OWNER_GID).unwrap());
    attrs
}

fn large_file_bytes() -> Vec<u8> {
    (0..LARGE_SIZE)
        .map(|index| (index.wrapping_mul(31) ^ (index >> 8)).to_le_bytes()[0])
        .collect()
}

fn nested_file_bytes() -> Vec<u8> {
    NESTED_LINE.repeat(NESTED_REPEATS)
}

/// The tree of both tests; `special` adds a node that no layer may show.
fn build_scripted_tree(special: bool) -> (Arc<ScriptedCore>, BindingId) {
    let core = Arc::new(ScriptedCore::new(11));
    let binding = core.attach();
    core.script_directory(tree_attrs(ROOT, NodeKind::Directory, 0o755))
        .unwrap();
    core.script_file(
        tree_attrs(HELLO, NodeKind::File, 0o644),
        HELLO_BYTES.to_vec(),
    )
    .unwrap();
    core.script_file(tree_attrs(LARGE, NodeKind::File, 0o644), large_file_bytes())
        .unwrap();
    core.script_directory(tree_attrs(SUB, NodeKind::Directory, 0o755))
        .unwrap();
    // Script set-uid and set-gid bits; the driver must clear them to 0o644.
    core.script_file(
        tree_attrs(NESTED, NodeKind::File, 0o6644),
        nested_file_bytes(),
    )
    .unwrap();
    core.script_symlink(
        tree_attrs(LINK, NodeKind::SymbolicLink, 0o777),
        LinkTarget::new(LINK_TARGET.as_bytes()).unwrap(),
    )
    .unwrap();
    core.script_file(
        tree_attrs(SECRET, NodeKind::File, 0o600),
        SECRET_BYTES.to_vec(),
    )
    .unwrap();

    for (parent, name, child) in [
        (ROOT, "hello.txt", HELLO),
        (ROOT, "large.bin", LARGE),
        (ROOT, "sub", SUB),
        (SUB, "nested.txt", NESTED),
        (ROOT, "link", LINK),
        (ROOT, "secret.txt", SECRET),
    ] {
        core.script_link(parent, Name::new(name.as_bytes()).unwrap(), child)
            .unwrap();
    }
    if special {
        core.script_special(tree_attrs(SPECIAL, NodeKind::Special, 0o600))
            .unwrap();
        core.script_link(ROOT, Name::new(b"special").unwrap(), SPECIAL)
            .unwrap();
    }
    core.script_context(Attestation::FuseUid { uid: OWNER_UID }, ContextId(1));
    core.script_context(Attestation::FuseUid { uid: OTHER_UID }, ContextId(2));
    core.script_access(SECRET, ContextId(2), AccessMask::from_bits(0).unwrap());
    core.set_root(binding, ROOT).unwrap();
    (core, binding)
}

fn mount_environment() -> (PathBuf, u32, u32) {
    assert_eq!(
        std::process::id(),
        1,
        "run as PID 1 in a disposable namespace"
    );
    let outside = std::env::var_os("IRONAFS_FUSE_TEST_OUTSIDE_MNT_NS")
        .expect("set IRONAFS_FUSE_TEST_OUTSIDE_MNT_NS");
    let inside = fs::read_link("/proc/self/ns/mnt").unwrap();
    assert_ne!(inside.as_os_str(), outside, "mount namespace must be new");

    let mountinfo = fs::read_to_string("/proc/self/mountinfo").unwrap();
    assert!(!mountinfo.is_empty(), "mountinfo must describe namespace");
    for line in mountinfo.lines() {
        let (fields, _) = line.split_once(" - ").unwrap();
        assert!(
            fields.split_whitespace().skip(6).all(|tag| {
                !tag.starts_with("shared:")
                    && !tag.starts_with("master:")
                    && !tag.starts_with("propagate_from:")
            }),
            "mount propagation must be private: {line}"
        );
    }

    let status = fs::read_to_string("/proc/self/status").unwrap();
    let effective = status
        .lines()
        .find_map(|line| line.strip_prefix("CapEff:"))
        .unwrap();
    assert_ne!(
        u64::from_str_radix(effective.trim(), 16).unwrap() & CAP_SYS_ADMIN,
        0,
        "effective CAP_SYS_ADMIN required"
    );
    let uid = status_effective_id(&status, "Uid:");
    let gid = status_effective_id(&status, "Gid:");

    let dir =
        std::env::var_os("IRONAFS_FUSE_TEST_MOUNT_DIR").expect("set IRONAFS_FUSE_TEST_MOUNT_DIR");
    let path = PathBuf::from(dir);
    let mountpoint = fs::symlink_metadata(&path).unwrap();
    assert!(path.is_absolute() && mountpoint.is_dir());
    assert_eq!(mountpoint.mode() & 0o777, 0o700);
    assert_eq!(fs::read_dir(&path).unwrap().count(), 0);
    (path.canonicalize().unwrap(), uid, gid)
}

fn status_effective_id(status: &str, key: &str) -> u32 {
    status
        .lines()
        .find_map(|line| line.strip_prefix(key))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap()
}

/// Ensures a spawned child is killed and reaped on timeout or unwind.
struct ChildGuard(Option<Child>);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn base_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    cmd.env("LC_ALL", "C")
        .env("TZ", "UTC")
        .env_remove("BLOCK_SIZE")
        .env_remove("BLOCKSIZE")
        .env_remove("LS_BLOCK_SIZE")
        .env_remove("POSIXLY_CORRECT")
        .env_remove("TIME_STYLE")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd
}

fn read_pipe(mut pipe: impl Read + Send + 'static) -> JoinHandle<io::Result<Vec<u8>>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        pipe.read_to_end(&mut bytes)?;
        Ok(bytes)
    })
}

fn try_run_command(mut cmd: Command, max_polls: usize) -> Result<Output, String> {
    let mut child = cmd
        .spawn()
        .map_err(|error| format!("spawn failed: {error}"))?;
    let out_reader = read_pipe(child.stdout.take().unwrap());
    let err_reader = read_pipe(child.stderr.take().unwrap());

    let mut guard = ChildGuard(Some(child));
    let mut status = None;
    for _ in 0..max_polls {
        match guard.0.as_mut().unwrap().try_wait() {
            Ok(Some(done)) => {
                status = Some(done);
                guard.0 = None;
                break;
            }
            Ok(None) => thread::sleep(CHILD_POLL_STEP),
            Err(error) => {
                drop(guard);
                let _ = out_reader.join();
                let _ = err_reader.join();
                return Err(format!("wait failed: {error}"));
            }
        }
    }

    let Some(status) = status else {
        drop(guard);
        let _ = out_reader.join();
        let _ = err_reader.join();
        return Err("command timed out and was killed".to_owned());
    };
    let stdout = out_reader.join();
    let stderr = err_reader.join();
    let stdout = stdout
        .map_err(|_| "stdout reader panicked".to_owned())?
        .map_err(|error| format!("reading stdout failed: {error}"))?;
    let stderr = stderr
        .map_err(|_| "stderr reader panicked".to_owned())?
        .map_err(|error| format!("reading stderr failed: {error}"))?;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

#[track_caller]
fn run_command(cmd: Command, label: &str) -> Output {
    try_run_command(cmd, CHILD_MAX_POLLS).unwrap_or_else(|error| panic!("{label}: {error}"))
}

fn command_as_user(uid: u32, gid: u32, program: &str, args: &[&str]) -> Command {
    let uid = uid.to_string();
    let gid = gid.to_string();
    let mut cmd = base_command("setpriv");
    cmd.args([
        "--reuid",
        &uid,
        "--regid",
        &gid,
        "--clear-groups",
        "--no-new-privs",
        "--bounding-set=-all",
        "--inh-caps=-all",
        "--ambient-caps=-all",
        "--",
        program,
    ])
    .args(args);
    cmd
}

/// Live FUSE mount with best-effort cleanup in `Drop`, including on panic.
/// If it still owns the server handle, `Drop` attempts to unmount, detaches
/// the attachment and calls `ServeHandle::wait`, which can time out before joining.
struct MountedFuse {
    mountpoint: PathBuf,
    uid: u32,
    gid: u32,
    core: Arc<ScriptedCore>,
    binding: BindingId,
    attachment: Arc<TestAttachment>,
    server: Option<ServeHandle>,
}

impl MountedFuse {
    fn start(special: bool) -> Self {
        Self::start_with_device(special, |file| file)
    }

    fn start_with_device<D: Device + 'static>(special: bool, wrap: impl FnOnce(File) -> D) -> Self {
        let (mountpoint, uid, gid) = mount_environment();
        let (core, binding) = build_scripted_tree(special);
        let attachment = TestAttachment::new(Arc::clone(&core), binding, ROOT);
        let device = OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/fuse")
            .unwrap();
        mount_fuse(&mountpoint, device.as_fd(), ROOT_MODE, uid, gid).unwrap();
        let server = ServeHandle::spawn(Arc::new(wrap(device)), Arc::clone(&attachment));
        Self {
            mountpoint,
            uid,
            gid,
            core,
            binding,
            attachment,
            server: Some(server),
        }
    }

    fn path(&self) -> &Path {
        &self.mountpoint
    }

    #[track_caller]
    fn unmount_and_verify(mut self) -> Ended {
        // The final RELEASE and RELEASEDIR can arrive after the commands exit.
        self.attachment.wait_idle();

        let mut cmd = base_command("umount");
        cmd.args(["-n", "--"]).arg(&self.mountpoint);
        let output = run_command(cmd, "umount");
        assert!(output.status.success(), "umount failed: {output:?}");
        assert!(output.stderr.is_empty(), "umount stderr: {output:?}");

        let server = self.server.take().unwrap();
        let ended = server.join().expect("serve must return Ok after unmount");
        verify_ended(&ended, &self.core, self.binding);
        ended
    }
}

impl Drop for MountedFuse {
    fn drop(&mut self) {
        let Some(server) = self.server.take() else {
            return;
        };
        let mut umount = base_command("umount");
        umount.args(["-n", "--"]).arg(&self.mountpoint);
        let unmounted =
            try_run_command(umount, CLEANUP_MAX_POLLS).is_ok_and(|output| output.status.success());
        if !unmounted {
            let mut lazy = base_command("umount");
            lazy.args(["-n", "-l", "--"]).arg(&self.mountpoint);
            let _ = try_run_command(lazy, CLEANUP_MAX_POLLS);
        }
        self.attachment.detach();
        let _ = server.wait();
    }
}

#[track_caller]
fn verify_ended(ended: &Ended, core: &ScriptedCore, binding: BindingId) {
    assert!(
        matches!(
            ended.reason,
            EndReason::Destroy | EndReason::DeviceGone | EndReason::Eof
        ),
        "unexpected end reason: {ended:?}"
    );
    let offered = ended.offered.expect("kernel must have sent INIT");
    let negotiated = ended.negotiated.expect("INIT must have settled");
    assert_eq!(offered.major(), MAJOR);
    assert!(negotiated.minor() >= MIN_MINOR);
    let offer_flags = offered.offer().expect("major 7 INIT carries flags");
    assert_eq!(negotiated.flags(), select_flags(offer_flags));
    assert!(!negotiated.flags().contains(DIRECT_IO_ALLOW_MMAP));
    assert_eq!(negotiated.flags().intersection(NEVER).bits(), 0);
    assert_eq!(core.layer_faults(binding), 0);
}

/// The entries of `ls -la`, one space between fields. GNU coreutils and the uutils of Ubuntu 26.04
/// differ in the column widths, in the total and in adding `.` and `..`; those are left out, as is
/// the mark that `SELinux` or an access list puts after the ten mode characters.
fn listed_entries(stdout: &[u8]) -> Vec<String> {
    let text = std::str::from_utf8(stdout).expect("ls stdout must be UTF-8");
    text.lines()
        .filter(|line| !line.starts_with("total "))
        .map(|line| {
            let mut fields: Vec<_> = line.split_whitespace().collect();
            if let Some(mode) = fields.first_mut() {
                *mode = mode.get(..10).unwrap_or(mode);
            }
            fields.join(" ")
        })
        .filter(|entry| !entry.ends_with(" .") && !entry.ends_with(" .."))
        .collect()
}

#[track_caller]
fn check_root_listing_with_special(output: &Output) {
    // GNU ls reports the failed look at `special` and exits with an error; the ls of Ubuntu 26.04
    // does neither. `check_stats_and_link` checks the EIO itself.
    let mut entries = listed_entries(&output.stdout);
    assert_eq!(entries.len(), EXPECTED_ROOT_ENTRIES.len() + 1, "{output:?}");
    let special = entries.remove(4);
    assert!(
        matches!(
            special.as_str(),
            "?????????? ? ? ? ? ? special" | "-????????? ? ? ? ? ? special"
        ),
        "special node must sort before sub and never present a device or attributes: {special:?}"
    );
    assert_eq!(entries, EXPECTED_ROOT_ENTRIES);
}

#[track_caller]
fn check_stat_exact(path: &Path, expected: &str) {
    let mut cmd = base_command("stat");
    cmd.args(["--format", STAT_FORMAT, "--"]).arg(path);
    let output = run_command(cmd, "stat --format");
    assert!(output.status.success(), "stat failed: {output:?}");
    assert!(output.stderr.is_empty(), "stat stderr: {output:?}");
    assert_eq!(
        std::str::from_utf8(&output.stdout).unwrap(),
        expected,
        "stat mismatch for {}",
        path.display()
    );
}

#[track_caller]
fn check_mount_entry(mount_stdout: &str, target: &Path, uid: u32, gid: u32) -> String {
    let prefix = format!("ironafs on {} type fuse (", target.display());
    let line = mount_stdout
        .lines()
        .find(|line| line.starts_with(&prefix) && line.ends_with(')'))
        .unwrap_or_else(|| {
            panic!(
                "missing mount entry for {} in:\n{mount_stdout}",
                target.display()
            )
        });
    let options = line
        .strip_prefix(&prefix)
        .unwrap()
        .strip_suffix(')')
        .unwrap();
    let shown: BTreeSet<_> = options
        .split(',')
        .filter(|&opt| opt != "relatime" && opt != "seclabel")
        .collect();
    let user_opt = format!("user_id={uid}");
    let group_opt = format!("group_id={gid}");
    assert_eq!(
        shown,
        BTreeSet::from([
            "rw",
            "nosuid",
            "nodev",
            "allow_other",
            user_opt.as_str(),
            group_opt.as_str(),
        ])
    );
    line.to_owned()
}

#[track_caller]
fn cat(path: &Path) -> Vec<u8> {
    let mut cmd = base_command("cat");
    cmd.arg("--").arg(path);
    let out = run_command(cmd, &format!("cat {}", path.display()));
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    out.stdout
}

fn check_cat_files(mountpoint: &Path) {
    assert_eq!(cat(&mountpoint.join("hello.txt")), HELLO_BYTES);

    let large = cat(&mountpoint.join("large.bin"));
    let expected_large = large_file_bytes();
    assert_eq!(large.len(), expected_large.len());
    if let Some((offset, (got, want))) = large
        .iter()
        .zip(&expected_large)
        .enumerate()
        .find(|(_, (got, want))| got != want)
    {
        panic!("cat large.bin differed at byte {offset}: got {got:#x}, expected {want:#x}");
    }

    assert_eq!(cat(&mountpoint.join("sub/nested.txt")), nested_file_bytes());
    assert_eq!(cat(&mountpoint.join("link")), HELLO_BYTES);
}

fn check_stats_and_link(mountpoint: &Path) {
    let nested_len = NESTED_LINE.len() * NESTED_REPEATS;
    for (rel, expected) in [
        ("", expected_stat("directory", 0, 0, 1, 2, "755|drwxr-xr-x")),
        ("hello.txt", expected_stat_hello()),
        (
            "large.bin",
            expected_stat("regular file", LARGE_SIZE, 2057, 3, 1, "644|-rw-r--r--"),
        ),
        (
            "sub",
            expected_stat("directory", 0, 0, 4, 2, "755|drwxr-xr-x"),
        ),
        (
            "sub/nested.txt",
            expected_stat("regular file", nested_len, 2, 5, 1, "644|-rw-r--r--"),
        ),
        (
            "link",
            expected_stat(
                "symbolic link",
                LINK_TARGET.len(),
                1,
                6,
                1,
                "777|lrwxrwxrwx",
            ),
        ),
        (
            "secret.txt",
            expected_stat(
                "regular file",
                SECRET_BYTES.len(),
                1,
                7,
                1,
                "600|-rw-------",
            ),
        ),
    ] {
        let target = if rel.is_empty() {
            mountpoint.to_path_buf()
        } else {
            mountpoint.join(rel)
        };
        check_stat_exact(&target, &expected);
    }

    let mut special = base_command("stat");
    special.arg("--").arg(mountpoint.join("special"));
    let out = run_command(special, "stat special");
    assert!(!out.status.success() && out.stdout.is_empty(), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("Input/output error"),
        "{out:?}"
    );

    let mut rl = base_command("readlink");
    rl.arg("--").arg(mountpoint.join("link"));
    let out = run_command(rl, "readlink link");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, format!("{LINK_TARGET}\n").as_bytes());
}

fn check_refusals(mountpoint: &Path) {
    let mut missing = base_command("ls");
    missing.arg("--").arg(mountpoint.join("does-not-exist"));
    let out = run_command(missing, "ls missing");
    assert!(!out.status.success() && out.stdout.is_empty(), "{out:?}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("does-not-exist") && stderr.contains("No such file or directory"),
        "{stderr:?}"
    );

    let mut write_file = base_command("dd");
    write_file
        .arg("if=/dev/zero")
        .arg(format!("of={}", mountpoint.join("hello.txt").display()))
        .args(["bs=1", "count=1", "conv=notrunc"]);
    let out = run_command(write_file, "dd write hello.txt");
    assert!(!out.status.success(), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("Read-only file system"),
        "{out:?}"
    );

    let mut mkdir = base_command("mkdir");
    mkdir.arg("--").arg(mountpoint.join("new-dir"));
    let out = run_command(mkdir, "mkdir new-dir");
    assert!(!out.status.success(), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("Read-only file system"),
        "{out:?}"
    );

    let mut shared = base_command("python3");
    shared
        .args(["-c", MAP_SHARED_SCRIPT])
        .arg(mountpoint.join("hello.txt"));
    let out = run_command(shared, "python3 MAP_SHARED");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout, format!("{UNIX_ENODEV}\n").as_bytes());

    let mut xattr = base_command("python3");
    xattr
        .args(["-c", SETXATTR_SCRIPT])
        .arg(mountpoint.join("hello.txt"));
    let out = run_command(xattr, "python3 64 KiB setxattr");
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(
        out.stdout,
        format!("{}\n", Errno::EOPNOTSUPP.get()).as_bytes()
    );

    // The mount must still serve reads cleanly after the 64 KiB SETXATTR.
    assert_eq!(cat(&mountpoint.join("hello.txt")), HELLO_BYTES);
}

fn check_second_user_isolation(mountpoint: &Path) {
    let secret_path = mountpoint.join("secret.txt");
    let hello_path = mountpoint.join("hello.txt");
    let secret = secret_path.to_str().unwrap();
    let hello = hello_path.to_str().unwrap();

    let owner_cat = run_command(
        command_as_user(OWNER_UID, OWNER_GID, "cat", &["--", secret]),
        "owner cat secret.txt",
    );
    assert!(
        owner_cat.status.success() && owner_cat.stderr.is_empty(),
        "{owner_cat:?}"
    );
    assert_eq!(owner_cat.stdout, SECRET_BYTES);

    // Control: the second user can traverse the mount and read hello.txt.
    let other_hello = run_command(
        command_as_user(OTHER_UID, OTHER_UID, "cat", &["--", hello]),
        "other user cat hello.txt",
    );
    assert!(
        other_hello.status.success() && other_hello.stderr.is_empty(),
        "{other_hello:?}"
    );
    assert_eq!(other_hello.stdout, HELLO_BYTES);

    let other_secret = run_command(
        command_as_user(OTHER_UID, OTHER_UID, "cat", &["--", secret]),
        "other user cat secret.txt",
    );
    assert!(
        !other_secret.status.success() && other_secret.stdout.is_empty(),
        "{other_secret:?}"
    );
    assert!(
        String::from_utf8_lossy(&other_secret.stderr).contains("Permission denied"),
        "{other_secret:?}"
    );
}

#[test]
#[ignore = "needs /dev/fuse and CAP_SYS_ADMIN in a private mount and PID namespace"]
fn mount_serves_scripted_tree_and_enforces_read_only_rules() {
    let mounted = MountedFuse::start(true);
    let mountpoint = mounted.path().to_path_buf();

    let mut root_ls = base_command("ls");
    root_ls.args(["-la", "--"]).arg(&mountpoint);
    check_root_listing_with_special(&run_command(root_ls, "ls -la root"));

    let mut sub_ls = base_command("ls");
    sub_ls.args(["-la", "--"]).arg(mountpoint.join("sub"));
    let sub_out = run_command(sub_ls, "ls -la sub");
    assert!(
        sub_out.status.success() && sub_out.stderr.is_empty(),
        "{sub_out:?}"
    );
    assert_eq!(listed_entries(&sub_out.stdout), EXPECTED_SUB_ENTRIES);

    check_cat_files(&mountpoint);
    check_stats_and_link(&mountpoint);
    check_refusals(&mountpoint);
    check_second_user_isolation(&mountpoint);

    mounted.unmount_and_verify();
}

#[test]
#[ignore = "needs /dev/fuse and CAP_SYS_ADMIN in a private mount and PID namespace"]
fn show_a_listing() {
    let mounted = MountedFuse::start(false);
    let mountpoint = mounted.path().to_path_buf();

    let mount_out = run_command(base_command("mount"), "mount");
    assert!(
        mount_out.status.success() && mount_out.stderr.is_empty(),
        "{mount_out:?}"
    );
    let mount_stdout = std::str::from_utf8(&mount_out.stdout).unwrap();
    let mount_line = check_mount_entry(mount_stdout, &mountpoint, mounted.uid, mounted.gid);
    println!("$ mount  # entry for {}", mountpoint.display());
    println!("{mount_line}\n");

    let mut ls = base_command("ls");
    ls.args(["-la", "--"]).arg(&mountpoint);
    let ls_out = run_command(ls, "ls -la");
    println!("$ ls -la {}", mountpoint.display());
    print!("{}", String::from_utf8_lossy(&ls_out.stdout));
    print!("{}", String::from_utf8_lossy(&ls_out.stderr));
    println!();
    assert!(
        ls_out.status.success() && ls_out.stderr.is_empty(),
        "{ls_out:?}"
    );
    assert_eq!(listed_entries(&ls_out.stdout), EXPECTED_ROOT_ENTRIES);

    let hello_path = mountpoint.join("hello.txt");
    let cat_out = cat(&hello_path);
    println!("$ cat {}", hello_path.display());
    print!("{}", String::from_utf8_lossy(&cat_out));
    println!();
    assert_eq!(cat_out, HELLO_BYTES);

    let mut stat = base_command("stat");
    stat.arg("--").arg(&hello_path);
    let stat_out = run_command(stat, "stat hello.txt");
    println!("$ stat {}", hello_path.display());
    print!("{}", String::from_utf8_lossy(&stat_out.stdout));
    assert!(
        stat_out.status.success() && stat_out.stderr.is_empty(),
        "{stat_out:?}"
    );
    let stat_text = std::str::from_utf8(&stat_out.stdout).unwrap();
    for expected in [
        "hello.txt",
        "Size: 19",
        "Blocks: 1",
        "IO Block: 4096",
        "regular file",
        "Inode: 2",
        "Links: 1",
        "0644/-rw-r--r--",
        "12345",
        "23456",
        "2023-11-14 22:13:20",
        "Birth: -",
    ] {
        assert!(
            stat_text.contains(expected),
            "missing {expected:?} in stat output:\n{stat_text}"
        );
    }
    check_stat_exact(&hello_path, &expected_stat_hello());

    mounted.unmount_and_verify();
}

const STATX_ATIME: u32 = 0x20;
const STATX_CTIME: u32 = 0x80;
// Frame offsets include the headers (fuse-codec.md 5.1, points 2 to 5).
const STATX_REQUEST_FLAGS: usize = 56;
const STATX_REPLY_MASK: usize = 48;
const STATX_REPLY_ATIME: usize = 112;
const STATX_REPLY_CTIME: usize = 144;
const STATX_REPLY_SIZE: usize = 304;

const STAT_TIMES_SCRIPT: &str = "\
import os, sys
st = os.stat(sys.argv[1])
print(st.st_atime_ns, st.st_mtime_ns, st.st_ctime_ns, sep='|')
";

// Request every basic field and birth time. The last four columns give
// access, modification, change and birth times with nanoseconds.
const STATX_PROBE_FORMAT: &str = "%F|%a|%h|%u|%g|%i|%s|%b|%x|%y|%z|%w\n";

#[derive(Default)]
struct StatxTrace {
    pending: BTreeSet<u64>,
    events: Vec<String>,
    saw_statx: bool,
}

/// Records metadata calls and alters only successful STATX replies for
/// the probe inode, keyed by the request's unique number.
struct StatxProbeDevice {
    file: File,
    trace: Arc<Mutex<StatxTrace>>,
    clear: u32,
    nonzero: bool,
}

impl Device for StatxProbeDevice {
    fn receive(&self, buffer: &mut [u8]) -> io::Result<usize> {
        let len = self.file.receive(buffer)?;
        if let Some(frame) = buffer.get(..len)
            && let Some(header) = peek_header(frame)
        {
            let mut trace = lock(&self.trace);
            let opcode = Opcode::from_u32(header.opcode);
            let unique = header.unique;
            let node = header.nodeid;
            if opcode == Some(Opcode::Statx) {
                if node == HELLO.0 {
                    trace.pending.insert(unique);
                    trace.saw_statx = true;
                }
                let mut body = Reader::new(frame.get(STATX_REQUEST_FLAGS..).unwrap_or_default());
                let flags = body.u32();
                let mask = body.u32();
                trace.events.push(format!(
                    "STATX unique={unique} node={node} flags={flags:#x?} mask={mask:#x?}"
                ));
            } else {
                let number = header.opcode;
                trace.events.push(format!(
                    "{opcode:?} opcode={number} unique={unique} node={node}"
                ));
            }
        }
        Ok(len)
    }

    fn send(&self, reply: &[u8]) -> io::Result<usize> {
        let (_, error, unique) = reply_header(reply);
        if !lock(&self.trace).pending.remove(&unique) {
            return self.file.send(reply);
        }
        if error != 0 || reply.len() != STATX_REPLY_SIZE {
            lock(&self.trace).events.push(format!(
                "STATX reply unique={unique} error={error} len={}",
                reply.len()
            ));
            return self.file.send(reply);
        }
        let mut reply = reply.to_vec();
        let mut mask = Reader::new(&reply[STATX_REPLY_MASK..]).u32().unwrap();
        mask &= !self.clear;
        reply[STATX_REPLY_MASK..][..4].copy_from_slice(&mask.to_le_bytes());

        let times = [
            (STATX_ATIME, STATX_REPLY_ATIME, (11i64, 111u32)),
            (STATX_CTIME, STATX_REPLY_CTIME, (33, 333)),
        ]
        .map(|(bit, offset, sentinel)| {
            let field = &mut reply[offset..];
            if self.clear & bit != 0 {
                let (seconds, nanos) = if self.nonzero { sentinel } else { (0, 0) };
                field[..8].copy_from_slice(&seconds.to_le_bytes());
                field[8..12].copy_from_slice(&nanos.to_le_bytes());
            }
            let mut reader = Reader::new(field);
            (reader.u64().unwrap().cast_signed(), reader.u32().unwrap())
        });
        lock(&self.trace).events.push(format!(
            "STATX reply unique={unique} mask={mask:#05x} [atime, ctime]={times:?}"
        ));
        self.file.send(&reply)
    }
}

fn run_stat_probe(cmd: Command, trace: &Mutex<StatxTrace>) -> (Output, Vec<String>, bool) {
    let output = run_command(cmd, "stat probe");
    let mut trace = lock(trace);
    (
        output,
        std::mem::take(&mut trace.events),
        std::mem::take(&mut trace.saw_statx),
    )
}

#[test]
#[ignore = "needs /dev/fuse, CAP_SYS_ADMIN, GNU stat and Python in private mount and PID namespaces"]
fn measure_statx_times_with_clear_mask_bits() {
    let release = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap();
    for (case, clear, nonzero) in [
        ("control", 0, false),
        ("atime-zero", STATX_ATIME, false),
        ("atime-sentinel", STATX_ATIME, true),
        ("ctime-zero", STATX_CTIME, false),
        ("ctime-sentinel", STATX_CTIME, true),
        ("both-zero", STATX_ATIME | STATX_CTIME, false),
        ("both-sentinel", STATX_ATIME | STATX_CTIME, true),
    ] {
        let trace = Arc::new(Mutex::new(StatxTrace::default()));
        let mounted = MountedFuse::start_with_device(false, |file| StatxProbeDevice {
            file,
            trace: Arc::clone(&trace),
            clear,
            nonzero,
        });
        let mut attrs = tree_attrs(HELLO, NodeKind::File, 0o644);
        attrs.accessed = WallTime::from_unix(1, 11);
        attrs.modified = WallTime::from_unix(2, 22).unwrap();
        attrs.changed = WallTime::from_unix(3, 33);
        attrs.created = WallTime::from_unix(4, 44);
        mounted
            .core
            .script_file(attrs, HELLO_BYTES.to_vec())
            .unwrap();
        let path = mounted.path().join("hello.txt");

        let stat_command = || {
            let mut cmd = base_command("python3");
            cmd.args(["-c", STAT_TIMES_SCRIPT]).arg(&path);
            cmd
        };
        let (before, before_events, _) = run_stat_probe(stat_command(), &trace);
        let mut cmd = base_command("stat");
        cmd.args(["--cached=never", "--printf", STATX_PROBE_FORMAT, "--"])
            .arg(&path);
        let (statx, statx_events, saw_statx) = run_stat_probe(cmd, &trace);
        let (after, after_events, _) = run_stat_probe(stat_command(), &trace);
        let minor = mounted.unmount_and_verify().negotiated.unwrap().minor();

        println!(
            "case={case} kernel={} fuse=7.{minor} stat_before={before:?} \
             before_fuse={before_events:?} statx={statx:?} statx_fuse={statx_events:?} \
             returned_statx_mask=unavailable_in_gnu_stat stat_after={after:?} after_fuse={after_events:?}",
            release.trim(),
        );
        assert!(
            saw_statx,
            "{case}: forced statx sent no FUSE STATX for the probe inode"
        );
        if clear == 0 {
            let expected = b"1000000011|2000000022|3000000033\n";
            for output in [before, after] {
                assert!(output.status.success() && output.stdout == expected);
            }
            assert!(statx.status.success());
            assert!(statx.stdout.ends_with(
                b"|1970-01-01 00:00:01.000000011 +0000|1970-01-01 00:00:02.000000022 +0000|\
                  1970-01-01 00:00:03.000000033 +0000|1970-01-01 00:00:04.000000044 +0000\n"
            ));
        }
    }
}
