// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Nonblocking mount stop channel and stop watch (seams and scheduling
//! §5.3, point 3 and §5.7a, point 6).

#[cfg(any(unix, test))]
use std::io::{self, ErrorKind, Read, Write};
#[cfg(target_os = "linux")]
use std::os::fd::{AsFd as _, BorrowedFd};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::{
    fmt,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

#[cfg(unix)]
use ironafs_time::WatchRef;
use ironafs_time::{Registration, Waker, Watch, WatchFull};

#[cfg(test)]
mod tests;

#[cfg(any(target_os = "linux", test))]
pub(super) fn reserve_watch(
    account: &ironafs_budget::Account,
) -> Result<ironafs_budget::Reservation<'_>, ironafs_budget::ReserveError> {
    use core::{alloc::Layout, sync::atomic::AtomicUsize};
    use ironafs_budget::ReserveError;

    // Arc does not expose its backing layout. This bound for the pinned
    // standard library includes both atomic counts, the value and padding.
    let (layout, _) = Layout::new::<[AtomicUsize; 2]>()
        .extend(Layout::new::<StopWatch>())
        .map_err(|_| ReserveError::Overflow)?;
    account.reserve(layout.pad_to_align().size())
}

/// Maximum concurrent wakers registered on one stop watch.
const MAX_WAKERS: usize = 16;

/// Single wake byte written on stop or writer close.
#[cfg(any(unix, test))]
const WAKE_BYTE: u8 = 1;

struct Wakers {
    next: u64,
    slots: [Option<(Registration, Arc<dyn Waker>)>; MAX_WAKERS],
}

impl Wakers {
    const fn new() -> Self {
        Self {
            next: 1,
            slots: [const { None }; MAX_WAKERS],
        }
    }
}

/// One-shot stop latch implementing [`Watch`].
///
/// Firing sets the latch first and then wakes every registered waker, so no
/// waiter misses a stop across the check-to-sleep boundary.
pub struct StopWatch {
    latched: AtomicBool,
    wakers: Mutex<Wakers>,
}

impl StopWatch {
    /// Creates an unfired stop watch.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            latched: AtomicBool::new(false),
            wakers: Mutex::new(Wakers::new()),
        }
    }

    /// Latches stop and wakes every registered waker once. Idempotent.
    pub fn fire(&self) {
        if self.latched.swap(true, Ordering::SeqCst) {
            return;
        }
        let mut to_wake: [Option<Arc<dyn Waker>>; MAX_WAKERS] = [const { None }; MAX_WAKERS];
        {
            let guard = self.wakers.lock().unwrap_or_else(PoisonError::into_inner);
            for (slot, out) in guard.slots.iter().zip(to_wake.iter_mut()) {
                if let Some((_, waker)) = slot {
                    *out = Some(Arc::clone(waker));
                }
            }
        }
        for waker in to_wake.into_iter().flatten() {
            waker.wake();
        }
    }
}

impl Default for StopWatch {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for StopWatch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let registered = self
            .wakers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .slots
            .iter()
            .filter(|slot| slot.is_some())
            .count();
        formatter
            .debug_struct("StopWatch")
            .field("latched", &self.latched.load(Ordering::SeqCst))
            .field("registered", &registered)
            .finish()
    }
}

impl Watch for StopWatch {
    fn is_set(&self) -> bool {
        self.latched.load(Ordering::SeqCst)
    }

    fn register(&self, waker: Arc<dyn Waker>) -> Result<Registration, WatchFull> {
        let outcome = {
            let mut guard = self.wakers.lock().unwrap_or_else(PoisonError::into_inner);
            match guard.next.checked_add(1) {
                Some(next) => {
                    let registration = Registration::new(guard.next);
                    if let Some(slot) = guard.slots.iter_mut().find(|slot| slot.is_none()) {
                        *slot = Some((registration, waker));
                        guard.next = next;
                        Ok(registration)
                    } else {
                        Err(waker)
                    }
                }
                None => Err(waker),
            }
        };
        match outcome {
            Ok(registration) => Ok(registration),
            Err(rejected) => {
                drop(rejected);
                Err(WatchFull)
            }
        }
    }

