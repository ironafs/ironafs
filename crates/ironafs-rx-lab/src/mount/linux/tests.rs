// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Linux process and mount-table guards.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use ironafs_test_support::{SeededClock, SeededRng};
use ironafs_time::{
    AwakeInstant, BootInstant, Clock, ClockError, Deadline, Stamp, Waited, WallTime, Watch,
};

use super::super::tests::{CapturedChild, TempDir, UID, bounded_output, test_command};
use super::*;

struct StartupClock {
    inner: SeededClock,
    stopping: AtomicBool,
    closing_samples: AtomicUsize,
}

impl Clock for StartupClock {
    fn boot(&self) -> Result<BootInstant, ClockError> {
        self.inner.boot()
    }

    fn awake(&self) -> Result<AwakeInstant, ClockError> {
        self.inner.awake()
    }

    fn wall(&self) -> Result<WallTime, ClockError> {
        self.inner.wall()
    }

    fn sample(&self) -> Result<Stamp, ClockError> {
        if self.stopping.load(Ordering::Relaxed) {
            self.closing_samples.fetch_add(1, Ordering::Relaxed);
        }
        self.inner.sample()
    }

    fn wait(&self, signal: &dyn Watch, deadline: &Deadline, cancel: &dyn Watch) -> Waited {
        self.inner.wait(signal, deadline, cancel)
    }
}

struct StartupDevice<'a>(&'a StartupClock);

impl Device for StartupDevice<'_> {
    fn receive(&self, _: &mut [u8]) -> io::Result<usize> {
        panic!("startup refusal must not receive a device request")
    }

    fn send(&self, _: &[u8]) -> io::Result<usize> {
        panic!("startup refusal must not write a device reply")
    }

    fn stopping(&self) {
        assert!(!self.0.stopping.swap(true, Ordering::Relaxed));
    }
}

impl Drop for StartupDevice<'_> {
    fn drop(&mut self) {
        // The failed handed call already retired the fileserver. Shutdown
        // samples Closing entry, location-link retirement and completed purge.
        assert_eq!(self.0.closing_samples.load(Ordering::Relaxed), 3);
        writeln!(
            io::stdout().lock(),
            "startup closing completed before device drop"
        )
        .unwrap();
    }
}

#[test]
fn refused_start_finishes_closing_before_device_drop() {
    const CHILD: &str = "IRONAFS_MOUNT_STARTUP_CLOSING";
    if std::env::var_os(CHILD).is_some() {
        let clock = StartupClock {
            inner: SeededClock::from_seed(4),
            stopping: AtomicBool::new(false),
            closing_samples: AtomicUsize::new(0),
        };
        let mut models = crate::model::Models::new().unwrap();
        models.set_silent(Some(crate::model::ENDPOINTS[1]));
        let account = Account::new(PROCESS_BYTES);
        match adapter::with_model_owner(
            ModelLink::new(models),
            &clock,
            &SeededRng::new(9),
            |owner| {
                run_mount(
                    StartupDevice(&clock),
                    owner,
                    &account,
                    adapter::model_config(UID),
                    None,
                    || {},
                    ModelLink::close,
                )
            },
        ) {
            Ok(never) => match never {},
            Err(error) => panic!("startup fixture failed: {error}"),
        }
    }
    let mut command =
        test_command("mount::linux::tests::refused_start_finishes_closing_before_device_drop");
    command.env(CHILD, "1");
    let child = CapturedChild::spawn_in(&std::env::temp_dir(), &mut command, true, true);
    let output = bounded_output(child);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        output
            .stdout
            .ends_with(b"startup closing completed before device drop\n"),
        "{output:?}"
    );
    assert_eq!(
        output.stderr,
        b"mount service failed: the request's deadline passed\n"
    );
}

#[test]
fn child_status_refuses_any_retained_privilege() {
    let ids = ChildIds {
        uid: 12345,
        gid: 23456,
    };
    let status = [
        "Uid:\t12345\t12345\t12345\t12345",
        "Gid:\t23456\t23456\t23456\t23456",
        "Groups:\t",
        "CapInh:\t0000000000000000",
        "CapPrm:\t0000000000000000",
        "CapEff:\t0000000000000000",
        "CapBnd:\t0000000000000000",
        "CapAmb:\t0000000000000000",
        "NoNewPrivs:\t1",
    ];
    check_child_status(&status.join("\n"), ids).unwrap();
    for (line, original) in status.into_iter().enumerate() {
        let mut changed = status;
        let (name, _) = original.split_once(':').unwrap();
        let bad = format!("{name}: 0 0 0 0");
        changed[line] = &bad;
        assert_eq!(
            check_child_status(&changed.join("\n"), ids)
                .unwrap_err()
                .kind(),
            io::ErrorKind::PermissionDenied,
            "{name}"
        );
    }
}

