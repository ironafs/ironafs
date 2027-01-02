// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Process tests against a stand-in core and scripted device.

use std::{
    collections::VecDeque,
    env,
    fs::{self, File, OpenOptions},
    io::{self, Read as _, Seek as _, SeekFrom, Write},
    path::{Path, PathBuf},
    process::{Child, ExitStatus, Output, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

use ironafs_fuse::driver::{Device, Direct, DirectCore, HandleKind, Held, Settled};
use ironafs_test_support::{Flag, SeededClock, lock};
use ironafs_time::{BootDeadline, Clock, ClockKind};
use ironafs_vfs::{
    Attestation, CallerCap, Completion, ContextId, Cookie, CredentialGeneration, DirectoryEntry,
    EntryName, Envelope, HandleCap, HandleId, IgnoredExtensions, Ingress, Listing, Mint, Name,
    NodeId, Reply, RequestId, VfsError,
};

use super::{WatchdogStorage, adapter::BINDING, helper::Serving, serve_prepared};
use ironafs_fuse::driver::{
    IdleProbe, LoopStep, StopCause, Stopped, serve_direct, serve_direct_blocking,
};

pub(super) mod callback_trace;

// The kernel cases pass a descriptor, which ironafs-os offers with glibc only.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub(super) mod kernel;

#[expect(
    clippy::disallowed_types,
    reason = "rule 7: re-exec exercises process exits"
)]
type Command = std::process::Command;

pub(super) const UID: u32 = 12_345;
const GID: u32 = 23_456;
const CASE: &str = "IRONAFS_MOUNT_PROCESS_CASE";
const HOLD_DIR: &str = "IRONAFS_MOUNT_HOLD_DIR";
const HOLD_CHILD: &str = "IRONAFS_MOUNT_HOLD_CHILD";
const HOLD_POLLS: &str = "IRONAFS_MOUNT_HOLD_POLLS";
const INTERVAL: Duration = Duration::from_millis(200);

struct Core {
    clock: SeededClock,
    end_after_answer: bool,
    answered: bool,
    overreported: bool,
    before_answer: Box<dyn FnMut()>,
    stop_at_check: Option<StopCause>,
    on_stop: fn(StopCause),
    idle_wait: Option<Box<dyn FnMut(IdleProbe) -> LoopStep>>,
    hold_close: Option<Duration>,
}

impl Core {
    fn new() -> Self {
        Self {
            clock: SeededClock::from_seed(1),
            end_after_answer: false,
            answered: false,
            overreported: false,
            before_answer: Box::new(|| {}),
            stop_at_check: None,
            on_stop: |_| {},
            idle_wait: None,
            hold_close: None,
        }
    }
}

impl DirectCore for Core {
    fn root(&self) -> NodeId {
        NodeId(1)
    }

    fn arrive(&mut self, request: RequestId) -> Result<Ingress, VfsError> {
        Ok(Ingress {
            request,
            arrival: self.clock.sample().unwrap(),
            cancel: Arc::new(Flag::default()),
        })
    }

    fn attest(&mut self, who: Attestation) -> Result<CallerCap, VfsError> {
        if !matches!(who, Attestation::FuseUid { uid: UID }) {
            return Err(VfsError::Access);
        }
        Ok(Mint::new().caller(BINDING, ContextId(1), CredentialGeneration(1), 1))
    }

    fn answer(&mut self, _envelope: Envelope, request: Direct<'_>) -> Completion {
        (self.before_answer)();
        self.answered = true;
        let outcome = match request {
            Direct::OpenDirectory { .. } => Ok(Reply::DirectoryOpened(Mint::new().handle(
                BINDING,
                HandleId(1),
                1,
            ))),
            Direct::ReadDirectory { .. } => Ok(Reply::Listing(
                Listing::new(
                    vec![DirectoryEntry {
                        name: EntryName::Name(Name::new(b"entry").unwrap()),
                        display: 2,
                        kind: None,
                        next: Cookie(65_537),
                    }],
                    false,
                )
                .unwrap(),
            )),
            _ => Err(VfsError::NotFound),
        };
        Completion {
            outcome,
            ignored_extensions: IgnoredExtensions::new([]).unwrap(),
        }
    }

    fn check(&mut self, _held: Held) -> Result<Option<VfsError>, StopCause> {
        self.stop_at_check.map_or(Ok(None), Err)
    }

