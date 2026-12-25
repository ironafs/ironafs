// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared helpers: a journald native-protocol reader written from
//! `docs/specs/events.md` §5.8, point 1, the golden `volume.offline` both
//! encodings' vectors use, the largest origin, and a generator of arbitrary
//! events.

use ironafs_events::journald::JournaldEncoder;
use ironafs_events::syslog::{APP_NAME_MAX, AppName, HOSTNAME_MAX, Origin, SyslogEncoder};
use ironafs_events::{
    AUDIT_ID_MAX, AUDIT_ID_MIN, AuditEnvelope, AuditHost, AuditOutcome, CorrelationId,
    DIAGNOSTIC_ID_MAX, DIAGNOSTIC_ID_MIN, Event, FieldKind, Policy, Reference, Role, ServerText,
    Stream, catalogue,
};
use ironafs_test_support::Source;

/// One journald field: its name and its value's bytes.
pub(crate) type Field = (String, Vec<u8>);

/// Reads a native-protocol message into its fields, in order.
pub(crate) fn parse_journald(bytes: &[u8]) -> Result<Vec<Field>, String> {
    parse_journald_forms(bytes).map(|fields| {
        fields
            .into_iter()
            .map(|(name, value, _)| (name, value))
            .collect()
    })
}

/// Reads a native-protocol message into its fields, each with whether it
/// took the length-prefixed form.
pub(crate) fn parse_journald_forms(
    mut bytes: &[u8],
) -> Result<Vec<(String, Vec<u8>, bool)>, String> {
    let mut fields = Vec::new();
    while !bytes.is_empty() {
        let end = bytes
            .iter()
            .position(|&byte| byte == b'\n' || byte == b'=')
            .ok_or("a field with no end")?;
        let name =
            String::from_utf8(bytes[..end].to_vec()).map_err(|_| "a name that is not UTF-8")?;
        if bytes[end] == b'=' {
            let rest = &bytes[end + 1..];
            let line = rest
                .iter()
                .position(|&byte| byte == b'\n')
                .ok_or("a value with no newline")?;
            fields.push((name, rest[..line].to_vec(), false));
            bytes = &rest[line + 1..];
        } else {
            let rest = &bytes[end + 1..];
            let length: [u8; 8] = rest.get(..8).ok_or("a short length")?.try_into().unwrap();
            let length =
                usize::try_from(u64::from_le_bytes(length)).map_err(|_| "a huge length")?;
            let value = rest.get(8..8 + length).ok_or("a short value")?;
            if rest.get(8 + length) != Some(&b'\n') {
                return Err("no newline after a binary value".into());
            }
            fields.push((name, value.to_vec(), true));
            bytes = &rest[8 + length + 1..];
        }
    }
    Ok(fields)
}

/// The value of the one field called `name`.
pub(crate) fn field<'a>(fields: &'a [Field], name: &str) -> Option<&'a [u8]> {
    let mut found = fields.iter().filter(|(candidate, _)| candidate == name);
    let first = found.next().map(|(_, value)| value.as_slice());
    assert!(found.next().is_none(), "{name} appears twice");
    first
}

/// Whether `name` meets `docs/specs/events.md` §5.8, point 3.
pub(crate) fn is_journald_name(name: &str) -> bool {
    name.len() <= 64
        && name
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_uppercase())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
}

/// The `volume.offline` of the golden vectors (`docs/specs/events.md`
/// §10.1): a server message holding a newline and a non-ASCII character.
pub(crate) fn golden_volume_offline() -> Event {
    Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon)
        .unwrap()
        .with("volume", 536_870_915_u64)
        .unwrap()
        .with("message", ServerText::from_wire(b"down\n\xc3\xa9"))
        .unwrap()
        .build()
        .unwrap()
}

pub(crate) fn journald_encoder(policy: Policy) -> JournaldEncoder {
    JournaldEncoder::new(AppName::new("ironafsd").unwrap(), policy)
}

pub(crate) fn syslog_encoder(policy: Policy) -> SyslogEncoder {
    let origin = Origin::new("client1", AppName::new("ironafsd").unwrap(), Some(4242));
    SyslogEncoder::new(origin, policy)
}

