// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The direct driver with a stand-in core and the actual nonblocking device opener.

use std::{
    net::UdpSocket,
    os::fd::AsFd as _,
    sync::atomic::{AtomicBool, Ordering},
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
}

impl Device for ReceiveGate {
    fn receive(&self, out: &mut [u8]) -> io::Result<usize> {
        if !self.init_accepted.load(Ordering::Relaxed)
            || self.withdrawn.swap(true, Ordering::Relaxed)
        {
            return self.file.receive(out);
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
            let signals = Fixture::paths();
            let mut core = Core::new();
            core.idle_wait = Some(Box::new(move |probe| {
                if probe == IdleProbe::Empty {
                    signals.mark("returned-to-idle");
                }
                assert!(
                    poll_awake(INIT_WAIT, || {
                        match poll_mount(poll_device.as_fd(), udp.as_fd(), stop.as_fd(), None, 250)
                            .unwrap()
                        {
                            PollMount::Ready(roles) => {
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
            let ended = serve_direct(
                &ReceiveGate {
                    file,
                    fixture: Fixture::paths(),
                    init_accepted: AtomicBool::new(false),
                    withdrawn: AtomicBool::new(false),
                },
                &mut core,
                BINDING,
            )
            .unwrap();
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
        fixture.wait_for("init-accepted");
        first = Some(fixture.stat());
        fixture.wait_for("ready-before-read");
        let signal = send_signal(&fixture, first.as_ref().unwrap().child.id(), "-KILL", true);
        assert!(signal.status.success(), "{signal:?}");
        assert!(poll_awake(WITNESS_WAIT, || first
            .as_mut()
            .unwrap()
            .child
            .try_wait()
            .unwrap()
            .is_some()));
        let output = output_for(first.take().unwrap(), WITNESS_WAIT);
        assert_eq!(output.status.signal(), Some(9), "{output:?}");
        fixture.mark("request-reaped");
        fixture.wait_for("would-block");
        fixture.wait_for("returned-to-idle");
        assert!(!fixture.signals.join("answered-next").exists());
        next = Some(fixture.stat());
        assert!(poll_awake(WITNESS_WAIT, || next
            .as_mut()
            .unwrap()
            .child
            .try_wait()
            .unwrap()
            .is_some()));
        assert_client_failed(&output_for(next.take().unwrap(), WITNESS_WAIT));
        fixture.wait_for("answered-next");
        fixture.outside_unmount();
        assert!(poll_awake(WITNESS_WAIT, || server
            .as_mut()
            .unwrap()
            .child
            .try_wait()
            .unwrap()
            .is_some()));
        let output = output_for(server.take().unwrap(), WITNESS_WAIT);
        assert!(output.status.success(), "{output:?}");
    }));
    for child in server
        .iter_mut()
        .chain(first.iter_mut())
        .chain(next.iter_mut())
    {
        let _ = child.child.kill();
    }
    for mut child in server.into_iter().chain(first).chain(next) {
        let _ = child.child.wait();
    }
    if is_mounted(&fixture.mount).unwrap() {
        fixture.outside_unmount();
    }
    if let Err(failure) = result {
        std::panic::resume_unwind(failure);
    }
}
