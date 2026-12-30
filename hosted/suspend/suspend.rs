// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Real ACPI S3 suspend and PM-freezer measurements for F59 on a serving lab mount.
//!
//! Copied into `crates/ironafs-rx-lab/src/mount/tests/kernel/suspend.rs` only
//! during the disposable hosted suspend job; the tracked crates stay unchanged.

use std::os::unix::fs::MetadataExt as _;

use ironafs_time::Stamp;

use super::{
    acceptance::{assert_success, client},
    cutoff::{
        PROGRAM, assert_cut_off_with, assert_no_detach_complaints, observe_detached_before_end,
        process_ended, witnessed_pid,
    },
    peers::{Peers, SOCKET_BYTES},
    *,
};
use crate::model::VOLUME;

const CELL: &str = "test.invalid";
const SUSPEND_CTL: &str = "IRONAFS_SUSPEND_CTL";
const SUSPEND_BINARY: &str = "IRONAFS_SUSPEND_BINARY";
const CORE_PREFIX: &str = "ironafs-core.";
const SHORT_SLEEP_SECS: u64 = 6;
const WATCH_MARK_SLEEP_SECS: u64 = 17;
const FREEZE_ATTEMPT_SECS: u64 = 60;
const PRE_MARK_FREEZE_MARGIN: Duration = Duration::from_secs(12);
const CLIENT_CALL_DEADLINE: Duration = Duration::from_secs(20);
const POST_BOUND_MARGIN_SECS: u64 = 6;
const SUSPEND_AWAKE_WAIT: Duration = Duration::from_secs(45);
const EXIT_WAIT: Duration = Duration::from_secs(30);
const WATCH_MARK_AWAKE_LIMIT: Duration = Duration::from_secs(3);
const LAB_TOTAL: Duration = Duration::from_secs(120);
const LAB_RESERVE: Duration = Duration::from_secs(30);

struct RtcwakeRun {
    requested_secs: u64,
    rc: i32,
    helper_log: String,
    before: Stamp,
    after: Stamp,
    boot_delta: Duration,
    awake_delta: Duration,
    sleep_gap: Duration,
    success_before: u64,
    success_after: u64,
    fail_before: u64,
    fail_after: u64,
}

struct LabChild {
    pid: u32,
    start: BootInstant,
    mark: BootInstant,
    end: BootInstant,
}

struct ObservedShutdown {
    child_gone: Option<Stamp>,
    detached: Option<Stamp>,
    parent_exit: Stamp,
    read_exit: Option<Stamp>,
    parent_output: Output,
    read_output: Option<Output>,
}

struct JsonRecord<'a> {
    case: &'a str,
    sleep: &'a RtcwakeRun,
    start: Option<BootInstant>,
    mark: Option<BootInstant>,
    end: Option<BootInstant>,
    child_gone: Option<Stamp>,
    parent_exit: Option<Stamp>,
    parent_exit_code: Option<i32>,
    child_signal: Option<i32>,
    detach: Option<Stamp>,
    detached_before_end: Option<bool>,
    still_mounted: Option<bool>,
    read_started_boot: Option<BootInstant>,
    read_own_deadline_boot: Option<BootInstant>,
    read_exit: Option<Stamp>,
    read_exit_code: Option<i32>,
    read_stdout_bytes: Option<usize>,
    read_exit_minus_mark_ns: Option<i128>,
    read_exit_minus_own_deadline_ns: Option<i128>,
    packets_before_freeze: Option<usize>,
    packets_after_exit: Option<usize>,
}

impl<'a> JsonRecord<'a> {
    fn new(case: &'a str, sleep: &'a RtcwakeRun) -> Self {
        Self {
            case,
            sleep,
            start: None,
            mark: None,
            end: None,
            child_gone: None,
            parent_exit: None,
            parent_exit_code: None,
            child_signal: None,
            detach: None,
            detached_before_end: None,
            still_mounted: None,
            read_started_boot: None,
            read_own_deadline_boot: None,
            read_exit: None,
            read_exit_code: None,
            read_stdout_bytes: None,
            read_exit_minus_mark_ns: None,
            read_exit_minus_own_deadline_ns: None,
            packets_before_freeze: None,
            packets_after_exit: None,
        }
    }
}

fn binary_label() -> String {
    env::var(SUSPEND_BINARY).unwrap_or_else(|_| "unknown".to_owned())
}

fn opt_u64(value: Option<u64>) -> String {
    value.map_or_else(|| "null".to_owned(), |v| v.to_string())
}

fn opt_i32(value: Option<i32>) -> String {
    value.map_or_else(|| "null".to_owned(), |v| v.to_string())
}

fn opt_i128(value: Option<i128>) -> String {
    value.map_or_else(|| "null".to_owned(), |v| v.to_string())
}

fn opt_usize(value: Option<usize>) -> String {
    value.map_or_else(|| "null".to_owned(), |v| v.to_string())
}

fn opt_bool(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "true",
        Some(false) => "false",
        None => "null",
    }
}

