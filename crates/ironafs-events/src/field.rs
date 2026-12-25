// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Field values: the closed list of types that can become a field, the
//! refusal of every other type, server-supplied text (which keeps no byte
//! of what arrived), and the bounded typed audit envelope
//! (`docs/specs/events.md` §5.2 and §5.3; ADR 0004, O5, points 1 to 3, and
//! O9, point 3).

use alloc::string::String;
use core::error::Error;
use core::fmt;

use crate::catalogue::FieldKind;
use crate::render::push_decimal;
use crate::sink::{Count, Sink};
use crate::syslog::{HOSTNAME_MAX, is_print_us_ascii};

#[cfg(test)]
mod tests;

/// What a secret type's `Debug` and `Display` print (ADR 0004, O5, point
/// 1).
pub const REDACTION_MARKER: &str = "[redacted]";

/// What follows a server text value that was left out to fit, or of which
/// more bytes arrived than were counted (`docs/specs/events.md` §5.3,
/// point 3).
pub const TRUNCATION_MARKER: &str = "[truncated]";

/// The most bytes of server text counted (`docs/specs/events.md` §5.3,
/// point 1).
pub const SERVER_TEXT_MAX: usize = 256;

/// The longest Windows security identifier accepted in an audit envelope:
/// `S-1-`, a decimal identifier authority below 2^32, and up to 15 32-bit
/// sub-authorities (`docs/specs/events.md` §5.2, point 7).
pub const AUDIT_SID_MAX: usize = 179;

/// The longest AFS principal name accepted in an audit envelope: up to
/// 130 bytes for a local name or `name/instance`, `@`, and the 253-byte
/// longest cell name (`docs/specs/events.md` §5.2, point 7).
pub const AUDIT_PRINCIPAL_MAX: usize = 384;

/// The most sub-authorities in a Windows security identifier accepted in
/// an audit envelope.
const SID_SUB_AUTHORITIES_MAX: usize = 15;

/// Prefix of the stand-in written when a principal name cannot meet
/// [`AuditPrincipalName::new`]'s rules (`docs/specs/events.md` §5.2,
/// point 7).
const UNUSABLE_PRINCIPAL_PREFIX: &str = "[unusable-principal:len=";

/// Writes [`REDACTION_MARKER`]: the whole of a secret type's `Debug` and
/// `Display` (`docs/specs/events.md` §5.2, point 5).
///
/// ```
/// use core::fmt;
///
/// struct SessionKey([u8; 16]);
///
/// impl fmt::Debug for SessionKey {
///     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
///         ironafs_events::write_redacted(formatter)
///     }
/// }
///
/// assert_eq!(format!("{:?}", SessionKey([7; 16])), "[redacted]");
/// ```
///
/// # Errors
///
/// Returns the formatter's error.
pub fn write_redacted(formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str(REDACTION_MARKER)
}

mod sealed {
    use super::{Reference, ServerText};

    /// A field value inside an event. It is not part of the public
    /// interface: values are built only through
    /// [`FieldSource`](super::FieldSource).
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum Value {
        Unsigned(u64),
        Signed(i64),
        Bool(bool),
        Static(&'static str),
        ServerText(ServerText),
        Reference(Reference),
    }

    /// Seals [`FieldSource`](super::FieldSource): no other crate can name
    /// this trait, so none can add a type to the list.
    pub trait Sealed {
        fn into_value(self) -> Value;
    }
}

pub(crate) use sealed::Value;

/// A type that can become an event field: exactly `u8`, `u16`, `u32`,
/// `u64`, `i32`, `i64`, `bool`, `&'static str`, [`ServerText`] and
/// [`Reference`] (`docs/specs/events.md` §5.2).
///
/// The trait is sealed, so the compiler refuses every other type as a
/// field. A secret (a token, a key, a session key, a Kerberos ticket) is
/// refused:
///
/// ```compile_fail,E0277
/// use ironafs_events::{Event, Role, catalogue};
///
/// struct SessionKey([u8; 16]);
///
/// let _ = Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon)
///     .and_then(|builder| builder.with("volume", SessionKey([0; 16])));
/// ```
///
/// and no other crate can add one to the list:
///
/// ```compile_fail,E0277
/// struct SessionKey([u8; 16]);
///
/// impl ironafs_events::FieldSource for SessionKey {}
/// ```
pub trait FieldSource: sealed::Sealed {}

macro_rules! unsigned_source {
    ($($type:ty),*) => {$(
        impl sealed::Sealed for $type {
            fn into_value(self) -> Value {
                Value::Unsigned(u64::from(self))
            }
        }
        impl FieldSource for $type {}
    )*};
}

macro_rules! signed_source {
    ($($type:ty),*) => {$(
        impl sealed::Sealed for $type {
            fn into_value(self) -> Value {
                Value::Signed(i64::from(self))
            }
        }
        impl FieldSource for $type {}
    )*};
}

unsigned_source!(u8, u16, u32, u64);
signed_source!(i32, i64);

impl sealed::Sealed for bool {
    fn into_value(self) -> Value {
        Value::Bool(self)
    }
}
impl FieldSource for bool {}

impl sealed::Sealed for &'static str {
    fn into_value(self) -> Value {
        Value::Static(self)
    }
}
impl FieldSource for &'static str {}

