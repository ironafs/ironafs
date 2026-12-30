// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Callback packet checks shared by the kernel fixture and its trace tests.

use std::ops::Range;

use ironafs_rx::{
    ServiceId,
    packet::{HEADER_SIZE, Header, SendHeader},
};

pub(super) const FIRST_CONTACT: SendHeader = SendHeader {
    epoch: 0x8000_02bc,
    connection: 4,
    call: 1,
    serial: 1,
    service: ServiceId(1),
};
pub(super) const IDLE_QUESTION: SendHeader = SendHeader {
    connection: 8,
    ..FIRST_CONTACT
};
pub(super) const UNANSWERED_QUESTION: SendHeader = SendHeader {
    connection: 12,
    ..FIRST_CONTACT
};
pub(super) const IDENTITY_BYTES: usize = 440;

fn same_call(header: Header, question: SendHeader) -> bool {
    header.epoch == question.epoch
        && header.connection == question.connection
        && header.call == question.call
}

pub(super) fn is_answer(header: Header, len: usize, question: SendHeader, payload: usize) -> bool {
    same_call(header, question)
        && header.service == question.service
        && header.packet_type == 1
        && header.sequence == 1
        && header.flags == 4
        && len == HEADER_SIZE + payload
}

pub(super) fn matches_callbacks(
    packets: impl IntoIterator<Item = (u16, Header, usize)>,
    file_port: u16,
    idle: Range<usize>,
) -> bool {
    let mut callbacks = packets
        .into_iter()
        .enumerate()
        .filter(|(_, (_, header, _))| {
            !header.from_initiator()
                || same_call(*header, IDLE_QUESTION)
                || same_call(*header, UNANSWERED_QUESTION)
        });
    let first_contact = 0..idle.start;
    for (question, payload, window) in [
        (FIRST_CONTACT, IDENTITY_BYTES, first_contact.clone()),
        (
            SendHeader {
                call: 2,
                ..FIRST_CONTACT
            },
            0,
            first_contact,
        ),
        (IDLE_QUESTION, IDENTITY_BYTES, idle),
    ] {
        let Some((index, (port, header, len))) = callbacks.next() else {
            return false;
        };
        if !window.contains(&index)
            || port != file_port
            || !is_answer(header, len, question, payload)
        {
            return false;
        }
    }
    callbacks.next().is_none()
}

#[cfg(test)]
mod tests;
