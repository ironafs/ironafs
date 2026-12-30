// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Kernel acceptance of the runner-backed model mount.

use std::{
    io::{Read as _, Write as _},
    os::{
        fd::{AsFd as _, OwnedFd},
        unix::net::UnixStream,
    },
    process::Output,
    sync::{Arc, Mutex},
};

use ironafs_fuse::init::Negotiated;
use ironafs_fuse::opcode::Opcode;
use ironafs_test_support::lock;

use super::*;
use crate::{
    model::{KernelActions, ModelLink, Models},
    mount::linux::{mount_entries_at, serve_models},
};

pub(super) const MODEL_CHILD_TEST: &str = "mount::tests::kernel::acceptance::model_child";
const IO_CHILD: &str = "mount::tests::kernel::acceptance::io_child";
const IO_MODE: &str = "IRONAFS_MOUNT_TEST_IO";
// A reader waits while both files are opened and the first read is witnessed.
const GO_WAIT: Duration = Duration::from_secs(110);

/// Logs the actual request and reply headers before any fixture intervention.
struct ObservedDevice {
    device: File,
    fixture: Fixture,
    trace: Mutex<File>,
    actions: Arc<Mutex<KernelActions>>,
    crossing: bool,
    trace_kinds: bool,
    listing: Mutex<Option<u64>>,
    trace_ranges: bool,
    range_unique: Mutex<Option<u64>>,
    short_reply: std::sync::atomic::AtomicU64,
    local_call: Mutex<Option<(u32, u64)>>,
    access: Mutex<Option<(u64, u64, u32, u64)>>,
    rpc_log: PathBuf,
}

impl Device for ObservedDevice {
    fn receive(&self, buf: &mut [u8]) -> io::Result<usize> {
        if let Some((opcode, rpc_bytes)) = lock(&self.local_call).take() {
            assert_eq!(
                self.rpc_bytes()?,
                rpc_bytes,
                "local FUSE opcode {opcode} sent an RPC"
            );
        }
        let count = self.device.receive(buf)?;
        if count >= 40 {
            let opcode = u32::from_le_bytes(buf[4..8].try_into().unwrap());
            let unique = u64::from_le_bytes(buf[8..16].try_into().unwrap());
            let node = u64::from_le_bytes(buf[16..24].try_into().unwrap());
            let uid = u32::from_le_bytes(buf[24..28].try_into().unwrap());
            let mut trace = lock(&self.trace);
            trace.write_all(format!("request {opcode} {unique} {node} {uid}\n").as_bytes())?;
            if self.trace_kinds && opcode == Opcode::Readdir as u32 {
                *lock(&self.listing) = Some(unique);
            }
            if self.trace_ranges {
                let rpc = self.rpc_bytes()?;
                if opcode == 14 {
                    trace.write_all(format!("range-open {unique} {rpc}\n").as_bytes())?;
                    *lock(&self.range_unique) = Some(unique);
                } else if opcode == 15 && count >= 60 {
                    let offset = u64::from_le_bytes(buf[48..56].try_into().unwrap());
                    let wanted = u32::from_le_bytes(buf[56..60].try_into().unwrap());
                    trace.write_all(
                        format!("range-read {unique} {offset} {wanted} {rpc}\n").as_bytes(),
                    )?;
                    *lock(&self.range_unique) = Some(unique);
                }
            }
            if opcode == 34 && count >= 48 {
                let mask = u32::from_le_bytes(buf[40..44].try_into().unwrap());
                *lock(&self.access) = Some((unique, node, mask, self.rpc_bytes()?));
            }
            if opcode == 1 {
                let name = buf[40..count].split(|&byte| byte == 0).next().unwrap();
                trace.write_all(
                    format!("lookup {unique} {node} {}\n", String::from_utf8_lossy(name))
                        .as_bytes(),
                )?;
            }
            if self.crossing {
                if matches!(opcode, 2 | 18 | 29 | 42) {
                    *lock(&self.local_call) = Some((opcode, self.rpc_bytes()?));
                }
                if opcode == 28 && count >= 56 {
                    let cookie = u64::from_le_bytes(buf[48..56].try_into().unwrap());
                    trace.write_all(format!("page {unique} {cookie}\n").as_bytes())?;
                }
                let condition =
                    fs::read_to_string(self.fixture.signals.join("crossing-condition"))?;
                if condition == "short-open" && opcode == 14 {
                    self.short_reply
                        .store(unique, std::sync::atomic::Ordering::Relaxed);
                }
                lock(&self.actions).crossing = Some(condition);
            }
            if !self.crossing {
                let mut actions = lock(&self.actions);
                actions.deny_many_lookup =
                    Some(self.fixture.signals.join("deny-many-lookup").exists());
                actions.deny_many_fetch =
                    Some(self.fixture.signals.join("deny-many-fetch").exists());
            }
            if self.fixture.signals.join("change").exists()
                && !self.fixture.signals.join("change-received").exists()
            {
                lock(&self.actions).change = true;
                self.fixture.mark("change-received");
            }
            if opcode == 15
                && self.fixture.signals.join("silence").exists()
                && !self.fixture.signals.join("silent-read").exists()
            {
                lock(&self.actions).silence = true;
                self.fixture.mark("silent-read");
            }
        }
        Ok(count)
    }

    fn send(&self, bytes: &[u8]) -> io::Result<usize> {
        let error = i32::from_le_bytes(bytes[4..8].try_into().unwrap());
        let unique = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
        lock(&self.trace)
            .write_all(format!("reply {unique} {error} {}\n", bytes.len()).as_bytes())?;
        if lock(&self.listing).take() == Some(unique) && error == 0 {
            let mut payload = &bytes[16..];
            while !payload.is_empty() {
                let name_len = u32::from_le_bytes(payload[16..20].try_into().unwrap()) as usize;
                let kind = u32::from_le_bytes(payload[20..24].try_into().unwrap());
                let name = std::str::from_utf8(&payload[24..24 + name_len]).unwrap();
                writeln!(lock(&self.trace), "kind {unique} {kind} {name}")?;
                payload = &payload[(24 + name_len).next_multiple_of(8)..];
            }
        }
        if let Some(request) = lock(&self.range_unique).take() {
            assert_eq!(unique, request);
            let rpc = self.rpc_bytes()?;
            lock(&self.trace).write_all(
                format!("range-end {unique} {error} {} {rpc}\n", bytes.len()).as_bytes(),
            )?;
        }
        if let Some((request, node, mask, start)) = lock(&self.access).take() {
            assert_eq!(unique, request);
            let end = self.rpc_bytes()?;
            lock(&self.trace).write_all(
                format!("access {unique} {node} {mask} {error} {start} {end}\n").as_bytes(),
            )?;
        }
        if self.crossing && bytes.len() >= 24 && error == 0 {
            let value = u64::from_le_bytes(bytes[16..24].try_into().unwrap());
            lock(&self.trace).write_all(format!("payload {unique} {value}\n").as_bytes())?;
            if self.short_reply.load(std::sync::atomic::Ordering::Relaxed) == unique {
                lock(&self.trace).write_all(format!("short {unique}\n").as_bytes())?;
                self.fixture.mark("short-crossing-write");
                return Ok(bytes.len() - 1);
            }
        }
        if self.crossing
            && error == -5
            && fs::read_to_string(self.fixture.signals.join("crossing-condition"))? == "hold-nul"
        {
            self.fixture.mark("held-crossing-write");
            self.fixture.wait_for("release-crossing-write");
        }
        let count = self.device.send(bytes)?;
        lock(&self.trace).write_all(format!("sent {unique}\n").as_bytes())?;
        Ok(count)
    }

