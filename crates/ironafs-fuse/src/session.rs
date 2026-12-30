// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! One FUSE connection's codec state (fuse-codec.md 5.6, point 3): its
//! phase, and the requests still owed a reply.
//!
//! A [`Session`] is the only way to decode a request and the only way to
//! turn a [`Reply`] into bytes for the device. It issues a request's reply
//! token once for each pending request id, and retires the id when that
//! reply is finished, so a reply cannot be duplicated by decoding a frame
//! twice, sent on another connection, or sent for a request nobody is
//! owed.

use core::sync::atomic::{AtomicU64, Ordering};
use ironafs_vfs::SortedMap;
#[cfg(any(test, feature = "direct-mount"))]
use ironafs_vfs::{Account, Allocation, ReserveError};

use crate::reply::Reply;
use crate::request::{self, DecodeError, Header, Malformed, Phase, Request, RequestError};
use crate::{Opcode, opcode};

#[cfg(test)]
pub(crate) mod tests;

/// The next session's id. Each session takes a distinct one, so a reply
/// can name the session that issued its token.
static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

/// The most requests a session holds owed a reply.
pub const MAX_PENDING: usize = 4096;

/// A reply [`Session::finish`] refused, handed back unwritten.
#[derive(Debug, PartialEq, Eq)]
pub struct Unfinished {
    /// Why it was refused.
    pub error: FinishError,
    /// The reply, still owed to its own session.
    pub reply: Reply,
}

/// A connection's codec state.
#[derive(Debug)]
pub struct Session {
    id: u64,
    phase: Phase,
    /// The request ids whose reply token is outstanding, at most
    /// [`MAX_PENDING`].
    pending: SortedMap<u64, ()>,
    serial_safety: bool,
    #[cfg(any(test, feature = "direct-mount"))]
    terminal: Option<Vec<[u8; crate::reply::HEADER_SIZE]>>,
    /// The id of the INIT whose reply token is outstanding, if any,
    /// whether the INIT was decoded or refused: one at a time, so one INIT
    /// reply settles the protocol.
    init: Option<u64>,
}

/// The serial codec state and the receipts for its fixed storage.
#[cfg(any(test, feature = "direct-mount"))]
#[derive(Debug)]
pub(crate) struct DirectSession<'a> {
    session: Session,
    _charges: [Allocation<'a>; 2],
}

#[cfg(any(test, feature = "direct-mount"))]
impl<'a> DirectSession<'a> {
    /// The last pending slot serves local terminal replies and malformed
    /// requests owed an error. The loop finishes each reply before receiving
    /// another frame, so these operations cannot starve one another.
    pub(crate) fn new(account: &'a Account) -> Result<Self, ReserveError> {
        let pending = SortedMap::fixed(account, MAX_PENDING)?;
        let (mut terminal, terminal_charge) = account.fixed_vec(1)?;
        terminal.push([0; crate::reply::HEADER_SIZE]);
        Ok(Self {
            session: Session {
                pending: pending.0,
                terminal: Some(terminal),
                serial_safety: true,
                ..Session::new()
            },
            _charges: [pending.1, terminal_charge],
        })
    }

    pub(crate) fn decode<'frame>(
        &mut self,
        frame: &'frame [u8],
    ) -> Result<(Header, Request<'frame>), DecodeError> {
        self.session.decode(frame)
    }

    pub(crate) fn finish_with<T>(
        &mut self,
        reply: Reply,
        write: impl FnOnce(&[u8]) -> T,
    ) -> Result<T, Unfinished> {
        self.session.finish_with(reply, write)
    }

    #[cfg(test)]
    pub(crate) fn finish(&mut self, reply: Reply) -> Result<Vec<u8>, Unfinished> {
        self.session.finish(reply)
    }

    #[cfg(test)]
    pub(crate) fn pending(&self) -> usize {
        self.session.pending()
    }

    #[cfg(test)]
    pub(crate) fn terminal_address(&self) -> Option<usize> {
        Some(self.session.terminal.as_ref()?.as_ptr().addr())
    }
}

/// Why [`Session::finish`] refused a reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinishError {
    /// The reply's token came from another session.
    OtherSession,
    /// No request with the reply's id is owed one.
    NotPending,
}

impl core::fmt::Display for FinishError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::OtherSession => "the reply belongs to another fuse session",
            Self::NotPending => "no request with the reply's id is owed one",
        })
    }
}

impl core::error::Error for FinishError {}

impl core::fmt::Display for Unfinished {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.error.fmt(formatter)
    }
}