fn signed_diff_ns(later: BootInstant, earlier: BootInstant) -> i128 {
    i128::from(later.as_nanos()) - i128::from(earlier.as_nanos())
}

fn print_json(record: &JsonRecord<'_>) {
    let binary = binary_label();
    println!(
        concat!(
            "{{\"case\":\"{}\",\"binary\":\"{}\",\"requested_sleep_s\":{},\"rtcwake_exit_code\":{},",
            "\"suspend_success_before\":{},\"suspend_success_after\":{},",
            "\"suspend_fail_before\":{},\"suspend_fail_after\":{},",
            "\"before_boot_ns\":{},\"before_awake_ns\":{},\"before_episodes\":{},\"before_doubt_boot\":{},",
            "\"after_boot_ns\":{},\"after_awake_ns\":{},\"after_episodes\":{},\"after_doubt_boot\":{},",
            "\"boot_delta_ns\":{},\"awake_delta_ns\":{},\"sleep_gap_ns\":{},",
            "\"start_boot_ns\":{},\"mark_boot_ns\":{},\"end_boot_ns\":{},",
            "\"child_gone_boot_ns\":{},\"child_gone_awake_ns\":{},\"child_signal\":{},",
            "\"parent_exit_boot_ns\":{},\"parent_exit_awake_ns\":{},\"parent_exit_code\":{},",
            "\"detach_boot_ns\":{},\"detach_awake_ns\":{},\"detached_before_end\":{},\"still_mounted\":{},",
            "\"read_started_boot_ns\":{},\"read_own_deadline_boot_ns\":{},",
            "\"read_exit_boot_ns\":{},\"read_exit_awake_ns\":{},\"read_exit_code\":{},\"read_stdout_bytes\":{},",
            "\"read_exit_minus_mark_ns\":{},\"read_exit_minus_own_deadline_ns\":{},",
            "\"packets_before_freeze\":{},\"packets_after_exit\":{}}}"
        ),
        record.case,
        binary,
        record.sleep.requested_secs,
        record.sleep.rc,
        record.sleep.success_before,
        record.sleep.success_after,
        record.sleep.fail_before,
        record.sleep.fail_after,
        record.sleep.before.boot.as_nanos(),
        record.sleep.before.awake.as_nanos(),
        record.sleep.before.episodes,
        record.sleep.before.doubt.boot,
        record.sleep.after.boot.as_nanos(),
        record.sleep.after.awake.as_nanos(),
        record.sleep.after.episodes,
        record.sleep.after.doubt.boot,
        record.sleep.boot_delta.as_nanos(),
        record.sleep.awake_delta.as_nanos(),
        record.sleep.sleep_gap.as_nanos(),
        opt_u64(record.start.map(BootInstant::as_nanos)),
        opt_u64(record.mark.map(BootInstant::as_nanos)),
        opt_u64(record.end.map(BootInstant::as_nanos)),
        opt_u64(record.child_gone.map(|s| s.boot.as_nanos())),
        opt_u64(record.child_gone.map(|s| s.awake.as_nanos())),
        opt_i32(record.child_signal),
        opt_u64(record.parent_exit.map(|s| s.boot.as_nanos())),
        opt_u64(record.parent_exit.map(|s| s.awake.as_nanos())),
        opt_i32(record.parent_exit_code),
        opt_u64(record.detach.map(|s| s.boot.as_nanos())),
        opt_u64(record.detach.map(|s| s.awake.as_nanos())),
        opt_bool(record.detached_before_end),
        opt_bool(record.still_mounted),
        opt_u64(record.read_started_boot.map(BootInstant::as_nanos)),
        opt_u64(record.read_own_deadline_boot.map(BootInstant::as_nanos)),
        opt_u64(record.read_exit.map(|s| s.boot.as_nanos())),
        opt_u64(record.read_exit.map(|s| s.awake.as_nanos())),
        opt_i32(record.read_exit_code),
        opt_usize(record.read_stdout_bytes),
        opt_i128(record.read_exit_minus_mark_ns),
        opt_i128(record.read_exit_minus_own_deadline_ns),
        opt_usize(record.packets_before_freeze),
        opt_usize(record.packets_after_exit),
    );
}

#[track_caller]
fn read_suspend_stat(name: &str) -> u64 {
    let path = format!("/sys/power/suspend_stats/{name}");
    fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed reading {path}: {err}"))
        .trim()
        .parse()
        .unwrap_or_else(|err| panic!("failed parsing {path}: {err}"))
}