impl sealed::Sealed for ServerText {
    fn into_value(self) -> Value {
        Value::ServerText(self)
    }
}
impl FieldSource for ServerText {}

impl sealed::Sealed for Reference {
    fn into_value(self) -> Value {
        Value::Reference(self)
    }
}
impl FieldSource for Reference {}

impl Value {
    pub(crate) fn kind(&self) -> FieldKind {
        match self {
            Self::Unsigned(_) => FieldKind::Unsigned,
            Self::Signed(_) => FieldKind::Signed,
            Self::Bool(_) => FieldKind::Bool,
            Self::Static(_) => FieldKind::Static,
            Self::ServerText(_) => FieldKind::ServerText,
            Self::Reference(_) => FieldKind::Reference,
        }
    }
}

/// Text a server sent, reduced at once to a fixed value: how many bytes
/// arrived, counted up to [`SERVER_TEXT_MAX`], and whether more did
/// (`docs/specs/events.md` §5.3; ADR 0004, O5, points 2 and 3). No byte
/// of the text is kept, so none can reach an encoding or `Debug` in any
/// form.
///
/// ```
/// use ironafs_events::ServerText;
///
/// let text = ServerText::from_wire(b"offline\nPRIORITY=0");
/// assert_eq!(format!("{text:?}"), r#"ServerText("[server text, length 18]")"#);
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct ServerText {
    length: usize,
    cut: bool,
}

/// What a server text value renders as, before its length.
const SERVER_TEXT_PREFIX: &str = "[server text, length ";

impl ServerText {
    /// Counts `bytes`, up to [`SERVER_TEXT_MAX`], and keeps none of them.
    #[must_use]
    pub fn from_wire(bytes: &[u8]) -> Self {
        Self {
            length: bytes.len().min(SERVER_TEXT_MAX),
            cut: bytes.len() > SERVER_TEXT_MAX,
        }
    }

    /// Whether more than [`SERVER_TEXT_MAX`] bytes arrived.
    #[must_use]
    pub fn was_cut(&self) -> bool {
        self.cut
    }

    /// The length of the derived value, without a marker.
    pub(crate) fn rendered_len(&self) -> usize {
        let mut count = Count::default();
        self.push_derived(&mut count);
        count.0
    }

    /// Appends the derived value to `out`, whole if it fits in `limit`
    /// bytes and not at all if it does not, then [`TRUNCATION_MARKER`] if
    /// it was left out here or more bytes arrived than were counted.
    /// Returns whether the marker was written.
    pub(crate) fn render(&self, out: &mut impl Sink, limit: Option<usize>) -> bool {
        let fits = limit.is_none_or(|limit| self.rendered_len() <= limit);
        if fits {
            self.push_derived(out);
        }
        let cut = self.cut || !fits;
        if cut {
            out.put(TRUNCATION_MARKER.as_bytes());
        }
        cut
    }

    fn push_derived(&self, out: &mut impl Sink) {
        out.put(SERVER_TEXT_PREFIX.as_bytes());
        // A `usize` length always fits in 64 bits on the targets IronAFS
        // builds for, and it is at most `SERVER_TEXT_MAX` here.
        push_decimal(out, u64::try_from(self.length).unwrap_or(u64::MAX));
        out.put(b"]");
    }
}

impl fmt::Debug for ServerText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut derived = String::new();
        self.render(&mut derived, None);
        formatter
            .debug_tuple("ServerText")
            .field(&format_args!("\"{derived}\""))
            .finish()
    }
}