#[test]
fn mountinfo_preserves_escaped_paths_and_detects_propagation() {
    let table = b"1 2 0:1 / /tmp/a\\040b rw,nosuid,nodev - tmpfs tmpfs rw\n2 1 0:2 / /other rw shared:8 - tmpfs tmpfs rw\n";
    let entries = mount_entries(table).unwrap();
    assert_eq!(
        entries,
        [
            MountEntry {
                id: 1,
                parent_id: 2,
                path: b"/tmp/a\\040b",
                options: b"rw,nosuid,nodev",
                filesystem: b"tmpfs",
                source: b"tmpfs",
                has_optional_fields: false
            },
            MountEntry {
                id: 2,
                parent_id: 1,
                path: b"/other",
                options: b"rw",
                filesystem: b"tmpfs",
                source: b"tmpfs",
                has_optional_fields: true
            }
        ]
    );
    assert_eq!(
        mount_entries(b"").err().unwrap().kind(),
        io::ErrorKind::InvalidData
    );
}

#[test]
fn zero_uid_or_gid_is_refused() {
    ChildIds {
        uid: 12345,
        gid: 23456,
    }
    .check()
    .unwrap();
    for ids in [
        ChildIds { uid: 0, gid: 23456 },
        ChildIds { uid: 12345, gid: 0 },
        ChildIds { uid: 0, gid: 0 },
    ] {
        assert_eq!(
            ids.check().unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
    }
}

#[test]
fn detach_requires_the_recorded_id_type_and_source() {
    let target = Path::new("/tmp/a b");
    let ours = b"12 1 0:2 / /tmp/a\\040b rw - fuse ironafs rw";
    assert_eq!(inspect_mount_table(ours, target, 12), MountCheck::Matches);
    for table in [
        b"13 1 0:2 / /tmp/a\\040b rw - fuse ironafs rw".as_slice(),
        b"12 1 0:2 / /tmp/a\\040b rw - fuse other rw",
        b"12 1 0:2 / /tmp/a\\040b rw - tmpfs ironafs rw",
        b"12 1 0:2 / /tmp/a\\040b rw - fuse ironafs rw\n13 12 0:3 / /tmp/a\\040b rw - tmpfs tmpfs rw",
        b"12 1 0:2 / /moved rw - fuse ironafs rw",
        b"12 1 0:2 / /tmp/a\\040b rw - fuse ironafs rw\n14 12 0:4 / /tmp/a\\040b/sub rw - tmpfs tmpfs rw",
    ] {
        assert!(
            matches!(inspect_mount_table(table, target, 12), MountCheck::Refused(_)),
            "{}",
            String::from_utf8_lossy(table)
        );
    }
    assert_eq!(
        inspect_mount_table(b"99 1 0:2 / /other rw - tmpfs tmpfs rw", target, 12),
        MountCheck::Absent
    );
    for table in [
        b"id 1 0:2 / /tmp/a\\040b rw - fuse ironafs rw".as_slice(),
        b"12 1 0:2 / /tmp/a\\040b rw - fuse ironafs",
    ] {
        assert!(matches!(
            inspect_mount_table(table, target, 12),
            MountCheck::Unreadable(_)
        ));
    }
}

fn target_arch() -> super::super::nonblocking::TargetArch {
    use super::super::nonblocking::TargetArch;

    #[cfg(target_arch = "x86_64")]
    {
        TargetArch::X86_64
    }
    #[cfg(target_arch = "aarch64")]
    {
        TargetArch::Aarch64
    }
}

fn target_libc() -> super::super::nonblocking::TargetLibc {
    use super::super::nonblocking::TargetLibc;

    #[cfg(target_env = "gnu")]
    {
        TargetLibc::Gnu
    }
    #[cfg(target_env = "musl")]
    {
        TargetLibc::Musl
    }
    #[cfg(not(any(target_env = "gnu", target_env = "musl")))]
    {
        TargetLibc::Other
    }
}

fn c11_check_o_nonblock(
    dir: &Path,
    name: &str,
    expected: i32,
    arch: super::super::nonblocking::TargetArch,
    libc: super::super::nonblocking::TargetLibc,
) -> std::process::Output {
    let source = super::super::nonblocking::c11_o_nonblock_source(expected, arch, libc);
    let file = dir.join(name);
    fs::write(&file, source).unwrap();
    let compiler = std::env::var_os("CC").unwrap_or_else(|| "cc".into());
    Command::new(compiler)
        .args([
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-fsyntax-only",
            "-fdiagnostics-color=never",
        ])
        .env("LC_ALL", "C")
        .arg(&file)
        .output()
        .expect("run target C compiler to prove O_NONBLOCK against <fcntl.h>")
}

#[test]
fn o_nonblock_matches_target_fcntl_header() {
    use super::super::nonblocking::{
        TargetArch, TargetLibc, VALUE_MISMATCH_MSG, check_c11_negative_control,
        compiler_mismatch_msg,
    };

    let dir = TempDir::new("o-nonblock-abi");
    let arch = target_arch();
    let libc = target_libc();

    let positive = c11_check_o_nonblock(&dir.0, "positive.c", O_NONBLOCK, arch, libc);
    assert!(
        positive.status.success(),
        "O_NONBLOCK ({O_NONBLOCK}) disagreed with target <fcntl.h> ({arch:?}, {libc:?}): {}",
        String::from_utf8_lossy(&positive.stderr)
    );

    // Off-by-one negative control proves the compiler evaluated the header macro.
    let negative = c11_check_o_nonblock(&dir.0, "negative.c", O_NONBLOCK + 1, arch, libc);
    check_c11_negative_control(negative.status.code(), &negative.stderr, VALUE_MISMATCH_MSG)
        .unwrap_or_else(|reason| panic!("off-by-one negative control failed: {reason}"));

    // Wrong-architecture negative control proves the compiler identity check fires.
    let (wrong_arch, wrong_arch_name) = match arch {
        TargetArch::X86_64 => (TargetArch::Aarch64, "aarch64"),
        TargetArch::Aarch64 => (TargetArch::X86_64, "x86_64"),
    };
    let bad_arch = c11_check_o_nonblock(&dir.0, "wrong-arch.c", O_NONBLOCK, wrong_arch, libc);
    let expected_arch = compiler_mismatch_msg(wrong_arch_name, "architecture");
    check_c11_negative_control(bad_arch.status.code(), &bad_arch.stderr, &expected_arch)
        .unwrap_or_else(|reason| panic!("wrong-architecture negative control failed: {reason}"));

    // Wrong-libc negative control proves a glibc/musl compiler mismatch fails.
    let wrong_libc = match libc {
        TargetLibc::Gnu => Some((TargetLibc::Musl, "musl")),
        TargetLibc::Musl => Some((TargetLibc::Gnu, "glibc")),
        TargetLibc::Other => None,
    };
    if let Some((wrong_libc, wrong_libc_name)) = wrong_libc {
        let bad_libc = c11_check_o_nonblock(&dir.0, "wrong-libc.c", O_NONBLOCK, arch, wrong_libc);
        let expected_libc = compiler_mismatch_msg(wrong_libc_name, "C library");
        check_c11_negative_control(bad_libc.status.code(), &bad_libc.stderr, &expected_libc)
            .unwrap_or_else(|reason| panic!("wrong-libc negative control failed: {reason}"));
    }
}

#[test]
fn nonblocking_opener_sets_flag_returns_would_block_and_keeps_mode_across_aliases() {
    use std::io::Read as _;

    let dir = TempDir::new("nonblock-fifo");
    let fifo = dir.0.join("device.fifo");
    let status = Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("create FIFO with mkfifo");
    assert!(status.success(), "mkfifo failed: {status}");

    let mut opened = open_nonblocking_rw(&fifo).unwrap();
    assert!(fd_has_nonblocking(opened.as_fd()).unwrap());

    let mut buf = [0_u8; 1];
    assert_eq!(
        opened.read(&mut buf).unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );

    // Same alias mechanism used by serving_device (try_clone_to_owned) and try_clone.
    let mut dup_owned = File::from(opened.as_fd().try_clone_to_owned().unwrap());
    let mut dup_file = opened.try_clone().unwrap();
    assert!(fd_has_nonblocking(dup_owned.as_fd()).unwrap());
    assert!(fd_has_nonblocking(dup_file.as_fd()).unwrap());
    assert_eq!(
        dup_owned.read(&mut buf).unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
    assert_eq!(
        dup_file.read(&mut buf).unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );

    // Data written through one alias arrives through another, then returns to WouldBlock.
    opened.write_all(b"k").unwrap();
    assert_eq!(dup_owned.read(&mut buf).unwrap(), 1);
    assert_eq!(buf, *b"k");
    assert_eq!(
        dup_file.read(&mut buf).unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );

    // Blocking control has O_NONBLOCK clear in fdinfo.
    let blocking = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&fifo)
        .unwrap();
    assert!(!fd_has_nonblocking(blocking.as_fd()).unwrap());
}
