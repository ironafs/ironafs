// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Native Linux poll evidence. Unix stream pairs stand in for the device
//! and network-change source. The timed tests require a closed container.

use std::io::{Read, Write};
use std::net::UdpSocket;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::thread;
use std::time::Duration;

use super::super::poll_mount;
use crate::clock::OsClock;
use crate::linux_clock::read_clock;
use crate::poll_mount::{PollMount, PollMountError, PollMountFlags};

#[test]
fn closed_stop_reports_hangup() {
    let (device, _device_peer) = UnixStream::pair().unwrap();
    let (udp, _udp_peer) = UnixStream::pair().unwrap();
    let (stop, stop_peer) = UnixStream::pair().unwrap();
    drop(stop_peer);
    let result = poll_mount(device.as_fd(), udp.as_fd(), stop.as_fd(), None, 250).unwrap();
    let PollMount::Ready(roles) = result else {
        panic!("expected a stop hangup, got {result:?}");
    };
    assert!(roles.stop.errors.hup, "{roles:?}");
    assert!(!roles.stop.errors.err, "{roles:?}");
    assert_eq!(roles.device, PollMountFlags::default());
    assert_eq!(roles.udp, PollMountFlags::default());
    assert_eq!(roles.network_change, None);
}

#[test]
fn native_wrapper_refuses_out_of_range_intervals() {
    let (device, udp) = UnixStream::pair().unwrap();
    let (stop, _peer) = UnixStream::pair().unwrap();
    for timeout in [0, -1, 251, i64::MAX] {
        assert!(matches!(
            poll_mount(device.as_fd(), udp.as_fd(), stop.as_fd(), None, timeout),
            Err(PollMountError::InvalidTimeout { timeout_ms }) if timeout_ms == timeout
        ));
    }
}

/// Connected peers for the four roles. The device and network-input
/// pairs are test fixtures, and only UDP uses a loopback port.
struct Channels {
    device: (UnixStream, UnixStream),
    udp: (UdpSocket, UdpSocket),
    stop: (UnixStream, UnixStream),
    network: (UnixStream, UnixStream),
}

impl Channels {
    fn new() -> Self {
        let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        sender.connect(udp.local_addr().unwrap()).unwrap();
        udp.set_nonblocking(true).unwrap();
        let pair = || {
            let (reader, writer) = UnixStream::pair().unwrap();
            reader.set_nonblocking(true).unwrap();
            writer.set_nonblocking(true).unwrap();
            (reader, writer)
        };
        Self {
            device: pair(),
            udp: (udp, sender),
            stop: pair(),
            network: pair(),
        }
    }

    fn wait(&self, timeout: i64) -> PollMount {
        poll_mount(
            self.device.0.as_fd(),
            self.udp.0.as_fd(),
            self.stop.0.as_fd(),
            Some(self.network.0.as_fd()),
            timeout,
        )
        .unwrap()
    }

    fn send(&self, [device, udp, stop, network]: [bool; 4]) {
        for (ready, mut writer) in [
            (device, &self.device.1),
            (stop, &self.stop.1),
            (network, &self.network.1),
        ] {
            if ready {
                writer.write_all(b"x").unwrap();
            }
        }
        if udp {
            assert_eq!(self.udp.1.send(b"x").unwrap(), 1);
        }
    }

    #[track_caller]
    fn assert_ready(&self, result: PollMount, expected: [bool; 4]) {
        let PollMount::Ready(roles) = result else {
            panic!("expected readiness {expected:?}, got {result:?}");
        };
        let events = [
            roles.device,
            roles.udp,
            roles.stop,
            roles.network_change.unwrap(),
        ];
        assert_eq!(events.map(|flags| flags.readable), expected);
        for flags in events {
            assert_eq!(flags.errors, crate::PollFlags::default());
        }
        let [device, udp, stop, network] = expected;
        let mut byte = [0];
        for (ready, mut reader) in [
            (device, &self.device.0),
            (stop, &self.stop.0),
            (network, &self.network.0),
        ] {
            if ready {
                reader.read_exact(&mut byte).unwrap();
                assert_eq!(byte, *b"x");
            }
        }
        if udp {
            assert_eq!(self.udp.0.recv(&mut byte).unwrap(), 1);
            assert_eq!(byte, *b"x");
        }
    }
}