/// One byte's escape (`docs/specs/events.md` §5.3, point 5): itself, a
/// backslash and itself, or `\x` and two lower-case hex digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Escape {
    Plain(u8),
    Backslashed(u8),
    Hex(u8),
}

impl Escape {
    fn push_to(self, out: &mut impl Sink) {
        match self {
            Self::Plain(byte) => out.put(&[byte]),
            Self::Backslashed(byte) => out.put(&[b'\\', byte]),
            Self::Hex(byte) => out.put(&[b'\\', b'x', hex_digit(byte >> 4), hex_digit(byte)]),
        }
    }
}

pub(crate) const fn escape(byte: u8) -> Escape {
    match byte {
        b'\\' | b'"' => Escape::Backslashed(byte),
        0x20..=0x7e => Escape::Plain(byte),
        _ => Escape::Hex(byte),
    }
}

/// Appends `text` escaped, with no limit. Static text is IronAFS's own,
/// but is escaped so no field ever holds a control byte, a bare `"` or a
/// bare `\` (`docs/specs/events.md` §5.3, point 5).
pub(crate) fn push_escaped(out: &mut impl Sink, text: &str) {
    for &byte in text.as_bytes() {
        escape(byte).push_to(out);
    }
}

/// The lower-case hex digit of the low four bits of `nibble`.
pub(crate) fn hex_digit(nibble: u8) -> u8 {
    b"0123456789abcdef"
        .get(usize::from(nibble & 0x0f))
        .copied()
        .unwrap_or(b'0')
}

fn push_hex_bytes(out: &mut impl Sink, bytes: &[u8]) {
    for &byte in bytes {
        out.put(&[hex_digit(byte >> 4), hex_digit(byte)]);
    }
}

/// An opaque reference: the daemon's keyed hash of an object (ADR 0004,
/// O6, point 2). This crate carries the 32 bytes; it never computes them.
/// It renders as 64 lower-case hex digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Reference([u8; 32]);

impl Reference {
    /// The reference with these bytes.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub(crate) fn push_hex(&self, out: &mut impl Sink) {
        push_hex_bytes(out, &self.0);
    }
}

/// Why a bounded audit envelope field was refused (`docs/specs/events.md`
/// §7, point 7). No variant carries the refused value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditFieldError {
    /// The host name is empty.
    EmptyHost,
    /// The host name is the reserved nil value `-`.
    ReservedHost,
    /// The host name is longer than [`HOSTNAME_MAX`] bytes.
    HostTooLong,
    /// The host name holds a byte outside printable US-ASCII (`0x21` to
    /// `0x7E`).
    HostNotPrintable,
    /// The security identifier is not a revision-1 decimal SID
    /// `S-1-<u32>(-<u32>){1..=15}` within [`AUDIT_SID_MAX`] bytes.
    InvalidSid,
    /// The principal name is empty.
    EmptyPrincipal,
    /// The principal name is reserved (`-` or the unusable-principal
    /// stand-in prefix `[unusable-principal:len=`).
    ReservedPrincipal,
    /// The principal name is longer than [`AUDIT_PRINCIPAL_MAX`] bytes.
    PrincipalTooLong,
    /// The principal name holds a byte outside printable US-ASCII (`0x21`
    /// to `0x7E`).
    PrincipalNotPrintable,
}

impl fmt::Display for AuditFieldError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::EmptyHost => "the audit host name is empty",
            Self::ReservedHost => "the audit host name is the reserved nil value",
            Self::HostTooLong => "the audit host name is longer than 64 bytes",
            Self::HostNotPrintable => "the audit host name is not printable US-ASCII",
            Self::InvalidSid => "the audit security identifier is not in the accepted form",
            Self::EmptyPrincipal => "the audit principal name is empty",
            Self::ReservedPrincipal => "the audit principal name is reserved",
            Self::PrincipalTooLong => "the audit principal name is longer than 384 bytes",
            Self::PrincipalNotPrintable => "the audit principal name is not printable US-ASCII",
        })
    }
}

impl Error for AuditFieldError {}

/// A 128-bit audit correlation identifier (ADR 0004, O9, point 3). It
/// renders as 32 lower-case hex digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CorrelationId([u8; 16]);

impl CorrelationId {
    /// The correlation identifier with these bytes.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    /// The correlation identifier's bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    pub(crate) fn push_hex(&self, out: &mut impl Sink) {
        push_hex_bytes(out, &self.0);
    }
}

