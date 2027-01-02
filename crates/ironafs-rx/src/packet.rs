// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Borrowed Rx packets and caller-buffer encoding (rx.md, 5.1–5.5 and Q1).

use core::{error::Error, fmt};

use crate::{NullClass, Peer, SecurityObject, ServiceId};

/// Fixed header size in octets.
pub const HEADER_SIZE: usize = 28;
/// Maximum datagram size, including ignored bytes.
pub const PACKET_MAX: usize = 1444;
/// Maximum DATA payload with the null class.
pub const PAYLOAD_MAX: usize = PACKET_MAX - HEADER_SIZE;

pub(crate) const DATA: u8 = 1;
const ACK: u8 = 2;
pub(crate) const ABORT: u8 = 4;
const INITIATOR: u8 = 0x01;
const REQUEST_ACK: u8 = 0x02;
const LAST: u8 = 0x04;
const EXTENDED: u8 = 0x08;
const JUMBO: u8 = 0x20;
const ACK_FIXED: usize = 18;
const ACK_RESERVED: usize = 3;
const ACK_TRAILERS: [u32; 4] = [1444, 1444, 32, 1];
const ACK_BODY_MIN: usize = ACK_FIXED + ACK_RESERVED + 16;
pub(crate) const PLAIN_ACK_SIZE: usize = HEADER_SIZE + ACK_BODY_MIN;

/// Raw header fields. The two identity words are preserved whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    /// Epoch word.
    pub epoch: u32,
    /// Connection word.
    pub connection: u32,
    /// Call number.
    pub call: u32,
    /// DATA sequence; ignored on other types.
    pub sequence: u32,
    /// Packet serial.
    pub serial: u32,
    /// Packet type octet.
    pub packet_type: u8,
    /// Flags as received, including bits the receiver ignores.
    pub flags: u8,
    /// Service-specific status, ignored on receipt.
    pub user_status: u8,
    /// Security-class index.
    pub security_index: u8,
    /// Class-specific field, ignored on the null class.
    pub security_specific: u16,
    /// Service identifier.
    pub service: ServiceId,
}

impl Header {
    /// Reads fixed header fields before applying any placement rules.
    ///
    /// # Errors
    ///
    /// Returns `TooShort` if the fixed header cannot be read.
    pub fn decode(head: &[u8; HEADER_SIZE]) -> Result<Self, DropReason> {
        let (
            [
                epoch,
                connection,
                call,
                sequence,
                serial,
                [kind, flags, status, index],
                [s0, s1, id0, id1],
            ],
            [],
        ) = head.as_chunks::<4>()
        else {
            return Err(DropReason::TooShort);
        };
        Ok(Self {
            epoch: u32::from_be_bytes(*epoch),
            connection: u32::from_be_bytes(*connection),
            call: u32::from_be_bytes(*call),
            sequence: u32::from_be_bytes(*sequence),
            serial: u32::from_be_bytes(*serial),
            packet_type: *kind,
            flags: *flags,
            user_status: *status,
            security_index: *index,
            security_specific: u16::from_be_bytes([*s0, *s1]),
            service: ServiceId(u16::from_be_bytes([*id0, *id1])),
        })
    }

    /// Whether this header can start a single-packet incoming call.
    #[must_use]
    pub const fn starts_incoming(self) -> bool {
        self.packet_type == DATA
            && self.sequence == 1
            && self.connection.trailing_zeros() >= 2
            && self.call != 0
            && self.call <= NUMBER_MAX
            && matches!(self.flags, 0x05 | 0x07)
    }

    /// Whether the packet came from the connection initiator.
    #[must_use]
    pub const fn from_initiator(self) -> bool {
        self.flags & INITIATOR != 0
    }

    /// Whether this DATA or ACK carries the request-ack flag.
    #[must_use]
    pub const fn requests_ack(self) -> bool {
        matches!(self.packet_type, DATA | ACK) && self.flags & REQUEST_ACK != 0
    }

    /// Whether this DATA carries the last-packet flag.
    #[must_use]
    pub const fn is_last(self) -> bool {
        self.packet_type == DATA && self.flags & LAST != 0
    }
}