#[track_caller]
fn run_rtcwake(clock: &SystemClock, secs: u64) -> RtcwakeRun {
    assert!(secs >= 3, "suspend request too short: {secs}");
    let ctl = PathBuf::from(env::var_os(SUSPEND_CTL).expect("IRONAFS_SUSPEND_CTL"));
    let done = ctl.join("done");
    let request = ctl.join("request");
    let tmp = ctl.join("request.tmp");
    let _ = fs::remove_file(&done);

    let success_before = read_suspend_stat("success");
    let fail_before = read_suspend_stat("fail");
    let before = clock.sample().unwrap();
    fs::write(&tmp, format!("{secs}\n")).unwrap();
    fs::rename(&tmp, &request).unwrap();

    let awake_limit = before.awake.checked_add(SUSPEND_AWAKE_WAIT).unwrap();
    let boot_limit = before
        .boot
        .checked_add(Duration::from_secs(secs.saturating_add(60)))
        .unwrap();
    let completed = loop {
        if done.exists() {
            break true;
        }
        let now = clock.sample().unwrap();
        if now.awake >= awake_limit || now.boot >= boot_limit {
            break false;
        }
        thread::sleep(Duration::from_millis(25));
    };
    let helper_log = fs::read_to_string(ctl.join("rtcwake.log")).unwrap_or_default();
    assert!(
        completed,
        "rtcwake helper did not finish within bounds for {secs}s sleep; log:\n{helper_log}"
    );
    let rc: i32 = fs::read_to_string(&done).unwrap().trim().parse().unwrap();
    let after = clock.sample().unwrap();
    let success_after = read_suspend_stat("success");
    let fail_after = read_suspend_stat("fail");
    let boot_delta = after.boot.checked_duration_since(before.boot).unwrap();
    let awake_delta = after.awake.checked_duration_since(before.awake).unwrap();
    let sleep_gap = boot_delta.saturating_sub(awake_delta);

    RtcwakeRun {
        requested_secs: secs,
        rc,
        helper_log,
        before,
        after,
        boot_delta,
        awake_delta,
        sleep_gap,
        success_before,
        success_after,
        fail_before,
        fail_after,
    }
}

#[track_caller]
fn trigger_suspend(clock: &SystemClock, secs: u64) -> RtcwakeRun {
    let run = run_rtcwake(clock, secs);
    assert_eq!(
        run.rc, 0,
        "rtcwake -m mem -s {secs} exited with {}; log:\n{}",
        run.rc, run.helper_log
    );
    assert_eq!(
        (run.success_before, run.success_after),
        (0, 1),
        "expected suspend_stats/success 0->1, got {}->{} (fail {}->{})",
        run.success_before,
        run.success_after,
        run.fail_before,
        run.fail_after,
    );
    let min_gap = Duration::from_secs(secs.saturating_sub(2));
    let max_gap = Duration::from_secs(secs.saturating_add(25));
    assert!(
        run.sleep_gap >= min_gap && run.sleep_gap <= max_gap,
        "suspend did not advance CLOCK_BOOTTIME relative to CLOCK_MONOTONIC as expected: \
         requested={secs}s, boot_delta={:?}, awake_delta={:?}, sleep_gap={:?}, log:\n{}",
        run.boot_delta,
        run.awake_delta,
        run.sleep_gap,
        run.helper_log,
    );
    run
}

#[track_caller]
fn trigger_freeze_attempt(clock: &SystemClock, secs: u64) -> RtcwakeRun {
    let run = run_rtcwake(clock, secs);
    assert!(
        !(run.rc == 0
            || run.sleep_gap >= Duration::from_secs(1)
            || run.success_after > run.success_before),
        "UNEXPECTED: kernel slept while a FUSE read was held (rc={}, success {}->{}, \
         fail {}->{}, boot_delta={:?}, awake_delta={:?}, sleep_gap={:?}); \
         freeze-refusal reasoning is wrong; log:\n{}",
        run.rc,
        run.success_before,
        run.success_after,
        run.fail_before,
        run.fail_after,
        run.boot_delta,
        run.awake_delta,
        run.sleep_gap,
        run.helper_log,
    );
    assert_ne!(run.rc, 0, "expected rtcwake to fail on freeze refusal");
    assert!(
        run.helper_log.contains("write error"),
        "expected rtcwake 'write error', got:\n{}",
        run.helper_log
    );
    assert_eq!(
        (run.success_before, run.success_after),
        (0, 0),
        "expected suspend_stats/success to stay 0, got {}->{}",
        run.success_before,
        run.success_after,
    );
    assert_eq!(
        run.fail_after,
        run.fail_before.saturating_add(1),
        "expected suspend_stats/fail to grow by 1, got {}->{}",
        run.fail_before,
        run.fail_after,
    );
    let min_elapsed = Duration::from_secs(15);
    let max_elapsed = Duration::from_secs(30);
    assert!(
        run.boot_delta >= min_elapsed && run.boot_delta <= max_elapsed,
        "boot_delta {:?} outside [15s, 30s] during freeze refusal",
        run.boot_delta,
    );
    assert!(
        run.awake_delta >= min_elapsed && run.awake_delta <= max_elapsed,
        "awake_delta {:?} outside [15s, 30s] during freeze refusal",
        run.awake_delta,
    );
    assert!(
        run.sleep_gap < Duration::from_secs(1),
        "sleep_gap {:?} >= 1s during freeze refusal",
        run.sleep_gap,
    );
    run
}

fn lab_mount_command(fixture: &Fixture, peers: &Peers) -> Command {
    let mut command = Command::new(fixture.root().join(PROGRAM));
    command
        .arg("mount-lab")
        .arg(&fixture.mount)
        .arg(&fixture.outside)
        .args([UID.to_string(), GID.to_string()])
        .args([CELL, VOLUME])
        .args(peers.endpoints())
        .stdin(Stdio::null());
    command
}