    fn protocol_settled(&self, negotiated: Negotiated) {
        if self.trace_kinds {
            assert_eq!(negotiated.flags().bits() & ((1 << 13) | (1 << 14)), 0);
        }
        self.fixture.mark("mounted");
    }
}

impl ObservedDevice {
    fn rpc_bytes(&self) -> io::Result<u64> {
        Ok(fs::metadata(&self.rpc_log)?.len())
    }
}

#[test]
fn model_child() {
    let Ok(action) = env::var(ACTION) else { return };
    if !action.starts_with("model-") {
        return;
    }
    let fixture = Fixture::paths();
    let device = serving_device(IDS).unwrap();
    fs::write(
        fixture.signals.join("child-pid"),
        std::process::id().to_string(),
    )
    .unwrap();
    let crossing = action.starts_with("model-crossing");
    let mut models = if crossing {
        Models::two_volumes().unwrap()
    } else {
        Models::new().unwrap()
    };
    if crossing {
        models.set_crossing_condition(
            fs::read_to_string(fixture.signals.join("crossing-condition")).unwrap(),
        );
    }
    if action == "model-crossing-depth" {
        models.full_crossing_directories().unwrap();
    }
    if action == "model-kinds" {
        models.add_kind_workload().unwrap();
    }
    if action == "model-kind-loss" {
        models.lose_first_kind_request();
    }
    if action == "model-links" {
        models.add_link_fixtures().unwrap();
    }
    if let Some(mode) = match action.as_str() {
        "model-setuid" => Some(0o4755),
        "model-setgid" => Some(0o2755),
        _ => None,
    } {
        // util-linux supplies a standalone executable that accepts --dump
        // even when invoked at the model file's name.
        let executable = fs::read("/usr/bin/setpriv").unwrap();
        assert!(executable.len() <= 4_194_304);
        models.set_executable(executable, mode).unwrap();
    }
    let trace_ranges = matches!(
        action.as_str(),
        "model-small-reads" | "model-middle" | "model-crossing-depth"
    );
    if action == "model-small-reads" {
        // Seed the fixture separately from the test's reference generator.
        let bytes = (1_u8..=251).cycle().take(65_536).collect();
        models.replace_file(16, bytes).unwrap();
    }
    let rpc_log = fixture.signals.join(format!("{action}-rpc.log"));
    models.trace_calls(File::create(&rpc_log).unwrap(), trace_ranges);
    let mut link = ModelLink::new(models);
    let actions = Arc::new(Mutex::new(KernelActions::default()));
    link.actions = Some(actions.clone());
    let device = ObservedDevice {
        device,
        trace: Mutex::new(
            File::create(fixture.signals.join(format!("{action}-fuse.log"))).unwrap(),
        ),
        fixture,
        actions,
        crossing,
        trace_kinds: matches!(action.as_str(), "model-kinds" | "model-kind-loss"),
        listing: Mutex::default(),
        trace_ranges,
        range_unique: Mutex::default(),
        short_reply: 0.into(),
        local_call: Mutex::default(),
        access: Mutex::default(),
        rpc_log,
    };
    let result = serve_models(device, IDS, link);
    match result.unwrap() {}
}

pub(super) fn boot(fixture: &Fixture, action: &str) -> CapturedChild {
    let mut parent = fixture.parent(action);
    // A permitted operation on the mounted filesystem prompts deferred INIT.
    fixture.wait_until_mounted();
    let clock = SystemClock::polling();
    let until = awake_until(&clock, INIT_WAIT);
    assert_success(&output_until(fixture.stat(), &clock, until));
    let signal = fixture.signals.join("mounted");
    assert!(
        poll_until(&clock, until, Duration::from_millis(5), || signal.exists()),
        "missing INIT witness"
    );
    assert_no_device_in_parent(&mut parent, WITNESS_WAIT);
    parent
}

/// Discard a line whose write has not finished yet.
fn complete_lines(trace: &str) -> &str {
    trace
        .rfind('\n')
        .and_then(|end| trace.get(..=end))
        .unwrap_or("")
}

/// Every handle the kernel was given has had its release answered.
///
/// The kernel sends a release after the client has gone, so a forced unmount
/// before its reply would end the serving child with an error.
fn handles_released(trace: &str) -> bool {
    let complete = complete_lines(trace);
    let mut opcodes = std::collections::BTreeMap::new();
    let (mut opened, mut released) = (0, 0);
    for line in complete.lines() {
        let words: Vec<_> = line.split_ascii_whitespace().collect();
        match words.as_slice() {
            ["request", opcode, id, ..] => {
                opcodes.insert(*id, *opcode);
            }
            ["reply", id, "0", _] if matches!(opcodes.get(id), Some(&("14" | "27"))) => {
                opened += 1;
            }
            ["sent", id] if matches!(opcodes.get(id), Some(&("18" | "29"))) => released += 1,
            _ => {}
        }
    }
    opened == released
}

#[test]
fn handles_are_released_when_every_reply_is_sent() {
    let opened = "request 14 2 1 7\nreply 2 0 32\nsent 2\nrequest 27 4 1 7\nreply 4 -13 16\n";
    assert!(!handles_released(opened));
    let answered = format!("{opened}sent 4\nrequest 18 6 1 0\nreply 6 0 16\n");
    assert!(!handles_released(&answered));
    assert!(!handles_released(&format!("{answered}sent 6")));
    assert!(handles_released(&format!("{answered}sent 6\n")));
}

#[track_caller]
pub(super) fn wait_for_releases(fixture: &Fixture, action: &str) {
    assert!(
        poll_awake(WITNESS_WAIT, || handles_released(&trace(
            fixture, action, "fuse"
        ))),
        "a handle was not released"
    );
}

#[track_caller]
pub(super) fn shutdown(fixture: &Fixture, parent: CapturedChild, action: &str) {
    wait_for_releases(fixture, action);
    fixture.unmount(&[]);
    assert_eq!(parent_status(parent), 0);
    assert!(!is_mounted(&fixture.mount).unwrap());
}

pub(super) fn launch(
    fixture: &Fixture,
    uid: u32,
    gid: u32,
    program: impl AsRef<OsStr>,
    arguments: &[&OsStr],
) -> CapturedChild {
    let mut command = user_command(uid, gid);
    command
        .arg(program)
        .args(arguments)
        .env("LC_ALL", "C")
        .stdin(Stdio::null());
    CapturedChild::spawn_in(fixture.root(), &mut command, true, true)
}

