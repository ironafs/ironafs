// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Field values: the closed list of types that can become a field, the
//! refusal of every other type, and server-supplied text, which keeps no
//! byte of what arrived (`docs/specs/events.md` §5.2 and §5.3; ADR 0004,
//! O5, points 1 to 3).

use alloc::string::String;
use core::fmt;

use crate::catalogue::FieldKind;
use crate::render::push_decimal;
use crate::sink::{Count, Sink};

#[cfg(test)]
mod tests;

/// What every formatting trait implemented by a secret-bearing type prints,
/// including alternate `Debug` (ADR 0004, O5, point 1;
/// `docs/specs/events.md` §5.2, point 5).
///
/// Crates that may depend on `ironafs-events` write this marker through
/// [`write_redacted`]. Crates whose dependency rules forbid that edge write
/// the exact literal `"[redacted]"` locally instead of adding a dependency,
/// and secret-bearing types do not add formatting traits just to satisfy
/// this rule. The decoded types and borrowed wrappers of a secret-bearing
/// XDR message follow `docs/specs/xdr.md` §5.1, point 8, instead.
pub const REDACTION_MARKER: &str = "[redacted]";

/// What follows a server text value that was left out to fit, or of which
/// more bytes arrived than were counted (`docs/specs/events.md` §5.3,
/// point 3).
pub const TRUNCATION_MARKER: &str = "[truncated]";

/// The most bytes of server text counted (`docs/specs/events.md` §5.3,
/// point 1).
pub const SERVER_TEXT_MAX: usize = 256;

/// Writes [`REDACTION_MARKER`]: the whole output of every formatting trait a
/// secret-bearing type implements, including alternate `Debug`
/// (`docs/specs/events.md` §5.2, point 5).
///
/// Crates whose dependency rules forbid depending on `ironafs-events` write
/// the exact literal `"[redacted]"` locally instead of calling this helper.
/// Secret-bearing types do not implement extra formatting traits (such as
/// `Display`) just to satisfy this rule. The decoded types and borrowed
/// wrappers of a secret-bearing XDR message follow `docs/specs/xdr.md`
/// §5.1, point 8, instead.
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
/// let first = SessionKey([7; 16]);
/// let second = SessionKey([0xa5; 16]);
/// assert_eq!(format!("{first:?}"), "[redacted]");
/// assert_eq!(format!("{first:#?}"), "[redacted]");
/// assert_eq!(format!("{second:?}"), format!("{first:?}"));
/// assert_eq!(format!("{second:#?}"), format!("{first:#?}"));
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
        for &byte in &self.0 {
            out.put(&[hex_digit(byte >> 4), hex_digit(byte)]);
        }
    }
}
