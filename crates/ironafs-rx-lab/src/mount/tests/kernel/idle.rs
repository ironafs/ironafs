// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Count actual returns at the real owner's two wait seams on a mounted device.

use std::{net::Ipv4Addr, os::fd::AsFd as _, sync::Mutex};

use ironafs_budget::{Account, PROCESS_BYTES};
use ironafs_client::{CheckedSend, Datagram, Io, Received, SendCutoff, WaitMount, WaitRead};
use ironafs_rx::{Peer, machine::Local};
use ironafs_test_support::lock;
use ironafs_time::{Clock, ClockError, Deadline, Stamp, Waited, WallTime, Watch};

use crate::{
    Link, MountLink, SystemRandom,
    model::VOLUME,
    mount::{
        WatchdogStorage, adapter,
        linux::{open_fuse_nonblocking, with_mount},
        serve_idle, stop,
    },
};

use super::{peers::Peers, *};

struct Sample {
    start: Option<(Stamp, (u64, u64, u64))>,
    end: Option<(Stamp, (u64, u64, u64))>,
    last_empty: Option<BootInstant>,
    received: usize,
    receive_errors: usize,
    sent: usize,
    returns: usize,
    done: bool,
}

struct Meter {
    clock: SystemClock,
    state: Mutex<Sample>,
    armed: Mutex<Option<AwakeInstant>>,
    signals: PathBuf,
}

impl Meter {
    fn empty_received(&self, before: BootInstant) {
        let now = self.clock.boot().unwrap();
        let mut state = lock(&self.state);
        if !state.done
            && let Some((start, _)) = state.start
        {
            let gap = now
                .checked_duration_since(state.last_empty.unwrap_or(start.boot))
                .unwrap();
            assert!(
                gap < Duration::from_secs(1),
                "UDP empty receive gap: {gap:?}"
            );
            self.complete(&mut state, now);
            state.last_empty = Some(before);
        }
    }

    // Bound the separation of the two readings even if sample() exhausted
    // its own retries. Three attempts suffice to reject an unmeasurable run.
    fn paired_sample(&self) -> Stamp {
        for _ in 0..3 {
            let before = self.clock.boot().unwrap();
            let stamp = self.sample().unwrap();
            let after = self.clock.boot().unwrap();
            if after.checked_duration_since(before).unwrap() <= Duration::from_millis(10) {
                return stamp;
            }
        }
        panic!("clock pair did not settle within 10 ms");
    }

    fn traffic(&self, received: usize, receive_errors: usize, sent: usize) {
        let mut state = lock(&self.state);
        if state.start.is_some() && !state.done {
            state.received += received;
            state.receive_errors += receive_errors;
            state.sent += sent;
        }
    }

    fn returned(&self, mount_timed_out: bool) {
        let mut state = lock(&self.state);
        if state.done || state.end.is_some() {
            return;
        }
        let now = self.clock.awake().unwrap();
        if state.start.is_none() {
            if !mount_timed_out {
                return;
            }
            let mut armed = lock(&self.armed);
            if armed.is_none() && self.signals.join("quiet-armed").exists() {
                *armed = Some(now);
            }
            if armed
                .is_none_or(|at| now.checked_duration_since(at).unwrap() < Duration::from_secs(3))
            {
                return;
            }
            // CPU snapshots enclose both paired samples and their observation work.
            let before = usage();
            state.start = Some((self.paired_sample(), before));
            fs::write(self.signals.join("quiet-started"), b"").unwrap();
            return;
        }
        state.returns += 1;
        let (start, _) = state.start.unwrap();
        let now = self.paired_sample();
        let elapsed = now.awake.checked_duration_since(start.awake).unwrap();
        if elapsed < Duration::from_secs(60) {
            return;
        }
        state.end = Some((now, usage()));
    }