    fn deregister(&self, registration: Registration) {
        let removed = {
            let mut guard = self.wakers.lock().unwrap_or_else(PoisonError::into_inner);
            guard.slots.iter_mut().find_map(|slot| {
                matches!(slot, Some((id, _)) if *id == registration)
                    .then(|| slot.take())
                    .flatten()
            })
        };
        drop(removed);
    }
}

/// Outcome of one nonblocking byte read on the stop channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopRead {
    /// One wake byte was read.
    Byte,
    /// No wake byte was queued (`WouldBlock`).
    Empty,
    /// A signal interrupted the read (`EINTR`).
    Interrupted,
    /// The writing end is closed and no wake bytes remain (EOF).
    Eof,
}

/// Outcome of one nonblocking wake-byte write attempt by the sole writer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopWrite {
    /// One wake byte was queued into the stop stream.
    Wrote,
    /// The stop stream buffer was full; the wake coalesced and the writer stayed open.
    Coalesced,
    /// The writer was already closed or closed after another write failure.
    Closed,
}

/// Performs one nonblocking 1-byte read without retrying.
#[cfg(any(unix, test))]
pub(crate) fn read_one_byte(mut reader: impl Read) -> io::Result<StopRead> {
    let mut byte = [0_u8; 1];
    match reader.read(&mut byte) {
        Ok(1) => Ok(StopRead::Byte),
        Ok(0) => Ok(StopRead::Eof),
        Ok(_) => Err(io::Error::new(
            ErrorKind::InvalidData,
            "stop channel read exceeded 1 byte",
        )),
        Err(error) if error.kind() == ErrorKind::WouldBlock => Ok(StopRead::Empty),
        Err(error) if error.kind() == ErrorKind::Interrupted => Ok(StopRead::Interrupted),
        Err(error) => Err(error),
    }
}

/// Performs one nonblocking 1-byte write without retrying.
#[cfg(any(unix, test))]
pub(crate) fn write_one_byte(mut writer: impl Write) -> StopWrite {
    match writer.write(&[WAKE_BYTE]) {
        Ok(1) => StopWrite::Wrote,
        Err(error) if error.kind() == ErrorKind::WouldBlock => StopWrite::Coalesced,
        Ok(_) | Err(_) => StopWrite::Closed,
    }
}

/// Creates a nonblocking Unix stream stop channel with a sole writer and
/// shared stop watch (seams and scheduling §5.7a, point 6).
///
/// # Errors
///
/// Returns the operating system's error if the stream pair cannot be created
/// or made nonblocking.
#[cfg(unix)]
pub fn channel() -> io::Result<(StopReader, StopWriter)> {
    let (reader, writer) = UnixStream::pair()?;
    reader.set_nonblocking(true)?;
    writer.set_nonblocking(true)?;
    let watch = Arc::new(StopWatch::new());
    Ok((
        StopReader {
            stream: reader,
            watch: Arc::clone(&watch),
        },
        StopWriter {
            stream: Some(writer),
            watch,
        },
    ))
}

/// Reading half of the nonblocking mount stop channel.
///
/// The underlying descriptor is borrowed only inside this crate so callers
/// cannot alias it and clear its nonblocking file status flag:
///
/// ```compile_fail,E0277
/// use std::os::fd::AsFd;
/// use ironafs_rx_lab::mount::stop::StopReader;
///
/// fn require_as_fd<T: AsFd>(_: &T) {}
/// fn reject(reader: &StopReader) {
///     require_as_fd(reader);
/// }
/// ```
///
/// Calling `as_fd()` directly is also refused outside this crate (no error
/// code because Linux rejects a private method while other Unix targets have
/// none):
///
/// ```compile_fail
/// use ironafs_rx_lab::mount::stop::StopReader;
///
/// fn reject(reader: &StopReader) {
///     let _ = reader.as_fd();
/// }
/// ```
#[cfg(unix)]
#[derive(Debug)]
pub struct StopReader {
    stream: UnixStream,
    watch: Arc<StopWatch>,
}

