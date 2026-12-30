// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stop-watch and nonblocking stop-channel contract tests.

use std::{
    io::{self, ErrorKind, Read, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use ironafs_time::{Waker, Watch, WatchFull};

use super::*;

#[test]
fn stop_watch_charge_covers_the_shared_allocation() {
    use ironafs_budget::Account;
    use ironafs_test_support::allocations::AllocationProbe;

    AllocationProbe::verify();
    let account = Account::new(usize::MAX);
    let charge = reserve_watch(&account).unwrap();

    let before = AllocationProbe::count();
    let before_bytes = AllocationProbe::requested_bytes();
    let watch = std::hint::black_box(Arc::new(StopWatch::new()));
    let requests = AllocationProbe::count() - before;
    let bytes = AllocationProbe::requested_bytes() - before_bytes;
    if requests != 0 {
        assert_eq!(requests, 1);
        assert!(
            charge.bytes() >= bytes,
            "stop watch charged {} bytes for a {bytes}-byte request",
            charge.bytes()
        );
    }
    assert!(charge.bytes() >= size_of::<StopWatch>() + size_of::<[AtomicUsize; 2]>());
    drop(watch);
    drop(charge);
    assert_eq!(account.reserved(), 0);
}

struct CountingWaker {
    wakes: AtomicUsize,
    on_wake: Option<Box<dyn Fn() + Send + Sync>>,
}

impl CountingWaker {
    fn build(on_wake: Option<Box<dyn Fn() + Send + Sync>>) -> Arc<Self> {
        Arc::new(Self {
            wakes: AtomicUsize::new(0),
            on_wake,
        })
    }

    fn new() -> Arc<Self> {
        Self::build(None)
    }

    fn with_hook(hook: impl Fn() + Send + Sync + 'static) -> Arc<Self> {
        Self::build(Some(Box::new(hook)))
    }

    fn wakes(&self) -> usize {
        self.wakes.load(Ordering::SeqCst)
    }
}

fn fill_wakers(watch: &StopWatch, count: usize) -> (Vec<Registration>, Vec<Arc<CountingWaker>>) {
    let mut regs = Vec::with_capacity(count);
    let mut wakers = Vec::with_capacity(count);
    for _ in 0..count {
        let waker = CountingWaker::new();
        regs.push(
            watch
                .register(Arc::clone(&waker) as Arc<dyn Waker>)
                .unwrap(),
        );
        wakers.push(waker);
    }
    (regs, wakers)
}

impl Waker for CountingWaker {
    fn wake(&self) {
        self.wakes.fetch_add(1, Ordering::SeqCst);
        if let Some(hook) = &self.on_wake {
            hook();
        }
    }
}

#[test]
fn stop_watch_latches_wakes_registered_wakers_once_and_enforces_bound() {
    let watch = Arc::new(StopWatch::new());
    assert!(!watch.is_set());

    let seen_latched = Arc::new(AtomicBool::new(false));
    let w_ref = Arc::clone(&watch);
    let seen_ref = Arc::clone(&seen_latched);
    let first = CountingWaker::with_hook(move || {
        seen_ref.store(w_ref.is_set(), Ordering::SeqCst);
    });
    let removed = CountingWaker::new();

    let reg_first = watch
        .register(Arc::clone(&first) as Arc<dyn Waker>)
        .unwrap();
    let reg_removed = watch
        .register(Arc::clone(&removed) as Arc<dyn Waker>)
        .unwrap();
    watch.deregister(reg_removed);

    let (extra, extra_wakers) = fill_wakers(&watch, MAX_WAKERS - 1);
    let mut live = vec![Arc::clone(&first)];
    live.extend(extra_wakers);
    assert_eq!(live.len(), MAX_WAKERS);
    assert_eq!(
        watch.register(CountingWaker::new() as Arc<dyn Waker>),
        Err(WatchFull)
    );

    watch.fire();
    assert!(watch.is_set());
    assert!(seen_latched.load(Ordering::SeqCst));
    for (index, waker) in live.iter().enumerate() {
        assert_eq!(waker.wakes(), 1, "live waker {index} after first fire");
    }
    assert_eq!(removed.wakes(), 0);

    // Firing again is idempotent for every registered waker.
    watch.fire();
    for (index, waker) in live.iter().enumerate() {
        assert_eq!(waker.wakes(), 1, "live waker {index} after second fire");
    }
    assert_eq!(removed.wakes(), 0);

    watch.deregister(reg_first);
    for reg in extra {
        watch.deregister(reg);
    }
    assert!(
        watch
            .register(CountingWaker::new() as Arc<dyn Waker>)
            .is_ok()
    );
}

#[test]
fn stop_watch_latches_before_collecting_wakers() {
    use std::{sync::Barrier, thread, time::Duration};

    let watch = Arc::new(StopWatch::new());
    let waker = CountingWaker::new();
    let reg = watch
        .register(Arc::clone(&waker) as Arc<dyn Waker>)
        .unwrap();

    let guard = watch.wakers.lock().unwrap();
    let started = Arc::new(Barrier::new(2));
    let fire_watch = Arc::clone(&watch);
    let fire_started = Arc::clone(&started);
    let handle = thread::spawn(move || {
        fire_started.wait();
        fire_watch.fire();
    });
    started.wait();

    for _ in 0..2_000 {
        if watch.is_set() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    let latched_while_locked = watch.is_set();
    let wakes_while_locked = waker.wakes();

    // Release and join before asserting so a failing plant cannot leave the thread blocked.
    drop(guard);
    handle.join().unwrap();

    assert!(
        latched_while_locked,
        "StopWatch::fire must set the latch before acquiring the wakers mutex"
    );
    assert_eq!(
        wakes_while_locked, 0,
        "waker must not run while the wakers mutex is held"
    );
    assert_eq!(waker.wakes(), 1);
    watch.deregister(reg);
}

struct DeregisterOnDropWaker {
    watch: Arc<StopWatch>,
    other: Registration,
    mutex_was_unlocked: Arc<AtomicBool>,
    dropped: Arc<AtomicBool>,
}

impl Waker for DeregisterOnDropWaker {
    fn wake(&self) {}
}

impl Drop for DeregisterOnDropWaker {
    fn drop(&mut self) {
        self.dropped.store(true, Ordering::SeqCst);
        let unlocked = self.watch.wakers.try_lock().is_ok();
        self.mutex_was_unlocked.store(unlocked, Ordering::SeqCst);
        if unlocked {
            self.watch.deregister(self.other);
        }
    }
}

fn deregister_probe(
    watch: &Arc<StopWatch>,
    other: Registration,
) -> (Arc<dyn Waker>, Arc<AtomicBool>, Arc<AtomicBool>) {
    let mutex_was_unlocked = Arc::new(AtomicBool::new(false));
    let dropped = Arc::new(AtomicBool::new(false));
    let waker = Arc::new(DeregisterOnDropWaker {
        watch: Arc::clone(watch),
        other,
        mutex_was_unlocked: Arc::clone(&mutex_was_unlocked),
        dropped: Arc::clone(&dropped),
    }) as Arc<dyn Waker>;
    (waker, mutex_was_unlocked, dropped)
}

#[test]
fn deregister_and_full_register_drop_wakers_after_releasing_mutex() {
    // Deregistering the sole Arc of a waker whose Drop re-enters deregister.
    let watch = Arc::new(StopWatch::new());
    let second = CountingWaker::new();
    let reg_second = watch
        .register(Arc::clone(&second) as Arc<dyn Waker>)
        .unwrap();
    let (probe, mutex_was_unlocked, dropped) = deregister_probe(&watch, reg_second);
    let reg_first = watch.register(probe).unwrap();

    watch.deregister(reg_first);
    assert!(dropped.load(Ordering::SeqCst));
    assert!(
        mutex_was_unlocked.load(Ordering::SeqCst),
        "deregister dropped waker while still holding the watch mutex"
    );
    watch.fire();
    assert_eq!(
        second.wakes(),
        0,
        "re-entrant deregister from Drop must remove the second waker"
    );

    // Rejecting a registration when full drops the rejected waker outside the mutex.
    let full_watch = Arc::new(StopWatch::new());
    let target = CountingWaker::new();
    let target_reg = full_watch
        .register(Arc::clone(&target) as Arc<dyn Waker>)
        .unwrap();
    let (extra_regs, _) = fill_wakers(&full_watch, MAX_WAKERS - 1);

    let (rejected_probe, rejected_unlocked, rejected_dropped) =
        deregister_probe(&full_watch, target_reg);
    assert_eq!(full_watch.register(rejected_probe), Err(WatchFull));
    assert!(rejected_dropped.load(Ordering::SeqCst));
    assert!(
        rejected_unlocked.load(Ordering::SeqCst),
        "full register dropped rejected waker while still holding the watch mutex"
    );
    full_watch.fire();
    assert_eq!(
        target.wakes(),
        0,
        "re-entrant deregister from rejected waker Drop must remove target"
    );
    full_watch.deregister(target_reg);
    for reg in extra_regs {
        full_watch.deregister(reg);
    }
}

struct ScriptIo {
    next: io::Result<usize>,
    calls: usize,
}

impl ScriptIo {
    fn new(next: io::Result<usize>) -> Self {
        Self { next, calls: 0 }
    }

    fn take(&mut self) -> io::Result<usize> {
        self.calls += 1;
        assert_eq!(self.calls, 1, "single-shot stop helper must not retry");
        std::mem::replace(&mut self.next, Ok(0))
    }
}

impl Read for ScriptIo {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        assert_eq!(buf.len(), 1);
        let result = self.take();
        if let Ok(1) = result
            && let Some(first) = buf.first_mut()
        {
            *first = WAKE_BYTE;
        }
        result
    }
}

impl Write for ScriptIo {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        assert_eq!(buf, [WAKE_BYTE]);
        self.take()
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn read_and_write_helpers_classify_single_nonblocking_outcomes() {
    assert_eq!(read_one_byte(ScriptIo::new(Ok(1))).unwrap(), StopRead::Byte);
    assert_eq!(read_one_byte(ScriptIo::new(Ok(0))).unwrap(), StopRead::Eof);
    assert_eq!(
        read_one_byte(ScriptIo::new(Err(ErrorKind::WouldBlock.into()))).unwrap(),
        StopRead::Empty
    );
    assert_eq!(
        read_one_byte(ScriptIo::new(Err(ErrorKind::Interrupted.into()))).unwrap(),
        StopRead::Interrupted
    );
    assert_eq!(
        read_one_byte(ScriptIo::new(Err(ErrorKind::ConnectionReset.into())))
            .unwrap_err()
            .kind(),
        ErrorKind::ConnectionReset
    );
    assert_eq!(
        read_one_byte(ScriptIo::new(Ok(2))).unwrap_err().kind(),
        ErrorKind::InvalidData
    );

    assert_eq!(write_one_byte(ScriptIo::new(Ok(1))), StopWrite::Wrote);
    assert_eq!(
        write_one_byte(ScriptIo::new(Err(ErrorKind::WouldBlock.into()))),
        StopWrite::Coalesced
    );
    assert_eq!(write_one_byte(ScriptIo::new(Ok(0))), StopWrite::Closed);
    assert_eq!(
        write_one_byte(ScriptIo::new(Err(ErrorKind::BrokenPipe.into()))),
        StopWrite::Closed
    );
    assert_eq!(
        write_one_byte(ScriptIo::new(Err(ErrorKind::Interrupted.into()))),
        StopWrite::Closed
    );
}

#[cfg(unix)]
#[test]
fn empty_stop_reader_reads_without_blocking() {
    let (reader, _writer) = channel().unwrap();
    assert!(!reader.is_stopped());
    assert!(!reader.watch().is_set());
    assert_eq!(reader.try_read_byte().unwrap(), StopRead::Empty);
}

#[cfg(unix)]
#[test]
fn stop_latches_and_fires_watch_before_writing_wake_byte() {
    let (reader, mut writer) = channel().unwrap();
    let reader = Arc::new(reader);
    let watch = reader.watch();

    let saw_latched_during_wake = Arc::new(AtomicBool::new(false));
    let saw_empty_stream_during_wake = Arc::new(AtomicBool::new(false));
    let r = Arc::clone(&reader);
    let w = Arc::clone(&watch);
    let latched = Arc::clone(&saw_latched_during_wake);
    let empty = Arc::clone(&saw_empty_stream_during_wake);
    let waker = CountingWaker::with_hook(move || {
        latched.store(w.is_set(), Ordering::SeqCst);
        empty.store(
            matches!(r.try_read_byte(), Ok(StopRead::Empty)),
            Ordering::SeqCst,
        );
    });
    let registration = watch
        .register(Arc::clone(&waker) as Arc<dyn Waker>)
        .unwrap();

    assert_eq!(writer.stop(), StopWrite::Wrote);
    assert_eq!(waker.wakes(), 1);
    assert!(
        saw_latched_during_wake.load(Ordering::SeqCst),
        "latch must be set before waking the watch"
    );
    assert!(
        saw_empty_stream_during_wake.load(Ordering::SeqCst),
        "wake byte must not be written before the watch fires"
    );
    assert!(reader.is_stopped());
    assert!(!writer.is_closed());
    assert_eq!(reader.try_read_byte().unwrap(), StopRead::Byte);
    assert_eq!(reader.try_read_byte().unwrap(), StopRead::Empty);

    watch.deregister(registration);
}

#[cfg(unix)]
#[test]
fn full_buffer_coalesces_without_closing_writer() {
    let (reader, mut writer) = channel().unwrap();
    let stream = writer.stream.as_mut().unwrap();
    let chunk = [WAKE_BYTE; 4096];
    let mut filled = false;
    for _ in 0..4_096 {
        match stream.write(&chunk) {
            Ok(0) => break,
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                // Top up single bytes so even a 1-byte write sees WouldBlock.
                for _ in 0..4_096 {
                    match stream.write(&[WAKE_BYTE]) {
                        Ok(1) => {}
                        Err(err) if err.kind() == ErrorKind::WouldBlock => {
                            filled = true;
                            break;
                        }
                        other => panic!("unexpected fill outcome: {other:?}"),
                    }
                }
                break;
            }
            Err(error) => panic!("unexpected write error while filling buffer: {error}"),
        }
    }
    assert!(filled, "could not fill nonblocking UnixStream buffer");

    assert_eq!(writer.stop(), StopWrite::Coalesced);
    assert!(writer.is_stopped());
    assert!(reader.is_stopped());
    assert!(
        !writer.is_closed(),
        "full buffer must coalesce without closing the writer"
    );
    assert_eq!(reader.try_read_byte().unwrap(), StopRead::Byte);
}

#[cfg(unix)]
#[test]
fn non_wouldblock_write_failure_closes_writer() {
    let (reader, mut writer) = channel().unwrap();
    let watch = writer.watch();
    let waker = CountingWaker::new();
    let registration = watch
        .register(Arc::clone(&waker) as Arc<dyn Waker>)
        .unwrap();
    drop(reader);

    assert_eq!(writer.stop(), StopWrite::Closed);
    assert!(writer.is_stopped());
    assert_eq!(waker.wakes(), 1);
    assert!(writer.is_closed());
    // Subsequent stops stay closed and idempotent.
    assert_eq!(writer.stop(), StopWrite::Closed);
    assert_eq!(waker.wakes(), 1);
    watch.deregister(registration);
}

#[cfg(unix)]
#[test]
fn close_and_drop_latch_fire_watch_write_wake_byte_and_close_stream() {
    for explicit_close in [true, false] {
        let (reader, writer) = channel().unwrap();
        let watch = reader.watch();
        let waker = CountingWaker::new();
        let registration = watch
            .register(Arc::clone(&waker) as Arc<dyn Waker>)
            .unwrap();

        if explicit_close {
            assert_eq!(writer.close(), StopWrite::Wrote);
        } else {
            drop(writer);
        }

        assert!(reader.is_stopped());
        assert_eq!(waker.wakes(), 1);
        assert_eq!(reader.try_read_byte().unwrap(), StopRead::Byte);
        assert_eq!(reader.try_read_byte().unwrap(), StopRead::Eof);
        watch.deregister(registration);
    }
}

#[cfg(unix)]
#[test]
fn stop_close_and_drop_still_attempt_wake_byte_when_a_waker_unwinds() {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    enum Action {
        Stop,
        Close,
        Drop,
    }

    for (name, action, second_read) in [
        ("stop", Action::Stop, StopRead::Empty),
        ("close", Action::Close, StopRead::Eof),
        ("drop", Action::Drop, StopRead::Eof),
    ] {
        let (reader, mut writer) = channel().unwrap();
        let watch = reader.watch();
        let reg = watch
            .register(CountingWaker::with_hook(|| {
                panic!("intentional waker unwind")
            }))
            .unwrap();
        let (unwound, _kept_open) = match action {
            Action::Stop => (
                catch_unwind(AssertUnwindSafe(|| writer.stop())).map(|_| ()),
                Some(writer),
            ),
            Action::Close => (
                catch_unwind(AssertUnwindSafe(|| writer.close())).map(|_| ()),
                None,
            ),
            Action::Drop => (catch_unwind(AssertUnwindSafe(move || drop(writer))), None),
        };
        assert!(unwound.is_err(), "{name}: waker panic must propagate");
        assert!(reader.is_stopped(), "{name}: stop latch must be set");
        assert_eq!(
            reader.try_read_byte().unwrap(),
            StopRead::Byte,
            "{name}: first read must see wake byte"
        );
        assert_eq!(
            reader.try_read_byte().unwrap(),
            second_read,
            "{name}: second read"
        );
        watch.deregister(reg);
    }
}