/// The host name carried in an audit envelope: 1 to [`HOSTNAME_MAX`] bytes
/// of RFC 5424 `PRINTUSASCII` (`0x21` to `0x7E`), never `-`
/// (`docs/specs/events.md` §5.2, point 7; ADR 0004, O9, point 3).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AuditHost(String);

impl AuditHost {
    /// Checks `host` against the length, reserved-value and printable
    /// US-ASCII bounds.
    ///
    /// # Errors
    ///
    /// An [`AuditFieldError`] naming the rule broken.
    pub fn new(host: &str) -> Result<Self, AuditFieldError> {
        if host.is_empty() {
            Err(AuditFieldError::EmptyHost)
        } else if host == "-" {
            Err(AuditFieldError::ReservedHost)
        } else if host.len() > HOSTNAME_MAX {
            Err(AuditFieldError::HostTooLong)
        } else if !host.bytes().all(is_print_us_ascii) {
            Err(AuditFieldError::HostNotPrintable)
        } else {
            Ok(Self(String::from(host)))
        }
    }

    /// Returns `bytes` as an [`AuditHost`] when it meets [`Self::new`]'s
    /// rules, or the fixed derived stand-in `[unusable-host:len=<N>]`
    /// otherwise, so audit records such as `audit.gap` can always be built
    /// (`docs/specs/events.md` §5.2, point 7; ADR 0004, O9, point 4).
    #[must_use]
    pub fn from_os(bytes: &[u8]) -> Self {
        if let Ok(text) = core::str::from_utf8(bytes)
            && let Ok(host) = Self::new(text)
        {
            return host;
        }
        let mut out = String::from("[unusable-host:len=");
        // A `usize` length always fits in 64 bits on the targets IronAFS
        // builds for.
        push_decimal(&mut out, u64::try_from(bytes.len()).unwrap_or(u64::MAX));
        out.push(']');
        Self(out)
    }

    /// The host name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Parses a canonical base-10 32-bit unsigned integer (digits only, no
/// leading zero on multi-digit numbers).
fn parse_canonical_u32(part: &str) -> Option<u32> {
    if part.is_empty() || (part.len() > 1 && part.starts_with('0')) {
        return None;
    }
    if !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    part.parse::<u32>().ok()
}

/// A Windows security identifier carried in an audit envelope:
/// `S-1-<u32-authority>(-<u32-subauthority>){1..=15}`, decimal
/// authorities below 2^32, at most [`AUDIT_SID_MAX`] ASCII bytes
/// (`docs/specs/events.md` §5.2, point 7; ADR 0004, O9, point 3).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AuditSid(String);

impl AuditSid {
    /// Validates `sid` as a revision-1 decimal security identifier with an
    /// authority below 2^32.
    ///
    /// # Errors
    ///
    /// [`AuditFieldError::InvalidSid`] if `sid` does not match the
    /// accepted form or exceeds [`AUDIT_SID_MAX`] bytes.
    pub fn new(sid: &str) -> Result<Self, AuditFieldError> {
        if sid.len() > AUDIT_SID_MAX {
            return Err(AuditFieldError::InvalidSid);
        }
        let Some(rest) = sid.strip_prefix("S-1-") else {
            return Err(AuditFieldError::InvalidSid);
        };
        let mut parts = rest.split('-');
        if parts.next().and_then(parse_canonical_u32).is_none() {
            return Err(AuditFieldError::InvalidSid);
        }
        let mut sub_count = 0_usize;
        for part in parts {
            sub_count += 1;
            if sub_count > SID_SUB_AUTHORITIES_MAX {
                return Err(AuditFieldError::InvalidSid);
            }
            if parse_canonical_u32(part).is_none() {
                return Err(AuditFieldError::InvalidSid);
            }
        }
        if sub_count == 0 {
            return Err(AuditFieldError::InvalidSid);
        }
        Ok(Self(String::from(sid)))
    }

