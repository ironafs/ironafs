// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Process watchdog and the device boundaries that arm it.

use std::{
    io,
    sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError},
    thread,
    time::Duration,
};

use ironafs_budget::{Account, Allocation, ReserveError};
use ironafs_fuse::{driver::Device, init::Negotiated};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Signal {
    Arm,
    Rest,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WatcherState {
    Starting,
    Running,
    Gone,
}

struct State {
    wanted: Option<Signal>,
    arms: u64,
    watcher: WatcherState,
}

struct Signals {
    state: Mutex<State>,
    changed: Condvar,
}

impl Signals {
    fn new() -> Self {
        Self {
            state: Mutex::new(State {
                wanted: Some(Signal::Arm),
                arms: 0,
                watcher: WatcherState::Starting,
            }),
            changed: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The watchdog's fixed shared state and its startup charge.
pub(super) struct WatchdogStorage<'a> {
    signals: Vec<Signals>,
    _charge: Allocation<'a>,
}

impl<'a> WatchdogStorage<'a> {
    /// Reserves and allocates the watchdog state before starting the mount.
    ///
    /// # Errors
    ///
    /// Returns a layout, funding or allocation refusal.
    pub(super) fn new(account: &'a Account) -> Result<Self, ReserveError> {
        let (mut signals, charge) = account.fixed_vec(1)?;
        signals.push(Signals::new());
        Ok(Self {
            signals,
            _charge: charge,
        })
    }

    pub(super) fn with_device<D: Device, T>(
        &self,
        device: D,
        interval: Duration,
        serving: Serving,
        run: impl FnOnce(GuardedDevice<'_, D>) -> T,
    ) -> io::Result<T> {
        let signals = self.signals.first().ok_or(io::ErrorKind::InvalidData)?;
        // Both sides borrow the funded storage. The scope joins the helper
        // before the serving thread can drop the storage and its receipt.
        thread::scope(|scope| {
            let device = GuardedDevice::new(device, interval, serving, signals, scope)?;
            Ok(run(device))
        })
    }
}

struct Helper<'a>(&'a Signals);

impl Drop for Helper<'_> {
    fn drop(&mut self) {
        self.0.lock().wanted = None;
        self.0.changed.notify_one();
    }
}

struct Watcher<'a>(&'a Signals);

impl Drop for Watcher<'_> {
    fn drop(&mut self) {
        self.0.lock().watcher = WatcherState::Gone;
        self.0.changed.notify_one();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Serving {
    Blocking,
    #[cfg(any(target_os = "linux", test))]
    Idle,
}

/// Starts armed and allows the helper to rest only after accepted INIT.
pub(super) struct GuardedDevice<'a, D> {
    device: D,
    helper: Helper<'a>,
    settled: OnceLock<()>,
    serving: Serving,
}

impl<'a, D: Device> GuardedDevice<'a, D> {
    fn new<'env>(
        device: D,
        interval: Duration,
        serving: Serving,
        signals: &'env Signals,
        scope: &'a thread::Scope<'a, 'env>,
    ) -> io::Result<Self> {
        let helper = Helper(signals);
        let watcher = Watcher(signals);
        thread::Builder::new()
            .name("mount-helper".into())
            .spawn_scoped(scope, move || watcher.watch(interval))?;
        // The watcher sets Running under the lock, then enters its first
        // armed wait before releasing it. This initializes the mutex and
        // condition variable during startup, including on platforms that
        // allocate their state lazily.
        let ready = helper
            .0
            .changed
            .wait_while(helper.0.lock(), |state| {
                state.watcher == WatcherState::Starting
            })
            .unwrap_or_else(PoisonError::into_inner);
        if ready.watcher == WatcherState::Gone {
            end_process(125);
        }
        drop(ready);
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

    /// Closes the device while the helper still belongs to this process.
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
        let mut state = self.helper.0.lock();
        if state.watcher == WatcherState::Gone {
            end_process(125);
        }
        if signal == Signal::Arm {
            let Some(arms) = state.arms.checked_add(1) else {
                end_process(125);
            };
            state.arms = arms;
        }
        state.wanted = Some(signal);
        drop(state);
        self.helper.0.changed.notify_one();
    }
}

impl<D: Device> Device for GuardedDevice<'_, D> {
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

impl Watcher<'_> {
    fn watch(self, interval: Duration) {
        let mut state = self.0.lock();
        state.watcher = WatcherState::Running;
        self.0.changed.notify_one();
        while let Some(wanted) = state.wanted {
            let arms = state.arms;
            let same = |state: &mut State| state.wanted == Some(wanted) && state.arms == arms;
            state = if wanted == Signal::Arm {
                let (mut state, timeout) = self
                    .0
                    .changed
                    .wait_timeout_while(state, interval, same)
                    .unwrap_or_else(PoisonError::into_inner);
                if timeout.timed_out() && same(&mut state) {
                    end_process(124);
                }
                state
            } else {
                self.0
                    .changed
                    .wait_while(state, same)
                    .unwrap_or_else(PoisonError::into_inner)
            };
        }
        // The serving owner disappeared without exiting the process.
        drop(state);
        end_process(125);
    }
}

