// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Immutable procedure descriptors for the single-packet service.

use core::fmt;

use crate::ServiceId;
use crate::packet::{DropReason, HEADER_SIZE};

const REQUEST_MAX: usize = 48;
pub(super) const REPLY_MAX: usize = 440;

/// The request shape of a registered procedure.
#[derive(Clone, Copy)]
pub enum Request<'a> {
    /// Match a leading word and the whole payload length.
    Word {
        /// Procedure word in host order.
        word: u32,
        /// Whole payload length including the word.
        length: usize,
    },
    /// Match the entire payload, including the procedure word.
    Exact(&'a [u8]),
}

impl Request<'_> {
    fn word(self) -> Option<u32> {
        match self {
            Self::Word { word, .. } => Some(word),
            Self::Exact(bytes) => bytes.first_chunk().copied().map(u32::from_be_bytes),
        }
    }

    fn len(self) -> usize {
        match self {
            Self::Word { length, .. } => length,
            Self::Exact(bytes) => bytes.len(),
        }
    }

    fn matches(self, payload: &[u8]) -> bool {
        match self {
            Self::Word { length, .. } => payload.len() == length,
            Self::Exact(bytes) => payload == bytes,
        }
    }
}

impl fmt::Debug for Request<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request").finish_non_exhaustive()
    }
}

/// A complete request shape and the corresponding fixed reply.
#[derive(Clone, Copy)]
pub struct Procedure<'a> {
    /// Required request shape.
    pub request: Request<'a>,
    /// Reply payload.
    pub reply: &'a [u8],
    /// Whether the reply uses the single address-wide exception.
    pub identity: bool,
}

impl fmt::Debug for Procedure<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Procedure").finish_non_exhaustive()
    }
}

/// A service value did not fit the single-packet profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadService;

impl fmt::Display for BadService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid first-read service")
    }
}

impl core::error::Error for BadService {}

#[derive(Clone, Copy)]
pub(super) struct Service<'a> {
    pub id: ServiceId,
    procedures: &'a [Procedure<'a>],
}

impl<'a> Service<'a> {
    pub(super) fn new(
        id: ServiceId,
        procedures: &'a [Procedure<'a>],
        bytes: usize,
    ) -> Result<Self, BadService> {
        let mut charge = size_of_val(procedures);
        let mut previous = None;
        let mut identity = false;
        for procedure in procedures {
            let word = procedure.request.word().ok_or(BadService)?;
            if previous.is_some_and(|prior| word <= prior)
                || !(4..=REQUEST_MAX).contains(&procedure.request.len())
                || procedure.reply.len() > REPLY_MAX
                || (procedure.identity && identity)
            {
                return Err(BadService);
            }
            let request = match procedure.request {
                Request::Word { .. } => 0,
                Request::Exact(bytes) => bytes.len(),
            };
            charge = charge
                .checked_add(request)
                .and_then(|sum| sum.checked_add(procedure.reply.len()))
                .filter(|&sum| sum <= bytes)
                .ok_or(BadService)?;
            previous = Some(word);
            identity |= procedure.identity;
        }
        Ok(Self { id, procedures })
    }

    pub(super) fn answer(self, payload: &[u8]) -> Result<Procedure<'a>, DropReason> {
        let word = payload
            .first_chunk()
            .copied()
            .map(u32::from_be_bytes)
            .ok_or(DropReason::NoService)?;
        let index = self
            .procedures
            .binary_search_by_key(&Some(word), |item| item.request.word())
            .map_err(|_| DropReason::NoService)?;
        let procedure = self
            .procedures
            .get(index)
            .filter(|item| item.request.matches(payload))
            .ok_or(DropReason::NoService)?;
        let received = HEADER_SIZE.checked_add(payload.len());
        let sent = HEADER_SIZE.checked_add(procedure.reply.len());
        if !procedure.identity
            && received
                .and_then(|length| length.checked_mul(2))
                .zip(sent)
                .is_none_or(|(budget, sent)| sent > budget)
        {
            return Err(DropReason::ReplyRefused);
        }
        Ok(*procedure)
    }
}
