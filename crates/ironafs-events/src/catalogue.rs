// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The event catalogue: the types of an event definition, and the entries
//! (`docs/specs/events.md` §5.1; ADR 0004, O1, point 2, and O2, point 6).
//!
//! The entries are written by hand in `entries`. `cargo xtask events`
//! will generate that file from the catalogue's source and check it in.
// TODO(#94): generate `entries` with `cargo xtask events`.

mod entries;

#[cfg(test)]
mod tests;

pub use entries::{
    ALL, AUDIT_GAP, EVENTS_LOST, EVENTS_OVER_SIZE, EVENTS_SUPPRESSED, SERVER_REACHABLE,
    SERVER_UNREACHABLE, VOLUME_OFFLINE,
};

/// The catalogue's own version (ADR 0004, O2, point 6).
pub const CATALOGUE_VERSION: u16 = 1;

/// The most fields one event has (`docs/specs/events.md` §5.1, point 1).
pub const MAX_FIELDS: usize = 8;

/// The first diagnostic event id (`docs/specs/events.md` §5.1, point 1).
pub const DIAGNOSTIC_ID_MIN: u16 = 1;

/// The last diagnostic event id (`docs/specs/events.md` §5.1, point 1).
pub const DIAGNOSTIC_ID_MAX: u16 = 32_767;

/// The first audit event id (`docs/specs/events.md` §5.1, point 1).
pub const AUDIT_ID_MIN: u16 = 32_768;

/// The last audit event id (`docs/specs/events.md` §5.1, point 1).
pub const AUDIT_ID_MAX: u16 = u16::MAX;

/// The stream an event belongs to. Each stream owns a disjoint 16-bit id
/// range ([`DIAGNOSTIC_ID_MIN`]..=[`DIAGNOSTIC_ID_MAX`] for diagnostic,
/// [`AUDIT_ID_MIN`]..=[`AUDIT_ID_MAX`] for audit) so every entry has a
/// globally unique `(id, version)` under one Windows provider, while the
/// stream stays the routing discriminant. Only the daemon emits audit
/// (ADR 0004, O2, point 6, O8, point 3, and O9, point 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stream {
    /// Every event that is not audit.
    Diagnostic,
    /// The audit stream.
    Audit,
}

impl Stream {
    /// The stream's name in encodings: `diagnostic` or `audit`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Diagnostic => "diagnostic",
            Self::Audit => "audit",
        }
    }

    /// The reserved 16-bit id range for events in this stream
    /// (`docs/specs/events.md` §5.1, point 1).
    #[must_use]
    pub const fn id_range(self) -> core::ops::RangeInclusive<u16> {
        match self {
            Self::Diagnostic => DIAGNOSTIC_ID_MIN..=DIAGNOSTIC_ID_MAX,
            Self::Audit => AUDIT_ID_MIN..=AUDIT_ID_MAX,
        }
    }

    /// Whether `id` lies in this stream's reserved 16-bit range.
    #[must_use]
    pub const fn contains_id(self, id: u16) -> bool {
        match self {
            Self::Diagnostic => id >= DIAGNOSTIC_ID_MIN && id <= DIAGNOSTIC_ID_MAX,
            Self::Audit => id >= AUDIT_ID_MIN,
        }
    }
}

/// An event's severity: RFC 5424, section 6.2.1, with the same numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// 0: the system is unusable.
    Emergency,
    /// 1: action must be taken immediately.
    Alert,
    /// 2: a critical condition.
    Critical,
    /// 3: an error.
    Error,
    /// 4: a warning.
    Warning,
    /// 5: normal but significant.
    Notice,
    /// 6: informational.
    Informational,
    /// 7: debug.
    Debug,
}

impl Severity {
    /// The severity's number, 0 to 7, as RFC 5424 and journald's
    /// `PRIORITY` use it.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Emergency => 0,
            Self::Alert => 1,
            Self::Critical => 2,
            Self::Error => 3,
            Self::Warning => 4,
            Self::Notice => 5,
            Self::Informational => 6,
            Self::Debug => 7,
        }
    }
}