    fn settle(&mut self, reply: Settled) {
        // This scripted core reserves no listing positions. A reported
        // directory entry therefore asks it to stop.
        self.overreported = matches!(reply, Settled::Accepted { entries } if entries > 0);
    }

    fn forget(&mut self, _node: NodeId, _count: u64) {}

    fn release(
        &mut self,
        _kind: HandleKind,
        _node: NodeId,
        _handle: &HandleCap,
    ) -> Result<(), VfsError> {
        Ok(())
    }

    fn end(&mut self) -> LoopStep {
        if self.overreported {
            LoopStep::Stop(StopCause::DriverFailure)
        } else if self.end_after_answer && self.answered {
            LoopStep::Stop(StopCause::OwnerRefusal)
        } else {
            LoopStep::Continue
        }
    }

    fn idle(&mut self, probe: IdleProbe) -> LoopStep {
        if let Some(wait) = &mut self.idle_wait {
            return wait(probe);
        }
        if self.hold_close.is_some() && probe == IdleProbe::Empty {
            thread::sleep(2 * INTERVAL);
            LoopStep::Stop(StopCause::Signal)
        } else {
            LoopStep::Continue
        }
    }

    fn stop(&mut self, cause: StopCause) -> Stopped {
        if let Some(hold) = self.hold_close {
            closing_witness();
            thread::sleep(hold);
        }
        (self.on_stop)(cause);
        Stopped {
            cause,
            closing_clean: true,
            error: None,
        }
    }
}

#[derive(Default)]
struct Script {
    frames: Mutex<VecDeque<io::Result<Vec<u8>>>>,
    send_delay: Duration,
    send_short: bool,
    idle: Duration,
    major_only: bool,
    receives: Mutex<usize>,
    writes: Mutex<Vec<(u64, i32)>>,
    expected: Vec<(u64, i32)>,
    drop_delay: Duration,
}

impl Drop for Script {
    fn drop(&mut self) {
        assert_eq!(*lock(&self.writes), self.expected);
        writeln!(io::stdout().lock(), "entered device drop").unwrap();
        thread::sleep(self.drop_delay);
        writeln!(io::stdout().lock(), "device dropped").unwrap();
    }
}

impl Device for Script {
    fn receive(&self, out: &mut [u8]) -> io::Result<usize> {
        let mut receives = lock(&self.receives);
        if *receives >= 2 {
            thread::sleep(self.idle);
        }
        *receives += 1;
        let bytes = lock(&self.frames)
            .pop_front()
            .transpose()?
            .unwrap_or_default();
        out[..bytes.len()].copy_from_slice(&bytes);
        Ok(bytes.len())
    }

    fn send(&self, reply: &[u8]) -> io::Result<usize> {
        if self.major_only {
            assert_eq!(
                reply,
                [20, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 0]
            );
            writeln!(io::stdout().lock(), "sent major-only INIT reply")?;
        }
        let key = u64::from_le_bytes(reply[8..16].try_into().unwrap());
        if key != 1 {
            thread::sleep(self.send_delay);
        }
        let status = i32::from_le_bytes(reply[4..8].try_into().unwrap());
        lock(&self.writes).push((key, status));
        Ok(reply.len() - usize::from(self.send_short))
    }
}

fn frame(opcode: u32, unique: u64, body: &[u8]) -> Vec<u8> {
    frame_for(opcode, unique, 1, UID, body)
}

pub(super) fn frame_for(opcode: u32, unique: u64, node: u64, uid: u32, body: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(u32::try_from(40 + body.len()).unwrap().to_le_bytes());
    bytes.extend(opcode.to_le_bytes());
    bytes.extend(unique.to_le_bytes());
    bytes.extend(node.to_le_bytes());
    bytes.extend(uid.to_le_bytes());
    bytes.extend(GID.to_le_bytes());
    bytes.extend([0; 8]);
    bytes.extend(body);
    bytes
}

pub(super) fn init(major: u32, minor: u32) -> Vec<u8> {
    frame(26, 1, &[major, minor, 0, 0].map(u32::to_le_bytes).concat())
}

fn lookup(unique: u64) -> Vec<u8> {
    frame(1, unique, b"missing\0")
}

pub(super) fn closing_witness() {
    writeln!(io::stdout().lock(), "entered idle closing").unwrap();
}

#[test]
fn process_case() {
    let Ok(case) = env::var(CASE) else { return };
    if let Some(mode) = case.strip_prefix("idle-closing-") {
        super::adapter::hold_idle_closing(mode);
    } else {
        run_process_case(&case);
    }
}

