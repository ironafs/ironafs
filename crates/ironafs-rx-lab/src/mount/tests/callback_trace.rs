// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Callback packet fixtures and trace checks.

use std::ops::Range;
use std::time::Duration;

use ironafs_rx::{
    ServiceId,
    packet::{HEADER_SIZE, Header, SendHeader},
};
use ironafs_time::{BootDeadline, BootInstant};

pub(super) const FIRST_CONTACT: SendHeader = SendHeader {
    epoch: 0x8000_02bc,
    connection: 4,
    call: 1,
    serial: 1,
    service: ServiceId(1),
};
pub(super) const RESET_QUESTION: SendHeader = SendHeader {
    call: 2,
    serial: 3,
    ..FIRST_CONTACT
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

pub(in crate::mount) fn reset_question(key: SendHeader) -> Vec<u8> {
    let mut reset = [0; 48];
    reset[..4].copy_from_slice(&213_u32.to_be_bytes());
    crate::model::packet(key, 1, 1, 5, &reset)
}

pub(super) fn same_call(header: Header, question: SendHeader) -> bool {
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

pub(super) fn identity_allowance_ready(
    packets: impl IntoIterator<Item = (u16, Header, usize, BootInstant)>,
    file_port: u16,
) -> BootDeadline {
    let reset_received_by = packets
        .into_iter()
        .find_map(|(port, header, len, received_by)| {
            (port == file_port && is_answer(header, len, RESET_QUESTION, 0)).then_some(received_by)
        })
        .expect("missing first-contact reset answer");
    // The reset answer cannot precede the client's charge for sending the identity answer.
    BootDeadline::after(reset_received_by, Duration::from_millis(1010)).unwrap()
}

fn valid_identity(payload: &[u8]) -> bool {
    let (words, trailing) = payload.as_chunks::<4>();
    trailing.is_empty()
        && words.len() == IDENTITY_BYTES / 4
        && words.iter().enumerate().all(|(index, word)| match index {
            1 => true,
            2 | 3 => word.starts_with(&[0; 2]),
            4..=11 => word.starts_with(&[0; 3]),
            108 => *word == 1_u32.to_be_bytes(),
            _ => *word == [0; 4],
        })
}

pub(super) fn matches_callbacks<'a>(
    packets: impl IntoIterator<Item = (u16, Header, usize, &'a [u8])>,
    file_port: u16,
    idle: Range<usize>,
) -> bool {
    let mut callbacks = packets
        .into_iter()
        .enumerate()
        .filter(|(_, (_, header, _, _))| {
            !header.from_initiator()
                || same_call(*header, IDLE_QUESTION)
                || same_call(*header, UNANSWERED_QUESTION)
        });
    let first_contact = 0..idle.start;
    let mut first_identity = None;
    for (question, payload, window) in [
        (FIRST_CONTACT, IDENTITY_BYTES, first_contact.clone()),
        (RESET_QUESTION, 0, first_contact),
        (IDLE_QUESTION, IDENTITY_BYTES, idle),
    ] {
        let Some((index, (port, header, len, body))) = callbacks.next() else {
            return false;
        };
        if !window.contains(&index)
            || port != file_port
            || !is_answer(header, len, question, payload)
        {
            return false;
        }
        if question.connection == IDLE_QUESTION.connection {
            if first_identity != Some(body) {
                return false;
            }
        } else if payload == IDENTITY_BYTES {
            if !valid_identity(body) {
                return false;
            }
            first_identity = Some(body);
        }
    }
    callbacks.next().is_none()
}

#[cfg(test)]
mod tests;
