// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The readiness-to-receive race on a nonblocking kernel device.

use std::{
    net::UdpSocket,
    os::fd::AsFd as _,
    sync::atomic::{AtomicUsize, Ordering},
};

use ironafs_fuse::driver::{IdleProbe, LoopStep, StopCause, serve_direct};
use ironafs_os::{PollMount, poll_mount};

use crate::mount::linux::{open_fuse_nonblocking, with_mount};

use super::*;

struct ReceiveGate {
    file: File,
    fixture: Fixture,
    receives: AtomicUsize,
}

impl Device for ReceiveGate {
    fn receive(&self, out: &mut [u8]) -> io::Result<usize> {
        let attempt = self.receives.fetch_add(1, Ordering::Relaxed) + 1;
        if attempt != 2 {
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
        let result = self.file.send(reply);
        if self.receives.load(Ordering::Relaxed) == 1 {
            assert_eq!(result.as_ref().ok(), Some(&reply.len()), "INIT: {result:?}");
            self.fixture.mark("init-accepted");
        }
        result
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
            let (stop, _writer) = io::pipe()?;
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
                                    || roles.device.errors.hup
                                    || roles.device.errors.err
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
                    receives: AtomicUsize::new(0),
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
fn withdrawn_ready_request_returns_to_owner_before_next_request() {
    let fixture = Fixture::new();
    let mut command = test_command("mount::tests::kernel::withdrawal::withdrawal_server");
    command.env(ACTION, "withdrawal").stdin(Stdio::null());
    let server = fixture.spawn(&mut command, true, true);
    fixture.wait_for("init-accepted");
    let first = fixture.stat();
    fixture.wait_for("ready-before-read");
    let signal = send_signal(&fixture, first.child.id(), "-KILL", true);
    assert!(signal.status.success(), "{signal:?}");
    let first = output_for(first, WITNESS_WAIT);
    assert_eq!(first.status.signal(), Some(9), "{first:?}");
    fixture.mark("request-reaped");
    fixture.wait_for("would-block");
    fixture.wait_for("returned-to-idle");
    assert!(!fixture.signals.join("answered-next").exists());
    let next = output_for(fixture.stat(), WITNESS_WAIT);
    assert_client_failed(&next);
    fixture.wait_for("answered-next");
    fixture.outside_unmount();
    let server = output_for(server, WITNESS_WAIT);
    assert!(server.status.success(), "{server:?}");
}