fn find_lab_child(parent_pid: u32) -> Option<LabChild> {
    let expected_ppid = format!("PPid:\t{parent_pid}");
    for entry in fs::read_dir("/proc").ok()? {
        let Ok(entry) = entry else { continue };
        let name = entry.file_name();
        let Some(pid) = name.to_str().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        let Some(status) = read_proc_status(pid) else {
            continue;
        };
        if !status.lines().any(|line| line == expected_ppid) {
            continue;
        }
        let Ok(raw) = fs::read(format!("/proc/{pid}/cmdline")) else {
            continue;
        };
        let args: Vec<&str> = raw
            .split(|&byte| byte == 0)
            .filter(|part| !part.is_empty())
            .filter_map(|part| str::from_utf8(part).ok())
            .collect();
        if args.get(1) != Some(&"serve-lab") || args.len() < 11 {
            continue;
        }
        let tail = args.get(args.len() - 3..)?;
        let start = tail.first()?.parse::<u64>().ok()?;
        let mark = tail.get(1)?.parse::<u64>().ok()?;
        let end = tail.get(2)?.parse::<u64>().ok()?;
        return Some(LabChild {
            pid,
            start: BootInstant::from_nanos(start),
            mark: BootInstant::from_nanos(mark),
            end: BootInstant::from_nanos(end),
        });
    }
    None
}

#[track_caller]
fn read_one_ok(fixture: &Fixture) {
    let one = fixture.mount.join("one");
    let read = client(fixture, "/usr/bin/cat", &[one.as_os_str()]);
    assert_success(&read);
    assert_eq!(read.stdout, SOCKET_BYTES);
}

#[track_caller]
fn start_lab_mount(fixture: &Fixture, peers: &Peers) -> (CapturedChild, LabChild) {
    let mut parent = fixture.spawn(&mut lab_mount_command(fixture, peers), true, true);
    fixture.wait_until_mounted();
    let stat = request_output(fixture.stat());
    assert!(stat.status.success(), "initial stat failed: {stat:?}");
    assert_no_device_in_parent(&mut parent, WITNESS_WAIT);

    let parent_pid = parent.child.id();
    let mut child = None;
    assert!(
        poll_awake(WITNESS_WAIT, || {
            child = find_lab_child(parent_pid);
            child.is_some()
        }),
        "could not find serve-lab child of parent {parent_pid}"
    );
    let child = child.unwrap();
    assert!(
        child.start < child.mark && child.mark < child.end,
        "unexpected serve-lab times: start={:?}, mark={:?}, end={:?}",
        child.start,
        child.mark,
        child.end,
    );
    assert_eq!(
        child.end.checked_duration_since(child.start),
        Some(LAB_TOTAL),
        "serve-lab run length differed from 120 s"
    );
    assert_eq!(
        child.end.checked_duration_since(child.mark),
        Some(LAB_RESERVE),
        "serve-lab reserve differed from 30 s"
    );
    let status_meta = fs::metadata(format!("/proc/{}/status", child.pid)).unwrap();
    assert_eq!(
        status_meta.uid(),
        0,
        "serving child {} is dumpable",
        child.pid
    );

    fs::write(fixture.signals.join("child-pid"), child.pid.to_string()).unwrap();
    fs::write(
        fixture.signals.join("mark"),
        child.mark.as_nanos().to_string(),
    )
    .unwrap();
    fs::write(
        fixture.signals.join("end"),
        child.end.as_nanos().to_string(),
    )
    .unwrap();
    (parent, child)
}

#[track_caller]
fn wait_for_pre_mark_window(
    fixture: &Fixture,
    clock: &SystemClock,
    parent: &mut CapturedChild,
    child: &LabChild,
    margin: Duration,
) {
    let deadline = BootDeadline::at(child.mark);
    assert!(
        poll_until(
            clock,
            awake_until(clock, Duration::from_secs(95)),
            Duration::from_millis(100),
            || {
                assert!(
                    !process_ended(child.pid),
                    "serving child {} exited before pre-mark freeze window",
                    child.pid
                );
                assert!(
                    parent.child.try_wait().unwrap().is_none(),
                    "parent exited before pre-mark freeze window"
                );
                assert!(
                    is_mounted(&fixture.mount).unwrap(),
                    "mount vanished before pre-mark freeze window"
                );
                deadline.remaining(clock.boot().unwrap()) <= margin
            },
        ),
        "did not reach pre-mark window ({margin:?} before mark)"
    );
}

#[track_caller]
fn assert_no_core_files() {
    let mut cores = Vec::new();
    for entry in fs::read_dir("/tmp").unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        if name.to_string_lossy().starts_with(CORE_PREFIX) {
            cores.push(entry.path());
        }
    }
    assert!(cores.is_empty(), "core dump files created: {cores:?}");
}