/// The first packet refusal, with no peer data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropReason {
    /// Datagram exceeds the byte cap.
    TooLong,
    /// Datagram lacks a complete header.
    TooShort,
    /// Source is an IPv4-mapped IPv6 endpoint.
    MappedSource,
    /// Source port is zero.
    BadSource,
    /// Type is outside the assigned range.
    UnknownType,
    /// Type is outside the supported subset.
    UnusedType,
    /// A DATA or ACK has call number zero.
    BadContext,
    /// DATA carries the jumbo flag.
    Jumbo,
    /// Packet has no eligible call context.
    Unmatched,
    /// Plain ACK lacks the full table and trailer.
    AckShort,
    /// ACK carries the extended-SACK flag.
    AckTrailerCount,
    /// ABORT body is not four octets.
    AbortLength,
    /// DATA has sequence zero.
    BadSequence,
    /// Nonfinal DATA has no payload.
    EmptyData,
    /// ACK reports an unsent sequence or a zero first packet.
    AckInvalid,
    /// ACK moves the cumulative position backwards.
    AckBackwards,
    /// DATA is inconsistent with the accepted end of the reply.
    AfterLast,
    /// Call number is outside the allowed advancing range.
    StaleCall,
    /// Service or procedure is unavailable.
    NoService,
    /// A start names an unregistered security index.
    BadSecurityIndex,
    /// A first-read resource or quota limit refused the candidate.
    OverloadDropped,
    /// An incoming reply reached its deadline.
    ReplyExpired,
    /// A datagram could not be encoded.
    EncodeRefused,
    /// The answer exceeds the service's send budget.
    ReplyRefused,
}

impl fmt::Display for DropReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLong => "too_long",
            Self::TooShort => "too_short",
            Self::MappedSource => "mapped_source",
            Self::BadSource => "bad_source",
            Self::UnknownType => "unknown_type",
            Self::UnusedType => "unused_type",
            Self::BadContext => "bad_context",
            Self::Jumbo => "jumbo",
            Self::Unmatched => "unmatched",
            Self::AckShort => "ack_short",
            Self::AckTrailerCount => "ack_trailer_count",
            Self::AbortLength => "abort_length",
            Self::BadSequence => "bad_sequence",
            Self::EmptyData => "empty_data",
            Self::AckInvalid => "ack_invalid",
            Self::AckBackwards => "ack_backwards",
            Self::AfterLast => "after_last",
            Self::StaleCall => "stale_call",
            Self::NoService => "no_service",
            Self::BadSecurityIndex => "bad_security_index",
            Self::OverloadDropped => "overload_dropped",
            Self::ReplyExpired => "reply_expired",
            Self::EncodeRefused => "encode_refused",
            Self::ReplyRefused => "reply_refused",
        })
    }
}

impl Error for DropReason {}

/// Normalises the source for lookup. The driver supplies the address in the
/// receiving socket's family. Ordinary IPv4 and IPv6 endpoints are kept whole.
///
/// # Errors
///
/// Drops mapped IPv6 sources first, then sources with port zero.
pub fn normalize_peer(peer: Peer) -> Result<Peer, DropReason> {
    if let core::net::SocketAddr::V6(addr) = peer.0
        && addr.ip().to_ipv4_mapped().is_some()
    {
        return Err(DropReason::MappedSource);
    }
    if peer.0.port() == 0 {
        return Err(DropReason::BadSource);
    }
    Ok(peer)
}

/// A borrowed receive prefix before size, source or placement validation.
pub struct Packet<'a> {
    bytes: &'a [u8],
    header: Option<Header>,
    cut: bool,
}

impl<'a> Packet<'a> {
    /// Reads the header once, where the prefix includes it.
    #[must_use]
    pub fn new(bytes: &'a [u8], cut: bool) -> Self {
        Self {
            bytes,
            header: bytes
                .first_chunk()
                .and_then(|head| Header::decode(head).ok()),
            cut,
        }
    }

    /// The received type and any direction flags, even in a short prefix.
    #[must_use]
    pub fn type_and_flags(&self) -> Option<(u8, Option<u8>)> {
        if let Some(header) = self.header {
            return Some((header.packet_type, Some(header.flags)));
        }
        Some((*self.bytes.get(20)?, self.bytes.get(21).copied()))
    }

    /// Whether the initiator bit is present and set, even in a short prefix.
    #[must_use]
    pub fn from_initiator(&self) -> bool {
        self.type_and_flags()
            .and_then(|(_, flags)| flags)
            .is_some_and(|flags| flags & INITIATOR != 0)
    }

    /// The header and complete body of an uncut datagram, before validation.
    #[must_use]
    pub fn header_and_body(&self) -> Option<(Header, &'a [u8])> {
        if self.cut {
            return None;
        }
        Some((self.header?, self.bytes.get(HEADER_SIZE..)?))
    }

