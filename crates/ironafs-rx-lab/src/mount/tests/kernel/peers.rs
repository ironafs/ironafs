// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Timestamped loopback peers for the socket-backed mount.

use std::{
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
};

use ironafs_rx::{
    ServiceId,
    packet::{HEADER_SIZE, Header, PACKET_MAX, SendHeader, encode_request},
};
use ironafs_test_support::lock;
use ironafs_time::{BootInstant, Stamp};

use super::*;
use crate::{
    CALLBACK_PORT, IDENTITY_QUESTION,
    model::{ENDPOINTS, Models},
};

pub(super) const SOCKET_BYTES: &[u8] = b"served by the loopback socket fixture\n";

const CLIENT: (Ipv4Addr, u16) = (Ipv4Addr::LOCALHOST, CALLBACK_PORT);

#[derive(Debug)]
struct Packet {
    at: Stamp,
    header: Header,
    port: u16,
}

pub(super) struct Peers {
    sockets: [UdpSocket; 2],
    trace: Arc<Mutex<Vec<Packet>>>,
    silent: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Peers {
    pub(super) fn start() -> Self {
        let sockets = [(); 2].map(|()| {
            let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            socket.set_nonblocking(true).unwrap();
            socket
        });
        let stop = Arc::new(AtomicBool::new(false));
        let silent = Arc::new(AtomicBool::new(false));
        let trace = Arc::new(Mutex::new(Vec::new()));
        let thread = {
            let sockets = sockets.each_ref().map(|socket| socket.try_clone().unwrap());
            let (stop, silent, trace) = (stop.clone(), silent.clone(), trace.clone());
            thread::spawn(move || record(&sockets, &trace, &stop, &silent))
        };
        Self {
            sockets,
            trace,
            silent,
            stop,
            thread: Some(thread),
        }
    }

    pub(super) fn endpoints(&self) -> [String; 2] {
        self.sockets
            .each_ref()
            .map(|socket| socket.local_addr().unwrap().to_string())
    }

    pub(super) fn silence(&self) -> usize {
        self.silent.store(true, Ordering::Release);
        lock(&self.trace).len()
    }

    pub(super) fn wait_for_file_call(&self, after: usize) {
        assert!(
            poll_awake(WITNESS_WAIT, || {
                let port = self.sockets[1].local_addr().unwrap().port();
                lock(&self.trace)
                    .iter()
                    .skip(after)
                    .any(|p| p.port == port && p.header.starts_incoming())
            }),
            "no file request reached the silent peer"
        );
    }

    pub(super) fn queue_idle(&self) {
        let mut bytes = [0; PACKET_MAX];
        let len = encode_request(
            SendHeader {
                epoch: 700,
                connection: 8,
                call: 1,
                serial: 1,
                service: ServiceId(1),
            },
            &IDENTITY_QUESTION,
            &mut bytes,
        )
        .unwrap();
        assert_eq!(self.sockets[1].send_to(&bytes[..len], CLIENT).unwrap(), len);
        for _ in 0..8_192 {
            match self.sockets[1].send_to(&bytes, CLIENT) {
                Ok(sent) => assert_eq!(sent, bytes.len()),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                Err(error) => panic!("queueing idle input failed: {error}"),
            }
        }
    }

    pub(super) fn assert_no_callback_answers(&self) {
        assert!(
            lock(&self.trace)
                .iter()
                .all(|packet| packet.header.from_initiator())
        );
    }

    pub(super) fn assert_quiet(&self, mark: Option<BootInstant>, exited: AwakeInstant) {
        // Keep both ports bound after exit to observe anything still in transit.
        thread::sleep(Duration::from_millis(100));
        let trace = lock(&self.trace);
        for socket in &self.sockets {
            let port = socket.local_addr().unwrap().port();
            assert!(trace.iter().any(|packet| packet.port == port));
        }
        let last = trace.last().unwrap();
        println!(
            "last peer packet at {:?}, port {}, child exit observed at {exited:?}",
            last.at, last.port
        );
        assert!(last.at.awake < exited);
        if let Some(mark) = mark {
            println!("sending mark {mark:?}");
            assert!(trace.iter().all(|packet| packet.at.boot < mark));
        }
        let _rebound = UdpSocket::bind(CLIENT).unwrap();
    }
}

impl Drop for Peers {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take()
            && let Err(error) = thread.join()
            && !thread::panicking()
        {
            std::panic::resume_unwind(error);
        }
    }
}

fn record(
    sockets: &[UdpSocket; 2],
    trace: &Mutex<Vec<Packet>>,
    stop: &AtomicBool,
    silent: &AtomicBool,
) {
    let mut models = Models::with_file_address(Ipv4Addr::LOCALHOST).unwrap();
    models.replace_file(4, SOCKET_BYTES.to_vec()).unwrap();
    let clock = SystemClock::new(OsTime);
    let mut bytes = [0; PACKET_MAX + 1];
    while !stop.load(Ordering::Acquire) {
        let mut received = false;
        for (socket, endpoint) in sockets.iter().zip(ENDPOINTS) {
            let (len, source) = match socket.recv_from(&mut bytes) {
                Ok(read) => read,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => continue,
                Err(error) => panic!("peer receive failed: {error}"),
            };
            let at = clock.sample().unwrap();
            assert_eq!(source, SocketAddr::from(CLIENT));
            let header = Header::decode(bytes[..HEADER_SIZE].try_into().unwrap()).unwrap();
            let port = socket.local_addr().unwrap().port();
            lock(trace).push(Packet { at, header, port });
            received = true;
            if !silent.load(Ordering::Acquire)
                && let Some(replies) = models.exchange(endpoint, &bytes[..len])
            {
                for reply in replies {
                    assert_eq!(socket.send_to(&reply, source).unwrap(), reply.len());
                }
            }
        }
        if !received {
            thread::sleep(Duration::from_millis(1));
        }
    }
}
