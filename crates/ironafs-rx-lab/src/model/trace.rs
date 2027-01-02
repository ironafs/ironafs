// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deterministic loss and wire observations for the direct programs.

use std::{
    cell::RefCell,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use ironafs_client::{CheckedSend, Datagram, Io, Received, SendCutoff, SendRefusal, WaitMount};
use ironafs_rx::{
    Peer,
    machine::Local,
    packet::{HEADER_SIZE, Header},
};
use ironafs_test_support::SeededClock;
use ironafs_time::{AwakeInstant, Clock};

use super::{ENDPOINTS, ModelLink, Models};

pub(crate) struct Loss {
    pub(crate) armed: Arc<AtomicBool>,
    pub(crate) opcode: u32,
}

pub(crate) struct TraceLink<'a> {
    pub(crate) model: ModelLink,
    pub(crate) clock: &'a SeededClock,
    pub(crate) sent: &'a RefCell<Vec<(AwakeInstant, Vec<u8>)>>,
    pub(crate) loss: Option<Loss>,
}

impl<'a> TraceLink<'a> {
    pub(crate) fn new(
        model: Models,
        clock: &'a SeededClock,
        sent: &'a RefCell<Vec<(AwakeInstant, Vec<u8>)>>,
    ) -> Self {
        Self {
            model: ModelLink::new(model),
            clock,
            sent,
            loss: None,
        }
    }
}

impl Datagram for TraceLink<'_> {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        self.model.receive(bytes)
    }

    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()> {
        self.sent
            .borrow_mut()
            .push((self.clock.awake().unwrap(), bytes.to_vec()));
        if let Some(loss) = &self.loss
            && request(bytes).is_some_and(|(_, opcode)| opcode == loss.opcode)
            && loss.armed.swap(false, Ordering::Relaxed)
        {
            return Io::Accepted(());
        }
        self.model.send(local, peer, bytes)
    }

    fn send_checked(
        &mut self,
        local: Local,
        peer: Peer,
        bytes: &[u8],
        endpoints: [Peer; 2],
        time: &mut dyn FnMut() -> Result<(), SendCutoff>,
    ) -> CheckedSend<Io<()>> {
        checked_send(peer, endpoints, time, || self.send(local, peer, bytes))
    }

    fn wait_mount(&mut self, _: i64) -> Result<WaitMount, std::io::ErrorKind> {
        use ironafs_client::MountEvents;
        Ok(WaitMount::Ready {
            device: MountEvents {
                readable: true,
                error: false,
                hangup: false,
                invalid: false,
            },
            udp: MountEvents::default(),
            stop_byte: false,
        })
    }
}

pub(crate) fn checked_send(
    peer: Peer,
    endpoints: [Peer; 2],
    time: &mut dyn FnMut() -> Result<(), SendCutoff>,
    attempt: impl FnOnce() -> Io<()>,
) -> CheckedSend<Io<()>> {
    assert_eq!(endpoints, ENDPOINTS);
    if !endpoints.contains(&peer) {
        return CheckedSend::Refused(SendRefusal::Destination);
    }
    if let Err(reason) = time() {
        return CheckedSend::Refused(SendRefusal::Cutoff(reason));
    }
    CheckedSend::Attempted {
        result: attempt(),
        cutoff: time().err(),
    }
}

pub(crate) fn request(bytes: &[u8]) -> Option<(Header, u32)> {
    let (raw, body) = bytes.split_first_chunk::<HEADER_SIZE>()?;
    let header = Header::decode(raw).ok()?;
    let opcode = u32::from_be_bytes(*body.first_chunk()?);
    header.starts_incoming().then_some((header, opcode))
}

pub(crate) fn assert_copy(sent: &[(AwakeInstant, Vec<u8>)], opcode: u32, copies: usize) {
    assert_eq!(
        sent.iter()
            .filter(|(_, bytes)| request(bytes).is_some_and(|(head, _)| head.flags == 0x07))
            .count(),
        copies,
        "request copies"
    );
    if copies == 0 {
        return;
    }
    let (at, bytes) = sent
        .iter()
        .find(|(_, bytes)| request(bytes).is_some_and(|(head, _)| head.flags == 0x07))
        .unwrap();
    let (copy, procedure) = request(bytes).unwrap();
    assert_eq!(procedure, opcode);
    let (first_at, first) = sent
        .iter()
        .find(|(_, bytes)| {
            request(bytes).is_some_and(|(head, _)| {
                head.epoch == copy.epoch
                    && head.connection == copy.connection
                    && head.call == copy.call
            })
        })
        .unwrap();
    let (head, _) = request(first).unwrap();
    assert_eq!(head.flags, 0x05);
    assert_eq!(head.sequence, copy.sequence);
    assert_ne!(head.serial, copy.serial);
    assert_eq!(head.service, copy.service);
    assert_eq!(&bytes[HEADER_SIZE..], &first[HEADER_SIZE..]);
    assert_eq!(
        at.checked_duration_since(*first_at),
        Some(Duration::from_secs(1))
    );
}

pub(crate) fn checksum<'a>(bytes: impl Iterator<Item = &'a u8>) -> u64 {
    bytes.fold(0u64, |n, b| n.wrapping_mul(257).wrapping_add(u64::from(*b)))
}