    /// Checks the packet for role dispatch. Either direction of nonzero
    /// ABORT can reach lookup.
    ///
    /// # Errors
    ///
    /// Returns the first applicable pre-lookup drop reason.
    pub fn route(&self, source: Peer) -> Result<Frame<'a>, DropReason> {
        if self.cut || self.bytes.len() > PACKET_MAX {
            return Err(DropReason::TooLong);
        }
        let (header, body) = self.header_and_body().ok_or(DropReason::TooShort)?;
        let peer = normalize_peer(source)?;
        match header.packet_type {
            DATA | ACK if header.call == 0 => return Err(DropReason::BadContext),
            DATA if header.flags & JUMBO != 0 => return Err(DropReason::Jumbo),
            ABORT if header.call == 0 => {
                return Err(DropReason::Unmatched);
            }
            DATA | ACK | ABORT => {}
            3 | 5..=13 => return Err(DropReason::UnusedType),
            _ => return Err(DropReason::UnknownType),
        }
        Ok(Frame { header, peer, body })
    }
}

impl fmt::Debug for Packet<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Packet").finish_non_exhaustive()
    }
}

/// Header and source that passed the checks preceding lookup.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Frame<'a> {
    header: Header,
    peer: Peer,
    body: &'a [u8],
}

impl<'a> Frame<'a> {
    /// Decodes the header and checks size, source, type, context and jumbo flag.
    /// An ABORT with call number 0 or the client-initiated flag is refused
    /// as `unmatched` here (rx.md, Q1, row 7).
    ///
    /// # Errors
    ///
    /// Returns the first applicable drop reason.
    pub fn decode(datagram: &'a [u8], source: Peer) -> Result<Self, DropReason> {
        let frame = Self::decode_routed(datagram, source)?;
        if frame.header.packet_type == ABORT && frame.header.from_initiator() {
            return Err(DropReason::Unmatched);
        }
        Ok(frame)
    }

    /// Decodes a frame for role dispatch. Either direction of nonzero
    /// ABORT can reach lookup. Callers check the exact live call before
    /// interpreting an ABORT body.
    ///
    /// # Errors
    ///
    /// Returns the first applicable pre-lookup drop reason.
    pub fn decode_routed(datagram: &'a [u8], source: Peer) -> Result<Self, DropReason> {
        Packet::new(datagram, false).route(source)
    }

    /// The raw header, available for lookup before body interpretation.
    #[must_use]
    pub const fn header(self) -> Header {
        self.header
    }

    /// The normalised source endpoint for lookup.
    #[must_use]
    pub const fn peer(self) -> Peer {
        self.peer
    }

    /// Interprets the body using the class selected by the caller.
    /// The caller has matched the connection and live call, checked ABORT
    /// eligibility, compared the wire service id and security index with the
    /// connection's values, and selected its stored class (rx.md, 5.4,
    /// points 7, 8 and 15; 5.9, point 1). This function checks the ABORT
    /// length itself (5.4, point 13).
    ///
    /// # Errors
    ///
    /// Returns the first applicable body refusal.
    pub fn decode_body(self, class: NullClass) -> Result<Body<'a>, DropReason> {
        match self.header.packet_type {
            DATA => {
                if self.header.sequence == 0 {
                    return Err(DropReason::BadSequence);
                }
                let payload = class.open(&self.header, self.body);
                if payload.is_empty() && !self.header.is_last() {
                    return Err(DropReason::EmptyData);
                }
                Ok(Body::Data(payload))
            }
            ACK => self.decode_ack().map(Body::Ack),
            ABORT => self
                .body
                .try_into()
                .map(i32::from_be_bytes)
                .map(Body::Abort)
                .map_err(|_| DropReason::AbortLength),
            _ => Err(DropReason::UnusedType),
        }
    }

    fn decode_ack(self) -> Result<AckBody<'a>, DropReason> {
        if self.header.flags & EXTENDED != 0 {
            return Err(DropReason::AckTrailerCount);
        }
        let (fixed, tail) = self
            .body
            .split_first_chunk::<ACK_FIXED>()
            .ok_or(DropReason::AckShort)?;
        let ([[b0, b1, s0, s1], first, previous, serial], [reason, count]) = fixed.as_chunks::<4>()
        else {
            return Err(DropReason::AckShort);
        };
        let (entries, tail) = tail
            .split_at_checked(usize::from(*count))
            .ok_or(DropReason::AckShort)?;
        let words = tail
            .get(ACK_RESERVED..)
            .and_then(|bytes| bytes.first_chunk::<16>())
            .ok_or(DropReason::AckShort)?;
        let (trailers, _) = words.as_chunks::<4>();
        let trailers = <&[[u8; 4]; 4]>::try_from(trailers)
            .map_err(|_| DropReason::AckShort)?
            .map(u32::from_be_bytes);
        Ok(AckBody {
            buffer_space: u16::from_be_bytes([*b0, *b1]),
            max_skew: u16::from_be_bytes([*s0, *s1]),
            first_packet: u32::from_be_bytes(*first),
            previous_packet: u32::from_be_bytes(*previous),
            serial: u32::from_be_bytes(*serial),
            reason: *reason,
            entries,
            trailers,
        })
    }
}