fn now() -> [u64; 2] {
    [
        read_clock(OsClock::Boot).unwrap(),
        read_clock(OsClock::Awake).unwrap(),
    ]
}

fn elapsed([boot_start, awake_start]: [u64; 2]) -> [u64; 2] {
    let [boot, awake] = now();
    [boot - boot_start, awake - awake_start]
}

#[test]
#[ignore = "requires a closed Linux container with loopback"]
fn closed_container_wakes_for_each_role_and_all_ready() {
    for ready in [
        [true, false, false, false],
        [false, true, false, false],
        [false, false, true, false],
        [false, false, false, true],
        [true; 4],
    ] {
        let channels = Channels::new();
        let timeout = 250;
        let (result, [boot_ns, awake_ns]) = if ready == [true; 4] {
            channels.send(ready);
            let start = now();
            (channels.wait(timeout), elapsed(start))
        } else {
            thread::scope(|scope| {
                scope.spawn(|| {
                    thread::sleep(Duration::from_millis(10));
                    channels.send(ready);
                });
                let start = now();
                (channels.wait(timeout), elapsed(start))
            })
        };
        println!("{ready:?}: requested {timeout} ms, boot {boot_ns} ns, awake {awake_ns} ns");
        channels.assert_ready(result, ready);
    }
}

/// The first field of schedstat is this test thread's CPU runtime in ns.
fn cpu_runtime_ns() -> u64 {
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

#[test]
#[ignore = "requires a quiet closed Linux container with loopback and procfs"]
fn closed_container_idle_waits_measure_waits_and_thread_cpu() {
    let seconds = match std::env::var("IRONAFS_POLL_MOUNT_IDLE_SECONDS") {
        Ok(value) => value.parse::<u64>().unwrap(),
        Err(std::env::VarError::NotPresent) => 5,
        Err(error) => panic!("{error}"),
    };
    assert!(matches!(seconds, 5 | 60));
    let channels = Channels::new();
    let timeout = 250;
    let requested_ns = u64::try_from(timeout).unwrap() * 1_000_000;
    let mut wakes = 0;
    let mut samples = Vec::new();
    let cpu_start = cpu_runtime_ns();
    let start = now();
    let mut total = [0, 0];
    while total[1] < seconds * 1_000_000_000 {
        let wait_start = now();
        let result = channels.wait(timeout);
        let [boot_ns, awake_ns] = elapsed(wait_start);
        assert_eq!(
            result,
            PollMount::TimedOut {
                network_change: Some(PollMountFlags::default())
            }
        );
        assert!(
            boot_ns >= requested_ns,
            "idle poll returned after {boot_ns} ns"
        );
        samples.push([boot_ns, awake_ns]);
        wakes += 1;
        total = elapsed(start);
    }
    let cpu_ns = cpu_runtime_ns() - cpu_start;
    for [boot_ns, awake_ns] in samples {
        println!("idle: requested {timeout} ms, boot {boot_ns} ns, awake {awake_ns} ns");
    }
    let [boot_ns, awake_ns] = total;
    println!(
        "quiet loop: {wakes} returns, boot {boot_ns} ns, awake {awake_ns} ns, thread CPU {cpu_ns} ns"
    );
    if seconds == 60 {
        assert!(
            wakes <= 241,
            "{wakes} returns exceed the quiet-minute limit"
        );
        assert!(
            cpu_ns <= 50_000_000,
            "{cpu_ns} ns exceed the quiet-minute CPU limit"
        );
    }
}
