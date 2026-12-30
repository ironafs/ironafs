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
    start: Option<(AwakeInstant, BootInstant, (u64, u64, u64))>,
    last_empty: Option<AwakeInstant>,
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
    fn empty_received(&self, before: AwakeInstant) {
        let now = self.clock.awake().unwrap();
        let mut state = lock(&self.state);
        if !state.done
            && let Some((start, _, _)) = state.start
        {
            let gap = now
                .checked_duration_since(state.last_empty.unwrap_or(start))
                .unwrap();
            assert!(
                gap <= Duration::from_secs(1),
                "UDP empty receive gap: {gap:?}"
            );
            state.last_empty = Some(before);
        }
    }

    fn returned(&self, full_slice: bool) {
        let mut state = lock(&self.state);
        if state.done {
            return;
        }
        let now = self.clock.awake().unwrap();
        if state.start.is_none() {
            if !full_slice {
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
            // CPU snapshots enclose the awake interval, so observation work
            // cannot make the owner CPU figure an underestimate.
            let before = usage();
            let boot = self.clock.boot().unwrap();
            state.start = Some((self.clock.awake().unwrap(), boot, before));
            fs::write(self.signals.join("quiet-started"), b"").unwrap();
            return;
        }
        state.returns += 1;
        let (start, boot, before) = state.start.unwrap();
        let elapsed = now.checked_duration_since(start).unwrap();
        if elapsed < Duration::from_secs(60) {
            return;
        }
        let gap = now
            .checked_duration_since(state.last_empty.unwrap_or(start))
            .unwrap();
        assert!(
            gap <= Duration::from_secs(1),
            "UDP empty receive to window end: {gap:?}"
        );
        let end = usage();
        let boot_elapsed = self
            .clock
            .boot()
            .unwrap()
            .checked_duration_since(boot)
            .unwrap();
        let cpu = end.0 - before.0;
        let voluntary = end.1 - before.1;
        let preemptions = end.2 - before.2;
        println!(
            "quiet owner: awake {elapsed:?}, boot {boot_elapsed:?}, actual wait returns {}, CPU {cpu} ns, voluntary switches {voluntary}, involuntary switches {preemptions}",
            state.returns
        );
        assert!(
            elapsed <= Duration::from_millis(60_500),
            "late sample: {elapsed:?}"
        );
        assert!(
            boot_elapsed.abs_diff(elapsed) <= Duration::from_millis(250),
            "suspend: {boot_elapsed:?}, {elapsed:?}"
        );
        assert!(
            state.returns <= 241 && cpu <= 50_000_000,
            "quiet budget: {} returns, {cpu} ns CPU",
            state.returns
        );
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
        let before = self.meter.clock.awake().unwrap();
        let result = self.link.receive(bytes);
        if matches!(result, Io::WouldBlock) {
            self.meter.empty_received(before);
        }
        result
    }
    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()> {
        self.link.send(local, peer, bytes)
    }
    fn send_checked(
        &mut self,
        local: Local,
        peer: Peer,
        bytes: &[u8],
        endpoints: [Peer; 2],
        time: &mut dyn FnMut() -> Result<(), SendCutoff>,
    ) -> CheckedSend<Io<()>> {
        self.link.send_checked(local, peer, bytes, endpoints, time)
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
        self.meter
            .returned(result == Ok(WaitMount::TimedOut) && timeout_ms >= 249);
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
                    last_empty: None,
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
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        fixture.wait_until_mounted();
        let output = request_output(fixture.stat());
        assert!(output.status.success(), "{output:?}");
        let packets = peers.packet_count();
        fixture.mark("quiet-armed");
        for (name, bound) in [
            ("quiet-started", WITNESS_WAIT),
            ("quiet-measured", Duration::from_secs(90)),
        ] {
            assert!(
                poll_awake(bound, || {
                    if server.as_mut().unwrap().child.try_wait().unwrap().is_some() {
                        let output = output_for(server.take().unwrap(), WITNESS_WAIT);
                        panic!(
                            "quiet server ended before {name}: {}\nstdout:\n{}\nstderr:\n{}",
                            output.status,
                            String::from_utf8_lossy(&output.stdout),
                            String::from_utf8_lossy(&output.stderr)
                        );
                    }
                    fixture.signals.join(name).exists()
                }),
                "missing fixture signal {name}"
            );
        }
        assert_eq!(packets, peers.packet_count(), "traffic during quiet window");
        let output = request_output(fixture.stat());
        assert!(output.status.success(), "{output:?}");
        fixture.unmount(&[]);
        let output = output_for(server.take().unwrap(), WITNESS_WAIT);
        println!("{}", String::from_utf8_lossy(&output.stdout));
        assert!(output.status.success(), "{output:?}");
    }));
    if let Some(mut server) = server {
        let _ = server.child.kill();
        let _ = server.child.wait();
    }
    if is_mounted(&fixture.mount).unwrap() {
        fixture.outside_unmount();
    }
    if let Err(failure) = result {
        std::panic::resume_unwind(failure);
    }
}