#[track_caller]
fn observe_shutdown(
    fixture: &Fixture,
    clock: &SystemClock,
    parent: &mut Option<CapturedChild>,
    child_pid: u32,
    pending: &mut Option<CapturedChild>,
) -> ObservedShutdown {
    let until = awake_until(clock, EXIT_WAIT);
    let mut child_gone = None;
    let mut detached = None;
    let mut parent_status = None;
    let mut parent_exit = None;
    let mut read_status = None;
    let mut read_exit = None;

    while clock.awake().unwrap() < until {
        if child_gone.is_none() && process_ended(child_pid) {
            child_gone = Some(clock.sample().unwrap());
        }
        if detached.is_none() && !is_mounted(&fixture.mount).unwrap() {
            detached = Some(clock.sample().unwrap());
        }
        if read_status.is_none()
            && let Some(reader) = pending.as_mut()
            && let Some(status) = reader.child.try_wait().unwrap()
        {
            read_exit = Some(clock.sample().unwrap());
            read_status = Some(status);
        }
        if parent_status.is_none()
            && let Some(status) = parent.as_mut().unwrap().child.try_wait().unwrap()
        {
            parent_exit = Some(clock.sample().unwrap());
            parent_status = Some(status);
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }

    let parent_status = parent_status.expect("parent did not exit within awake wait after wake");
    let parent_exit = parent_exit.unwrap();
    let parent_output = parent.take().unwrap().finish(parent_status);

    if child_gone.is_none() && process_ended(child_pid) {
        child_gone = Some(clock.sample().unwrap());
    }
    if detached.is_none() && !is_mounted(&fixture.mount).unwrap() {
        detached = Some(clock.sample().unwrap());
    }

    let read_output = if let Some(status) = read_status {
        Some(pending.take().unwrap().finish(status))
    } else if let Some(reader) = pending.take() {
        let output = request_output(reader);
        read_exit = Some(clock.sample().unwrap());
        Some(output)
    } else {
        None
    };

    ObservedShutdown {
        child_gone,
        detached,
        parent_exit,
        read_exit,
        parent_output,
        read_output,
    }
}

#[track_caller]
fn assert_child_settled(pid: u32, diagnostic: &str) {
    let named_unreaped = diagnostic.contains("unreaped process left for fixture: ");
    if named_unreaped {
        assert!(
            diagnostic.contains(&format!(
                "unreaped process left for fixture: serving child (pid {pid})\n"
            )),
            "unreaped serving child PID did not match {pid}: {diagnostic}"
        );
    }
    assert!(
        poll_awake(WITNESS_WAIT, || {
            match read_proc_status(pid) {
                None => true,
                Some(status) if named_unreaped && std::process::id() == 1 => {
                    status.lines().any(|line| line.starts_with("State:\tZ"))
                        && status.lines().any(|line| line == "PPid:\t1")
                }
                Some(_) => false,
            }
        }),
        "serving child {pid} did not settle after cutoff (named_unreaped={named_unreaped}, self_pid={})",
        std::process::id(),
    );
}

#[test]
#[ignore = "requires disposable Linux guest with ACPI S3 and rtcwake helper"]
fn clock_control() {
    let clock = SystemClock::polling();
    let sleep = trigger_suspend(&clock, SHORT_SLEEP_SECS);
    print_json(&JsonRecord::new("clock_control", &sleep));
    assert_eq!(sleep.after.doubt.boot, 0, "boot clock became doubtful");
    assert_eq!(sleep.after.doubt.awake, 0, "awake clock became doubtful");
    assert!(
        sleep.after.episodes > sleep.before.episodes,
        "SystemClock did not record a suspend episode: before={}, after={}",
        sleep.before.episodes,
        sleep.after.episodes,
    );
}

#[test]
#[ignore = "requires disposable Linux guest with ACPI S3 and rtcwake helper"]
fn short() {
    let fixture = Fixture::new();
    let peers = Peers::start();
    let clock = SystemClock::polling();
    let mut parent = None;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (launched, child) = start_lab_mount(&fixture, &peers);
        parent = Some(launched);

        read_one_ok(&fixture);
        let one = fixture.mount.join("one");

        let sleep = trigger_suspend(&clock, SHORT_SLEEP_SECS);
        assert!(
            sleep.after.boot < child.mark,
            "short sleep crossed the mark: after={:?}, mark={:?}",
            sleep.after.boot,
            child.mark,
        );
        assert!(
            !process_ended(child.pid),
            "serving child exited during short sleep"
        );
        assert!(
            parent.as_mut().unwrap().child.try_wait().unwrap().is_none(),
            "parent exited during short sleep"
        );
        assert!(
            is_mounted(&fixture.mount).unwrap(),
            "mount vanished during short sleep"
        );

        // Fresh empty-receive evidence must be established after the >1 s gap
        // before answering either an idle callback or a new file request.
        let idle = peers.witness_idle_callback_answer(Some(BootDeadline::at(child.mark)));
        let after_read = client(&fixture, "/usr/bin/cat", &[one.as_os_str()]);
        let read_exit = clock.sample().unwrap();
        assert_success(&after_read);
        assert_eq!(after_read.stdout, SOCKET_BYTES);

        fixture.unmount(&[]);
        let detach = clock.sample().unwrap();
        let output = output_for(parent.take().unwrap(), EXIT_WAIT);
        let parent_exit = clock.sample().unwrap();
        let child_gone = process_ended(child.pid).then(|| clock.sample().unwrap());
        let detached_before_end = observe_detached_before_end(&fixture);
        let still_mounted = is_mounted(&fixture.mount).unwrap();

        print_json(&JsonRecord {
            start: Some(child.start),
            mark: Some(child.mark),
            end: Some(child.end),
            child_gone,
            parent_exit: Some(parent_exit),
            parent_exit_code: output.status.code(),
            detach: Some(detach),
            detached_before_end: Some(detached_before_end.is_ok()),
            still_mounted: Some(still_mounted),
            read_exit: Some(read_exit),
            read_exit_code: after_read.status.code(),
            read_stdout_bytes: Some(after_read.stdout.len()),
            ..JsonRecord::new("short", &sleep)
        });

        assert_eq!(output.status.code(), Some(0), "{output:?}");
        detached_before_end.unwrap();
        assert!(!still_mounted, "mount still present after clean unmount");
        assert!(
            read_proc_status(child.pid).is_none(),
            "clean parent returned with child {} present",
            child.pid
        );
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        assert_no_detach_complaints(&diagnostic, &[], format_args!("{output:?}"));
        peers.assert_quiet(None);
        peers.assert_callback_exchange(idle, false);
    }));
    fixture.cleanup([parent]);
    if let Err(failure) = result {
        std::panic::resume_unwind(failure);
    }
}