pub(super) fn end_process(status: i32) -> ! {
    std::process::exit(status);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mount::tests::{CapturedChild, bounded_output, test_command};

    fn guard_without_watcher(signals: &Signals) -> GuardedDevice<'_, std::fs::File> {
        GuardedDevice {
            device: std::fs::File::open("Cargo.toml").unwrap(),
            helper: Helper(signals),
            settled: OnceLock::new(),
            serving: Serving::Blocking,
        }
    }

    #[test]
    fn arm_burst_does_not_wait_for_helper() {
        let account = Account::new(ironafs_budget::PROCESS_BYTES);
        let watchdog = WatchdogStorage::new(&account).unwrap();
        let capacity = watchdog.signals.capacity();
        let address = watchdog.signals.as_ptr();
        let ordinary = account
            .reserve(account.ceiling() - account.reserved())
            .unwrap();
        let signals = &watchdog.signals[0];
        drop(signals.changed.wait_timeout(signals.lock(), Duration::ZERO));
        signals.lock().watcher = WatcherState::Running;
        let device = guard_without_watcher(signals);
        for _ in 0..4096 {
            device.arm();
            device.signal(Signal::Rest);
        }
        {
            let state = signals.lock();
            assert_eq!(state.arms, 4096);
            assert_eq!(state.wanted, Some(Signal::Rest));
        }
        device.arm();
        assert_eq!(signals.lock().arms, 4097);
        assert_eq!(signals.lock().wanted, Some(Signal::Arm));
        drop(device);
        assert!(signals.lock().wanted.is_none());
        assert_eq!(watchdog.signals.capacity(), capacity);
        assert_eq!(watchdog.signals.as_ptr(), address);
        assert_eq!(account.reserved(), account.ceiling());
        drop(watchdog);
        assert_eq!(account.reserved(), ordinary.bytes());
        drop(ordinary);
        assert_eq!(account.reserved(), 0);
    }

    const DEAD_HELPER: &str = "IRONAFS_MOUNT_DEAD_HELPER";

    #[test]
    fn gone_helper_child() {
        if std::env::var_os(DEAD_HELPER).is_none() {
            return;
        }
        let signals = Signals::new();
        drop(Watcher(&signals));
        let device = guard_without_watcher(&signals);
        device.arm();
    }

    #[test]
    fn signalling_a_gone_helper_exits_with_125() {
        let mut command = test_command("mount::helper::tests::gone_helper_child");
        command.env(DEAD_HELPER, "1");
        let child = CapturedChild::spawn_in(&std::env::temp_dir(), &mut command, false, false);
        assert_eq!(bounded_output(child).status.code(), Some(125));
    }

    const ABANDON_DEVICE: &str = "IRONAFS_MOUNT_ABANDON_DEVICE";
    const EXHAUSTED_ACCOUNT: &str = "IRONAFS_MOUNT_EXHAUSTED_ACCOUNT";

    #[test]
    fn exhausted_watchdog_child() {
        if std::env::var_os(EXHAUSTED_ACCOUNT).is_none() {
            return;
        }
        let account = Account::new(0);
        let watchdog = match WatchdogStorage::new(&account) {
            Ok(watchdog) => watchdog,
            Err(ReserveError::Busy) => end_process(1),
            Err(error) => panic!("{error:?}"),
        };
        watchdog
            .with_device(
                std::fs::File::open("Cargo.toml").unwrap(),
                Duration::from_secs(30),
                Serving::Blocking,
                |device| device.finish(0),
            )
            .unwrap();
    }

    #[test]
    fn watchdog_refuses_startup_without_room_for_shared_state() {
        let mut command = test_command("mount::helper::tests::exhausted_watchdog_child");
        command.env(EXHAUSTED_ACCOUNT, "1");
        let child = CapturedChild::spawn_in(&std::env::temp_dir(), &mut command, false, false);
        assert_eq!(bounded_output(child).status.code(), Some(1));
    }

    #[test]
    fn abandoned_device_child() {
        if std::env::var_os(ABANDON_DEVICE).is_none() {
            return;
        }
        let account = Account::new(core::mem::size_of::<Signals>());
        let watchdog = WatchdogStorage::new(&account).unwrap();
        watchdog
            .with_device(
                std::fs::File::open("Cargo.toml").unwrap(),
                Duration::from_secs(30),
                Serving::Blocking,
                |device| {
                    assert_eq!(account.reserved(), account.ceiling());
                    let signals = device.helper.0;
                    drop(device);
                    // A quietly returning helper signals Gone. Wait so the
                    // child cannot return from the test before the helper does.
                    drop(
                        signals
                            .changed
                            .wait_while(signals.lock(), |state| state.watcher != WatcherState::Gone)
                            .unwrap(),
                    );
                },
            )
            .unwrap();
    }

    #[test]
    fn abandoning_a_device_exits_with_125() {
        let mut command = test_command("mount::helper::tests::abandoned_device_child");
        command.env(ABANDON_DEVICE, "1");
        let child = CapturedChild::spawn_in(&std::env::temp_dir(), &mut command, false, false);
        assert_eq!(bounded_output(child).status.code(), Some(125));
    }
}
