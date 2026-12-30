// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Process tests against a stand-in core and scripted device.

use std::{
    collections::VecDeque,
    env,
    io::{self, Write},
    process::{Child, Output, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use ironafs_fuse::driver::{Device, Direct, DirectCore, HandleKind, Held, Settled};
use ironafs_test_support::{Flag, SeededClock, lock};
use ironafs_time::Clock as _;
use ironafs_vfs::{
    Attestation, CallerCap, Completion, ContextId, Cookie, CredentialGeneration, DirectoryEntry,
    EntryName, Envelope, HandleCap, HandleId, IgnoredExtensions, Ingress, Listing, Mint, Name,
    NodeId, Reply, RequestId, VfsError,
};

use super::{adapter::BINDING, serve};
use ironafs_fuse::driver::{
    IdleProbe, LoopStep, StopCause, Stopped, serve_direct, serve_direct_blocking,
};

mod callback_trace;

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
const INTERVAL: Duration = Duration::from_millis(200);

struct Core {
    clock: SeededClock,
    end_after_answer: bool,
    answered: bool,
    overreported: bool,
    before_answer: Box<dyn FnMut()>,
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
        Ok(None)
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
        if self.overreported || (self.end_after_answer && self.answered) {
            LoopStep::Stop(StopCause::OwnerRefusal)
        } else {
            LoopStep::Continue
        }
    }

    fn idle(&mut self, probe: IdleProbe) -> LoopStep {
        if self.hold_close.is_some() && probe == IdleProbe::Empty {
            thread::sleep(2 * INTERVAL);
            LoopStep::Stop(StopCause::Signal)
        } else {
            LoopStep::Continue
        }
    }

    fn stop(&mut self, cause: StopCause) -> Stopped {
        if let Some(hold) = self.hold_close {
            writeln!(io::stdout().lock(), "entered idle closing").unwrap();
            thread::sleep(hold);
        }
        Stopped {
            cause,
            closing_clean: true,
            error: None,
        }
    }
}

struct Script {
    frames: Mutex<VecDeque<io::Result<Vec<u8>>>>,
    send_delay: Duration,
    send_short: bool,
    idle: Duration,
    major_only: bool,
    receives: Mutex<usize>,
    writes: Arc<Mutex<Vec<(u64, i32)>>>,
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

#[test]
fn process_case() {
    let Ok(case) = env::var(CASE) else { return };
    let mut core = Core::new();
    let mut frames = VecDeque::from([Ok(init(7, 23))]);
    let mut device = Script {
        frames: Mutex::default(),
        send_delay: Duration::ZERO,
        send_short: false,
        idle: Duration::ZERO,
        major_only: false,
        receives: Mutex::default(),
        writes: Arc::default(),
    };
    let mut closing = Duration::ZERO;
    let mut interval = INTERVAL;
    let mut expected = vec![(1, 0)];
    match case.as_str() {
        "eof" => {}
        "start-refused" | "start-hangs" => expected.clear(),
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
        "close-hangs" => closing = Duration::from_secs(3),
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
            closing = device.send_delay;
            expected.push((2, -2));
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
    run_script(&case, device, &mut core, interval, closing, &expected);
}

fn run_script(
    case: &str,
    device: Script,
    core: &mut Core,
    interval: Duration,
    closing: Duration,
    expected: &[(u64, i32)],
) -> ! {
    let writes = device.writes.clone();
    if case == "idle-closing" {
        let account = ironafs_budget::Account::new(ironafs_budget::PROCESS_BYTES);
        let watchdog = super::WatchdogStorage::new(&account).unwrap();
        super::serve_idle(device, interval, &watchdog, |device| {
            Ok(serve_direct(device, core, BINDING)?)
        });
    }
    serve(
        device,
        interval,
        core,
        |core, device| {
            if case == "start-refused" {
                return Err(io::Error::from(io::ErrorKind::TimedOut).into());
            }
            if case == "start-hangs" {
                thread::sleep(Duration::from_secs(3));
            }
            Ok(serve_direct_blocking(device, core, BINDING)?)
        },
        |_| {
            thread::sleep(closing);
            assert_eq!(lock(&writes).as_slice(), expected);
            writeln!(io::stdout().lock(), "owner closed").unwrap();
        },
    );
}

pub(super) fn test_command(name: &str) -> Command {
    let mut command = Command::new(env::current_exe().unwrap());
    command.args(["--exact", name, "--nocapture"]);
    command
}

#[track_caller]
pub(super) fn bounded_output(child: Child) -> Output {
    let mut polls = 0..2_000;
    bounded_output_while(child, || polls.next().is_some())
}

#[track_caller]
fn bounded_output_while(mut child: Child, mut may_wait: impl FnMut() -> bool) -> Output {
    while may_wait() {
        if child.try_wait().unwrap().is_some() {
            return child.wait_with_output().unwrap();
        }
        thread::sleep(Duration::from_millis(5));
    }
    let _ = child.kill();
    panic!("child did not end");
}

fn run(case: &str) -> Output {
    bounded_output(
        test_command("mount::tests::process_case")
            .env(CASE, case)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    )
}

#[track_caller]
fn assert_process(case: &str, code: i32, closed: bool) {
    let output = run(case);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(code), "{case}: {stderr}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).contains("owner closed\n"),
        closed,
        "{case}"
    );
}

#[test]
fn owner_closed_after_loop() {
    for case in ["eof", "enodev", "destroy", "core-stop", "page-overreported"] {
        assert_process(case, 0, true);
    }
    for case in [
        "init-refused",
        "short-write",
        "receive-error",
        "start-refused",
    ] {
        assert_process(case, 1, true);
    }
}

#[test]
fn helper_ends_what_hangs() {
    for case in ["start-hangs", "write-hangs", "close-hangs", "no-init"] {
        assert_process(case, 124, false);
    }
    assert_process("fresh-close", 0, true);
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
                };
                assert_eq!(
                    super::idle_exit(ended).is_ok(),
                    may_succeed && closing_clean && writes_accepted,
                    "{cause:?}, clean {closing_clean}, accepted {writes_accepted}",
                );
            }
        }
    }
}

#[test]
fn f97b_helper_rests_then_bounds_held_idle_closing() {
    let output = run("idle-closing");
    assert_eq!(output.status.code(), Some(124));
    assert!(String::from_utf8_lossy(&output.stdout).contains("entered idle closing\n"));
}

#[test]
fn helper_rests_while_idle() {
    assert_process("idle", 0, true);
}

#[test]
fn helper_stays_armed_after_major_only_init_reply() {
    let output = run("major-retry");
    let trace = String::from_utf8_lossy(&output.stdout);
    assert!(trace.contains("sent major-only INIT reply\n"), "{output:?}");
    assert_eq!(output.status.code(), Some(124), "{output:?}");
    assert!(!trace.contains("owner closed\n"), "{output:?}");
}