#[test]
#[ignore = "requires disposable Linux guest with ACPI S3 and rtcwake helper"]
fn past_mark_idle() {
    let fixture = Fixture::new();
    let mut peers = Peers::start();
    let clock = SystemClock::polling();
    let mut parent = None;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (launched, child) = start_lab_mount(&fixture, &peers);
        parent = Some(launched);

        read_one_ok(&fixture);

        let left = BootDeadline::at(child.mark).remaining(clock.boot().unwrap());
        assert!(
            left >= Duration::from_secs(10),
            "too little time left to mark before suspend: {left:?}"
        );
        let sleep_secs = left.as_secs().saturating_add(POST_BOUND_MARGIN_SECS);
        peers.fence_before_mark(child.mark);
        let sleep = trigger_suspend(&clock, sleep_secs);
        assert!(
            sleep.after.boot >= child.mark && sleep.after.boot < child.end,
            "past_mark_idle: wake boot time {:?} did not land between mark {:?} and end {:?}",
            sleep.after.boot,
            child.mark,
            child.end,
        );

        let mut no_pending = None;
        let observed = observe_shutdown(&fixture, &clock, &mut parent, child.pid, &mut no_pending);
        let detach_before_end = observe_detached_before_end(&fixture);
        let still_mounted = is_mounted(&fixture.mount).unwrap();

        print_json(&JsonRecord {
            start: Some(child.start),
            mark: Some(child.mark),
            end: Some(child.end),
            child_gone: observed.child_gone,
            parent_exit: Some(observed.parent_exit),
            parent_exit_code: observed.parent_output.status.code(),
            detach: observed.detached,
            detached_before_end: Some(detach_before_end.is_ok()),
            still_mounted: Some(still_mounted),
            ..JsonRecord::new("past_mark_idle", &sleep)
        });

        assert_cut_off_with(detach_before_end, &observed.parent_output, child.pid);
        assert!(!still_mounted, "past_mark_idle: mount still present");
        assert_no_core_files();
        peers.assert_quiet(Some(child.mark));
    }));
    fixture.cleanup([parent]);
    if let Err(failure) = result {
        std::panic::resume_unwind(failure);
    }
}

fn report_held_read(
    read_output: Option<&Output>,
    read_exit: Option<Stamp>,
    mark: BootInstant,
    read_own_deadline: BootInstant,
) -> (Option<i128>, Option<i128>) {
    let minus_mark = read_exit.map(|stamp| signed_diff_ns(stamp.boot, mark));
    let minus_deadline = read_exit.map(|stamp| signed_diff_ns(stamp.boot, read_own_deadline));
    if let Some(output) = read_output {
        println!(
            "held read ended: status={:?}, stdout_bytes={}, stderr={:?}, \
             minus_mark_ns={minus_mark:?}, minus_own_deadline_ns={minus_deadline:?}",
            output.status.code(),
            output.stdout.len(),
            String::from_utf8_lossy(&output.stderr),
        );
    }
    (minus_mark, minus_deadline)
}