impl fmt::Debug for Frame<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Frame").finish_non_exhaustive()
    }
}

/// Packet contents after body checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body<'a> {
    /// DATA payload in place.
    Data(&'a [u8]),
    /// Plain ACK.
    Ack(AckBody<'a>),
    /// Received signed ABORT code.
    Abort(i32),
}

/// Plain ACK fields (rx.md, 5.1, point 5 and Q1, row 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AckBody<'a> {
    /// Uninterpreted buffer space.
    pub buffer_space: u16,
    /// Uninterpreted maximum skew.
    pub max_skew: u16,
    /// First packet word.
    pub first_packet: u32,
    /// Previous packet word.
    pub previous_packet: u32,
    /// Echoed serial word.
    pub serial: u32,
    /// Reason octet, including unassigned values.
    pub reason: u8,
    /// The N base report octets, in place.
    pub entries: &'a [u8],
    /// Maximum size, recommended size, receive window, packets per jumbogram.
    pub trailers: [u32; 4],
}

impl AckBody<'_> {
    /// Selective reports in order, one per base octet.
    pub fn reports(&self) -> impl ExactSizeIterator<Item = bool> + '_ {
        self.entries.iter().map(|entry| entry & 1 != 0)
    }
}

/// Identity and serial for a packet on a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SendHeader {
    /// Whole epoch word. The outgoing encoder requires bit 31 clear.
    pub epoch: u32,
    /// Whole connection word.
    pub connection: u32,
    /// Nonzero call number.
    pub call: u32,
    /// Serial for this transmission.
    pub serial: u32,
    /// Bound service identifier.
    pub service: ServiceId,
}

/// The three ACK forms Q1 row 6 permits. The caller selects a form after
/// checking call state and the packet or timer that triggered the ACK.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutgoingAck {
    /// Reason 1, echoing request-ack DATA.
    Requested {
        /// First missing sequence after draining.
        first_packet: u32,
        /// Sequence of the DATA that asked for the ACK.
        previous_packet: u32,
        /// Serial of that DATA.
        serial: u32,
    },
    /// Reason 8, on pace, delay or completion.
    Delay {
        /// First missing sequence after draining.
        first_packet: u32,
    },
    /// Reason 7, echoing a PING before any reply DATA.
    PingResponse {
        /// Serial of the PING.
        serial: u32,
    },
}

impl OutgoingAck {
    pub(crate) const fn first_packet(self) -> u32 {
        match self {
            Self::Requested { first_packet, .. } | Self::Delay { first_packet } => first_packet,
            Self::PingResponse { .. } => 1,
        }
    }
}

/// A packet could not be written. The output remains untouched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EncodeRefused;

impl fmt::Display for EncodeRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("encode_refused")
    }
}

impl Error for EncodeRefused {}

/// Writes one outgoing request DATA packet. Returns the octets written.
///
/// # Errors
///
/// Refuses an invalid outgoing identity, an empty or oversized payload,
/// or an output slice too short for the packet.
///
/// # Examples
///
/// ```
/// use ironafs_rx::{ServiceId, packet::{SendHeader, encode_request}};
///
/// let header = SendHeader { epoch: 1, connection: 4, call: 1, serial: 1, service: ServiceId(1) };
/// let mut out = [0; 32];
/// assert_eq!(encode_request(header, &[0, 0, 0, 7], &mut out), Ok(32));
/// ```
pub fn encode_request(
    header: SendHeader,
    payload: &[u8],
    out: &mut [u8],
) -> Result<usize, EncodeRefused> {
    encode_request_data(header, payload, false, out)
}

pub(crate) fn encode_request_data(
    header: SendHeader,
    payload: &[u8],
    retransmission: bool,
    out: &mut [u8],
) -> Result<usize, EncodeRefused> {
    if payload.is_empty() || header.epoch & 0x8000_0000 != 0 {
        return Err(EncodeRefused);
    }
    let flags = INITIATOR | LAST | if retransmission { REQUEST_ACK } else { 0 };
    encode_data(header, payload, flags, out)
}