/// Who an event is for (ADR 0004, O1, point 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Audience {
    /// Administrators.
    Admin,
    /// Operations: the client's own working.
    Operational,
    /// The audit stream.
    Audit,
    /// Debugging, with no promise to collectors (ADR 0004, O2, point 4).
    Debug,
}

impl Audience {
    /// The audience's name in encodings.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Operational => "operational",
            Self::Audit => "audit",
            Self::Debug => "debug",
        }
    }
}

/// The subsystem an event comes from: a closed list, which bounds the rate
/// limiter's state (`docs/specs/events.md` §5.1, point 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Subsystem {
    /// The event machinery itself: losses and summaries.
    Events,
    /// The daemon's own life.
    Daemon,
    /// The Rx transport.
    Rx,
    /// Volume location and file servers.
    Server,
    /// Volumes.
    Volume,
    /// The cache.
    Cache,
    /// Configuration and policy.
    Config,
    /// An operating-system layer.
    Adapter,
}

impl Subsystem {
    /// Every subsystem, in order.
    pub const ALL: [Self; 8] = [
        Self::Events,
        Self::Daemon,
        Self::Rx,
        Self::Server,
        Self::Volume,
        Self::Cache,
        Self::Config,
        Self::Adapter,
    ];

    /// How many subsystems there are.
    pub const COUNT: usize = Self::ALL.len();

    /// The subsystem's position in [`Subsystem::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Events => 0,
            Self::Daemon => 1,
            Self::Rx => 2,
            Self::Server => 3,
            Self::Volume => 4,
            Self::Cache => 5,
            Self::Config => 6,
            Self::Adapter => 7,
        }
    }

    /// The subsystem's name in encodings.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Events => "events",
            Self::Daemon => "daemon",
            Self::Rx => "rx",
            Self::Server => "server",
            Self::Volume => "volume",
            Self::Cache => "cache",
            Self::Config => "config",
            Self::Adapter => "adapter",
        }
    }
}

/// A kind of component that emits events (ADR 0004, O3, point 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    /// The daemon.
    Daemon,
    /// An operating-system layer: the FUSE layer or the FSKit extension.
    Adapter,
    /// The SMB front end.
    SmbFrontEnd,
    /// A Windows helper process.
    WindowsHelper,
    /// The `afs` command line.
    Cli,
    /// The login service.
    LoginService,
}

impl Role {
    const fn bit(self) -> u8 {
        match self {
            Self::Daemon => 1,
            Self::Adapter => 1 << 1,
            Self::SmbFrontEnd => 1 << 2,
            Self::WindowsHelper => 1 << 3,
            Self::Cli => 1 << 4,
            Self::LoginService => 1 << 5,
        }
    }
}

/// A set of producer roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Roles(u8);

impl Roles {
    /// Only the daemon: every audit event (ADR 0004, O9, point 1).
    pub const DAEMON: Self = Self(Role::Daemon.bit());

    /// Every role.
    pub const ALL: Self = Self(
        Role::Daemon.bit()
            | Role::Adapter.bit()
            | Role::SmbFrontEnd.bit()
            | Role::WindowsHelper.bit()
            | Role::Cli.bit()
            | Role::LoginService.bit(),
    );

    /// Whether `role` is in the set.
    #[must_use]
    pub const fn contains(self, role: Role) -> bool {
        self.0 & role.bit() != 0
    }

    /// Whether the set is empty.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// What a field's value may reveal, and so how redaction treats it
/// (`docs/specs/events.md` §5.4). No class holds a secret.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DataClass {
    /// Counts, states and IronAFS's own static text.
    Public,
    /// Paths, file names, native file ids and volume numbers: omitted from
    /// routine logs (ADR 0004, O6, point 1).
    Identifier,
    /// Text a server sent: written only as its derived value (ADR 0004,
    /// O5, point 3).
    ServerText,
    /// An opaque reference (ADR 0004, O6, point 2).
    Reference,
}