#[test]
#[ignore = "requires disposable Linux guest with ACPI S3 and rtcwake helper"]
fn freeze_across_mark_busy() {
    let fixture = Fixture::new();
    let mut peers = Peers::start();
    let clock = SystemClock::polling();
    let mut parent = None;
    let mut pending = None;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (launched, child) = start_lab_mount(&fixture, &peers);
        parent = Some(launched);

        read_one_ok(&fixture);

        wait_for_pre_mark_window(
            &fixture,
            &clock,
            parent.as_mut().unwrap(),
            &child,
            PRE_MARK_FREEZE_MARGIN,
        );

        let read_started = clock.boot().unwrap();
        let read_own_deadline = read_started.checked_add(CLIENT_CALL_DEADLINE).unwrap();
        let reader = peers.hold_file_read(&fixture, child.pid);
        pending = Some(reader);
        assert!(
            pending
                .as_mut()
                .unwrap()
                .child
                .try_wait()
                .unwrap()
                .is_none(),
            "held read exited before freeze attempt"
        );

        peers.fence_before_mark(child.mark);
        let packets_before_freeze = peers.packet_count();
        let attempt = trigger_freeze_attempt(&clock, FREEZE_ATTEMPT_SECS);
        assert!(
            attempt.before.boot < child.mark,
            "freeze attempt did not begin before mark: before={:?}, mark={:?}",
            attempt.before.boot,
            child.mark,
        );
        assert!(
            attempt.after.boot >= child.mark && attempt.after.boot < child.end,
            "freeze attempt end {:?} did not land between mark {:?} and end {:?}",
            attempt.after.boot,
            child.mark,
            child.end,
        );

        let observed = observe_shutdown(&fixture, &clock, &mut parent, child.pid, &mut pending);
        let detach_before_end = observe_detached_before_end(&fixture);
        let still_mounted = is_mounted(&fixture.mount).unwrap();
        let packets_after_exit = peers.packet_count();
        let (read_exit_minus_mark_ns, read_exit_minus_own_deadline_ns) = report_held_read(
            observed.read_output.as_ref(),
            observed.read_exit,
            child.mark,
            read_own_deadline,
        );

        print_json(&JsonRecord {
            start: Some(child.start),
            mark: Some(child.mark),
            end: Some(child.end),
            child_gone: observed.child_gone,
            parent_exit: Some(observed.parent_exit),
            parent_exit_code: observed.parent_output.status.code(),
            detach: observed.detached,
            detached_before_end: Some(detach_before_end.is_ok()),
            still_mounted: Some(still_mounted),
            read_started_boot: Some(read_started),
            read_own_deadline_boot: Some(read_own_deadline),
            read_exit: observed.read_exit,
            read_exit_code: observed
                .read_output
                .as_ref()
                .and_then(|out| out.status.code()),
            read_stdout_bytes: observed.read_output.as_ref().map(|out| out.stdout.len()),
            read_exit_minus_mark_ns,
            read_exit_minus_own_deadline_ns,
            packets_before_freeze: Some(packets_before_freeze),
            packets_after_exit: Some(packets_after_exit),
            ..JsonRecord::new("freeze_across_mark_busy", &attempt)
        });

        let read_output = observed.read_output.as_ref().expect("missing held read");
        assert_client_failed(read_output);
        assert_cut_off_with(detach_before_end, &observed.parent_output, child.pid);
        assert!(
            !still_mounted,
            "freeze_across_mark_busy: mount still present"
        );
        assert_no_core_files();
        // If no packet arrived after the pre-freeze fence, prove strict pre-mark silence.
        // A packet lawfully sent before freeze while the peer thread was freezing can be
        // stamped on thaw (between mark and end); bound it strictly before end and verify
        // silence after exit.
        if packets_after_exit == packets_before_freeze {
            peers.assert_quiet(Some(child.mark));
        } else {
            peers.assert_quiet(Some(child.end));
        }
    }));
    fixture.cleanup([parent, pending]);
    if let Err(failure) = result {
        std::panic::resume_unwind(failure);
    }
}