fn run_process_case(case: &str) {
    let mut core = Core::new();
    core.on_stop = |cause| writeln!(io::stdout().lock(), "owner stopped: {cause:?}").unwrap();
    let mut frames = VecDeque::from([Ok(init(7, 23))]);
    let mut device = Script::default();
    let mut interval = INTERVAL;
    let mut expected = vec![(1, 0)];
    match case {
        "eof" => {}
        "start-hangs" => expected.clear(),
        "enodev" => frames.push_back(Err(io::Error::from_raw_os_error(19))),
        "receive-error" => frames.push_back(Err(io::ErrorKind::PermissionDenied.into())),
        "destroy" => {
            frames.extend([Ok(frame(38, 2, &[])), Ok(lookup(3))]);
            expected.push((2, 0));
        }
        "init-refused" => {
            frames = VecDeque::from([Ok(init(7, 22)), Ok(lookup(3))]);
            expected = vec![(1, -71)];
        }
        "short-write" => {
            device.send_short = true;
            frames.push_back(Ok(lookup(3)));
        }
        "core-stop" => {
            core.end_after_answer = true;
            frames.extend([Ok(lookup(2)), Ok(lookup(3))]);
            expected.push((2, -2));
        }
        "page-overreported" => {
            let read = [
                &1_u64.to_le_bytes()[..],
                &[0; 8],
                &280_u32.to_le_bytes(),
                &[0; 20],
            ]
            .concat();
            frames.extend([
                Ok(frame(27, 2, &[0; 8])),
                Ok(frame(28, 3, &read)),
                Ok(lookup(4)),
            ]);
            expected.extend([(2, 0), (3, 0)]);
        }
        "write-hangs" => {
            frames.push_back(Ok(lookup(2)));
            expected.push((2, -2));
            device.send_delay = Duration::from_secs(3);
        }
        "close-hangs" => core.hold_close = Some(Duration::from_secs(3)),
        "idle-closing" => {
            core.hold_close = Some(Duration::from_secs(3));
            frames.push_back(Err(io::ErrorKind::WouldBlock.into()));
        }
        "no-init" => {
            frames.clear();
            expected.clear();
            device.idle = Duration::from_secs(3);
            *lock(&device.receives) = 2;
        }
        "major-retry" => {
            frames = VecDeque::from([Ok(frame(26, 1, &8_u32.to_le_bytes()))]);
            device.major_only = true;
            device.idle = Duration::from_secs(3);
            *lock(&device.receives) = 1;
        }
        "fresh-close" => {
            interval = Duration::from_secs(1);
            frames.push_back(Ok(lookup(2)));
            core.end_after_answer = true;
            device.send_delay = Duration::from_millis(650);
            core.hold_close = Some(device.send_delay);
            expected.push((2, -2));
        }
        "closing-budget" => {
            interval = Duration::from_secs(1);
            frames.push_back(Ok(lookup(2)));
            core.stop_at_check = Some(StopCause::OwnerRefusal);
            device.send_delay = Duration::from_millis(650);
            device.drop_delay = device.send_delay;
            expected.push((2, -116));
        }
        "idle" => {
            device.idle = 2 * INTERVAL;
            frames.extend([
                Ok(lookup(2)),
                Ok(frame(2, 3, &1_u64.to_le_bytes())),
                Ok(frame(42, 4, &[0; 8])),
                Ok(frame(36, 5, &2_u64.to_le_bytes())),
                Ok(lookup(6)),
            ]);
            expected.extend([(2, -2), (6, -2)]);
        }
        _ => panic!("unknown process case"),
    }
    *lock(&device.frames) = frames;
    device.expected = expected;
    run_script(case, device, core, interval);
}

fn run_script(case: &str, device: Script, mut core: Core, interval: Duration) -> ! {
    let account = ironafs_budget::Account::new(ironafs_budget::PROCESS_BYTES);
    let watchdog = WatchdogStorage::new(&account).unwrap();
    if case == "idle-closing" {
        super::serve_idle(device, interval, &watchdog, |device| {
            Ok(serve_direct(device, &mut core, BINDING)?)
        });
    }
    serve_prepared(device, interval, &watchdog, Serving::Blocking, |device| {
        if case == "start-hangs" {
            thread::sleep(Duration::from_secs(3));
        }
        Ok(serve_direct_blocking(device, &mut core, BINDING)?)
    });
}