/// The origin with the largest header section 5.9 allows.
pub(crate) fn largest_origin() -> Origin {
    Origin::new(
        &"h".repeat(HOSTNAME_MAX),
        AppName::new(&"a".repeat(APP_NAME_MAX)).unwrap(),
        Some(u32::MAX),
    )
}

/// A daemon-only audit envelope with the given host, correlation byte,
/// outcome and sequence.
pub(crate) fn daemon_audit_envelope(
    host: &str,
    correlation_byte: u8,
    outcome: AuditOutcome,
    sequence: u64,
) -> AuditEnvelope {
    AuditEnvelope::daemon_only(
        CorrelationId::from_bytes([correlation_byte; 16]),
        AuditHost::new(host).unwrap(),
        outcome,
        sequence,
    )
}

/// The worst-case daemon-only audit envelope: 64 bytes of `"` (valid
/// `PRINTUSASCII` that doubles to 128 bytes when escaped in journald),
/// `[0xff; 16]` correlation, `Uncertain` outcome, and `u64::MAX` sequence.
pub(crate) fn worst_case_gap_envelope() -> AuditEnvelope {
    daemon_audit_envelope(
        &"\"".repeat(HOSTNAME_MAX),
        0xff,
        AuditOutcome::Uncertain,
        u64::MAX,
    )
}

/// An arbitrary event of any definition, with arbitrary values, some
/// optional fields left out. The fields `docs/specs/events.md` §5.1,
/// point 10, links follow its rule: an `audit.gap` range in order, or none
/// for `possible-loss`; an `events.over_size` sequence for an audit event
/// only.
pub(crate) fn arbitrary_event(source: &mut Source) -> Event {
    arbitrary_event_and_fields(source).0
}

/// [`arbitrary_event`], with the names of the fields it set, so a test can
/// say from its inputs which fields an encoding must write.
pub(crate) fn arbitrary_event_and_fields(source: &mut Source) -> (Event, Vec<&'static str>) {
    let def = *source.pick(catalogue::ALL);
    let mut set = Vec::new();
    let choices: Vec<&'static str> = def
        .fields()
        .iter()
        .map(|spec| match spec.kind() {
            FieldKind::Static => *source.pick(spec.choices()),
            _ => "",
        })
        .collect();
    let choice = |name: &str| {
        def.fields()
            .iter()
            .position(|spec| spec.name() == name)
            .map(|index| choices[index])
    };
    let unset: &[&str] = match (def.name(), choice("kind"), choice("stream")) {
        ("audit.gap", Some("possible-loss"), _) => &["first", "last"],
        ("events.over_size", _, Some("diagnostic")) => &["sequence"],
        _ => &[],
    };
    let mut range = [source.u64(), source.u64()];
    range.sort_unstable();
    if def.name() == "audit.gap" && unset.is_empty() && range == [0, u64::MAX] {
        range[1] = u64::MAX - 1;
    }
    let mut builder = Event::builder(def, Role::Daemon).unwrap();
    for (index, spec) in def.fields().iter().enumerate() {
        if unset.contains(&spec.name()) || (!spec.required() && source.bool()) {
            continue;
        }
        set.push(spec.name());
        builder = match spec.kind() {
            FieldKind::Unsigned if def.name() == "audit.gap" => {
                builder.with(spec.name(), range[usize::from(spec.name() == "last")])
            }
            FieldKind::Unsigned if def.name() == "events.over_size" && spec.name() == "event" => {
                let id = if choice("stream") == Some("audit") {
                    source.u64_in(u64::from(AUDIT_ID_MIN)..=u64::from(AUDIT_ID_MAX))
                } else {
                    source.u64_in(u64::from(DIAGNOSTIC_ID_MIN)..=u64::from(DIAGNOSTIC_ID_MAX))
                };
                builder.with(spec.name(), id)
            }
            FieldKind::Unsigned => builder.with(spec.name(), source.u64_in(0..=spec.max())),
            FieldKind::Signed => builder.with(spec.name(), source.i64()),
            FieldKind::Bool => builder.with(spec.name(), source.bool()),
            FieldKind::Static => builder.with(spec.name(), choices[index]),
            FieldKind::ServerText => {
                builder.with(spec.name(), ServerText::from_wire(&source.bytes(0..=300)))
            }
            FieldKind::Reference => {
                let bytes: [u8; 32] = source.bytes(32..=32).try_into().unwrap();
                builder.with(spec.name(), Reference::from_bytes(bytes))
            }
        }
        .unwrap();
    }
    if def.stream() == Stream::Audit {
        let corr: [u8; 16] = source.bytes(16..=16).try_into().unwrap();
        let host_bytes = source.vec_of(1..=HOSTNAME_MAX, |source| {
            u8::try_from(source.u64_in(0x21..=0x7e)).unwrap()
        });
        let mut host = String::from_utf8(host_bytes).unwrap();
        if host == "-" {
            host = String::from("h");
        }
        let outcome = *source.pick(&AuditOutcome::ALL);
        let mut sequence = source.u64();
        if def.name() == "audit.gap"
            && unset.is_empty()
            && (range[0]..=range[1]).contains(&sequence)
        {
            sequence = if let Some(after) = range[1].checked_add(1) {
                source.u64_in(after..=u64::MAX)
            } else {
                let before = range[0] - 1;
                source.u64_in(0..=before)
            };
        }
        let envelope = AuditEnvelope::daemon_only(
            CorrelationId::from_bytes(corr),
            AuditHost::new(&host).unwrap(),
            outcome,
            sequence,
        );
        builder = builder.with_audit(envelope).unwrap();
    } else if source.bool() {
        builder = builder.direct().unwrap();
    }
    (builder.build().unwrap(), set)
}