#[test]
#[ignore = "requires disposable Linux guest with ACPI S3 and rtcwake helper"]
fn past_end_idle() {
    let fixture = Fixture::new();
    let mut peers = Peers::start();
    let clock = SystemClock::polling();
    let mut parent = None;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (launched, child) = start_lab_mount(&fixture, &peers);
        parent = Some(launched);

        read_one_ok(&fixture);
        let one = fixture.mount.join("one");

        let left = BootDeadline::at(child.end).remaining(clock.boot().unwrap());
        assert!(
            left >= Duration::from_secs(10),
            "too little time left to end before suspend: {left:?}"
        );
        let sleep_secs = left.as_secs().saturating_add(POST_BOUND_MARGIN_SECS);
        peers.fence_before_mark(child.mark);
        let sleep = trigger_suspend(&clock, sleep_secs);
        assert!(
            sleep.after.boot >= child.end,
            "past_end_idle: wake boot time {:?} did not cross end {:?}",
            sleep.after.boot,
            child.end,
        );

        let mut no_pending = None;
        let observed = observe_shutdown(&fixture, &clock, &mut parent, child.pid, &mut no_pending);
        let detach_before_end = observe_detached_before_end(&fixture);
        let still_mounted = is_mounted(&fixture.mount).unwrap();

        let after_read = client(&fixture, "/usr/bin/cat", &[one.as_os_str()]);
        let read_exit = clock.sample().unwrap();

        print_json(&JsonRecord {
            start: Some(child.start),
            mark: Some(child.mark),
            end: Some(child.end),
            child_gone: observed.child_gone,
            parent_exit: Some(observed.parent_exit),
            parent_exit_code: observed.parent_output.status.code(),
            detach: observed.detached,
            detached_before_end: Some(detach_before_end.is_ok()),
            still_mounted: Some(still_mounted),
            read_exit: Some(read_exit),
            read_exit_code: after_read.status.code(),
            read_stdout_bytes: Some(after_read.stdout.len()),
            ..JsonRecord::new("past_end_idle", &sleep)
        });

        let diagnostic = String::from_utf8_lossy(&observed.parent_output.stderr);
        assert!(
            !still_mounted,
            "mount still present after past-end wake; parent stderr:\n{diagnostic}"
        );
        assert_client_failed(&after_read);
        assert_eq!(
            observed.parent_output.status.code(),
            Some(1),
            "{:?}",
            observed.parent_output
        );
        assert!(
            diagnostic.contains("mount failed: cut off\n"),
            "missing cut off diagnostic:\n{diagnostic}"
        );
        assert!(
            diagnostic.contains("detach was not proved before the run end\n"),
            "missing late-detach diagnostic:\n{diagnostic}"
        );
        assert!(
            !diagnostic.contains("unconfirmed") && !diagnostic.contains("detach timed out"),
            "unexpected detach failure after past-end wake:\n{diagnostic}"
        );
        assert!(
            detach_before_end.is_err(),
            "detach was unexpectedly proved before end"
        );
        assert_child_settled(child.pid, &diagnostic);
        assert_no_core_files();
        peers.assert_quiet(Some(child.end));
    }));
    fixture.cleanup([parent]);
    if let Err(failure) = result {
        std::panic::resume_unwind(failure);
    }
}

#[test]
#[ignore = "requires disposable Linux guest with ACPI S3 and rtcwake helper"]
fn watch_mark_uses_boot_clock() {
    let fixture = Fixture::new();
    let clock = SystemClock::polling();
    let now = clock.boot().unwrap().as_nanos();
    let start = BootInstant::from_nanos(now);
    let mark = BootInstant::from_nanos(now.checked_add(14_000_000_000).unwrap());
    let end = BootInstant::from_nanos(now.checked_add(16_000_000_000).unwrap());
    let (reader, writer) = io::pipe().unwrap();

    let mut command = user_command(UID, GID);
    command
        .arg(fixture.root().join(PROGRAM))
        .arg("serve-cutoff-models")
        .args([UID.to_string(), GID.to_string()])
        .arg(&fixture.signals)
        .arg("startup")
        .args([
            start.as_nanos().to_string(),
            mark.as_nanos().to_string(),
            end.as_nanos().to_string(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::from(reader));
    let mut child = Some(fixture.spawn(&mut command, false, true));

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        fixture.wait_for("held");
        let pid = witnessed_pid(&fixture, "child-pid");
        let status_meta = fs::metadata(format!("/proc/{pid}/status")).unwrap();
        assert_eq!(status_meta.uid(), 0, "serving child {pid} is dumpable");
        assert!(
            child.as_mut().unwrap().child.try_wait().unwrap().is_none(),
            "serving child exited before suspend"
        );

        let sleep = trigger_suspend(&clock, WATCH_MARK_SLEEP_SECS);
        assert!(
            sleep.after.boot >= mark,
            "suspend did not cross model mark: after={:?}, mark={:?}",
            sleep.after.boot,
            mark,
        );
        assert!(
            sleep.awake_delta < Duration::from_secs(5),
            "awake clock grew too much during suspend: {:?}",
            sleep.awake_delta,
        );

        let until = awake_until(&clock, WATCH_MARK_AWAKE_LIMIT);
        let mut exit_status = None;
        let mut child_gone = None;
        while clock.awake().unwrap() < until {
            if let Some(status) = child.as_mut().unwrap().child.try_wait().unwrap() {
                child_gone = Some(clock.sample().unwrap());
                exit_status = Some(status);
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }

        let Some(status) = exit_status else {
            print_json(&JsonRecord {
                start: Some(start),
                mark: Some(mark),
                end: Some(end),
                ..JsonRecord::new("watch_mark_uses_boot_clock", &sleep)
            });
            panic!(
                "mark watcher did not abort child after suspend crossed mark \
                 (boot_delta={:?}, awake_delta={:?})",
                sleep.boot_delta, sleep.awake_delta,
            );
        };

        let output = child.take().unwrap().finish(status);
        print_json(&JsonRecord {
            start: Some(start),
            mark: Some(mark),
            end: Some(end),
            child_gone,
            child_signal: output.status.signal(),
            ..JsonRecord::new("watch_mark_uses_boot_clock", &sleep)
        });

        assert_eq!(output.status.signal(), Some(6), "{output:?}");
        assert!(!output.status.core_dumped(), "{output:?}");
        assert_no_core_files();
    }));

    drop(writer);
    fixture.cleanup([child]);
    if let Err(failure) = result {
        std::panic::resume_unwind(failure);
    }
}
