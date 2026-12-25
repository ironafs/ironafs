// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Building an event: the producer-role check, the direct-write flag and
//! its fallback omissions, and field values checked against their
//! definition (`docs/specs/events.md` §5.5; ADR 0004, O3, point 2, O4,
//! points 2, 4 and 5, and O9, point 2).

use core::error::Error;
use core::fmt;

use crate::catalogue::{self, Condition, DataClass, EventDef, MAX_FIELDS, Role, Stream};
use crate::field::{AuditEnvelope, FieldSource, Value};

#[cfg(test)]
mod tests;

/// Why an event could not be built (`docs/specs/events.md` §7, point 1).
/// No variant carries a field's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventError {
    /// The definition does not list this producer role.
    RoleNotAllowed {
        /// The event's name.
        event: &'static str,
        /// The role that tried to emit it.
        role: Role,
    },
    /// A direct write of an audit event (ADR 0004, O4, point 5).
    DirectAudit {
        /// The event's name.
        event: &'static str,
    },
    /// The definition has no field of this name.
    UnknownField {
        /// The event's name.
        event: &'static str,
    },
    /// The value's kind is not the field's kind.
    KindMismatch {
        /// The event's name.
        event: &'static str,
        /// The field's name.
        field: &'static str,
    },
    /// The field already has a value.
    DuplicateField {
        /// The event's name.
        event: &'static str,
        /// The field's name.
        field: &'static str,
    },
    /// A static text value that is not one of the field's catalogue
    /// choices, or an unsigned value above its field's maximum.
    ValueNotAllowed {
        /// The event's name.
        event: &'static str,
        /// The field's name.
        field: &'static str,
    },
    /// A required field has no value.
    MissingField {
        /// The event's name.
        event: &'static str,
        /// The field's name.
        field: &'static str,
    },
    /// A field that the choice of another field leaves unset has a value
    /// (`docs/specs/events.md` §5.1, point 10).
    FieldNotAllowed {
        /// The event's name.
        event: &'static str,
        /// The field's name.
        field: &'static str,
    },
    /// A range whose values decrease: `audit.gap`'s `first` above its
    /// `last` (`docs/specs/events.md` §5.1, point 10).
    ReversedRange {
        /// The event's name.
        event: &'static str,
    },
    /// An `audit.gap` event whose own audit sequence lies inside its lost
    /// range `first`..=`last` (`docs/specs/events.md` §5.1, point 8, and
    /// §5.2, point 7).
    SequenceInLostRange {
        /// The event's name.
        event: &'static str,
    },
    /// An audit event built without an audit envelope (ADR 0004, O9, point
    /// 3).
    MissingAuditEnvelope {
        /// The event's name.
        event: &'static str,
    },
    /// An audit envelope attached to a diagnostic event.
    AuditOnDiagnostic {
        /// The event's name.
        event: &'static str,
    },
    /// A daemon-only audit event given a user actor or named principal.
    DaemonActorRequired {
        /// The event's name.
        event: &'static str,
    },
}

impl fmt::Display for EventError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RoleNotAllowed { event, role } => {
                write!(formatter, "role {role:?} may not emit event {event}")
            }
            Self::DirectAudit { event } => {
                write!(formatter, "audit event {event} cannot be a direct write")
            }
            Self::UnknownField { event } => {
                write!(formatter, "event {event} has no field of that name")
            }
            Self::KindMismatch { event, field } => {
                write!(formatter, "field {field} of event {event} has another kind")
            }
            Self::DuplicateField { event, field } => {
                write!(formatter, "field {field} of event {event} is already set")
            }
            Self::ValueNotAllowed { event, field } => {
                write!(
                    formatter,
                    "field {field} of event {event} does not take that value"
                )
            }
            Self::MissingField { event, field } => {
                write!(
                    formatter,
                    "required field {field} of event {event} is missing"
                )
            }
            Self::FieldNotAllowed { event, field } => {
                write!(
                    formatter,
                    "field {field} of event {event} is not set with that choice"
                )
            }
            Self::ReversedRange { event } => {
                write!(formatter, "the range of event {event} is reversed")
            }
            Self::SequenceInLostRange { event } => {
                write!(
                    formatter,
                    "the sequence of event {event} lies in its lost range"
                )
            }
            Self::MissingAuditEnvelope { event } => {
                write!(
                    formatter,
                    "audit event {event} is missing its audit envelope"
                )
            }
            Self::AuditOnDiagnostic { event } => {
                write!(
                    formatter,
                    "diagnostic event {event} cannot carry an audit envelope"
                )
            }
            Self::DaemonActorRequired { event } => {
                write!(
                    formatter,
                    "audit event {event} requires the daemon-only actor and no principal"
                )
            }
        }
    }
}

