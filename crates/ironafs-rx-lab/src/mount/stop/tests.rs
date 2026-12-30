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

struct CountingWaker {
    wakes: AtomicUsize,
    on_wake: Option<Box<dyn Fn() + Send + Sync>>,
}

impl CountingWaker {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            wakes: AtomicUsize::new(0),
            on_wake: None,
        })
    }

    fn with_hook(hook: impl Fn() + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            wakes: AtomicUsize::new(0),
            on_wake: Some(Box::new(hook)),
        })
    }

    fn wakes(&self) -> usize {
        self.wakes.load(Ordering::SeqCst)
    }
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

    let mut extra = Vec::new();
    for _ in 1..MAX_WAKERS {
        extra.push(
            watch
                .register(CountingWaker::new() as Arc<dyn Waker>)
                .unwrap(),
        );
    }
    assert_eq!(
        watch.register(CountingWaker::new() as Arc<dyn Waker>),
        Err(WatchFull)
    );

    watch.fire();
    assert!(watch.is_set());
    assert!(seen_latched.load(Ordering::SeqCst));
    assert_eq!(first.wakes(), 1);
    assert_eq!(removed.wakes(), 0);

    // Firing again is idempotent.
    watch.fire();
    assert_eq!(first.wakes(), 1);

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

struct ScriptRead(io::Result<usize>);

impl Read for ScriptRead {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let result = std::mem::replace(&mut self.0, Ok(0));
        if let Ok(1) = result
            && let Some(first) = buf.first_mut()
        {
            *first = WAKE_BYTE;
        }
        result
    }
}

struct ScriptWrite(io::Result<usize>);

impl Write for ScriptWrite {
    fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
        std::mem::replace(&mut self.0, Ok(0))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn read_and_write_helpers_classify_single_nonblocking_outcomes() {
    assert_eq!(read_one_byte(ScriptRead(Ok(1))).unwrap(), StopRead::Byte);
    assert_eq!(read_one_byte(ScriptRead(Ok(0))).unwrap(), StopRead::Eof);
    assert_eq!(
        read_one_byte(ScriptRead(Err(ErrorKind::WouldBlock.into()))).unwrap(),
        StopRead::Empty
    );
    assert_eq!(
        read_one_byte(ScriptRead(Err(ErrorKind::Interrupted.into()))).unwrap(),
        StopRead::Interrupted
    );
    assert_eq!(
        read_one_byte(ScriptRead(Err(ErrorKind::ConnectionReset.into())))
            .unwrap_err()
            .kind(),
        ErrorKind::ConnectionReset
    );
    assert_eq!(
        read_one_byte(ScriptRead(Ok(2))).unwrap_err().kind(),
        ErrorKind::InvalidData
    );

    assert_eq!(write_one_byte(ScriptWrite(Ok(1))), StopWrite::Wrote);
    assert_eq!(
        write_one_byte(ScriptWrite(Err(ErrorKind::WouldBlock.into()))),
        StopWrite::Coalesced
    );
    assert_eq!(write_one_byte(ScriptWrite(Ok(0))), StopWrite::Closed);
    assert_eq!(
        write_one_byte(ScriptWrite(Err(ErrorKind::BrokenPipe.into()))),
        StopWrite::Closed
    );
    assert_eq!(
        write_one_byte(ScriptWrite(Err(ErrorKind::Interrupted.into()))),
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