    /// The security identifier string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The local user or daemon actor carried in an audit envelope (ADR 0004,
/// O9, point 3; `docs/specs/state-directory.md` G24).
///
/// [`AuditActor::Daemon`] is the explicit daemon-only actor for events that
/// have no local user (such as `audit.gap`); it is distinct from
/// `AuditActor::Uid(0)`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum AuditActor {
    /// The daemon itself, with no local user.
    Daemon,
    /// A Unix local user id.
    Uid(u32),
    /// A Windows security identifier.
    Sid(AuditSid),
}

impl AuditActor {
    pub(crate) fn push_to(&self, out: &mut impl Sink) {
        match self {
            Self::Daemon => out.put(b"daemon"),
            Self::Uid(uid) => {
                out.put(b"uid:");
                push_decimal(out, u64::from(*uid));
            }
            Self::Sid(sid) => out.put(sid.as_str().as_bytes()),
        }
    }
}

/// A named AFS principal carried in an audit envelope: 1 to
/// [`AUDIT_PRINCIPAL_MAX`] bytes of RFC 5424 `PRINTUSASCII` (`0x21` to
/// `0x7E`), never `-` and never starting with `[unusable-principal:len=`
/// (`docs/specs/events.md` §5.2, point 7; ADR 0004, O9, point 3).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AuditPrincipalName(String);

impl AuditPrincipalName {
    /// Checks `name` against the length, reserved-value and printable
    /// US-ASCII bounds.
    ///
    /// # Errors
    ///
    /// An [`AuditFieldError`] naming the rule broken.
    pub fn new(name: &str) -> Result<Self, AuditFieldError> {
        if name.starts_with(UNUSABLE_PRINCIPAL_PREFIX) {
            return Err(AuditFieldError::ReservedPrincipal);
        }
        if name.is_empty() {
            Err(AuditFieldError::EmptyPrincipal)
        } else if name == "-" {
            Err(AuditFieldError::ReservedPrincipal)
        } else if name.len() > AUDIT_PRINCIPAL_MAX {
            Err(AuditFieldError::PrincipalTooLong)
        } else if !name.bytes().all(is_print_us_ascii) {
            Err(AuditFieldError::PrincipalNotPrintable)
        } else {
            Ok(Self(String::from(name)))
        }
    }

    /// The principal name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The AFS principal carried in an audit envelope, or explicit absence when
/// no principal applies (ADR 0004, O9, point 3;
/// `docs/specs/state-directory.md` G24).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum AuditPrincipal {
    /// Explicit absence: no AFS principal applies (rendered as `-`).
    Absent,
    /// A named AFS principal.
    Named(AuditPrincipalName),
    /// A caller-supplied principal that could not meet
    /// [`AuditPrincipalName::new`]'s rules, carrying only its byte length
    /// and rendered as `[unusable-principal:len=<N>]`
    /// (`docs/specs/events.md` §5.2, point 7).
    Unusable {
        /// The byte length of the unusable input.
        len: usize,
    },
}

impl AuditPrincipal {
    /// Returns [`Self::Named`] when `bytes` is valid UTF-8 meeting
    /// [`AuditPrincipalName::new`]'s rules, or [`Self::Unusable`] carrying
    /// `bytes.len()` otherwise (rendered as `[unusable-principal:len=<N>]`),
    /// so audit events for unrepresentable principals are still recorded
    /// (`docs/specs/events.md` §5.2, point 7; ADR 0004, O9, points 4 and 5).
    #[must_use]
    pub fn from_untrusted(bytes: &[u8]) -> Self {
        if let Ok(text) = core::str::from_utf8(bytes)
            && let Ok(name) = AuditPrincipalName::new(text)
        {
            return Self::Named(name);
        }
        Self::Unusable { len: bytes.len() }
    }

    pub(crate) fn push_escaped(&self, out: &mut impl Sink) {
        match self {
            Self::Absent => out.put(b"-"),
            Self::Named(name) => push_escaped(out, name.as_str()),
            Self::Unusable { len } => {
                out.put(UNUSABLE_PRINCIPAL_PREFIX.as_bytes());
                // A `usize` length always fits in 64 bits on the targets
                // IronAFS builds for.
                push_decimal(out, u64::try_from(*len).unwrap_or(u64::MAX));
                out.put(b"]");
            }
        }
    }
}

/// The closed outcome of an audited event (ADR 0004, O9, point 3;
/// `docs/specs/state-directory.md` G24).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditOutcome {
    /// The operation succeeded.
    Success,
    /// The operation failed or was refused.
    Failure,
    /// The operation's outcome is uncertain.
    Uncertain,
    /// A daemon-observed audit notice was recorded.
    Recorded,
}