    fn complete(&self, state: &mut Sample, received_at: BootInstant) {
        let Some((now, end)) = state.end else { return };
        let (start, before) = state.start.unwrap();
        let elapsed = now.awake.checked_duration_since(start.awake).unwrap();
        let drain_gap = received_at.checked_duration_since(now.boot).unwrap();
        assert!(
            drain_gap < Duration::from_secs(1),
            "terminating wake to empty receive: {drain_gap:?}"
        );
        let gap = now
            .boot
            .checked_duration_since(state.last_empty.unwrap_or(start.boot))
            .unwrap();
        assert!(
            gap < Duration::from_secs(1),
            "UDP empty receive to window end: {gap:?}"
        );
        let boot_elapsed = now.boot.checked_duration_since(start.boot).unwrap();
        let cpu = end.0 - before.0;
        let voluntary = end.1 - before.1;
        let preemptions = end.2 - before.2;
        let figures = format!(
            "quiet owner: awake {elapsed:?}, boot {boot_elapsed:?}, actual wait returns {}, CPU {cpu} ns, voluntary switches {voluntary}, involuntary switches {preemptions}\n",
            state.returns
        );
        assert!(
            boot_elapsed.abs_diff(elapsed) <= Duration::from_millis(250),
            "suspend: {boot_elapsed:?}, {elapsed:?}"
        );
        assert!(
            state.received == 0 && state.receive_errors == 0 && state.sent == 0,
            "quiet transport traffic: {} receives, {} receive errors, {} sends",
            state.received,
            state.receive_errors,
            state.sent
        );
        assert!(
            state.returns <= 241 && cpu <= 50_000_000,
            "quiet budget: {} returns, {cpu} ns CPU",
            state.returns
        );
        print!("{figures}");
        fs::write(self.signals.join("quiet-owner.log"), figures).unwrap();
        state.done = true;
        fs::write(self.signals.join("quiet-measured"), b"").unwrap();
    }
}

/// Only the calling owner thread, including short pauses, locks and faults.
fn usage() -> (u64, u64, u64) {
    let sched = fs::read_to_string("/proc/thread-self/schedstat").unwrap();
    let status = read_proc_status("thread-self").unwrap();
    let switches = |label| {
        status
            .lines()
            .find_map(|line| line.strip_prefix(label))
            .unwrap()
            .trim()
            .parse()
            .unwrap()
    };
    (
        sched.split_whitespace().next().unwrap().parse().unwrap(),
        switches("voluntary_ctxt_switches:"),
        switches("nonvoluntary_ctxt_switches:"),
    )
}

impl Clock for Meter {
    fn boot(&self) -> Result<BootInstant, ClockError> {
        self.clock.boot()
    }
    fn awake(&self) -> Result<AwakeInstant, ClockError> {
        self.clock.awake()
    }
    fn wall(&self) -> Result<WallTime, ClockError> {
        self.clock.wall()
    }
    fn sample(&self) -> Result<Stamp, ClockError> {
        self.clock.sample()
    }
    fn wait(&self, signal: &dyn Watch, deadline: &Deadline, cancel: &dyn Watch) -> Waited {
        let result = self.clock.wait(signal, deadline, cancel);
        self.returned(false);
        result
    }
}

struct MeasuredLink<'a> {
    link: MountLink<'a>,
    meter: &'a Meter,
}

impl Datagram for MeasuredLink<'_> {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        let before = self.meter.clock.boot().unwrap();
        let result = self.link.receive(bytes);
        if matches!(result, Io::WouldBlock) {
            self.meter.empty_received(before);
        }
        self.meter.traffic(
            usize::from(matches!(result, Io::Accepted(_))),
            usize::from(matches!(result, Io::Error(_))),
            0,
        );
        result
    }
    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()> {
        let result = self.link.send(local, peer, bytes);
        self.meter
            .traffic(0, 0, usize::from(matches!(result, Io::Accepted(()))));
        result
    }
    fn send_checked(
        &mut self,
        local: Local,
        peer: Peer,
        bytes: &[u8],
        endpoints: [Peer; 2],
        time: &mut dyn FnMut() -> Result<(), SendCutoff>,
    ) -> CheckedSend<Io<()>> {
        let result = self.link.send_checked(local, peer, bytes, endpoints, time);
        self.meter.traffic(
            0,
            0,
            usize::from(matches!(
                result,
                CheckedSend::Attempted {
                    result: Io::Accepted(()),
                    ..
                }
            )),
        );
        result
    }
    fn can_wait_read(&self) -> bool {
        self.link.can_wait_read()
    }
    fn wait_read(&mut self) -> Result<WaitRead, io::ErrorKind> {
        let result = self.link.wait_read();
        self.meter.returned(false);
        result
    }
    fn wait_mount(&mut self, timeout_ms: i64) -> Result<WaitMount, io::ErrorKind> {
        let result = self.link.wait_mount(timeout_ms);
        self.meter.returned(result == Ok(WaitMount::TimedOut));
        result
    }
}