impl Error for EventError {}

/// The event an encoder refused, as its replacement names it (ADR 0005,
/// point 1.7). An audit event is named with the sequence it was assigned,
/// so each lost occurrence is told apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dropped {
    /// A diagnostic event.
    Diagnostic {
        /// Its id.
        id: u16,
    },
    /// An audit event.
    Audit {
        /// Its id.
        id: u16,
        /// The audit sequence it was assigned.
        sequence: u64,
    },
}

/// How a replacement is delivered: as the refused event was, so a direct
/// write's replacement carries the direct flag too (ADR 0004, O4, point 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    /// Through the daemon.
    Ordinary,
    /// Written to the operating system's log by the component itself.
    Direct,
}

/// What a direct writer cannot reach, and so omits (ADR 0004, O4, point
/// 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unreachable {
    /// The daemon's redaction policy: every identifier is omitted.
    Policy,
    /// The daemon's reference service: every reference is omitted.
    References,
    /// Both: every identifier and every reference is omitted.
    Both,
}

impl Unreachable {
    /// What is unreachable after both declarations: a later declaration
    /// adds to an earlier one and never clears it.
    const fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::Policy, Self::Policy) => Self::Policy,
            (Self::References, Self::References) => Self::References,
            _ => Self::Both,
        }
    }
}

/// An event under construction: a definition, the role emitting it, and
/// field values checked one by one. Its `Debug` shows no value.
#[derive(Clone)]
pub struct EventBuilder {
    event: Event,
}

impl fmt::Debug for EventBuilder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("EventBuilder")
            .field(&self.event)
            .finish()
    }
}

/// A complete event: every field set has a value of its field's kind, and
/// every required field is set, except two kinds of exemption `build`
/// allows: a field the definition's condition leaves unset, and a required
/// field of the class a direct write's fallback omits
/// ([`EventBuilder::direct_fallback`]). `Event::omits` carries the second
/// exemption, so an encoder asks it before it treats a required field as
/// present.
///
/// Its `Debug` shows the event's name, the direct flag and the names of the
/// fields set, never a value: redaction applies only when an encoder writes
/// the event (`docs/specs/events.md` §5.4).
#[derive(Clone, PartialEq, Eq)]
pub struct Event {
    def: &'static EventDef,
    role: Role,
    direct: bool,
    fallback: Option<Unreachable>,
    audit: Option<AuditEnvelope>,
    values: [Option<Value>; MAX_FIELDS],
}

impl fmt::Debug for Event {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let set = self
            .def
            .fields
            .iter()
            .enumerate()
            .filter(|(index, _)| self.value(*index).is_some())
            .map(|(_, spec)| spec.name);
        formatter
            .debug_struct("Event")
            .field("event", &self.def.name)
            .field("direct", &self.direct)
            .field("audit", &self.audit.is_some())
            .field("fields", &FieldNames(set))
            .finish_non_exhaustive()
    }
}

/// Formats field names as a list, from an iterator it can clone.
struct FieldNames<I>(I);

impl<I: Iterator<Item = &'static str> + Clone> fmt::Debug for FieldNames<I> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_list().entries(self.0.clone()).finish()
    }
}

