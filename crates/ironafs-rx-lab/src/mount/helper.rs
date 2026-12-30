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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Serving {
    Blocking,
    #[cfg(any(target_os = "linux", test))]
    Idle,
}

/// Starts armed and allows the helper to rest only after accepted INIT.
pub(super) struct GuardedDevice<D> {
    device: D,
    helper: SyncSender<Signal>,
    settled: OnceLock<()>,
    serving: Serving,
}

impl<D: Device> GuardedDevice<D> {
    pub(super) fn new(device: D, interval: Duration, serving: Serving) -> io::Result<Self> {
        // One queued transition is enough to keep the hand-off bounded.
        let (helper, signals) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("mount-helper".into())
            .spawn(move || watch(&signals, interval))?;
        Ok(Self {
            device,
            helper,
            settled: OnceLock::new(),
            serving,
        })
    }

    pub(super) fn arm(&self) {
        self.signal(Signal::Arm);
    }

    /// Closes the device while the helper channel still belongs to this process.
    pub(super) fn finish(self, status: i32) -> ! {
        let Self {
            device,
            helper: _helper,
            ..
        } = self;
        drop(device);
        end_process(status)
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
        if self.serving == Serving::Blocking {
            self.signal(Signal::Rest);
        }
        let received = self.device.receive(buffer);
        if self.serving == Serving::Blocking || matches!(received, Ok(1..)) {
            self.arm();
        }
        received
    }

    fn waiting(&self) {
        self.device.waiting();
        if self.settled.get().is_some() {
            self.signal(Signal::Rest);
        }
    }

    fn stopping(&self) {
        self.device.stopping();
        self.arm();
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
    let mut armed = true;
    loop {
        let signal = if armed {
            signals.recv_timeout(interval)
        } else {
            signals.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match signal {
            Ok(Signal::Arm) => armed = true,
            Ok(Signal::Rest) => armed = false,
            Err(RecvTimeoutError::Timeout) => end_process(124),
            Err(RecvTimeoutError::Disconnected) => end_process(125),
        }
    }
}

pub(super) fn end_process(status: i32) -> ! {
    std::process::exit(status);
}