/// The `key=value` pairs of an RFC 5424 `MSG`, values unescaped.
pub(crate) type Pairs = Vec<(String, String)>;

/// Splits an RFC 5424 message into its seven header fields and the pairs
/// of its `MSG`, read strictly as `docs/specs/events.md` §5.9, point 6,
/// lays it out: `key=value` pairs separated by one space, a value bare
/// (no space or quote) or in double quotes with `\"` and `\\` escapes,
/// and nothing else.
pub(crate) fn parse_syslog(text: &str) -> Result<(Vec<String>, Pairs), String> {
    let mut parts = text.splitn(8, ' ');
    let header: Vec<String> = parts.by_ref().take(7).map(String::from).collect();
    let mut rest = parts.next().ok_or("no MSG")?;
    let mut pairs = Vec::new();
    while !rest.is_empty() {
        let (key, after) = rest
            .split_once('=')
            .ok_or_else(|| format!("no `=` in {rest:?}"))?;
        if key.is_empty()
            || !key
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        {
            return Err(format!("not a key: {key:?}"));
        }
        let (value, tail) = if let Some(quoted) = after.strip_prefix('"') {
            let mut value = String::new();
            let mut chars = quoted.char_indices();
            let end = loop {
                match chars.next() {
                    Some((_, '\\')) => match chars.next().ok_or("a trailing backslash")?.1 {
                        escaped @ ('"' | '\\') => value.push(escaped),
                        'x' => {
                            let mut hex = String::new();
                            for _ in 0..2 {
                                hex.push(chars.next().ok_or("a short hex escape")?.1);
                            }
                            let byte =
                                u8::from_str_radix(&hex, 16).map_err(|_| "a bad hex escape")?;
                            value.push(char::from(byte));
                        }
                        other => return Err(format!("an unknown escape \\{other}")),
                    },
                    Some((index, '"')) => break index + 1,
                    Some((_, other)) => value.push(other),
                    None => return Err("an unclosed quote".into()),
                }
            };
            (value, quoted.get(end..).ok_or("a split character")?)
        } else {
            let (bare, tail) = after.split_at(after.find(' ').unwrap_or(after.len()));
            if bare.contains('"') {
                return Err("a quote in a bare value".into());
            }
            (bare.to_string(), tail)
        };
        pairs.push((key.to_string(), value));
        rest = match tail.strip_prefix(' ') {
            Some(next) if !next.is_empty() => next,
            Some(_) => return Err("a trailing space".into()),
            None if tail.is_empty() => tail,
            None => return Err(format!("no space before {tail:?}")),
        };
    }
    Ok((header, pairs))
}