impl Event {
    /// Starts an event of `def`, emitted by `role`.
    ///
    /// ```
    /// use ironafs_events::{Event, Role, ServerText, catalogue};
    ///
    /// let event = Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon)?
    ///     .with("volume", 536_870_915_u64)?
    ///     .with("message", ServerText::from_wire(b"salvaging"))?
    ///     .build()?;
    /// assert_eq!(event.def().name(), "volume.offline");
    /// # Ok::<(), ironafs_events::EventError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`EventError::RoleNotAllowed`] if the definition does not list
    /// `role`.
    pub fn builder(def: &'static EventDef, role: Role) -> Result<EventBuilder, EventError> {
        if !def.producers.contains(role) {
            return Err(EventError::RoleNotAllowed {
                event: def.name,
                role,
            });
        }
        Ok(EventBuilder {
            event: Self {
                def,
                role,
                direct: false,
                fallback: None,
                audit: None,
                values: Default::default(),
            },
        })
    }

    /// The "event dropped: over the size limit" event that replaces an
    /// event an encoder refused with
    /// [`EncodeError::OverSizeLimit`](crate::EncodeError::OverSizeLimit)
    /// (ADR 0005, point 1.7). The caller names a refused audit event with
    /// the sequence it assigned, and delivers the replacement as it was
    /// delivering the refused event.
    ///
    /// ```
    /// use ironafs_events::{Delivery, Dropped, Event, Role};
    ///
    /// let replacement = Event::over_size(
    ///     Dropped::Audit { id: 32_768, sequence: 42 },
    ///     Role::Daemon,
    ///     Delivery::Ordinary,
    /// )?;
    /// assert_eq!(replacement.def().name(), "events.over_size");
    /// assert!(!replacement.is_direct());
    /// # Ok::<(), ironafs_events::EventError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`EventError::RoleNotAllowed`] for an audit event named by any role
    /// but the daemon, which alone assigns audit sequences, or
    /// [`EventError::ValueNotAllowed`] if `id` lies outside the dropped
    /// stream's reserved 16-bit range. Every role may name a diagnostic
    /// event.
    pub fn over_size(dropped: Dropped, role: Role, delivery: Delivery) -> Result<Self, EventError> {
        let mut builder = Self::builder(&catalogue::EVENTS_OVER_SIZE, role)?;
        if delivery == Delivery::Direct {
            builder = builder.direct()?;
        }
        match dropped {
            Dropped::Diagnostic { id } => builder
                .with("stream", Stream::Diagnostic.name())?
                .with("event", id)?,
            Dropped::Audit { id, sequence } => builder
                .with("stream", Stream::Audit.name())?
                .with("event", id)?
                .with("sequence", sequence)?,
        }
        .build()
    }

    /// The event's definition.
    #[must_use]
    pub fn def(&self) -> &'static EventDef {
        self.def
    }

    /// Whether the event is a direct write (ADR 0004, O4, point 2).
    #[must_use]
    pub fn is_direct(&self) -> bool {
        self.direct
    }

    /// The event's audit envelope, present on every audit event and absent
    /// on every diagnostic event (ADR 0004, O9, point 3).
    #[must_use]
    pub fn audit(&self) -> Option<&AuditEnvelope> {
        self.audit.as_ref()
    }

    /// The template this event's message uses: the definition's
    /// [`template`](EventDef::template), or its
    /// [`unset_template`](EventDef::unset_template) when the condition
    /// leaves its fields unset (`docs/specs/events.md` §5.1, point 10).
    #[must_use]
    pub fn template(&self) -> &'static str {
        match self.unset_condition() {
            Some(condition) => condition.unset_template,
            None => self.def.template,
        }
    }

    /// The definition's condition, if the selector's value leaves its
    /// fields unset.
    fn unset_condition(&self) -> Option<Condition> {
        self.def.condition.filter(|condition| {
            self.value_of(condition.selector) == Some(&Value::Static(condition.unset_with))
        })
    }

    /// The value of the field at `index` in the definition, if set.
    pub(crate) fn value(&self, index: usize) -> Option<&Value> {
        self.values.get(index).and_then(Option::as_ref)
    }

    /// The value of the field called `name`, if set.
    fn value_of(&self, name: &str) -> Option<&Value> {
        self.def
            .field_index(name)
            .and_then(|index| self.value(index))
    }

    /// Whether a direct write's fallback omits every field of `class`
    /// (ADR 0004, O4, point 4), whatever the policy and whether it is set.
    pub(crate) fn omits(&self, class: DataClass) -> bool {
        matches!(
            (self.fallback, class),
            (
                Some(Unreachable::Policy | Unreachable::Both),
                DataClass::Identifier
            ) | (
                Some(Unreachable::References | Unreachable::Both),
                DataClass::Reference
            )
        )
    }
}