/// A field's value type (`docs/specs/events.md` §5.2, point 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FieldKind {
    /// An unsigned integer, up to 64 bits.
    Unsigned,
    /// A signed integer, up to 64 bits.
    Signed,
    /// A boolean.
    Bool,
    /// Text written in IronAFS's own source.
    Static,
    /// Text a server sent ([`ServerText`](crate::ServerText)).
    ServerText,
    /// An opaque reference ([`Reference`](crate::Reference)).
    Reference,
}

impl FieldKind {
    /// Whether a field of this kind may have the data class `class`
    /// (`docs/specs/events.md` §5.4, point 2).
    #[must_use]
    pub const fn allows(self, class: DataClass) -> bool {
        matches!(
            (self, class),
            (
                Self::Unsigned | Self::Signed,
                DataClass::Public | DataClass::Identifier
            ) | (Self::Bool | Self::Static, DataClass::Public)
                | (
                    Self::ServerText,
                    DataClass::ServerText | DataClass::Identifier
                )
                | (Self::Reference, DataClass::Reference)
        )
    }
}

/// One field of an event definition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldSpec {
    pub(crate) name: &'static str,
    pub(crate) kind: FieldKind,
    pub(crate) class: DataClass,
    pub(crate) required: bool,
    pub(crate) choices: &'static [&'static str],
    pub(crate) max: u64,
}

impl FieldSpec {
    /// The field's name: lower-case ASCII letters, digits and `_`, at most
    /// 24 bytes.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// The value's type.
    #[must_use]
    pub const fn kind(&self) -> FieldKind {
        self.kind
    }

    /// What the value may reveal.
    #[must_use]
    pub const fn class(&self) -> DataClass {
        self.class
    }

    /// Whether an event of this definition must set it. A required field can
    /// still be absent: when the definition's condition leaves it unset
    /// (`events.over_size`'s `sequence` for a diagnostic replacement,
    /// `audit.gap`'s `first` and `last` for `possible-loss`), and when it is
    /// of a class a direct write's fallback omits. It is not "always
    /// present"; `EventBuilder::build` applies both exemptions.
    #[must_use]
    pub const fn required(&self) -> bool {
        self.required
    }

    /// For a static text field, the only values it takes; empty for every
    /// other kind (`docs/specs/events.md` §5.2, point 3).
    #[must_use]
    pub const fn choices(&self) -> &'static [&'static str] {
        self.choices
    }

    /// For an unsigned field, the largest value it takes; `u64::MAX` for
    /// every other kind (`docs/specs/events.md` §5.1, point 4).
    #[must_use]
    pub const fn max(&self) -> u64 {
        self.max
    }
}

/// A rule on fields that are set together (`docs/specs/events.md` §5.1,
/// point 10): when the static field `selector` holds `unset_with`, none of
/// `fields` is set and the message is `unset_template`; with any other
/// choice every one is, their values never decrease in the order listed,
/// and only a role in `set_by` may emit the event. The fields are
/// required, so fitting never drops one (§5.10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Condition {
    pub(crate) selector: &'static str,
    pub(crate) unset_with: &'static str,
    pub(crate) fields: &'static [&'static str],
    pub(crate) unset_template: &'static str,
    pub(crate) set_by: Roles,
}

