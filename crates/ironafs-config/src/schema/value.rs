// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Type and range checks for explicit schema values.

use alloc::vec::Vec;
use core::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use super::catalogue::{CACHE_MAX, CACHE_MIN, Endpoints, EnvelopeForm, INTERFACE_MAX, ValueRule};
use super::diagnostic::cell_kind;
use super::{DnsScope, Families, KnownValue, Protocol, SchemaErrorKind, SecurityText};
use crate::{CellName, Element, Position, Scalar, Value};

pub(super) struct ValueFailure {
    pub(super) kind: SchemaErrorKind,
    pub(super) position: Position,
    pub(super) related: Option<Position>,
}

pub(super) fn string(value: &Value) -> Option<&str> {
    if let Value::Scalar(Scalar::String(text)) = value {
        Some(text)
    } else {
        None
    }
}

fn boolean(value: &Value) -> Result<bool, SchemaErrorKind> {
    if let Value::Scalar(Scalar::Boolean(value)) = value {
        Ok(*value)
    } else {
        Err(SchemaErrorKind::WrongType)
    }
}

pub(super) fn enum_value<T: Copy>(
    value: &Value,
    options: &[(&str, T)],
) -> Result<T, SchemaErrorKind> {
    let text = string(value).ok_or(SchemaErrorKind::WrongType)?;
    options
        .iter()
        .find(|(name, _)| *name == text)
        .map(|(_, value)| *value)
        .ok_or(SchemaErrorKind::UnsupportedEnum)
}

fn port(text: &str) -> Result<u16, SchemaErrorKind> {
    if text.is_empty() || text.starts_with('0') {
        return Err(SchemaErrorKind::InvalidPort);
    }
    text.bytes().try_fold(0_u16, |value, byte| {
        if !byte.is_ascii_digit() {
            return Err(SchemaErrorKind::InvalidPort);
        }
        value
            .checked_mul(10)
            .and_then(|value| value.checked_add(u16::from(byte - b'0')))
            .ok_or(SchemaErrorKind::InvalidPort)
    })
}

fn endpoint(text: &str, default_port: u16) -> Result<SocketAddr, SchemaErrorKind> {
    if let Ok(address) = text.parse::<IpAddr>() {
        return Ok(SocketAddr::new(address, default_port));
    }
    let (address, port_text) = if let Some(bracketed) = text.strip_prefix('[') {
        let (address, port_text) = bracketed
            .split_once("]:")
            .ok_or(SchemaErrorKind::InvalidAddress)?;
        let address = address
            .parse::<Ipv6Addr>()
            .map_err(|_| SchemaErrorKind::InvalidAddress)?;
        (IpAddr::V6(address), port_text)
    } else {
        let (address, port_text) = text
            .split_once(':')
            .ok_or(SchemaErrorKind::InvalidAddress)?;
        let address = address
            .parse::<Ipv4Addr>()
            .map_err(|_| SchemaErrorKind::InvalidAddress)?;
        (IpAddr::V4(address), port_text)
    };
    Ok(SocketAddr::new(address, port(port_text)?))
}

fn address_list<T: PartialEq>(
    value: &Value,
    position: Position,
    max: usize,
    mut parse_element: impl FnMut(&str) -> Result<T, SchemaErrorKind>,
) -> Result<Vec<T>, ValueFailure> {
    let failure = |kind| ValueFailure {
        kind,
        position,
        related: None,
    };
    let Value::Array(elements) = value else {
        return Err(failure(SchemaErrorKind::WrongType));
    };
    if elements.len() > max {
        return Err(failure(SchemaErrorKind::OutOfRange));
    }
    let mut parsed = Vec::with_capacity(elements.len());
    for Element { value, position } in elements {
        let failure = |kind| ValueFailure {
            kind,
            position: *position,
            related: None,
        };
        let Scalar::String(text) = value else {
            return Err(failure(SchemaErrorKind::WrongType));
        };
        let address = parse_element(text).map_err(failure)?;
        if let Some(first) = parsed.iter().position(|prior| *prior == address) {
            return Err(ValueFailure {
                kind: SchemaErrorKind::DuplicateElement,
                position: *position,
                related: elements.get(first).map(|element| element.position),
            });
        }
        parsed.push(address);
    }
    Ok(parsed)
}