pub(super) fn client(fixture: &Fixture, program: &str, arguments: &[&OsStr]) -> Output {
    request_output(launch(fixture, UID, GID, program, arguments))
}

#[track_caller]
pub(super) fn assert_success(output: &Output) {
    assert!(
        output.status.success() && output.stderr.is_empty(),
        "{output:?}"
    );
}

/// Match the kernel's reply rather than the utility's diagnostic or exit code.
#[track_caller]
fn refused_client(
    fixture: &Fixture,
    trace: &Path,
    program: &str,
    arguments: &[&OsStr],
    expected: &[(u32, i32)],
) {
    let start = usize::try_from(fs::metadata(trace).unwrap().len()).unwrap();
    let output = client(fixture, program, arguments);
    assert_client_failed(&output);
    let trace = fs::read_to_string(trace).unwrap();
    let requests = trace.get(start..).unwrap().lines();
    let mut opcodes = std::collections::BTreeMap::new();
    for line in requests {
        let words: Vec<_> = line.split_ascii_whitespace().collect();
        match words.as_slice() {
            ["request", opcode, id, ..] => {
                opcodes.insert(*id, opcode.parse::<u32>().unwrap());
            }
            ["reply", id, errno, _] => {
                if let Some(&opcode) = opcodes.get(id)
                    && expected.contains(&(opcode, errno.parse().unwrap()))
                {
                    return;
                }
            }
            _ => {}
        }
    }
    panic!("{program} had no expected FUSE refusal {expected:?}: {output:?}");
}