pub(super) fn test_command(name: &str) -> Command {
    let mut command = Command::new(env::current_exe().unwrap());
    command.args(["--exact", name, "--nocapture"]);
    command
}

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

fn next_scratch_path(dir: &Path, label: &str, seq: &AtomicU64) -> PathBuf {
    let id = seq.fetch_add(1, Ordering::Relaxed);
    dir.join(format!(
        "ironafs-rx-lab-{label}-{}-{id}",
        std::process::id()
    ))
}

pub(super) struct TempDir(pub(super) PathBuf);

impl TempDir {
    pub(super) fn new(label: &str) -> Self {
        let mut builder = fs::DirBuilder::new();
        builder.recursive(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt as _;
            builder.mode(0o700);
        }
        let base = env::temp_dir();
        loop {
            let path = next_scratch_path(&base, label, &SCRATCH_SEQ);
            match builder.create(&path) {
                Ok(()) => {
                    let dir = Self(path);
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt as _;
                        fs::set_permissions(&dir.0, fs::Permissions::from_mode(0o700)).unwrap();
                    }
                    return dir;
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!("create scratch dir {}: {error}", path.display()),
            }
        }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct CaptureFile {
    file: File,
    path: PathBuf,
}

impl CaptureFile {
    fn create_in(dir: &Path, label: &str, seq: &AtomicU64) -> Self {
        let mut options = OpenOptions::new();
        options.read(true).write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        loop {
            let path = next_scratch_path(dir, label, seq);
            match options.open(&path) {
                Ok(file) => return Self { file, path },
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!("create capture file {}: {error}", path.display()),
            }
        }
    }

    fn read_all(&mut self) -> Vec<u8> {
        self.file.seek(SeekFrom::Start(0)).unwrap();
        let mut bytes = Vec::new();
        self.file.read_to_end(&mut bytes).unwrap();
        bytes
    }
}

/// Child process whose stdout and stderr are captured into temporary files so a
/// held descendant cannot block output collection waiting for pipe EOF.
pub(super) struct CapturedChild {
    pub(super) child: Child,
    stdout: Option<CaptureFile>,
    stderr: Option<CaptureFile>,
}

impl Drop for CapturedChild {
    fn drop(&mut self) {
        if let Some(file) = self.stdout.take() {
            let _ = fs::remove_file(file.path);
        }
        if let Some(file) = self.stderr.take() {
            let _ = fs::remove_file(file.path);
        }
    }
}

impl CapturedChild {
    pub(super) fn spawn_stderr_in(dir: &Path, command: &mut Command) -> Self {
        Self::spawn_in(dir, command, false, true)
    }

    pub(super) fn spawn_in(
        dir: &Path,
        command: &mut Command,
        capture_stdout: bool,
        capture_stderr: bool,
    ) -> Self {
        let stdout = capture_stdout.then(|| {
            let file = CaptureFile::create_in(dir, "stdout", &SCRATCH_SEQ);
            command.stdout(Stdio::from(file.file.try_clone().unwrap()));
            file
        });
        let stderr = capture_stderr.then(|| {
            let file = CaptureFile::create_in(dir, "stderr", &SCRATCH_SEQ);
            command.stderr(Stdio::from(file.file.try_clone().unwrap()));
            file
        });
        let child = command.spawn().unwrap();
        Self {
            child,
            stdout,
            stderr,
        }
    }

    fn finish(mut self, status: ExitStatus) -> Output {
        let stdout = self
            .stdout
            .as_mut()
            .map_or_else(Vec::new, CaptureFile::read_all);
        let stderr = self
            .stderr
            .as_mut()
            .map_or_else(Vec::new, CaptureFile::read_all);
        Output {
            status,
            stdout,
            stderr,
        }
    }
}

/// Proves timely detach from the fixture's own observation: observes the
/// mount state first, then reads the boot clock afterwards and requires the
/// mount to be absent with a clean boot sample strictly before `end`.
pub(super) fn verify_detached_before_end(
    observe_mounted: impl FnOnce() -> io::Result<bool>,
    clock: &dyn Clock,
    end: BootDeadline,
) -> Result<(), String> {
    let mounted =
        observe_mounted().map_err(|error| format!("mount table observation failed: {error}"))?;
    let sample = clock
        .sample()
        .map_err(|error| format!("post-observation boot clock sample failed: {error}"))?;
    if mounted {
        return Err("mount still present after parent exit".into());
    }
    if sample.doubt.boot != 0 {
        return Err("boot clock became doubtful after mount observation".into());
    }
    if end.has_passed(sample.boot) {
        return Err(format!(
            "detach was not observed before the run end (boot={}ns, end={}ns)",
            sample.boot.as_nanos(),
            end.instant().as_nanos(),
        ));
    }
    Ok(())
}

/// Validates stderr from a cut-off timed parent: accepts only startup warnings,
/// an optional unreaped serving child, and the required cut-off line, refusing
/// missing timely-detach proof, clock/wait/kill failures, or any other unreaped
/// process.
pub(super) fn validate_cut_off_diagnostic(diagnostic: &str) -> Result<(), String> {
    let mut saw_cut_off = false;
    for line in diagnostic.lines() {
        if line == "mount failed: cut off" {
            saw_cut_off = true;
        } else if line == "warning: the contents shown by this lab mount are not authenticated"
            || line.starts_with("using real servers: ")
        {
        } else if let Some(rest) = line.strip_prefix("unreaped process left for fixture: ") {
            if !rest.starts_with("serving child (pid ") {
                return Err(format!(
                    "unexpected unreaped process in cutoff diagnostic: {diagnostic}"
                ));
            }
        } else {
            return Err(format!(
                "unexpected line {line:?} in cutoff diagnostic: {diagnostic}"
            ));
        }
    }
    if !saw_cut_off || !diagnostic.ends_with('\n') {
        return Err(format!("missing cut off line: {diagnostic}"));
    }
    Ok(())
}

#[track_caller]
pub(super) fn bounded_output(child: CapturedChild) -> Output {
    let mut polls = 0..2_000;
    bounded_output_while(child, || polls.next().is_some())
}

#[track_caller]
fn bounded_output_while(mut child: CapturedChild, mut may_wait: impl FnMut() -> bool) -> Output {
    while may_wait() {
        if let Some(status) = child.child.try_wait().unwrap() {
            return child.finish(status);
        }
        thread::sleep(Duration::from_millis(5));
    }
    let _ = child.child.kill();
    panic!("child did not end");
}

fn wait_for_witness(path: &Path, polls: usize, step: Duration) -> io::Result<()> {
    for _ in 0..polls {
        if path.exists() {
            return Ok(());
        }
        thread::sleep(step);
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        format!("missing witness: {}", path.display()),
    ))
}

#[derive(Debug, PartialEq, Eq)]
enum HeldGrandchildError {
    MiddleFailed { stderr: String },
    MissingAlive,
    WaitedForGrandchild,
    MissingRelease,
    RemoveDir(String),
}

fn run_held_grandchild_check(
    dir: &Path,
    grandchild_case: &str,
    capture_stdout: bool,
    capture_stderr: bool,
    witness_polls: usize,
) -> Result<Output, HeldGrandchildError> {
    let mut command = test_command("mount::tests::hold_case");
    command
        .env(CASE, "held-grandchild")
        .env(HOLD_DIR, dir)
        .env(HOLD_CHILD, grandchild_case)
        .env(HOLD_POLLS, witness_polls.to_string());
    let child = if !capture_stdout && capture_stderr {
        command.stdout(Stdio::null());
        CapturedChild::spawn_stderr_in(dir, &mut command)
    } else {
        CapturedChild::spawn_in(dir, &mut command, capture_stdout, capture_stderr)
    };
    let output = bounded_output(child);
    let grandchild_alive = dir.join("alive").exists();
    let grandchild_exited = dir.join("exited").exists();
    let _ = fs::write(dir.join("stop"), b"");
    if !output.status.success() {
        return Err(HeldGrandchildError::MiddleFailed {
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    if !grandchild_alive {
        return Err(HeldGrandchildError::MissingAlive);
    }
    if grandchild_exited {
        return Err(HeldGrandchildError::WaitedForGrandchild);
    }
    wait_for_witness(
        &dir.join("exited"),
        witness_polls,
        Duration::from_millis(10),
    )
    .map_err(|_| HeldGrandchildError::MissingRelease)?;
    fs::remove_dir_all(dir).map_err(|error| HeldGrandchildError::RemoveDir(error.to_string()))?;
    Ok(output)
}

fn run(case: &str) -> Output {
    test_case_output("mount::tests::process_case", CASE, case)
}

pub(super) fn test_case_output(test: &str, variable: &str, value: &str) -> Output {
    let mut command = test_command(test);
    command.env(variable, value);
    bounded_output(CapturedChild::spawn_in(
        &env::temp_dir(),
        &mut command,
        true,
        true,
    ))
}

#[test]
fn hold_case() {
    let Ok(case) = env::var(CASE) else { return };
    match case.as_str() {
        "sleep-hold" | "missing-release" => {
            let dir = PathBuf::from(env::var_os(HOLD_DIR).unwrap());
            fs::write(dir.join("alive"), b"").unwrap();
            let stop = dir.join("stop");
            for _ in 0..160 {
                if stop.exists() {
                    break;
                }
                thread::sleep(Duration::from_millis(25));
            }
            if case == "sleep-hold" {
                fs::write(dir.join("exited"), b"").unwrap();
            }
            std::process::exit(0);
        }
        "missing-alive" => {
            std::process::exit(0);
        }
        "held-grandchild" => {
            let dir = PathBuf::from(env::var_os(HOLD_DIR).unwrap());
            let grandchild_case = env::var(HOLD_CHILD).unwrap_or_else(|_| "sleep-hold".to_owned());
            let polls = env::var(HOLD_POLLS)
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(200);
            let _grandchild = test_command("mount::tests::hold_case")
                .env(CASE, grandchild_case)
                .env(HOLD_DIR, &dir)
                .stdin(Stdio::null())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit())
                .spawn()
                .unwrap();
            wait_for_witness(&dir.join("alive"), polls, Duration::from_millis(10))
                .expect("held grandchild did not write alive witness before middle process exit");
            writeln!(io::stdout().lock(), "parent stdout").unwrap();
            writeln!(io::stderr().lock(), "parent stderr").unwrap();
            std::process::exit(0);
        }
        _ => {}
    }
}

#[test]
fn captured_parent_does_not_block_on_held_grandchild_stdio() {
    let dir = TempDir::new("hold");
    let dir = &dir.0;
    let output = run_held_grandchild_check(dir, "sleep-hold", true, true, 200).unwrap();
    assert!(!dir.exists());
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("parent stdout\n"),
        "{output:?}"
    );
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("parent stderr\n"),
        "{output:?}"
    );
}

#[test]
fn captured_stderr_only_does_not_block_on_held_grandchild_stdio() {
    let dir = TempDir::new("hold-stderr");
    let dir = &dir.0;
    let output = run_held_grandchild_check(dir, "sleep-hold", false, true, 200).unwrap();
    assert!(!dir.exists());
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("parent stderr\n"),
        "{output:?}"
    );
}