impl EventBuilder {
    /// Marks the event as a direct write (ADR 0004, O4, point 2).
    ///
    /// # Errors
    ///
    /// [`EventError::DirectAudit`] for an audit event: a direct write is
    /// never audit (O4, point 5).
    pub fn direct(mut self) -> Result<Self, EventError> {
        if self.event.def.stream == Stream::Audit {
            return Err(EventError::DirectAudit {
                event: self.event.def.name,
            });
        }
        self.event.direct = true;
        Ok(self)
    }

    /// Marks the event as a direct write by a writer that cannot reach the
    /// daemon's redaction policy, its reference service, or both. Every
    /// field of the class it cannot reach is omitted from both encodings
    /// under every policy, and a required one may be left unset (ADR 0004,
    /// O4, point 4).
    ///
    /// ```
    /// use ironafs_events::{Event, Role, Unreachable, catalogue};
    ///
    /// let event = Event::builder(&catalogue::SERVER_REACHABLE, Role::Daemon)?
    ///     .direct_fallback(Unreachable::References)?
    ///     .build()?;
    /// assert!(event.is_direct());
    /// # Ok::<(), ironafs_events::EventError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`EventError::DirectAudit`] for an audit event, as
    /// [`direct`](Self::direct).
    ///
    /// A second declaration adds to the first: `Policy` then `References`
    /// omits both classes.
    pub fn direct_fallback(self, unreachable: Unreachable) -> Result<Self, EventError> {
        let mut builder = self.direct()?;
        builder.event.fallback = Some(match builder.event.fallback {
            Some(earlier) => earlier.and(unreachable),
            None => unreachable,
        });
        Ok(builder)
    }

    /// Attaches the common audit envelope required on every audit event
    /// (ADR 0004, O9, point 3).
    ///
    /// # Errors
    ///
    /// [`EventError::AuditOnDiagnostic`] for a diagnostic event, or
    /// [`EventError::DuplicateField`] if the audit envelope was already
    /// set.
    pub fn with_audit(mut self, envelope: AuditEnvelope) -> Result<Self, EventError> {
        let def = self.event.def;
        if def.stream != Stream::Audit {
            return Err(EventError::AuditOnDiagnostic { event: def.name });
        }
        if self.event.audit.is_some() {
            return Err(EventError::DuplicateField {
                event: def.name,
                field: "audit",
            });
        }
        self.event.audit = Some(envelope);
        Ok(self)
    }

    /// Sets the field called `name`.
    ///
    /// # Errors
    ///
    /// [`EventError::UnknownField`], [`EventError::KindMismatch`],
    /// [`EventError::ValueNotAllowed`] (a static value outside the
    /// field's choices, or an unsigned one above its maximum) or
    /// [`EventError::DuplicateField`].
    pub fn with(mut self, name: &str, value: impl FieldSource) -> Result<Self, EventError> {
        let def = self.event.def;
        let (spec, slot) = def
            .field_index(name)
            .and_then(|index| Some((def.fields.get(index)?, self.event.values.get_mut(index)?)))
            .ok_or(EventError::UnknownField { event: def.name })?;
        let mut value = value.into_value();
        if value.kind() != spec.kind {
            return Err(EventError::KindMismatch {
                event: def.name,
                field: spec.name,
            });
        }
        if let Value::Unsigned(number) = value
            && number > spec.max
        {
            return Err(EventError::ValueNotAllowed {
                event: def.name,
                field: spec.name,
            });
        }
        if let Value::Static(text) = value {
            // Keep the catalogue's own string: static text is only ever one
            // of the field's choices, whatever the caller's string was.
            let choice = spec.choices.iter().find(|choice| **choice == text);
            value = Value::Static(choice.ok_or(EventError::ValueNotAllowed {
                event: def.name,
                field: spec.name,
            })?);
        }
        if slot.is_some() {
            return Err(EventError::DuplicateField {
                event: def.name,
                field: spec.name,
            });
        }
        *slot = Some(value);
        Ok(self)
    }

