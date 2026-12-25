// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The seam between the monitor's workers and the operating system
//! (docs/specs/network-generation.md, 5.8, point 11): the route sockets,
//! the wakes and the threads. On Linux [`Route`] is `ironafs-os`'s site;
//! the tests script their own.

use std::io;
use std::marker::PhantomData;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use ironafs_netgen::Side;
use ironafs_os::{Receipt, RouteError, Sent, Waited};

/// What a worker's thread runs.
pub(crate) type Body = Box<dyn FnOnce() + Send>;

/// Route sockets, wakes and threads.
pub(crate) trait Site: Send + Sync + 'static {
    /// A route socket, closed when dropped.
    type Socket: Send + Sync;
    /// A wake's descriptor, closed when dropped.
    type Wake: Send + Sync;

    /// Makes `side`'s socket; the notify socket has joined its groups.
    fn socket(&self, side: Side) -> Result<Self::Socket, RouteError>;
    /// Makes the wake of `side`'s worker, in that worker's thread.
    fn wake(&self, side: Side) -> Result<Self::Wake, RouteError>;
    fn send(&self, socket: &Self::Socket, request: &[u8]) -> Result<Sent, RouteError>;
    /// Receives one datagram without waiting.
    fn receive(&self, socket: &Self::Socket, buffer: &mut [u8]) -> Result<Receipt, RouteError>;
    /// Waits until `socket` or `wake` is reported, for at most `timeout`.
    fn wait(
        &self,
        socket: &Self::Socket,
        wake: &Self::Wake,
        timeout: Duration,
    ) -> Result<Waited, RouteError>;
    /// Waits until `wake` is reported, on no socket, for at most `timeout`.
    fn pause(&self, wake: &Self::Wake, timeout: Duration) -> Result<Waited, RouteError>;
    fn signal(&self, wake: &Self::Wake) -> Result<(), RouteError>;
    fn clear(&self, wake: &Self::Wake) -> Result<(), RouteError>;
    /// Starts the thread of `side`'s worker.
    fn thread(&self, side: Side, body: Body) -> io::Result<JoinHandle<()>>;
}

/// The side of a wake that clears it and waits on it. It never leaves the
/// thread that made it: it is neither `Clone` nor `Send`.
pub(crate) struct WakeOwner<W> {
    wake: Arc<W>,
    not_send: PhantomData<*const ()>,
}

/// The side of a wake that only signals it, from any thread.
pub(crate) struct WakeSignal<W>(Arc<W>);

/// Both sides of `wake`, for the thread that made it.
pub(crate) fn split<W>(wake: W) -> (WakeOwner<W>, WakeSignal<W>) {
    let wake = Arc::new(wake);
    let signal = WakeSignal(Arc::clone(&wake));
    let owner = WakeOwner {
        wake,
        not_send: PhantomData,
    };
    (owner, signal)
}

impl<W> WakeOwner<W> {
    pub(crate) fn clear<S: Site<Wake = W>>(&self, site: &S) -> Result<(), RouteError> {
        site.clear(&self.wake)
    }

    pub(crate) fn wait<S: Site<Wake = W>>(
        &self,
        site: &S,
        socket: &S::Socket,
        timeout: Duration,
    ) -> Result<Waited, RouteError> {
        site.wait(socket, &self.wake, timeout)
    }

    pub(crate) fn pause<S: Site<Wake = W>>(
        &self,
        site: &S,
        timeout: Duration,
    ) -> Result<Waited, RouteError> {
        site.pause(&self.wake, timeout)
    }
}

impl<W> WakeSignal<W> {
    pub(crate) fn signal<S: Site<Wake = W>>(&self, site: &S) -> Result<(), RouteError> {
        site.signal(&self.0)
    }
}

/// `ironafs-os`'s route sockets and wakes (ADR 0005, row 23).
#[cfg(target_os = "linux")]
#[derive(Debug)]
pub(crate) struct Route;

#[cfg(target_os = "linux")]
impl Site for Route {
    type Socket = ironafs_os::RouteSocket;
    type Wake = ironafs_os::Wake;

    fn socket(&self, side: Side) -> Result<Self::Socket, RouteError> {
        match side {
            Side::Notify => Self::Socket::notify(),
            Side::Request => Self::Socket::request(),
        }
    }

    fn wake(&self, _side: Side) -> Result<Self::Wake, RouteError> {
        Self::Wake::new()
    }

    fn send(&self, socket: &Self::Socket, request: &[u8]) -> Result<Sent, RouteError> {
        socket.send(request)
    }

    fn receive(&self, socket: &Self::Socket, buffer: &mut [u8]) -> Result<Receipt, RouteError> {
        socket.receive(buffer)
    }

    fn wait(
        &self,
        socket: &Self::Socket,
        wake: &Self::Wake,
        timeout: Duration,
    ) -> Result<Waited, RouteError> {
        socket.wait(wake, timeout)
    }

    fn pause(&self, wake: &Self::Wake, timeout: Duration) -> Result<Waited, RouteError> {
        wake.wait(timeout)
    }

    fn signal(&self, wake: &Self::Wake) -> Result<(), RouteError> {
        wake.signal()
    }

    fn clear(&self, wake: &Self::Wake) -> Result<(), RouteError> {
        wake.clear().map(|_| ())
    }

    fn thread(&self, side: Side, body: Body) -> io::Result<JoinHandle<()>> {
        let name = match side {
            Side::Notify => "network-notify",
            Side::Request => "network-request",
        };
        std::thread::Builder::new().name(name.into()).spawn(body)
    }
}
