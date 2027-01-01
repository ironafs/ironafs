// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Device withdrawal with the actual nonblocking opener and both core fixtures.

use std::{
    net::UdpSocket,
    os::fd::AsFd as _,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use ironafs_client::{MountEvents, WaitMount};
use ironafs_fuse::driver::{DirectEnded, IdleProbe, LoopStep, StopCause, serve_direct};
use ironafs_fuse::init::Negotiated;
use ironafs_os::{PollMount, poll_mount};
use ironafs_test_support::lock;

use crate::mount::linux::{open_fuse_nonblocking, with_mount};
use crate::mount::stop;

use super::*;

const START_AND_WARMUP_ROUTES: [u32; 4] = [527, 533, 527, 533];

struct ReceiveGate {
    file: File,
    fixture: Fixture,
    init_accepted: AtomicBool,
    withdrawn: AtomicBool,
    readable: AtomicBool,
    kept: bool,
    route_calls: Mutex<Vec<u32>>,
}

impl Device for ReceiveGate {
    fn receive(&self, out: &mut [u8]) -> io::Result<usize> {
        if !self.init_accepted.load(Ordering::Relaxed) {
            return self.file.receive(out);
        }
        if self.kept && !self.fixture.signals.join("warmed").exists() {
            self.readable.store(false, Ordering::Relaxed);
            return self.file.receive(out);
        }
        if self.withdrawn.swap(true, Ordering::Relaxed) {
            return self.file.receive(out);
        }
        assert!(
            self.readable.swap(false, Ordering::Relaxed),
            "post-INIT receive without device readability from poll"
        );
        if self.kept {
            assert_eq!(
                *lock(&self.route_calls),
                START_AND_WARMUP_ROUTES,
                "route calls before withdrawal"
            );
        }
        self.fixture.mark("ready-before-read");
        self.fixture.wait_for("request-reaped");
        let result = self.file.receive(out);
        assert!(
            result
                .as_ref()
                .is_err_and(|err| err.kind() == io::ErrorKind::WouldBlock),
            "withdrawal not observed (a frame, including INTERRUPT, is not WouldBlock): {result:?}"
        );
        self.fixture.mark("would-block");
        result
    }

    fn send(&self, reply: &[u8]) -> io::Result<usize> {
        let written = self.file.send(reply)?;
        if self.kept && self.fixture.signals.join("would-block").exists() {
            self.fixture.mark("answered-next");
        }
        Ok(written)
    }

    fn protocol_settled(&self, _: Negotiated) {
        self.init_accepted.store(true, Ordering::Relaxed);
        self.fixture.mark("init-accepted");
    }
}

#[test]
fn withdrawal_server() {
    let kept = match env::var(ACTION).as_deref() {
        Ok("withdrawal") => false,
        Ok("withdrawal-routes") => true,
        _ => return,
    };
    let fixture = Fixture::paths();
    with_mount(
        &fixture.mount,
        &fixture.outside,
        IDS,
        open_fuse_nonblocking,
        || Ok(()),
        |_, _, file| {
            let poll_device = file.try_clone()?;
            let udp = UdpSocket::bind((std::net::Ipv4Addr::LOCALHOST, 0))?;
            let (stop, _writer) = stop::channel()?;
            let gate = Arc::new(ReceiveGate {
                file,
                fixture: Fixture::paths(),
                init_accepted: AtomicBool::new(false),
                withdrawn: AtomicBool::new(false),
                readable: AtomicBool::new(false),
                kept,
                route_calls: Mutex::default(),
            });
            let poll_gate = gate.clone();
            let mut poll = move |timeout_ms: i64| -> io::Result<WaitMount> {
                if kept && poll_gate.fixture.signals.join("would-block").exists() {
                    poll_gate.fixture.mark("returned-to-idle");
                }
                Ok(
                    match poll_mount(
                        poll_device.as_fd(),
                        udp.as_fd(),
                        stop.as_fd(),
                        None,
                        timeout_ms,
                    )
                    .map_err(io::Error::other)?
                    {
                        PollMount::Ready(roles) => {
                            let device = MountEvents {
                                readable: roles.device.readable,
                                error: roles.device.errors.err,
                                hangup: roles.device.errors.hup,
                                invalid: roles.device.errors.nval,
                            };
                            if poll_gate.init_accepted.load(Ordering::Relaxed) && device.readable {
                                poll_gate.readable.store(true, Ordering::Relaxed);
                            }
                            WaitMount::Ready {
                                device,
                                udp: MountEvents::default(),
                                stop_byte: false,
                            }
                        }
                        PollMount::TimedOut { .. } => WaitMount::TimedOut,
                        PollMount::Interrupted => WaitMount::Interrupted,
                    },
                )
            };
            let ended = if kept {
                let ended = crate::mount::adapter::serve_kernel_trial(
                    gate.as_ref(),
                    &gate.route_calls,
                    &mut poll,
                );
                assert_eq!(
                    *lock(&gate.route_calls),
                    START_AND_WARMUP_ROUTES,
                    "the request after withdrawal made fresh route calls"
                );
                ended
            } else {
                serve_withdrawal_model(gate.as_ref(), poll)
            };
            assert!(
                matches!(
                    ended.stopped.cause,
                    StopCause::Destroy | StopCause::DeviceEnd
                ) && ended.stopped.closing_clean
                    && ended.writes_accepted,
                "{ended:?}"
            );
            Ok(())
        },
    )
    .unwrap();
}

fn serve_withdrawal_model(
    gate: &ReceiveGate,
    mut poll: impl FnMut(i64) -> io::Result<WaitMount> + 'static,
) -> DirectEnded {
    let mut core = Core::new();
    let signals = Fixture::paths();
    core.idle_wait = Some(Box::new(move |probe| {
        if probe == IdleProbe::Empty && signals.signals.join("would-block").exists() {
            signals.mark("returned-to-idle");
        }
        assert!(
            poll_awake(INIT_WAIT, || match poll(250).unwrap() {
                WaitMount::Ready { device, .. } => {
                    device.readable
                        || signals.signals.join("would-block").exists()
                            && (device.hangup || device.error)
                }
                _ => false,
            }),
            "device never became ready after {probe:?}"
        );
        LoopStep::Continue
    }));
    let signals = Fixture::paths();
    core.before_answer = Box::new(move || signals.mark("answered-next"));
    serve_direct(gate, &mut core, BINDING).unwrap()
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn withdrawn_ready_request_returns_driver_to_idle_before_next_request() {
    check_withdrawal("withdrawal", false);
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn kept_routes_serve_the_request_after_a_withdrawn_device_read() {
    check_withdrawal("withdrawal-routes", true);
}

fn check_withdrawal(action: &str, kept: bool) {
    let fixture = Fixture::new();
    let mut command = test_command("mount::tests::kernel::withdrawal::withdrawal_server");
    command.env(ACTION, action).stdin(Stdio::null());
    let mut server = Some(fixture.spawn(&mut command, true, true));
    let mut first = None;
    let mut next = None;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        fixture.wait_for_server(&mut server, "init-accepted", WITNESS_WAIT);
        if kept {
            let output = request_output(fixture.stat());
            assert!(output.status.success(), "{output:?}");
            fixture.mark("warmed");
        }
        first = Some(fixture.stat());
        fixture.wait_for_server(&mut server, "ready-before-read", WITNESS_WAIT);
        let signal = send_signal(&fixture, first.as_ref().unwrap().child.id(), "-KILL", true);
        assert!(signal.status.success(), "{signal:?}");
        let output = retained_output(&mut first, WITNESS_WAIT);
        assert_eq!(output.status.signal(), Some(9), "{output:?}");
        fixture.mark("request-reaped");
        fixture.wait_for_server(&mut server, "would-block", WITNESS_WAIT);
        fixture.wait_for_server(&mut server, "returned-to-idle", WITNESS_WAIT);
        assert!(!fixture.signals.join("answered-next").exists());
        next = Some(fixture.stat());
        let output = retained_output(&mut next, WITNESS_WAIT);
        if kept {
            assert!(output.status.success(), "{output:?}");
        } else {
            assert_client_failed(&output);
        }
        fixture.wait_for_server(&mut server, "answered-next", WITNESS_WAIT);
        fixture.outside_unmount();
        let output = retained_output(&mut server, WITNESS_WAIT);
        assert!(output.status.success(), "{output:?}");
    }));
    fixture.cleanup([server, first, next]);
    if let Err(failure) = result {
        std::panic::resume_unwind(failure);
    }
}