#[test]
fn held_grandchild_test_fails_without_alive_or_release_witness() {
    let dir = TempDir::new("missing-alive");
    let dir = &dir.0;
    let missing_alive = run_held_grandchild_check(dir, "missing-alive", true, true, 20);
    let alive_written = dir.join("alive").exists();
    let kept = dir.exists();
    let _ = fs::remove_dir_all(dir);
    assert!(
        matches!(
            &missing_alive,
            Err(HeldGrandchildError::MiddleFailed { stderr })
                if stderr.contains("held grandchild did not write alive witness before middle process exit")
        ),
        "missing-alive must fail specifically on startup witness: {missing_alive:?}"
    );
    assert!(
        !alive_written,
        "missing-alive grandchild must not have written alive witness"
    );
    assert!(kept, "directory must not be removed without witnesses");

    let dir = TempDir::new("missing-release");
    let dir = &dir.0;
    let missing_release = run_held_grandchild_check(dir, "missing-release", true, true, 20);
    let startup_worked = dir.join("alive").exists();
    let release_written = dir.join("exited").exists();
    let kept = dir.exists();
    let _ = fs::remove_dir_all(dir);
    assert!(
        startup_worked,
        "missing-release must reach startup before failing on release witness"
    );
    assert!(
        !release_written,
        "missing-release grandchild must not have written release witness"
    );
    assert_eq!(
        missing_release,
        Err(HeldGrandchildError::MissingRelease),
        "missing-release must fail specifically on the missing release witness"
    );
    assert!(kept, "directory must not be removed before release witness");
}