impl ValueRule {
    /// Static guidance shared by every refusal of this value rule.
    pub(super) fn expectation(self) -> (&'static str, &'static str) {
        match self {
            Self::HomeCell => (
                "a valid cell name",
                "use ASCII labels with interior hyphens",
            ),
            Self::Protocol => ("the string \"afs3\"", "select a supported protocol"),
            Self::Endpoints { .. } => (
                "a bounded list of distinct literal server addresses",
                "check the list size, addresses and decimal ports",
            ),
            Self::CellDiscovery | Self::DiscoveryEnabled => ("a boolean", "use true or false"),
            Self::DnsScope => (
                "the string \"host\" or \"servers\"",
                "select a supported resolver scope",
            ),
            Self::Interface => (
                "an interface name of 1 to 15 ASCII letters, digits, dots, underscores or hyphens, excluding '.' and '..'",
                "use a name within the supported range",
            ),
            Self::Families => (
                "the string \"dual\", \"ipv4\", or \"ipv6\"",
                "select a supported family mode",
            ),
            Self::FlatList { .. } => (
                "a bounded list of distinct literal addresses without ports",
                "check the list size and use bare addresses",
            ),
            Self::CacheBytes => (
                "an integer from 67108864 to 4611686018427387903 bytes",
                "write a byte count within the supported range",
            ),
            Self::Sysname => (
                "a list checked against the namespace per-name rules",
                "omit this setting while the namespace per-name rules are pending",
            ),
            Self::Security(_) => (
                "a string for the reserved security key",
                "write a quoted string for this key",
            ),
            Self::Envelope { form, .. } => form.expectation(),
        }
    }

    pub(super) fn check(
        self,
        value: &Value,
        position: Position,
    ) -> Result<KnownValue, ValueFailure> {
        match self {
            Self::Endpoints { kind, max, port } => {
                let values = address_list(value, position, max, |text| endpoint(text, port))?;
                Ok(match kind {
                    Endpoints::Cell => KnownValue::CellServers(values),
                    Endpoints::CellDns => KnownValue::DnsServers(values),
                    Endpoints::Discovery => KnownValue::DiscoveryServers(values),
                })
            }
            Self::FlatList { max } => address_list(value, position, max, |text| {
                text.parse::<IpAddr>()
                    .map_err(|_| SchemaErrorKind::InvalidAddress)
            })
            .map(KnownValue::FlatListConfirmed),
            _ => self.check_scalar(value).map_err(|kind| ValueFailure {
                kind,
                position,
                related: None,
            }),
        }
    }

    fn check_scalar(self, value: &Value) -> Result<KnownValue, SchemaErrorKind> {
        match self {
            Self::HomeCell => {
                let text = string(value).ok_or(SchemaErrorKind::WrongType)?;
                CellName::new(text.as_bytes())
                    .map(KnownValue::HomeCell)
                    .map_err(cell_kind)
            }
            Self::Protocol => {
                enum_value(value, &[("afs3", Protocol::Afs3)]).map(KnownValue::Protocol)
            }
            Self::CellDiscovery => boolean(value).map(KnownValue::CellDiscovery),
            Self::DnsScope => enum_value(
                value,
                &[("host", DnsScope::Host), ("servers", DnsScope::Servers)],
            )
            .map(KnownValue::DnsScope),
            Self::Interface => {
                let text = string(value).ok_or(SchemaErrorKind::WrongType)?;
                if text.is_empty()
                    || text.len() > INTERFACE_MAX
                    || matches!(text, "." | "..")
                    || !text
                        .chars()
                        .all(|character| character == '.' || crate::syntax::is_bare(character))
                {
                    return Err(SchemaErrorKind::InvalidInterface);
                }
                Ok(KnownValue::DnsInterface(text.into()))
            }
            Self::Families => enum_value(
                value,
                &[
                    ("dual", Families::Dual),
                    ("ipv4", Families::Ipv4),
                    ("ipv6", Families::Ipv6),
                ],
            )
            .map(KnownValue::Families),
            Self::DiscoveryEnabled => boolean(value).map(KnownValue::DiscoveryEnabled),
            Self::CacheBytes => {
                let Value::Scalar(Scalar::Integer(value)) = value else {
                    return Err(SchemaErrorKind::WrongType);
                };
                if !(CACHE_MIN..=CACHE_MAX).contains(value) {
                    return Err(SchemaErrorKind::OutOfRange);
                }
                u64::try_from(*value)
                    .map(KnownValue::CacheSizeMax)
                    .map_err(|_| SchemaErrorKind::OutOfRange)
            }
            Self::Sysname => Err(SchemaErrorKind::SysnameRulesPending),
            Self::Security(key) => {
                let text = string(value).ok_or(SchemaErrorKind::WrongType)?;
                Ok(KnownValue::Security(key, SecurityText(text.into())))
            }
            Self::Envelope { .. } | Self::Endpoints { .. } | Self::FlatList { .. } => {
                Err(SchemaErrorKind::WrongType)
            }
        }
    }
}

impl EnvelopeForm {
    pub(super) fn expectation(self) -> (&'static str, &'static str) {
        match self {
            Self::VersionTriple => ("a client version triple", "use major.minor.patch"),
            Self::DistinctPathList { .. } => (
                "a bounded list of distinct schema paths",
                "check the path names and list size",
            ),
            Self::ExactMode(mode) => (mode, "use the supported policy directive"),
        }
    }
}