    /// Finishes the event.
    ///
    /// # Errors
    ///
    /// [`EventError::MissingField`] if a required field has no value, unless
    /// a direct write's fallback omits it or the definition's condition
    /// leaves it unset; [`EventError::FieldNotAllowed`] if that condition
    /// leaves a set field unset; [`EventError::ReversedRange`] if the
    /// condition's values decrease; [`EventError::RoleNotAllowed`] if the
    /// condition's fields are set and the condition does not let this role
    /// set them (`docs/specs/events.md` §5.1, point 10);
    /// [`EventError::MissingAuditEnvelope`] if an audit event has no audit
    /// envelope; [`EventError::DaemonActorRequired`] if a daemon-only audit
    /// event carries a user actor or named principal;
    /// [`EventError::SequenceInLostRange`] if a ranged `audit.gap` event's
    /// own audit sequence lies within `first`..=`last`; or
    /// [`EventError::ValueNotAllowed`] if `events.over_size` names an event
    /// id outside its chosen stream's reserved range.
    pub fn build(self) -> Result<Event, EventError> {
        let event = self.event;
        let def = event.def;
        let unset = event.unset_condition();
        for (index, spec) in def.fields.iter().enumerate() {
            let value = event.value(index);
            if unset.is_some_and(|condition| condition.fields.contains(&spec.name)) {
                if value.is_some() {
                    return Err(EventError::FieldNotAllowed {
                        event: def.name,
                        field: spec.name,
                    });
                }
            } else if spec.required && value.is_none() && !event.omits(spec.class) {
                return Err(EventError::MissingField {
                    event: def.name,
                    field: spec.name,
                });
            }
        }
        if let Some(condition) = def.condition
            && unset.is_none()
        {
            if !condition.set_by.contains(event.role) {
                return Err(EventError::RoleNotAllowed {
                    event: def.name,
                    role: event.role,
                });
            }
            let mut previous = 0_u64;
            for name in condition.fields {
                if let Some(Value::Unsigned(number)) = event.value_of(name) {
                    if *number < previous {
                        return Err(EventError::ReversedRange { event: def.name });
                    }
                    previous = *number;
                }
            }
        }
        if def.stream == Stream::Audit {
            let Some(audit) = &event.audit else {
                return Err(EventError::MissingAuditEnvelope { event: def.name });
            };
            if def.daemon_only_actor && !audit.is_daemon_only() {
                return Err(EventError::DaemonActorRequired { event: def.name });
            }
            if def.name == catalogue::AUDIT_GAP.name
                && let Some(Value::Unsigned(first)) = event.value_of("first")
                && let Some(Value::Unsigned(last)) = event.value_of("last")
                && (*first..=*last).contains(&audit.sequence())
            {
                return Err(EventError::SequenceInLostRange { event: def.name });
            }
        }
        if def.name == catalogue::EVENTS_OVER_SIZE.name
            && let Some(Value::Static(stream_name)) = event.value_of("stream")
            && let Some(Value::Unsigned(id)) = event.value_of("event")
        {
            let target = if *stream_name == Stream::Audit.name() {
                Stream::Audit
            } else {
                Stream::Diagnostic
            };
            let valid = u16::try_from(*id).is_ok_and(|id| target.contains_id(id));
            if !valid {
                return Err(EventError::ValueNotAllowed {
                    event: def.name,
                    field: "event",
                });
            }
        }
        Ok(event)
    }
}