#[test]
fn verify_detached_before_end_reads_boot_clock_after_mount_observation() {
    let clock = SeededClock::from_seed(11);
    let end = BootDeadline::after(clock.boot().unwrap(), Duration::from_secs(10)).unwrap();

    // Absent mount with clean boot reading after observation passes.
    verify_detached_before_end(|| Ok(false), &clock, end).unwrap();

    // Still-mounted target fails even before the run end.
    let err = verify_detached_before_end(|| Ok(true), &clock, end).unwrap_err();
    assert!(err.contains("mount still present"), "{err}");

    // Boot time crossing end DURING mount observation fails (clock is read AFTER observation).
    let clock_crossing = SeededClock::from_seed(12);
    let end_crossing =
        BootDeadline::after(clock_crossing.boot().unwrap(), Duration::from_secs(10)).unwrap();
    let err = verify_detached_before_end(
        || {
            clock_crossing.advance(Duration::from_secs(10)).unwrap();
            Ok(false)
        },
        &clock_crossing,
        end_crossing,
    )
    .unwrap_err();
    assert!(err.contains("not observed before the run end"), "{err}");

    // Doubtful boot clock after observation fails.
    let clock_doubt = SeededClock::from_seed(13);
    let end_doubt =
        BootDeadline::after(clock_doubt.boot().unwrap(), Duration::from_secs(10)).unwrap();
    let _ = clock_doubt.sample().unwrap();
    let err = verify_detached_before_end(
        || {
            clock_doubt
                .regress(ClockKind::Boot, Duration::from_nanos(1))
                .unwrap();
            Ok(false)
        },
        &clock_doubt,
        end_doubt,
    )
    .unwrap_err();
    assert!(err.contains("boot clock became doubtful"), "{err}");

    // Failing boot clock after observation fails.
    let clock_fail = SeededClock::from_seed(14);
    let end_fail =
        BootDeadline::after(clock_fail.boot().unwrap(), Duration::from_secs(10)).unwrap();
    let err = verify_detached_before_end(
        || {
            clock_fail.set_failing(ClockKind::Boot, true);
            Ok(false)
        },
        &clock_fail,
        end_fail,
    )
    .unwrap_err();
    assert!(err.contains("boot clock sample failed"), "{err}");
}