#[test]
fn measured_server() {
    if env::var(ACTION).as_deref() != Ok("quiet-server") {
        return;
    }
    let fixture = Fixture::paths();
    let endpoints = fs::read_to_string(fixture.signals.join("peers")).unwrap();
    let (location, file) = endpoints.split_once('\n').unwrap();
    let location: std::net::SocketAddrV4 = location.parse().unwrap();
    let file: std::net::SocketAddrV4 = file.parse().unwrap();
    // This test-only composition runs as root without the two watcher threads.
    let result: io::Result<()> = with_mount(
        &fixture.mount,
        &fixture.outside,
        IDS,
        open_fuse_nonblocking,
        || Ok(()),
        |_, _, device| {
            let account = Account::new(PROCESS_BYTES);
            let watchdog = WatchdogStorage::new(&account).unwrap();
            let _stop_charge = stop::reserve_watch(&account).unwrap();
            let poll_device = device.try_clone()?;
            let (reader, _writer) = stop::channel()?;
            let meter = Meter {
                clock: SystemClock::polling(),
                state: Mutex::new(Sample {
                    start: None,
                    end: None,
                    last_empty: None,
                    received: 0,
                    receive_errors: 0,
                    sent: 0,
                    returns: 0,
                    done: false,
                }),
                armed: Mutex::new(None),
                signals: fixture.signals.clone(),
            };
            let times = crate::mount::RunTimes::new(&meter, crate::mount::RunMode::Lab)?;
            let handoff = meter.sample().unwrap();
            let limit = crate::mount::limit::ProcessLimit {
                times,
                clock: meter,
                handoff,
                mode: crate::mount::RunMode::Lab,
                cutoff: std::process::abort,
            };
            limit.check();
            let guarded = crate::mount::limit::TimedDevice {
                device,
                limit: &limit,
            };
            let link = MeasuredLink {
                link: MountLink::new(
                    Link::bind(Ipv4Addr::LOCALHOST, crate::CALLBACK_PORT).unwrap(),
                    poll_device.as_fd(),
                    &reader,
                )?,
                meter: &limit.clock,
            };
            let cell = ironafs_config::CellName::new(b"test.invalid").unwrap();
            serve_idle(
                guarded,
                crate::mount::HELPER_INTERVAL,
                &watchdog,
                |device| {
                    adapter::with_owner(link, &cell, &limit.clock, &SystemRandom, |owner| {
                        let send_limit = ironafs_client::SendLimit::new(
                            location,
                            file,
                            times.mark().instant(),
                            times.end().instant(),
                            handoff,
                            &limit,
                        )
                        .unwrap();
                        let owner = owner
                            .with_send_limit(send_limit)
                            .with_idle_service(reader.watch())
                            .unwrap();
                        let (mut owner, storage) = adapter::prepare(owner, &account).unwrap();
                        let files = [*file.ip()];
                        let config =
                            adapter::config(UID, VOLUME.as_bytes(), *location.ip(), &files, true);
                        let runner =
                            adapter::start(&mut owner, config, None, &SystemRandom).unwrap();
                        let ended = adapter::run_idle_prepared(
                            device,
                            runner,
                            |link| link.link.close(),
                            storage,
                        );
                        limit.check();
                        Ok(ended)
                    })
                    .unwrap()
                    .map_err(Into::into)
                },
            )
        },
    );
    result.unwrap();
}

#[test]
#[ignore = "requires a quiet Linux runner, loopback UDP, and private mount and PID namespaces"]
fn mount_lab_quiet_minute_stays_within_idle_budget() {
    let fixture = Fixture::new();
    let peers = Peers::start();
    // Use the real adapter and owner with wait observers confined to this test.
    fs::write(fixture.signals.join("peers"), peers.endpoints().join("\n")).unwrap();
    let mut command = test_command("mount::tests::kernel::idle::measured_server");
    command.env(ACTION, "quiet-server").stdin(Stdio::null());
    let mut server = Some(fixture.spawn(&mut command, true, true));
    let mut request = None;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        fixture.wait_until_mounted();
        request = Some(fixture.stat());
        let output = retained_output(&mut request, REQUEST_WAIT);
        assert!(output.status.success(), "{output:?}");
        let packets = peers.packet_count();
        fixture.mark("quiet-armed");
        for (name, bound) in [
            ("quiet-started", WITNESS_WAIT),
            ("quiet-measured", Duration::from_secs(90)),
        ] {
            fixture.wait_for_server(&mut server, name, bound);
        }
        assert_eq!(packets, peers.packet_count(), "traffic during quiet window");
        request = Some(fixture.stat());
        let output = retained_output(&mut request, REQUEST_WAIT);
        assert!(output.status.success(), "{output:?}");
        fixture.unmount(&[]);
        let output = retained_output(&mut server, WITNESS_WAIT);
        println!("{}", String::from_utf8_lossy(&output.stdout));
        assert!(output.status.success(), "{output:?}");
    }));
    fixture.cleanup([server, request]);
    if let Err(failure) = result {
        std::panic::resume_unwind(failure);
    }
}