pub(super) fn names(fixture: &Fixture, path: &Path) -> Vec<String> {
    // A full listing can exceed the capacity of a subprocess stdout pipe.
    let listed = fixture.signals.join("listed");
    let mut command = user_command(UID, GID);
    command
        .args(["/usr/bin/ls", "-1U", "--"])
        .arg(path)
        .env("LC_ALL", "C")
        .stdout(Stdio::from(File::create(&listed).unwrap()));
    let out = request_output(CapturedChild::spawn_stderr_in(fixture.root(), &mut command));
    assert_success(&out);
    fs::read_to_string(listed)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn listings_keep_kernel_order() {
    let fixture = Fixture::new();
    let parent = boot(&fixture, "model-listings");
    assert_eq!(
        names(&fixture, &fixture.mount),
        [
            "empty",
            "many",
            "zero",
            "one",
            "piece",
            "pieces",
            "max",
            "oversized",
            "set-id",
            "large"
        ]
    );
    assert_eq!(
        names(&fixture, &fixture.mount.join("empty")),
        Vec::<String>::new()
    );
    let many: Vec<_> = (0..768)
        .map(|i| format!("entry-{i:04}-abcdefghijklmnopqrstuvwxyz"))
        .collect();
    assert_eq!(names(&fixture, &fixture.mount.join("many")), many);
    working_directory(&fixture, "model-listings");
    shutdown(&fixture, parent, "model-listings");
    let trace = fs::read_to_string(fixture.signals.join("model-listings-fuse.log")).unwrap();
    let mut pages = std::collections::BTreeMap::<&str, usize>::new();
    let mut reads = std::collections::BTreeMap::new();
    for event in trace.lines() {
        let words: Vec<_> = event.split_ascii_whitespace().collect();
        match words.as_slice() {
            ["request", "28", id, node, _] => {
                reads.insert(*id, *node);
            }
            ["reply", id, "0", bytes] if *bytes != "16" => {
                if let Some(node) = reads.get(id) {
                    *pages.entry(node).or_default() += 1;
                }
            }
            _ => {}
        }
    }
    assert!(pages.values().any(|count| *count > 1), "{pages:?}");
}

pub(super) fn trace_access(fuse: &str, rpc: &str) -> usize {
    let mut count = 0;
    for line in fuse.lines() {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        if let ["access", _, _, _, _, start, end] = fields.as_slice() {
            let start = start.parse::<usize>().unwrap();
            let end = end.parse::<usize>().unwrap();
            eprintln!("{line}\n{}", rpc.get(start..end).unwrap());
            count += 1;
        }
    }
    count
}

fn probes_log(fixture: &Fixture) -> File {
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(fixture.signals.join("probes.log"))
        .unwrap();
    if log.metadata().unwrap().len() == 0 {
        let release = fixture.signals.join("kernel-release");
        let mut command = user_command(UID, GID);
        command
            .args(["/usr/bin/uname", "-r"])
            .stdout(Stdio::from(File::create(&release).unwrap()));
        assert_success(&request_output(CapturedChild::spawn_stderr_in(
            fixture.root(),
            &mut command,
        )));
        let release = fs::read_to_string(release).unwrap();
        eprintln!("kernel {}", release.trim());
        log.write_all(format!("kernel {}\n", release.trim()).as_bytes())
            .unwrap();
    }
    log
}

fn request_name(number: u32) -> String {
    Opcode::from_u32(number).map_or_else(
        || format!("opcode-{number}"),
        |opcode| format!("{opcode:?}").to_ascii_uppercase(),
    )
}

fn probe_counts(events: &str) -> String {
    let mut requests = std::collections::BTreeMap::<u32, usize>::new();
    let mut masks = std::collections::BTreeMap::<u32, usize>::new();
    for event in events.lines() {
        let fields: Vec<_> = event.split_ascii_whitespace().collect();
        match fields.as_slice() {
            ["request", opcode, ..] => *requests.entry(opcode.parse().unwrap()).or_default() += 1,
            ["access", _, _, mask, ..] => *masks.entry(mask.parse().unwrap()).or_default() += 1,
            _ => (),
        }
    }
    let mut counts = Vec::new();
    for opcode in [34, 1, 3, 27, 28] {
        counts.push(format!(
            "{}={}",
            request_name(opcode),
            requests.remove(&opcode).unwrap_or_default()
        ));
    }
    format!("{} masks={masks:?} other={requests:?}", counts.join(" "))
}

fn request_answers(events: &str) -> String {
    let mut requests = Vec::new();
    let mut answers = std::collections::BTreeMap::new();
    for event in events.lines() {
        let fields: Vec<_> = event.split_ascii_whitespace().collect();
        match fields.as_slice() {
            ["request", opcode, id, ..] => requests.push((opcode.parse::<u32>().unwrap(), *id)),
            ["reply", id, error, bytes] => {
                answers.insert(*id, format!("{error}/{bytes}"));
            }
            _ => (),
        }
    }
    requests
        .into_iter()
        .map(|(opcode, id)| {
            let missing = if Opcode::from_u32(opcode).is_some_and(|opcode| !opcode.needs_reply()) {
                "no-reply"
            } else {
                "pending"
            };
            let answer = answers.get(id).map_or(missing, String::as_str);
            format!("{}#{id}={answer}", request_name(opcode))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn trace_probes(fixture: &Fixture, action: &str, path: &Path) {
    wait_for_releases(fixture, action);
    let mut log = probes_log(fixture);
    for (probe, program, flags) in [
        (
            "access X_OK",
            "/usr/bin/python3",
            &[
                "-c",
                "import os, sys; assert os.access(sys.argv[1], os.X_OK)",
            ][..],
        ),
        (
            "pathname lookup",
            "/usr/bin/python3",
            &["-c", "import os, sys; os.lstat(sys.argv[1])"][..],
        ),
        ("ls", "/bin/ls", &[][..]),
        ("ls -l", "/bin/ls", &["-l"][..]),
        ("ls -ld", "/bin/ls", &["-ld"][..]),
    ] {
        let before = complete_lines(&trace(fixture, action, "fuse")).len();
        let rpc_before = complete_lines(&trace(fixture, action, "rpc")).len();
        let mut args: Vec<_> = flags.iter().map(OsStr::new).collect();
        args.push(path.as_os_str());
        let mut command = user_command(UID, GID);
        command
            .arg(program)
            .args(&args)
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        assert_success(&request_output(CapturedChild::spawn_stderr_in(
            fixture.root(),
            &mut command,
        )));
        wait_for_releases(fixture, action);
        let fuse = trace(fixture, action, "fuse");
        let events = complete_lines(&fuse).get(before..).unwrap();
        let rpc = trace(fixture, action, "rpc");
        let access = trace_access(events, &rpc);
        let calls = complete_lines(&rpc)
            .get(rpc_before..)
            .unwrap()
            .lines()
            .count();
        eprintln!(
            "{} {probe}: {access} ACCESS requests, {calls} RPCs",
            path.display()
        );
        log.write_all(format!("{probe}: {} RPC={calls}\n", probe_counts(events)).as_bytes())
            .unwrap();
    }
}

fn working_directory(fixture: &Fixture, action: &str) {
    let script = r#"
import errno, os, pathlib, sys

root, signals = sys.argv[1:]
target = root + "/many"
denial = pathlib.Path(signals) / "deny-many-lookup"

def refused(operation, message):
    try:
        operation()
    except OSError as failure:
        assert failure.errno == errno.EACCES, (message, failure)
    else:
        raise AssertionError(message)

fd = os.open(target, os.O_RDONLY | os.O_DIRECTORY)
try:
    os.chdir(target)
    assert os.getcwd() == target, "ordinary chdir did not enter the directory"
    os.chdir("..")
    assert os.getcwd() == root, "ordinary ascent did not reach the parent"
    os.fchdir(fd)
    assert os.getcwd() == target, "ordinary fchdir did not enter the directory"
    os.chdir("..")
    denial.touch()
    refused(lambda: os.chdir(target), "chdir admitted without lookup permission")
    assert os.getcwd() == root
    denial.unlink()
    os.fchdir(fd)
    denial.touch()
    refused(lambda: os.fchdir(fd), "fchdir admitted without lookup permission")
    assert os.getcwd() == target, "denial moved the working directory"
    refused(lambda: os.lstat("entry-0767-abcdefghijklmnopqrstuvwxyz"),
            "relative lookup admitted after revocation")
    assert os.getcwd() == target
finally:
    os.close(fd)
    if denial.exists():
        denial.unlink()
"#;
    let before = complete_lines(&trace(fixture, action, "fuse")).len();
    assert_success(&client(
        fixture,
        "/usr/bin/python3",
        &[
            OsStr::new("-c"),
            OsStr::new(script),
            fixture.mount.as_os_str(),
            fixture.signals.as_os_str(),
        ],
    ));
    let fuse = trace(fixture, action, "fuse");
    assert!(
        trace_access(
            complete_lines(&fuse).get(before..).unwrap(),
            &trace(fixture, action, "rpc")
        ) > 0
    );
    fresh_lookup(fixture, action);
    trace_probes(fixture, action, &fixture.mount.join("many"));
}

fn fresh_lookup(fixture: &Fixture, action: &str) {
    wait_for_releases(fixture, action);
    let mut log = probes_log(fixture);
    let script = r#"
import errno, os, pathlib, sys

root, signals = sys.argv[1:]
os.chdir(root + "/many")
denial = pathlib.Path(signals) / "deny-many-fetch"
denial.touch()
try:
    assert os.access(".", os.X_OK), "status did not grant search"
    try:
        os.lstat("entry-0766-abcdefghijklmnopqrstuvwxyz")
    except OSError as failure:
        assert failure.errno == errno.EACCES, failure
    else:
        raise AssertionError("relative lookup reused an earlier grant")
finally:
    denial.unlink()
"#;
    let before = complete_lines(&trace(fixture, action, "fuse")).len();
    assert_success(&client(
        fixture,
        "/usr/bin/python3",
        &[
            OsStr::new("-c"),
            OsStr::new(script),
            fixture.mount.as_os_str(),
            fixture.signals.as_os_str(),
        ],
    ));
    let fuse = trace(fixture, action, "fuse");
    let id = complete_lines(&fuse)
        .get(before..)
        .unwrap()
        .lines()
        .rev()
        .find_map(|line| {
            let fields: Vec<_> = line.split_ascii_whitespace().collect();
            match fields.as_slice() {
                ["lookup", id, _, "entry-0766-abcdefghijklmnopqrstuvwxyz"] => Some(*id),
                _ => None,
            }
        })
        .expect("fresh LOOKUP was not reached");
    let sent = format!("sent {id}");
    assert!(
        poll_awake(WITNESS_WAIT, || complete_lines(&trace(
            fixture, action, "fuse"
        ))
        .lines()
        .any(|line| line == sent)),
        "fresh LOOKUP reply was not sent"
    );
    let fuse = trace(fixture, action, "fuse");
    let events = complete_lines(&fuse).get(before..).unwrap();
    eprintln!("fresh lookup trace:\n{events}");
    log.write_all(format!("fresh lookup (errno/bytes): {}\n", request_answers(events)).as_bytes())
        .unwrap();
    let mut lookups = std::collections::BTreeMap::new();
    let mut searched = std::collections::BTreeSet::new();
    let mut refused = false;
    for event in events.lines() {
        let fields: Vec<_> = event.split_ascii_whitespace().collect();
        match fields.as_slice() {
            ["access", _, node, "1", "0", _, _] => {
                searched.insert(*node);
            }
            ["lookup", id, node, "entry-0766-abcdefghijklmnopqrstuvwxyz"] => {
                lookups.insert(*id, *node);
            }
            ["reply", id, error, bytes] if lookups.contains_key(id) => {
                assert!(searched.contains(lookups[id]), "no search grant: {events}");
                assert_eq!((*error, *bytes), ("-13", "16"), "{events}");
                assert!(events.lines().any(|line| line == format!("sent {id}")));
                refused = true;
            }
            _ => (),
        }
    }
    assert!(refused, "no LOOKUP answered with EACCES: {events}");
}

const DIGESTS: [(&str, u64, &str); 6] = [
    (
        "zero",
        0,
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    ),
    (
        "one",
        1,
        "4bf5122f344554c53bde2ebb8cd2b7e3d1600ad631c385a5d7cce23c7785459a",
    ),
    (
        "piece",
        262_144,
        "15afa5c6835128d0e14dda2f54f45318eed5afa117de3b8ffc0f95649cdf3c12",
    ),
    (
        "pieces",
        786_441,
        "fad9d50bacf826ecb666f660d89613c3130276505efad1b2ed1529a848b806b9",
    ),
    (
        "max",
        4_194_304,
        "7c92c49e2f87906a5af480e76f8c9f9a4c0e9637204d226983bf6398c862ac08",
    ),
    (
        "large",
        8_388_617,
        "74e58f5f58004029f905ad480b844f331666ea1c582bdd66015a8ae197a2753d",
    ),
];

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn file_sizes_match_digests() {
    let fixture = Fixture::new();
    let parent = boot(&fixture, "model-sizes");
    let copied = fixture.signals.join("copied");
    for (name, length, digest) in DIGESTS {
        let mut cat_cmd = user_command(UID, GID);
        cat_cmd
            .arg("/usr/bin/cat")
            .arg(fixture.mount.join(name))
            .stdout(Stdio::from(File::create(&copied).unwrap()));
        let out = request_output(CapturedChild::spawn_stderr_in(fixture.root(), &mut cat_cmd));
        assert_success(&out);
        assert_eq!(fs::metadata(&copied).unwrap().len(), length, "{name}");
        let mut sha_cmd = Command::new("/usr/bin/sha256sum");
        sha_cmd.arg(&copied);
        let out = bounded_output(CapturedChild::spawn_in(
            fixture.root(),
            &mut sha_cmd,
            true,
            false,
        ));
        assert_success(&out);
        assert_eq!(
            String::from_utf8_lossy(&out.stdout)
                .split_whitespace()
                .next(),
            Some(digest),
            "{name}"
        );
    }
    shutdown(&fixture, parent, "model-sizes");
}

/// Checks each OPEN and READ against the target's model replies in its RPC window.
pub(super) fn assert_range_trace(
    fixture: &Fixture,
    action: &str,
    (volume, vnode): (&str, &str),
    content: std::ops::Range<u64>,
) {
    let fuse = trace(fixture, action, "fuse");
    let rpc = trace(fixture, action, "rpc");
    let mut boundaries = fuse.lines().filter(|line| line.starts_with("range-"));
    let mut position = content.start;
    let mut opens = 0;
    let mut eof_reads = 0;
    let mut octets = 0;
    while let Some(request) = boundaries.next() {
        let words: Vec<_> = request.split_whitespace().collect();
        let ["range-end", unique, "0", size, end] = boundaries
            .next()
            .unwrap()
            .split_whitespace()
            .collect::<Vec<_>>()[..]
        else {
            panic!("missing successful reply for {request}");
        };
        assert_eq!(unique, words[1]);
        let size: u64 = size.parse().unwrap();
        let start: usize = words.last().unwrap().parse().unwrap();
        let end: usize = end.parse().unwrap();
        let calls: Vec<(u64, u64, u64)> = rpc
            .get(start..end)
            .unwrap()
            .lines()
            .filter_map(
                |line| match line.split_whitespace().collect::<Vec<_>>()[..] {
                    ["data", vol, node, offset, wanted, count]
                        if (vol, node) == (volume, vnode) =>
                    {
                        Some((
                            offset.parse().unwrap(),
                            wanted.parse().unwrap(),
                            count.parse().unwrap(),
                        ))
                    }
                    _ => None,
                },
            )
            .collect();
        octets += calls.iter().map(|(_, _, count)| count).sum::<u64>();
        match words[..] {
            ["range-open", _, _] => {
                assert_eq!(opens, 0);
                assert_eq!(position, content.start);
                opens += 1;
                assert_eq!(calls, [(0, 1, 1)], "OPEN proof tuple");
            }
            ["range-read", _, offset, wanted, _] => {
                assert_eq!(opens, 1);
                let offset: u64 = offset.parse().unwrap();
                let wanted: u64 = wanted.parse().unwrap();
                assert_eq!(offset, position, "kernel READ coverage");
                let delivered = wanted.min(content.end - position);
                assert_eq!(size, 16 + delivered, "FUSE READ reply length");
                if delivered == 0 {
                    assert_eq!(position, content.end);
                    eof_reads += 1;
                    assert_eq!(calls, [(0, 1, 1)], "EOF proof tuple");
                } else {
                    let mut expected = Vec::new();
                    let end = position + delivered;
                    while position < end {
                        let span = (end - position).min(262_144);
                        expected.push((position, span, span));
                        position += span;
                    }
                    assert_eq!(calls, expected, "READ exact fetch tuples");
                }
            }
            _ => panic!("unexpected range trace: {request}"),
        }
    }
    assert_eq!(opens, 1);
    assert!(eof_reads <= 1);
    assert_eq!(position, content.end);
    let target = format!("data {volume} {vnode} ");
    let total: u64 = rpc
        .lines()
        .filter(|line| line.starts_with(&target))
        .map(|line| {
            line.split_whitespace()
                .last()
                .unwrap()
                .parse::<u64>()
                .unwrap()
        })
        .sum();
    assert_eq!(total, octets, "target octets outside OPEN or READ");
    assert_eq!(
        octets,
        content.end - content.start + 1 + eof_reads,
        "counted model octets"
    );
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn small_reads_fetch_each_content_octet_once() {
    let fixture = Fixture::new();
    let action = "model-small-reads";
    let parent = boot(&fixture, action);
    let out = client(
        &fixture,
        "/usr/bin/python3",
        &[
            OsStr::new("-c"),
            OsStr::new(
                r#"
import hashlib, os, sys

with open(sys.argv[1], "rb", buffering=0) as stream:
    digest = hashlib.sha256()
    for off in range(0, 65536, 8192):
        block = stream.read(8192)
        assert block == bytes(1 + i % 251 for i in range(off, off + 8192)), "small READ bytes"
        digest.update(block)
    assert stream.read(8192) == b"", "expected EOF"
    assert digest.hexdigest() == "60620e0e50a37065b9aeaace3066dcfffbc570d37fe1a52d49fc7f2b9c8f0f82", "small READ digest"
"#,
            ),
            fixture.mount.join("large").as_os_str(),
        ],
    );
    assert_success(&out);
    assert_range_trace(&fixture, action, ("20000009", "16"), 0..65_536);
    shutdown(&fixture, parent, action);
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn middle_read_crosses_four_mib() {
    let fixture = Fixture::new();
    let parent = boot(&fixture, "model-middle");
    let input = format!("if={}", fixture.mount.join("large").display());
    let out = client(
        &fixture,
        "/usr/bin/dd",
        &[
            OsStr::new(&input),
            OsStr::new("bs=32"),
            OsStr::new("iflag=skip_bytes,fullblock"),
            OsStr::new("skip=4194293"),
            OsStr::new("count=1"),
            OsStr::new("status=none"),
        ],
    );
    assert_success(&out);
    let expected: Vec<_> = (4_194_293..4_194_325)
        .map(ironafs_test_support::pattern_byte)
        .collect();
    assert_eq!(out.stdout, expected);
    assert_range_trace(
        &fixture,
        "model-middle",
        ("20000009", "16"),
        4_194_293..4_194_325,
    );
    shutdown(&fixture, parent, "model-middle");
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn oversized_file_fails_without_bytes() {
    let fixture = Fixture::new();
    let parent = boot(&fixture, "model-oversized");
    let trace = fixture.signals.join("model-oversized-fuse.log");
    refused_client(
        &fixture,
        &trace,
        "/usr/bin/cat",
        &[fixture.mount.join("oversized").as_os_str()],
        &[(1, -95), (3, -95), (14, -95), (52, -95)],
    );
    shutdown(&fixture, parent, "model-oversized");
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn mutations_are_refused_without_model_calls() {
    let fixture = Fixture::new();
    let parent = boot(&fixture, "model-mutations");
    let file = fixture.mount.join("one");
    let missing = fixture.mount.join("missing");
    let trace = fixture.signals.join("model-mutations-fuse.log");
    refused_client(
        &fixture,
        &trace,
        "/usr/bin/cat",
        &[missing.as_os_str()],
        &[(1, -2)],
    );
    refused_client(
        &fixture,
        &trace,
        "/usr/bin/touch",
        &[missing.as_os_str()],
        &[(4, -30), (8, -30), (14, -30), (35, -30)],
    );
    refused_client(
        &fixture,
        &trace,
        "/usr/bin/rm",
        &[file.as_os_str()],
        &[(10, -30)],
    );
    let output_path = format!("of={}", file.display());
    refused_client(
        &fixture,
        &trace,
        "/usr/bin/dd",
        &[
            OsStr::new("if=/dev/zero"),
            OsStr::new("bs=1"),
            OsStr::new("count=1"),
            OsStr::new("conv=notrunc"),
            OsStr::new(&output_path),
        ],
        &[(14, -30), (16, -30)],
    );
    refused_client(
        &fixture,
        &trace,
        "/usr/bin/mv",
        &[file.as_os_str(), missing.as_os_str()],
        &[(12, -30), (45, -22)],
    );
    let out = client(&fixture, "/usr/bin/cat", &[file.as_os_str()]);
    assert_success(&out);
    assert_eq!(out.stdout, [1]);
    shutdown(&fixture, parent, "model-mutations");
    // The read-only operation words are from the recorded RPC requests.
    let calls = fs::read_to_string(fixture.signals.join("model-mutations-rpc.log")).unwrap();
    assert_ne!(calls, "");
    for call in calls.lines() {
        assert!(
            matches!(call, "1 132" | "1 65537" | "52 527" | "52 533"),
            "{call}"
        );
    }
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn later_read_sees_changed_model_bytes() {
    let fixture = Fixture::new();
    let parent = boot(&fixture, "model-change");
    let file = fixture.mount.join("one");
    let out = client(&fixture, "/usr/bin/cat", &[file.as_os_str()]);
    assert_success(&out);
    assert_eq!(out.stdout, [1]);
    fixture.mark("change");
    let out = client(&fixture, "/usr/bin/cat", &[file.as_os_str()]);
    assert_success(&out);
    assert_eq!(out.stdout, b"changed");
    shutdown(&fixture, parent, "model-change");
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn follows_a_relative_link() {
    let fixture = Fixture::new();
    let parent = boot(&fixture, "model-links");
    let link = fixture.mount.join("relative");
    let out = client(&fixture, "/usr/bin/cat", &[link.as_os_str()]);
    assert_success(&out);
    assert_eq!(out.stdout, [1]);
    shutdown(&fixture, parent, "model-links");
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn dangling_link_is_listed_but_cannot_be_opened() {
    let fixture = Fixture::new();
    let parent = boot(&fixture, "model-links");
    let link = fixture.mount.join("dangling");
    let out = client(
        &fixture,
        "/usr/bin/ls",
        &[OsStr::new("-ld"), link.as_os_str()],
    );
    assert_success(&out);
    assert!(out.stdout.starts_with(b"l"));
    assert!(out.stdout.ends_with(b" -> absent\n"));
    assert_success(&request_output(io_process(
        &fixture, "dangling", UID, GID, None,
    )));
    shutdown(&fixture, parent, "model-links");
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn looping_link_gets_the_kernel_error() {
    let fixture = Fixture::new();
    let parent = boot(&fixture, "model-links");
    assert_success(&request_output(io_process(
        &fixture, "loop", UID, GID, None,
    )));
    shutdown(&fixture, parent, "model-links");
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn readlink_returns_exact_model_octets() {
    let fixture = Fixture::new();
    let parent = boot(&fixture, "model-links");
    for (name, target) in [
        ("relative", b"./one".as_slice()),
        ("link-shaped-mount", b"#vol.only1."),
    ] {
        let link = fixture.mount.join(name);
        let out = client(
            &fixture,
            "/usr/bin/readlink",
            &[OsStr::new("-n"), link.as_os_str()],
        );
        assert_success(&out);
        assert_eq!(out.stdout, target);
    }
    shutdown(&fixture, parent, "model-links");
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn mount_point_is_refused_without_showing_a_link() {
    let fixture = Fixture::new();
    let parent = boot(&fixture, "model-links");
    let listed = names(&fixture, &fixture.mount);
    let trace = fixture.signals.join("model-links-fuse.log");
    for name in ["mount", "no-execute"] {
        assert!(listed.iter().any(|entry| entry == name));
        let path = fixture.mount.join(name);
        refused_client(
            &fixture,
            &trace,
            "/usr/bin/ls",
            &[OsStr::new("-ld"), path.as_os_str()],
            &[(1, -95)],
        );
        refused_client(
            &fixture,
            &trace,
            "/usr/bin/readlink",
            &[path.as_os_str()],
            &[(1, -95)],
        );
    }
    shutdown(&fixture, parent, "model-links");
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn set_uid_root_gains_nothing() {
    let fixture = Fixture::new();
    for action in ["model-setuid", "model-setgid"] {
        let _ = fs::remove_file(fixture.signals.join("mounted"));
        let parent = boot(&fixture, action);
        let table = fs::read("/proc/self/mountinfo").unwrap();
        let mut entries = mount_entries_at(&table, &fixture.mount).unwrap();
        let entry = entries.next().expect("missing fixture mountinfo entry");
        assert_eq!(entries.next(), None, "stacked fixture mounts");
        assert_eq!(entry.filesystem, b"fuse");
        assert_eq!(entry.source, b"ironafs");
        for flag in [b"nosuid".as_slice(), b"nodev"] {
            assert!(
                entry
                    .options
                    .split(|byte| *byte == b',')
                    .any(|option| option == flag),
                "missing mount option {} in {entry:?}",
                String::from_utf8_lossy(flag)
            );
        }
        let exe = fixture.mount.join("set-id");
        let out = client(
            &fixture,
            "/usr/bin/stat",
            &[OsStr::new("-c"), OsStr::new("%a"), exe.as_os_str()],
        );
        assert_success(&out);
        assert_eq!(str::from_utf8(&out.stdout).unwrap().trim(), "755");
        let out = request_output(launch(&fixture, UID, GID, &exe, &[OsStr::new("--dump")]));
        assert_success(&out);
        assert_dump_ids(&out.stdout);
        shutdown(&fixture, parent, action);
    }
}

#[track_caller]
fn assert_dump_ids(stdout: &[u8]) {
    let dump = str::from_utf8(stdout).unwrap();
    for (label, expected) in [("uid:", UID), ("euid:", UID), ("gid:", GID), ("egid:", GID)] {
        let mut values = dump.lines().filter_map(|line| line.strip_prefix(label));
        assert_eq!(
            values.next().map(|value| value.trim().parse::<u32>()),
            Some(Ok(expected)),
            "missing or unexpected {label} in {dump:?}"
        );
        assert_eq!(values.next(), None, "duplicate {label} in {dump:?}");
    }
}

fn io_process(
    fixture: &Fixture,
    mode: &str,
    uid: u32,
    gid: u32,
    stream: Option<UnixStream>,
) -> CapturedChild {
    let mut command = user_command(uid, gid);
    command
        .arg(env::current_exe().unwrap())
        .args(["--exact", IO_CHILD, "--nocapture"])
        .env(IO_MODE, mode);
    if let Some(stream) = stream {
        command.stdin(Stdio::from(OwnedFd::from(stream)));
    }
    CapturedChild::spawn_in(fixture.root(), &mut command, true, true)
}

#[test]
fn io_child() {
    let Ok(mode) = env::var(IO_MODE) else { return };
    let fixture = Fixture::paths();
    match mode.as_str() {
        "dangling" | "loop" => {
            let errno = if mode == "dangling" { 2 } else { 40 };
            assert_eq!(
                File::open(fixture.mount.join(&mode))
                    .unwrap_err()
                    .raw_os_error(),
                Some(errno)
            );
        }
        "fd-open" | "fd-read" => {
            let stream = UnixStream::from(io::stdin().as_fd().try_clone_to_owned().unwrap());
            stream.set_read_timeout(Some(REQUEST_WAIT)).unwrap();
            stream.set_write_timeout(Some(REQUEST_WAIT)).unwrap();
            let path = fixture.mount.join("one");
            if mode == "fd-open" {
                let file = File::open(path).unwrap();
                ironafs_os::send_fd(&stream, file.as_fd()).unwrap();
            } else {
                let mut file = File::from(ironafs_os::receive_fd(&stream).unwrap());
                let mut byte = [255];
                file.read_exact(&mut byte).unwrap();
                assert_eq!(byte, [1]);
                assert_eq!(File::open(path).unwrap_err().raw_os_error(), Some(13));
            }
        }
        "first" | "second" | "unmount" => {
            let mut file = File::open(fixture.mount.join("piece")).unwrap();
            let task = fs::read_link("/proc/thread-self").unwrap();
            fs::write(
                fixture.signals.join(format!("{mode}-task")),
                task.as_os_str().as_encoded_bytes(),
            )
            .unwrap();
            fixture.mark(&format!("{mode}-open"));
            fixture.wait_for_signal(&format!("{mode}-go"), GO_WAIT);
            fixture.mark(&format!("{mode}-reading"));
            let error = file.read(&mut [0]).unwrap_err();
            eprintln!("read error: {error}");
            std::process::exit(if error.raw_os_error() == Some(110) {
                110
            } else {
                1
            });
        }
        _ => panic!("unknown fixture I/O mode"),
    }
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn passed_descriptor_reads() {
    let fixture = Fixture::new();
    let parent = boot(&fixture, "model-descriptor");
    let (send, receive) = UnixStream::pair().unwrap();
    let opener = io_process(&fixture, "fd-open", UID, GID, Some(send));
    let reader = io_process(&fixture, "fd-read", UID + 1, GID + 1, Some(receive));
    assert_success(&request_output(opener));
    assert_success(&request_output(reader));
    shutdown(&fixture, parent, "model-descriptor");
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn busy_mount_detaches_lazily() {
    let fixture = Fixture::new();
    let parent = boot(&fixture, "model-busy-detach");
    let (send, receive) = UnixStream::pair().unwrap();
    receive.set_read_timeout(Some(REQUEST_WAIT)).unwrap();
    let opener = io_process(&fixture, "fd-open", UID, GID, Some(send));
    let held = ironafs_os::receive_fd(&receive).unwrap();
    assert_success(&request_output(opener));

    let mut ordinary = Command::new("/usr/bin/timeout");
    ordinary
        .args([
            "--signal=KILL",
            "5s",
            "/usr/bin/umount",
            "--internal-only",
            "--no-canonicalize",
            "--",
        ])
        .arg(&fixture.mount);
    assert_eq!(
        bounded_output(CapturedChild::spawn_in(
            fixture.root(),
            &mut ordinary,
            false,
            false
        ))
        .status
        .code(),
        Some(32)
    );
    assert!(is_mounted(&fixture.mount).unwrap());
    kill_serving_process(&fixture);
    assert_eq!(parent_status(parent), 137);
    assert!(!is_mounted(&fixture.mount).unwrap());
    drop(held);
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn silent_reads_and_interrupt_end_within_queue_bound() {
    let fixture = Fixture::new();
    let parent = boot(&fixture, "model-silent");
    let mut first = io_process(&fixture, "first", UID, GID, None);
    let mut second = io_process(&fixture, "second", UID, GID, None);
    fixture.wait_for_signal("first-open", REQUEST_WAIT);
    fixture.wait_for_signal("second-open", REQUEST_WAIT);
    fixture.mark("silence");
    let clock = SystemClock::polling();
    let started = clock.awake().unwrap();
    fixture.mark("first-go");
    fixture.wait_for("silent-read");
    fixture.mark("second-go");
    fixture.wait_for("second-reading");
    let task = fs::read_to_string(fixture.signals.join("second-task")).unwrap();
    let waited = poll_awake(WITNESS_WAIT, || {
        assert!(second.child.try_wait().unwrap().is_none());
        fs::read_to_string(format!("/proc/{task}/status"))
            .unwrap()
            .lines()
            .any(|line| line.starts_with("State:\tS") || line.starts_with("State:\tD"))
    });
    assert!(waited, "second reader did not queue");
    assert!(
        first.child.try_wait().unwrap().is_none(),
        "first read ended before the interrupt"
    );
    let mut interrupt = Command::new("/usr/bin/kill");
    interrupt.args(["-INT", &second.child.id().to_string()]);
    assert_success(&bounded_output(CapturedChild::spawn_in(
        fixture.root(),
        &mut interrupt,
        false,
        false,
    )));
    let first = within_queue_bound(first, &clock, started, Duration::from_secs(30));
    assert_eq!(first.status.code(), Some(110), "{first:?}");
    let second = within_queue_bound(second, &clock, started, Duration::from_secs(60));
    assert_eq!(second.status.signal(), Some(2), "{second:?}");
    fixture.outside_unmount();
    // The kernel can decline a write to an interrupted request.
    assert!(matches!(parent_status(parent), 0 | 1));
}

/// Reap a late reader too, while still asserting the request's awake-time bound.
#[track_caller]
fn within_queue_bound(
    child: CapturedChild,
    clock: &SystemClock,
    started: ironafs_time::AwakeInstant,
    bound: Duration,
) -> Output {
    let expected = started.checked_add(bound).unwrap();
    let reap_until = expected.checked_add(REQUEST_WAIT).unwrap();
    let output = output_until(child, clock, reap_until);
    assert!(
        clock.awake().unwrap() <= expected,
        "reader exceeded its queue bound"
    );
    output
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn outside_unmount_ends_slow_read() {
    let fixture = Fixture::new();
    let parent = boot(&fixture, "model-unmount");
    let reader = io_process(&fixture, "unmount", UID, GID, None);
    fixture.wait_for_signal("unmount-open", REQUEST_WAIT);
    fixture.mark("silence");
    fixture.mark("unmount-go");
    fixture.wait_for("silent-read");
    fixture.outside_unmount();
    let reader = request_output(reader);
    assert!(matches!(reader.status.code(), Some(1 | 110)), "{reader:?}");
    assert!(matches!(parent_status(parent), 0 | 1));
    assert!(!is_mounted(&fixture.mount).unwrap());
}

#[track_caller]
fn check_kind_listing_version(fixture: &Fixture, release: &str, program: &str, version: &str) {
    let output = client(fixture, program, &[OsStr::new("--version")]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.lines().next() == Some(version),
        "Ubuntu {release}: expected {version:?} from {program:?}, got {stdout:?}, {} and stderr {:?}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
    );
}

/// Checks utility versions and returns the plain ls bound and whether ls -l runs.
#[track_caller]
fn check_kind_listing_commands(fixture: &Fixture, ls: &str, find: &str) -> (usize, bool) {
    let os_release = fs::read_to_string("/etc/os-release").unwrap();
    let release = os_release
        .lines()
        .find_map(|line| line.strip_prefix("VERSION_ID="))
        .map(|id| id.trim_matches('"'));
    let (release, ls_version, ls_bound, find_version) = [
        (
            "24.04",
            "ls (GNU coreutils) 9.4",
            31,
            "find (GNU findutils) 4.9.0",
        ),
        (
            "26.04",
            "ls (uutils coreutils) 0.10.0",
            55,
            "find (GNU findutils) 4.10.0",
        ),
    ]
    .into_iter()
    .find(|(id, ..)| Some(*id) == release)
    .unwrap_or_else(|| {
        panic!("the listing command bounds need Ubuntu 24.04 or 26.04, found {release:?}")
    });
    let long_listing = release == "24.04";
    if !long_listing {
        eprintln!("Ubuntu {release}: the ls -l row applies only to Ubuntu 24.04");
    }
    check_kind_listing_version(fixture, release, ls, ls_version);
    check_kind_listing_version(fixture, release, find, find_version);
    (ls_bound, long_listing)
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn f80_nested_kernel_commands_get_kinds_within_call_bounds() {
    let ls = "/bin/ls";
    let find = "/usr/bin/find";
    let action = "model-kinds";
    let fixture = Fixture::new();
    let (ls_bound, long_listing) = check_kind_listing_commands(&fixture, ls, find);
    let parent = boot(&fixture, action);
    let directory = fixture.mount.join("kinds");
    let expected: Vec<_> = (0..128).map(|index| format!("kind{index:03}")).collect();
    let commands = [(0, ls, &[][..], ls_bound)]
        .into_iter()
        .chain(long_listing.then_some((1, ls, &["-l"][..], 1_060)))
        .chain([(2, find, &[".", "-type", "f"][..], 39)]);
    for (index, program, args, bound) in commands {
        let ready = format!("kinds-ready-{index}");
        let go = format!("kinds-go-{index}");
        let mut kind_cmd = user_command(UID, GID);
        kind_cmd
            .arg("/bin/sh")
            .args([
                "-c",
                "cd \"$1\" || exit 1; : > \"$2\"; while [ ! -f \"$3\" ]; do sleep 0.01; done; shift 3; exec \"$@\"",
                "kind-test",
            ])
            .arg(&directory)
            .arg(fixture.signals.join(&ready))
            .arg(fixture.signals.join(&go))
            .arg(program)
            .args(args)
            .env("LC_ALL", "C");
        let child = CapturedChild::spawn_in(fixture.root(), &mut kind_cmd, true, true);
        fixture.wait_for(&ready);
        let rpc_start = complete_lines(&trace(&fixture, action, "rpc")).len();
        let fuse_start = complete_lines(&trace(&fixture, action, "fuse")).len();
        fixture.mark(&go);
        let output = request_output(child);
        assert_success(&output);
        let stdout = String::from_utf8(output.stdout).unwrap();
        let mut names: Vec<_> = stdout
            .lines()
            .filter_map(|line| line.split_ascii_whitespace().last())
            .map(|name| name.trim_start_matches("./"))
            .filter(|name| name.starts_with("kind"))
            .collect();
        names.sort_unstable();
        assert_eq!(names, expected);
        let rpc = trace(&fixture, action, "rpc");
        let calls: Vec<_> = complete_lines(&rpc)
            .get(rpc_start..)
            .unwrap()
            .lines()
            .collect();
        assert_eq!(calls.iter().filter(|&&call| call == "1 65536").count(), 4);
        assert!(
            calls.len() <= bound,
            "{program:?} {args:?}: {} calls",
            calls.len()
        );
        if index == 1 {
            assert!(calls.iter().filter(|&&call| call == "1 132").count() >= 128);
        }
        let fuse = trace(&fixture, action, "fuse");
        let events = complete_lines(&fuse).get(fuse_start..).unwrap();
        assert!(!events.lines().any(|event| event.starts_with("request 44 ")));
        let mut listed: Vec<_> = events
            .lines()
            .filter_map(|event| {
                let mut fields = event.split_ascii_whitespace();
                if fields.next()? != "kind" {
                    return None;
                }
                fields.next()?;
                assert_eq!(fields.next(), Some("8"));
                fields.next()
            })
            .collect();
        listed.sort_unstable();
        assert_eq!(listed, expected);
        eprintln!("{program:?} {args:?}: {} logical calls", calls.len());
    }
    shutdown(&fixture, parent, action);
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn f87_kernel_listing_continues_after_one_lost_kind_request() {
    let action = "model-kind-loss";
    let fixture = Fixture::new();
    let parent = boot(&fixture, action);
    let expected: Vec<_> = (0..768)
        .map(|index| format!("entry-{index:04}-abcdefghijklmnopqrstuvwxyz"))
        .collect();
    assert_eq!(names(&fixture, &fixture.mount.join("many")), expected);
    let fuse = trace(&fixture, action, "fuse");
    let mut kinds = fuse.lines().filter_map(|line| {
        let mut fields = line.split_ascii_whitespace();
        if fields.next()? != "kind" {
            return None;
        }
        fields.next()?;
        let kind = fields.next()?;
        fields.next()?.starts_with("entry-").then_some(kind)
    });
    assert_eq!(kinds.next(), Some("0"));
    assert!(kinds.any(|kind| kind == "8"));
    assert!(
        trace(&fixture, action, "rpc")
            .lines()
            .filter(|&call| call == "1 65536")
            .count()
            > 1
    );
    shutdown(&fixture, parent, action);
}