#[test]
fn capture_file_lives_in_target_dir_and_skips_preexisting_names() {
    let dir = TempDir::new("collision");
    let dir = &dir.0;
    let seq = AtomicU64::new(0);
    let pid = std::process::id();
    let mut stale = Vec::new();
    for offset in 0..4 {
        let path = dir.join(format!("ironafs-rx-lab-stdout-{pid}-{offset}"));
        fs::write(&path, b"stale").unwrap();
        stale.push(path);
    }

    let file = CaptureFile::create_in(dir, "stdout", &seq);
    assert_eq!(
        file.path,
        dir.join(format!("ironafs-rx-lab-stdout-{pid}-4"))
    );
    assert_eq!(file.path.parent(), Some(dir.as_path()));
    for path in &stale {
        assert_eq!(fs::read(path).unwrap(), b"stale");
    }
    let _ = fs::remove_file(&file.path);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn cut_off_diagnostic_accepts_unreaped_serving_child_and_rejects_unreaped_command() {
    validate_cut_off_diagnostic("mount failed: cut off\n").unwrap();
    validate_cut_off_diagnostic(
        "warning: the contents shown by this lab mount are not authenticated\nunreaped process left for fixture: serving child (pid 1001)\nmount failed: cut off\n",
    )
    .unwrap();
    validate_cut_off_diagnostic(
        "unreaped process left for fixture: serving child (pid 1001)\nmount failed: cut off\n",
    )
    .unwrap();
    for bad in [
        "unreaped process left for fixture: umount --force --lazy (pid 2001)\nmount failed: cut off\n",
        "detach is unconfirmed: /tmp/mount\nmount failed: cut off\n",
        "detach refused and is unconfirmed: /tmp/mount\nmount failed: cut off\n",
        "detach timed out\nmount failed: cut off\n",
        "detach was not proved before the run end\nmount failed: cut off\n",
        "detach was not proved before the run end\nunreaped process left for fixture: serving child (pid 1001)\nmount failed: cut off\n",
        "clock sample failed during detach\nunreaped process left for fixture: serving child (pid 1001)\nmount failed: cut off\n",
        "clock sample failed during detach\ndetach was not proved before the run end\nunreaped process left for fixture: serving child (pid 1001)\nmount failed: cut off\n",
        "detach failed\nmount failed: cut off\n",
        "unreaped process left for fixture: serving child (pid 1001)\n",
    ] {
        assert!(
            validate_cut_off_diagnostic(bad).is_err(),
            "should reject: {bad}"
        );
    }
}

#[track_caller]
fn assert_process(scenario: &str, code: i32, cause: Option<StopCause>) {
    let output = run(scenario);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(code), "{scenario}: {stderr}");
    let trace = String::from_utf8_lossy(&output.stdout);
    if let Some(cause) = cause {
        assert_stop_before_drop(&trace, cause);
        assert!(trace.ends_with("device dropped\n"), "{scenario}: {trace}");
    } else {
        assert!(
            !trace.contains("entered device drop"),
            "{scenario}: {trace}"
        );
    }
}