/// One catalogue entry (ADR 0004, O1, point 2).
///
/// Only the catalogue defines events: no other crate can build an
/// `EventDef`, so every definition an event, the limiter or an encoder
/// sees is one the catalogue's tests check.
///
/// ```compile_fail,E0451
/// use ironafs_events::{Audience, EventDef, Roles, Severity, Stream, Subsystem};
///
/// static FORGED: EventDef = EventDef {
///     stream: Stream::Audit,
///     id: 32_768,
///     version: 1,
///     name: "forged",
///     severity: Severity::Notice,
///     audience: Audience::Audit,
///     subsystem: Subsystem::Daemon,
///     fields: &[],
///     template: "anything",
///     meaning: "",
///     remedy: "",
///     producers: Roles::ALL,
///     condition: None,
///     daemon_only_actor: true,
/// };
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventDef {
    pub(crate) stream: Stream,
    pub(crate) id: u16,
    pub(crate) version: u8,
    pub(crate) name: &'static str,
    pub(crate) severity: Severity,
    pub(crate) audience: Audience,
    pub(crate) subsystem: Subsystem,
    pub(crate) fields: &'static [FieldSpec],
    pub(crate) template: &'static str,
    pub(crate) meaning: &'static str,
    pub(crate) remedy: &'static str,
    pub(crate) producers: Roles,
    pub(crate) condition: Option<Condition>,
    pub(crate) daemon_only_actor: bool,
}

impl EventDef {
    /// The stream, which selects routing and its reserved id range.
    #[must_use]
    pub const fn stream(&self) -> Stream {
        self.stream
    }

    /// The id, unique across the catalogue within its stream's reserved
    /// range, and never reused (ADR 0004, O2, points 1 and 6).
    #[must_use]
    pub const fn id(&self) -> u16 {
        self.id
    }

    /// The version, from 1.
    #[must_use]
    pub const fn version(&self) -> u8 {
        self.version
    }

    /// The name: lower-case ASCII letters, digits, `.` and `_`, at most 32
    /// bytes, unique in the catalogue.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// The severity.
    #[must_use]
    pub const fn severity(&self) -> Severity {
        self.severity
    }

    /// Who the event is for.
    #[must_use]
    pub const fn audience(&self) -> Audience {
        self.audience
    }

    /// Where it comes from.
    #[must_use]
    pub const fn subsystem(&self) -> Subsystem {
        self.subsystem
    }

    /// Its fields, at most [`MAX_FIELDS`].
    #[must_use]
    pub const fn fields(&self) -> &'static [FieldSpec] {
        self.fields
    }

    /// The base message template, with `{name}` placeholders for fields.
    /// An event whose condition leaves its fields unset uses
    /// [`unset_template`](Self::unset_template) instead; an event's own
    /// [`Event::template`](crate::Event::template) gives the one its
    /// message uses (`docs/specs/events.md` §5.1, point 10).
    #[must_use]
    pub const fn template(&self) -> &'static str {
        self.template
    }

    /// The template of the message when the definition's condition leaves
    /// its fields unset, if it has a condition (`docs/specs/events.md`
    /// §5.1, point 10).
    #[must_use]
    pub const fn unset_template(&self) -> Option<&'static str> {
        match self.condition {
            Some(condition) => Some(condition.unset_template),
            None => None,
        }
    }

    /// The roles that may emit the event with its conditional fields set,
    /// if it has a condition; `build` refuses any other role
    /// (`docs/specs/events.md` §5.1, point 10).
    #[must_use]
    pub const fn set_by(&self) -> Option<Roles> {
        match self.condition {
            Some(condition) => Some(condition.set_by),
            None => None,
        }
    }

    /// What the event means.
    #[must_use]
    pub const fn meaning(&self) -> &'static str {
        self.meaning
    }

    /// What an operator does about it.
    #[must_use]
    pub const fn remedy(&self) -> &'static str {
        self.remedy
    }

    /// The roles allowed to emit it.
    #[must_use]
    pub const fn producers(&self) -> Roles {
        self.producers
    }

    /// Whether this event requires the daemon-only audit actor and an
    /// absent principal (`docs/specs/events.md` §5.2, point 7).
    #[must_use]
    pub const fn daemon_only_actor(&self) -> bool {
        self.daemon_only_actor
    }

    /// The position of the field called `name`, if the event has one.
    #[must_use]
    pub fn field_index(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|field| field.name == name)
    }
}

/// The definition with this stream and id, if the catalogue has one.
#[must_use]
pub fn find(stream: Stream, id: u16) -> Option<&'static EventDef> {
    ALL.iter()
        .copied()
        .find(|def| def.stream == stream && def.id == id)
}
