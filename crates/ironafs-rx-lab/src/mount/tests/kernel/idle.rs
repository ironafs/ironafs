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
    fn returned(&self) {
        let mut state = lock(&self.state);
        if state.done {
            return;
        }
        let now = self.clock.awake().unwrap();
        if state.start.is_none() {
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
    let status = fs::read_to_string("/proc/thread-self/status").unwrap();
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
        self.returned();
        result
    }
}

struct MeasuredLink<'a> {
    link: MountLink<'a>,
    meter: &'a Meter,
}

impl Datagram for MeasuredLink<'_> {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        self.link.receive(bytes)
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
        self.meter.returned();
        result
    }
    fn wait_mount(&mut self, timeout_ms: i64) -> Result<WaitMount, io::ErrorKind> {
        let result = self.link.wait_mount(timeout_ms);
        self.meter.returned();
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
    let result: io::Result<()> = with_mount(
        &fixture.mount,
        &fixture.outside,
        IDS,
        open_fuse_nonblocking,
        || Ok(()),
        |_, _, device| {
            let account = Account::new(PROCESS_BYTES);
            let watchdog = WatchdogStorage::new(&account).unwrap();
            let poll_device = device.try_clone()?;
            let (reader, _writer) = stop::channel()?;
            let meter = Meter {
                clock: SystemClock::polling(),
                state: Mutex::new(Sample {
                    start: None,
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
                clock: SystemClock::polling(),
                handoff,
                mode: crate::mount::RunMode::Lab,
                cutoff: std::process::abort,
            };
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
                meter: &meter,
            };
            let cell = ironafs_config::CellName::new(b"test.invalid").unwrap();
            serve_idle(
                guarded,
                crate::mount::HELPER_INTERVAL,
                &watchdog,
                |device| {
                    adapter::with_owner(link, &cell, &meter, &SystemRandom, |owner| {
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
                        Ok(adapter::run_idle_prepared(
                            device,
                            runner,
                            |link| link.link.close(),
                            storage,
                        ))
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
    let server = fixture.spawn(&mut command, true, true);
    fixture.wait_until_mounted();
    let output = request_output(fixture.stat());
    assert!(output.status.success(), "{output:?}");
    fixture.mark("quiet-armed");
    fixture.wait_for("quiet-started");
    let packets = peers.packet_count();
    fixture.wait_for_signal("quiet-measured", Duration::from_secs(90));
    assert_eq!(packets, peers.packet_count(), "traffic during quiet window");
    let output = request_output(fixture.stat());
    assert!(output.status.success(), "{output:?}");
    fixture.unmount(&[]);
    let output = output_for(server, WITNESS_WAIT);
    println!("{}", String::from_utf8_lossy(&output.stdout));
    assert!(output.status.success(), "{output:?}");
}