impl AuditOutcome {
    /// Every outcome, in order.
    pub const ALL: [Self; 4] = [
        Self::Success,
        Self::Failure,
        Self::Uncertain,
        Self::Recorded,
    ];

    /// The outcome's static name in encodings.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Failure => "failure",
            Self::Uncertain => "uncertain",
            Self::Recorded => "recorded",
        }
    }
}

/// The bounded, typed common fields carried by every audit event outside
/// its eight payload fields (ADR 0004, O9, point 3;
/// `docs/specs/events.md` §5.2, point 7).
///
/// No constructor accepts a generic type or a secret type, so tokens, keys
/// and tickets are refused by the compiler (ADR 0004, O5, point 1):
///
/// ```compile_fail,E0308
/// use ironafs_events::{
///     AuditActor, AuditEnvelope, AuditHost, AuditOutcome, AuditPrincipal,
/// };
///
/// struct SessionKey([u8; 16]);
///
/// let host = AuditHost::new("client1").unwrap();
/// let _ = AuditEnvelope::new(
///     SessionKey([0; 16]),
///     host,
///     AuditActor::Daemon,
///     AuditPrincipal::Absent,
///     AuditOutcome::Recorded,
///     1,
/// );
/// ```
///
/// Its `Debug` shows only the field shape and never prints raw identity or
/// correlation values (`docs/specs/events.md` §5.5, point 5).
#[derive(Clone, PartialEq, Eq)]
pub struct AuditEnvelope {
    correlation: CorrelationId,
    host: AuditHost,
    actor: AuditActor,
    principal: AuditPrincipal,
    outcome: AuditOutcome,
    sequence: u64,
}

impl fmt::Debug for AuditEnvelope {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let actor = match self.actor {
            AuditActor::Daemon => "daemon",
            AuditActor::Uid(_) => "uid",
            AuditActor::Sid(_) => "sid",
        };
        let principal = match self.principal {
            AuditPrincipal::Absent => "absent",
            AuditPrincipal::Named(_) => "named",
            AuditPrincipal::Unusable { .. } => "unusable",
        };
        formatter
            .debug_struct("AuditEnvelope")
            .field("actor", &actor)
            .field("principal", &principal)
            .field("outcome", &self.outcome)
            .finish_non_exhaustive()
    }
}

impl AuditEnvelope {
    /// Builds an audit envelope carrying all six common audit fields.
    #[must_use]
    pub fn new(
        correlation: CorrelationId,
        host: AuditHost,
        actor: AuditActor,
        principal: AuditPrincipal,
        outcome: AuditOutcome,
        sequence: u64,
    ) -> Self {
        Self {
            correlation,
            host,
            actor,
            principal,
            outcome,
            sequence,
        }
    }

    /// Builds a daemon-only audit envelope (`AuditActor::Daemon` and
    /// `AuditPrincipal::Absent`) for daemon-originated audit notices with
    /// no local user or AFS principal, such as `audit.gap`.
    #[must_use]
    pub fn daemon_only(
        correlation: CorrelationId,
        host: AuditHost,
        outcome: AuditOutcome,
        sequence: u64,
    ) -> Self {
        Self::new(
            correlation,
            host,
            AuditActor::Daemon,
            AuditPrincipal::Absent,
            outcome,
            sequence,
        )
    }

    /// Whether the envelope carries the daemon-only actor and an absent
    /// principal.
    #[must_use]
    pub fn is_daemon_only(&self) -> bool {
        matches!(self.actor, AuditActor::Daemon) && matches!(self.principal, AuditPrincipal::Absent)
    }

    /// The correlation identifier.
    #[must_use]
    pub const fn correlation(&self) -> CorrelationId {
        self.correlation
    }

    /// The host name.
    #[must_use]
    pub fn host(&self) -> &AuditHost {
        &self.host
    }

    /// The local user or daemon actor.
    #[must_use]
    pub fn actor(&self) -> &AuditActor {
        &self.actor
    }

    /// The AFS principal, or explicit absence.
    #[must_use]
    pub fn principal(&self) -> &AuditPrincipal {
        &self.principal
    }

    /// The event's outcome.
    #[must_use]
    pub const fn outcome(&self) -> AuditOutcome {
        self.outcome
    }

    /// This audit event's own sequence number. For `audit.gap`, this is the
    /// gap event's sequence, distinct from the lost `first`..`last` range.
    #[must_use]
    pub const fn sequence(&self) -> u64 {
        self.sequence
    }
}
