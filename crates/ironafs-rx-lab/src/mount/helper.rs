// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Process watchdog and the device boundaries that arm it.

use std::{
    io,
    sync::{
        OnceLock,
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    },
    thread,
    time::Duration,
};

use ironafs_fuse::{driver::Device, init::Negotiated};

enum Signal {
    Arm,
    Rest,
}

/// Starts armed and allows receive to rest only after accepted INIT.
pub(super) struct GuardedDevice<D> {
    device: D,
    helper: SyncSender<Signal>,
    settled: OnceLock<()>,
}

impl<D: Device> GuardedDevice<D> {
    pub(super) fn new(device: D, interval: Duration) -> io::Result<Self> {
        // One queued transition is enough to keep the hand-off bounded.
        let (helper, signals) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("mount-helper".into())
            .spawn(move || watch(&signals, interval))?;
        Ok(Self {
            device,
            helper,
            settled: OnceLock::new(),
        })
    }

    pub(super) fn arm(&self) {
        self.signal(Signal::Arm);
    }

    fn signal(&self, signal: Signal) {
        if self.helper.send(signal).is_err() {
            end_process(125);
        }
    }
}

impl<D: Device> Device for GuardedDevice<D> {
    fn receive(&self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.settled.get().is_none() {
            return self.device.receive(buffer);
        }
        self.signal(Signal::Rest);
        let received = self.device.receive(buffer);
        self.arm();
        received
    }

    fn send(&self, reply: &[u8]) -> io::Result<usize> {
        self.device.send(reply)
    }

    fn protocol_settled(&self, negotiated: Negotiated) {
        let _ = self.settled.set(());
        self.device.protocol_settled(negotiated);
    }
}

fn watch(signals: &Receiver<Signal>, interval: Duration) {
    loop {
        match signals.recv_timeout(interval) {
            Ok(Signal::Arm) => {}
            Ok(Signal::Rest) => {
                if !matches!(signals.recv(), Ok(Signal::Arm)) {
                    end_process(125);
                }
            }
            Err(RecvTimeoutError::Timeout)
                if std::env::var("IRONAFS_MOUNT_TEST_ACTION").as_deref() == Ok("self-open") =>
            {
                continue;
            }
            Err(RecvTimeoutError::Timeout) => end_process(124),
            Err(RecvTimeoutError::Disconnected) => end_process(125),
        }
    }
}

pub(super) fn end_process(status: i32) -> ! {
    std::process::exit(status);
}
