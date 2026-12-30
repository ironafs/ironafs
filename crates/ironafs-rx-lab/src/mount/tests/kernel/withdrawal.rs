// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The direct driver with a stand-in core and the actual nonblocking device opener.

use std::{
    net::UdpSocket,
    os::fd::AsFd as _,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use ironafs_fuse::driver::{IdleProbe, LoopStep, StopCause, serve_direct};
use ironafs_fuse::init::Negotiated;
use ironafs_os::{PollMount, poll_mount};

use crate::mount::linux::{open_fuse_nonblocking, with_mount};
use crate::mount::stop;

use super::*;

struct ReceiveGate {
    file: File,
    fixture: Fixture,
    init_accepted: AtomicBool,
    withdrawn: AtomicBool,
    readable: AtomicBool,
}

impl Device for ReceiveGate {
    fn receive(&self, out: &mut [u8]) -> io::Result<usize> {
        if !self.init_accepted.load(Ordering::Relaxed)
            || self.withdrawn.swap(true, Ordering::Relaxed)
        {
            return self.file.receive(out);
        }
        assert!(
            self.readable.swap(false, Ordering::Relaxed),
            "post-INIT receive without device readability from poll"
        );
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
        self.file.send(reply)
    }

    fn protocol_settled(&self, _: Negotiated) {
        self.init_accepted.store(true, Ordering::Relaxed);
        self.fixture.mark("init-accepted");
    }
}

#[test]
fn withdrawal_server() {
    if env::var(ACTION).as_deref() != Ok("withdrawal") {
        return;
    }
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
            });
            let signals = Fixture::paths();
            let mut core = Core::new();
            let poll_gate = gate.clone();
            core.idle_wait = Some(Box::new(move |probe| {
                if probe == IdleProbe::Empty && signals.signals.join("would-block").exists() {
                    signals.mark("returned-to-idle");
                }
                assert!(
                    poll_awake(INIT_WAIT, || {
                        match poll_mount(poll_device.as_fd(), udp.as_fd(), stop.as_fd(), None, 250)
                            .unwrap()
                        {
                            PollMount::Ready(roles) => {
                                if poll_gate.init_accepted.load(Ordering::Relaxed)
                                    && roles.device.readable
                                {
                                    poll_gate.readable.store(true, Ordering::Relaxed);
                                }
                                roles.device.readable
                                    || signals.signals.join("would-block").exists()
                                        && (roles.device.errors.hup || roles.device.errors.err)
                            }
                            PollMount::TimedOut { .. } | PollMount::Interrupted => false,
                        }
                    }),
                    "device never became ready after {probe:?}"
                );
                LoopStep::Continue
            }));
            let signals = Fixture::paths();
            core.before_answer = Box::new(move || signals.mark("answered-next"));
            let ended = serve_direct(gate.as_ref(), &mut core, BINDING).unwrap();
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

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn withdrawn_ready_request_returns_driver_to_idle_before_next_request() {
    let fixture = Fixture::new();
    let mut command = test_command("mount::tests::kernel::withdrawal::withdrawal_server");
    command.env(ACTION, "withdrawal").stdin(Stdio::null());
    let mut server = Some(fixture.spawn(&mut command, true, true));
    let mut first = None;
    let mut next = None;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        fixture.wait_for_server(&mut server, "init-accepted", WITNESS_WAIT);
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
        assert_client_failed(&retained_output(&mut next, WITNESS_WAIT));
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