impl core::error::Error for Unfinished {}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    /// A new connection's state: awaiting INIT, nothing pending.
    #[must_use]
    pub fn new() -> Self {
        Self {
            id: NEXT_SESSION.fetch_add(1, Ordering::Relaxed),
            phase: Phase::AwaitingInit,
            pending: SortedMap::new(),
            serial_safety: false,
            #[cfg(any(test, feature = "direct-mount"))]
            terminal: None,
            init: None,
        }
    }

    /// The negotiated minor, once an INIT reply has been finished.
    #[must_use]
    pub const fn minor(&self) -> Option<u32> {
        match self.phase {
            Phase::AwaitingInit => None,
            Phase::Negotiated { minor } => Some(minor),
        }
    }

    /// How many requests are owed a reply.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    /// Decodes one request read from the device (fuse-codec.md 5.4).
    ///
    /// # Errors
    ///
    /// As [`request`]'s decoding says.
    pub fn decode<'a>(&mut self, bytes: &'a [u8]) -> Result<(Header, Request<'a>), DecodeError> {
        let mut refuse_ordinary = false;
        if let Some(header) = request::peek_header(bytes) {
            // A request whose id is still owed a reply is refused, whatever
            // its opcode, with no reply: a reply under that id would answer
            // the earlier request (5.6, point 3).
            if self.pending.contains_key(&header.unique) {
                return Err(DecodeError::Request(RequestError::unanswered(
                    header,
                    Malformed::DuplicateUnique,
                )));
            }
            if opcode::takes_reply(header.opcode) {
                // Past the cap no token is issued (5.6, point 3).
                if self.pending.reserve_bounded(MAX_PENDING).is_err() {
                    return Err(DecodeError::Request(RequestError::unanswered(
                        header,
                        Malformed::Overloaded,
                    )));
                }
                // One INIT at a time: a second is refused with an error reply,
                // which settles nothing.
                if self.init.is_some() && Opcode::from_u32(header.opcode) == Some(Opcode::Init) {
                    self.pending.insert(header.unique, ());
                    return Err(DecodeError::Request(RequestError::answered(
                        header,
                        Malformed::InitPending,
                        self.id,
                    )));
                }
                refuse_ordinary = self.serial_safety
                    && self.pending.len() == MAX_PENDING - 1
                    && !opcode::serial_terminal(header.opcode);
            }
        }
        let result = request::decode(bytes, self.phase, self.id, refuse_ordinary);
        let issued = match &result {
            Ok((header, _)) => Some(header),
            Err(DecodeError::Request(error)) if error.errno().is_some() => Some(&error.header),
            Err(_) => None,
        };
        if let Some(header) = issued
            && opcode::takes_reply(header.opcode)
        {
            self.pending.insert(header.unique, ());
            // Any INIT given a token before the protocol is settled, a
            // refused one included, holds the guard until its reply is
            // finished.
            if self.phase == Phase::AwaitingInit
                && Opcode::from_u32(header.opcode) == Some(Opcode::Init)
            {
                self.init = Some(header.unique);
            }
        }
        result
    }

    /// The bytes to write for `reply`, retiring its request id. A finished
    /// INIT reply that settled the protocol moves the session to its minor.
    ///
    /// # Errors
    ///
    /// [`Unfinished`], holding the reply unwritten, for a reply of another
    /// session or one no request is owed. Neither changes this session.
    pub fn finish(&mut self, reply: Reply) -> Result<Vec<u8>, Unfinished> {
        self.accept(reply).map(Reply::into_bytes)
    }

    #[cfg(any(test, feature = "direct-mount"))]
    fn finish_with<T>(
        &mut self,
        reply: Reply,
        write: impl FnOnce(&[u8]) -> T,
    ) -> Result<T, Unfinished> {
        let reply = self.accept(reply)?;
        let workspace = self.terminal.as_mut().and_then(|slots| slots.first_mut());
        Ok(reply.with_bytes(workspace, write))
    }

    fn accept(&mut self, reply: Reply) -> Result<Reply, Unfinished> {
        if reply.session() != self.id {
            return Err(Unfinished {
                error: FinishError::OtherSession,
                reply,
            });
        }
        if self.pending.remove(&reply.unique()).is_none() {
            return Err(Unfinished {
                error: FinishError::NotPending,
                reply,
            });
        }
        if self.init == Some(reply.unique()) {
            self.init = None;
        }
        if let Some(negotiated) = reply.negotiated() {
            self.phase = Phase::Negotiated {
                minor: negotiated.minor(),
            };
        }
        Ok(reply)
    }
}