#[cfg(unix)]
impl StopReader {
    /// Returns the shared stop watch for the owner and bounded pauses.
    #[must_use]
    pub fn watch(&self) -> WatchRef {
        let watch: Arc<StopWatch> = Arc::clone(&self.watch);
        watch
    }

    /// Whether stop has been latched.
    #[must_use]
    pub fn is_stopped(&self) -> bool {
        self.watch.is_set()
    }

    /// Attempts one nonblocking read of a single wake byte.
    ///
    /// # Errors
    ///
    /// Returns any operating-system error other than `WouldBlock` or `Interrupted`.
    pub fn try_read_byte(&self) -> io::Result<StopRead> {
        read_one_byte(&self.stream)
    }

    /// Borrows the read descriptor inside this crate for Linux mount polling.
    #[cfg(target_os = "linux")]
    pub(crate) fn as_fd(&self) -> BorrowedFd<'_> {
        self.stream.as_fd()
    }
}

/// Sole writer of the nonblocking mount stop channel.
///
/// Not `Clone`: only one writer holds the write end. Stopping, closing or
/// dropping latches stop and signals the watch first, then attempts one
/// nonblocking wake byte. A full buffer coalesces the wake and keeps the
/// writer open; any other write failure closes the writer.
#[cfg(unix)]
#[derive(Debug)]
pub struct StopWriter {
    stream: Option<UnixStream>,
    watch: Arc<StopWatch>,
}

#[cfg(unix)]
struct WakeByteGuard<'a> {
    stream: &'a mut Option<UnixStream>,
    attempted: bool,
    close_after: bool,
}

#[cfg(unix)]
impl WakeByteGuard<'_> {
    fn attempt(&mut self) -> StopWrite {
        self.attempted = true;
        let outcome = match self.stream.as_mut() {
            Some(stream) => match write_one_byte(stream) {
                StopWrite::Wrote => StopWrite::Wrote,
                StopWrite::Coalesced => StopWrite::Coalesced,
                StopWrite::Closed => {
                    *self.stream = None;
                    StopWrite::Closed
                }
            },
            None => StopWrite::Closed,
        };
        if self.close_after {
            *self.stream = None;
        }
        outcome
    }
}

#[cfg(unix)]
impl Drop for WakeByteGuard<'_> {
    fn drop(&mut self) {
        if !self.attempted {
            let _ = self.attempt();
        }
    }
}

#[cfg(unix)]
impl StopWriter {
    /// Returns the shared stop watch.
    #[must_use]
    pub fn watch(&self) -> WatchRef {
        let watch: Arc<StopWatch> = Arc::clone(&self.watch);
        watch
    }

    /// Whether stop has been latched.
    #[must_use]
    pub fn is_stopped(&self) -> bool {
        self.watch.is_set()
    }

    /// Whether the underlying write descriptor has been closed.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.stream.is_none()
    }

    /// Latches stop, signals the watch, and attempts one nonblocking wake byte.
    pub fn stop(&mut self) -> StopWrite {
        self.stop_inner(false)
    }

    /// Latches stop, signals the watch, attempts one nonblocking wake byte,
    /// and closes the writer descriptor.
    #[must_use]
    pub fn close(mut self) -> StopWrite {
        self.stop_inner(true)
    }

    fn stop_inner(&mut self, close_after: bool) -> StopWrite {
        let mut byte = WakeByteGuard {
            stream: &mut self.stream,
            attempted: false,
            close_after,
        };
        self.watch.fire();
        byte.attempt()
    }
}

#[cfg(unix)]
impl Drop for StopWriter {
    fn drop(&mut self) {
        if self.stream.is_some() || !self.watch.is_set() {
            let _ = self.stop_inner(true);
        }
    }
}