#[track_caller]
fn assert_stop_before_drop(trace: &str, cause: StopCause) {
    assert_eq!(trace.matches("owner stopped: ").count(), 1, "{trace}");
    assert_eq!(trace.matches("entered device drop\n").count(), 1, "{trace}");
    assert!(
        trace.contains(&format!("owner stopped: {cause:?}\nentered device drop\n")),
        "{trace}"
    );
}

#[test]
fn blocking_process_closes_the_owner_and_reports_the_outcome() {
    for (case, code, cause) in [
        ("eof", 0, StopCause::DeviceEnd),
        ("enodev", 0, StopCause::DeviceEnd),
        ("destroy", 0, StopCause::Destroy),
        ("init-refused", 1, StopCause::RefusedInit),
        ("short-write", 1, StopCause::UnacceptedWrite),
        ("receive-error", 1, StopCause::ReceiveError),
        ("core-stop", 1, StopCause::OwnerRefusal),
        ("page-overreported", 1, StopCause::DriverFailure),
    ] {
        assert_process(case, code, Some(cause));
    }
}

#[test]
fn helper_ends_what_hangs() {
    for case in ["start-hangs", "write-hangs", "close-hangs", "no-init"] {
        assert_process(case, 124, None);
    }
    assert_process("fresh-close", 1, Some(StopCause::OwnerRefusal));
}

#[test]
fn closing_budget_covers_owed_write_and_device_close() {
    let output = run("closing-budget");
    assert_eq!(output.status.code(), Some(124), "{output:?}");
    let trace = String::from_utf8_lossy(&output.stdout);
    assert_stop_before_drop(&trace, StopCause::OwnerRefusal);
    assert!(trace.ends_with("entered device drop\n"), "{trace}");
}

#[test]
fn f97f_child_success_requires_a_clean_device_end_and_accepted_writes() {
    use ironafs_fuse::driver::DirectEnded;

    for (cause, may_succeed) in [
        (StopCause::DeviceEnd, true),
        (StopCause::Destroy, true),
        (StopCause::ReceiveError, false),
        (StopCause::RefusedInit, false),
        (StopCause::UnacceptedWrite, false),
        (StopCause::OwnerRefusal, false),
        (StopCause::DriverFailure, false),
        (StopCause::Signal, false),
        (StopCause::WaitFailure, false),
        (StopCause::ClockFailed, false),
        (StopCause::CountExhausted, false),
        (StopCause::PeriodExhausted, false),
        (StopCause::NetworkExhausted, false),
        (StopCause::Rebind, false),
    ] {
        for closing_clean in [false, true] {
            for writes_accepted in [false, true] {
                let ended = DirectEnded {
                    offered: None,
                    negotiated: None,
                    stopped: Stopped {
                        cause,
                        closing_clean,
                        error: None,
                    },
                    writes_accepted,
                    error: None,
                };
                assert_eq!(
                    super::direct_exit(ended).is_ok(),
                    may_succeed && closing_clean && writes_accepted,
                    "{cause:?}, clean {closing_clean}, accepted {writes_accepted}",
                );
            }
        }
    }
}

#[test]
fn f97b_helper_rests_then_bounds_held_idle_closing() {
    for case in [
        "idle-closing-one",
        "idle-closing-two",
        "idle-closing-fresh",
        "idle-closing",
    ] {
        let output = run(case);
        assert_eq!(output.status.code(), Some(124), "{case}: {output:?}");
        assert!(
            output.stdout.ends_with(b"entered idle closing\n"),
            "{case}: {output:?}"
        );
    }
}

#[test]
fn helper_rests_while_idle() {
    assert_process("idle", 0, Some(StopCause::DeviceEnd));
}

#[test]
fn helper_stays_armed_after_major_only_init_reply() {
    let output = run("major-retry");
    let trace = String::from_utf8_lossy(&output.stdout);
    assert!(trace.contains("sent major-only INIT reply\n"), "{output:?}");
    assert_eq!(output.status.code(), Some(124), "{output:?}");
    assert!(!trace.contains("device dropped\n"), "{output:?}");
}