/// Writes a one-packet acceptor reply with the initiator's whole identity.
///
/// # Errors
///
/// Refuses a nonzero channel, an out-of-range call number, an oversized
/// payload or a short output buffer. An empty final payload is valid.
pub fn encode_reply(
    header: SendHeader,
    payload: &[u8],
    out: &mut [u8],
) -> Result<usize, EncodeRefused> {
    if header.connection & 3 != 0 || header.call > NUMBER_MAX {
        return Err(EncodeRefused);
    }
    encode_data(header, payload, LAST, out)
}

/// Highest usable call number.
pub const NUMBER_MAX: u32 = 0x7fff_ffff;

pub(crate) fn next_serial(previous: u32) -> u32 {
    previous.checked_add(1).unwrap_or(1)
}

fn encode_data(
    header: SendHeader,
    payload: &[u8],
    flags: u8,
    out: &mut [u8],
) -> Result<usize, EncodeRefused> {
    if payload.len() > PAYLOAD_MAX {
        return Err(EncodeRefused);
    }
    let length = HEADER_SIZE
        .checked_add(payload.len())
        .ok_or(EncodeRefused)?;
    let (head, body) = packet_output(header, length, out)?;
    let mut wire = send_header(header, DATA, 1, flags);
    let sealed = NullClass.seal(&wire, payload);
    wire.security_specific = sealed.security_specific;
    write_header(wire, head);
    body.copy_from_slice(sealed.payload);
    Ok(length)
}

/// Writes one full plain ACK. Returns the octets written.
///
/// # Errors
///
/// Refuses an invalid outgoing identity, a zero first sequence, a triggering
/// DATA sequence outside `1..first_packet`, or an output slice too short.
pub fn encode_ack(
    header: SendHeader,
    ack: OutgoingAck,
    out: &mut [u8],
) -> Result<usize, EncodeRefused> {
    let first = ack.first_packet();
    let (previous, serial, reason) = match ack {
        OutgoingAck::Requested {
            previous_packet,
            serial,
            ..
        } if previous_packet != 0 && previous_packet < first => (previous_packet, serial, 1),
        OutgoingAck::Requested { .. } => return Err(EncodeRefused),
        OutgoingAck::Delay { .. } => (first.checked_sub(1).ok_or(EncodeRefused)?, 0, 8),
        OutgoingAck::PingResponse { serial } => (0, serial, 7),
    };
    if header.epoch & 0x8000_0000 != 0 {
        return Err(EncodeRefused);
    }
    let length = PLAIN_ACK_SIZE;
    let (head, body) = packet_output(header, length, out)?;
    let (prefix, trailers) = body
        .split_first_chunk_mut::<{ ACK_FIXED + ACK_RESERVED }>()
        .ok_or(EncodeRefused)?;
    write_header(send_header(header, ACK, 0, 0x21), head);
    let (words, rest) = prefix.as_chunks_mut::<4>();
    for (slot, word) in words.iter_mut().zip([
        [0; 4],
        first.to_be_bytes(),
        previous.to_be_bytes(),
        serial.to_be_bytes(),
        [reason, 0, 0, 0],
    ]) {
        *slot = word;
    }
    rest.fill(0);
    for (slot, word) in trailers.as_chunks_mut::<4>().0.iter_mut().zip(ACK_TRAILERS) {
        *slot = word.to_be_bytes();
    }
    Ok(length)
}

fn packet_output(
    header: SendHeader,
    length: usize,
    out: &mut [u8],
) -> Result<(&mut [u8; HEADER_SIZE], &mut [u8]), EncodeRefused> {
    if header.call == 0 {
        return Err(EncodeRefused);
    }
    out.get_mut(..length)
        .and_then(<[u8]>::split_first_chunk_mut)
        .ok_or(EncodeRefused)
}

fn send_header(header: SendHeader, packet_type: u8, sequence: u32, flags: u8) -> Header {
    Header {
        epoch: header.epoch,
        connection: header.connection,
        call: header.call,
        sequence,
        serial: header.serial,
        packet_type,
        flags,
        user_status: 0,
        security_index: NullClass.index(),
        security_specific: 0,
        service: header.service,
    }
}

fn write_header(header: Header, out: &mut [u8; HEADER_SIZE]) {
    let [s0, s1] = header.security_specific.to_be_bytes();
    let [id0, id1] = header.service.0.to_be_bytes();
    let words = [
        header.epoch.to_be_bytes(),
        header.connection.to_be_bytes(),
        header.call.to_be_bytes(),
        header.sequence.to_be_bytes(),
        header.serial.to_be_bytes(),
        [
            header.packet_type,
            header.flags,
            header.user_status,
            header.security_index,
        ],
        [s0, s1, id0, id1],
    ];
    for (slot, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        *slot = word;
    }
}

#[cfg(test)]
mod tests;
