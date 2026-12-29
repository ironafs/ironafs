// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The ordered catalogue shared by the validators and the metadata queries.

use alloc::string::String;
use alloc::vec::Vec;

use super::{DnsScope, EnvelopeKey, Families, KnownValue, Layer, Protocol, SecurityKey};

mod suggestion;
pub(super) use suggestion::suggestions;

pub(super) const SOURCES_MAX: usize = 64;
pub(super) const UNKNOWN_REPORTED_MAX: usize = 64;
pub(super) const CACHE_MIN: i64 = 67_108_864;
pub(super) const CACHE_MAX: i64 = 4_611_686_018_427_387_903;
pub(super) const INTERFACE_MAX: usize = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Endpoints {
    Cell,
    CellDns,
    Discovery,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ValueRule {
    HomeCell,
    Protocol,
    Endpoints {
        kind: Endpoints,
        max: usize,
        port: u16,
    },
    CellDiscovery,
    DnsScope,
    Interface,
    Families,
    DiscoveryEnabled,
    FlatList {
        max: usize,
    },
    CacheBytes,
    Sysname,
    Security(SecurityKey),
    Envelope {
        field: EnvelopeKey,
        form: EnvelopeForm,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EnvelopeForm {
    VersionTriple,
    DistinctPathList { max: usize },
    ExactMode(&'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum DefaultValue {
    Absent,
    Setting(KnownValue),
    EmptyRequired,
}

pub(super) struct Row {
    pub(super) path: &'static str,
    pub(super) rule: ValueRule,
    pub(super) default: DefaultValue,
    pub(super) restart: bool,
    pub(super) replacement: Option<&'static str>,
}

impl Row {
    pub(super) fn table_and_key(&self) -> (&'static str, &'static str) {
        self.path.rsplit_once('.').unwrap_or(("", self.path))
    }

    pub(super) fn allows(&self, layer: Layer) -> bool {
        layer == Layer::Policy || !matches!(self.rule, ValueRule::Envelope { .. })
    }

    fn requirable(&self) -> bool {
        self.replacement.is_none() && self.allows(Layer::Local)
    }
}

use DefaultValue::{Absent, EmptyRequired, Setting};
use ValueRule as Check;

const fn row(path: &'static str, rule: ValueRule, default: DefaultValue) -> Row {
    Row {
        path,
        rule,
        default,
        restart: false,
        replacement: None,
    }
}

pub(super) static ROWS: &[Row] = &[
    row("home_cell", Check::HomeCell, Absent),
    row(
        "cells.*.protocol",
        Check::Protocol,
        Setting(KnownValue::Protocol(Protocol::Afs3)),
    ),
    row(
        "cells.*.servers",
        Check::Endpoints {
            kind: Endpoints::Cell,
            max: 16,
            port: 7003,
        },
        Setting(KnownValue::CellServers(Vec::new())),
    ),
    row(
        "cells.*.discovery",
        Check::CellDiscovery,
        Setting(KnownValue::CellDiscovery(true)),
    ),
    row(
        "cells.*.dns_scope",
        Check::DnsScope,
        Setting(KnownValue::DnsScope(DnsScope::Host)),
    ),
    row(
        "cells.*.dns_servers",
        Check::Endpoints {
            kind: Endpoints::CellDns,
            max: 8,
            port: 53,
        },
        Setting(KnownValue::DnsServers(Vec::new())),
    ),
    row("cells.*.dns_interface", Check::Interface, Absent),
    row(
        "cells.*.min_class",
        Check::Security(SecurityKey::MinClass),
        Absent,
    ),
    row(
        "cells.*.min_level",
        Check::Security(SecurityKey::MinLevel),
        Absent,
    ),
    row(
        "cells.*.legacy_fileservers",
        Check::Security(SecurityKey::LegacyFileservers),
        Absent,
    ),
    row(
        "cells.*.anonymous",
        Check::Security(SecurityKey::Anonymous),
        Absent,
    ),
    row(
        "cells.*.learned",
        Check::Security(SecurityKey::Learned),
        Absent,
    ),
    row("cells.*.rxgk", Check::Security(SecurityKey::Rxgk), Absent),
    Row {
        path: "network.families",
        rule: Check::Families,
        default: Setting(KnownValue::Families(Families::Dual)),
        restart: true,
        replacement: None,
    },
    row(
        "discovery.enabled",
        Check::DiscoveryEnabled,
        Setting(KnownValue::DiscoveryEnabled(true)),
    ),
    row(
        "discovery.flat_list_confirmed",
        Check::FlatList { max: 3 },
        Setting(KnownValue::FlatListConfirmed(Vec::new())),
    ),
    row(
        "discovery.servers",
        Check::Endpoints {
            kind: Endpoints::Discovery,
            max: 8,
            port: 53,
        },
        Setting(KnownValue::DiscoveryServers(Vec::new())),
    ),
    row(
        "cache.size_max",
        Check::CacheBytes,
        Setting(KnownValue::CacheSizeMax(1_073_741_824)),
    ),
    row(
        "namespace.sysname",
        Check::Sysname,
        Setting(KnownValue::SysnameTargetDefault),
    ),
    row(
        "security.min_class",
        Check::Security(SecurityKey::MinClass),
        Absent,
    ),
    row(
        "security.min_level",
        Check::Security(SecurityKey::MinLevel),
        Absent,
    ),
    row(
        "security.legacy_fileservers",
        Check::Security(SecurityKey::LegacyFileservers),
        Absent,
    ),
    row(
        "security.anonymous",
        Check::Security(SecurityKey::Anonymous),
        Absent,
    ),
    row(
        "security.learned",
        Check::Security(SecurityKey::Learned),
        Absent,
    ),
    row("security.rxgk", Check::Security(SecurityKey::Rxgk), Absent),
    row("security.fips", Check::Security(SecurityKey::Fips), Absent),
    row(
        "policy.min_client_version",
        Check::Envelope {
            field: EnvelopeKey::MinClientVersion,
            form: EnvelopeForm::VersionTriple,
        },
        Absent,
    ),
    row(
        "policy.required",
        Check::Envelope {
            field: EnvelopeKey::Required,
            form: EnvelopeForm::DistinctPathList {
                max: crate::MAX_ARRAY_ELEMENTS,
            },
        },
        EmptyRequired,
    ),
    row(
        "policy.mode",
        Check::Envelope {
            field: EnvelopeKey::Mode,
            form: EnvelopeForm::ExactMode("unmanaged"),
        },
        Absent,
    ),
];

const _: () = assert!(
    ROWS.len() <= u32::BITS as usize,
    "catalogue exceeds presence bitset width"
);

fn known_row<'a>(rows: &'a [Row], path: &str) -> Option<&'a Row> {
    rows.iter().find(|row| row.path == path && row.requirable())
}

/// Whether the exact path can be named by a policy requirement.
#[must_use]
pub fn is_known(path: &str) -> bool {
    required_path(path).is_some()
}

pub(super) fn required_path(path: &str) -> Option<&'static str> {
    known_row(ROWS, path).map(|row| row.path)
}

/// Whether a known setting takes effect at restart.
#[must_use]
pub fn is_restart(path: &str) -> Option<bool> {
    known_row(ROWS, path).map(|row| row.restart)
}

/// The built-in value of a known setting with a default.
#[must_use]
pub fn default_value(path: &str) -> Option<KnownValue> {
    match &known_row(ROWS, path)?.default {
        Setting(value) => Some(value.clone()),
        Absent | EmptyRequired => None,
    }
}

/// Matches a concrete table against a catalogue table or a prefix of it.
pub(super) fn table_prefix(pattern: &str, path: &[String]) -> bool {
    let mut segments = pattern.split('.').filter(|segment| !segment.is_empty());
    path.iter().all(|segment| {
        segments
            .next()
            .is_some_and(|expected| expected == "*" || expected == segment)
    })
}

pub(super) fn find_entry<'a>(
    rows: &'a [Row],
    layer: Layer,
    table: &[String],
    key: &str,
) -> Option<&'a Row> {
    rows.iter().find(|row| {
        let (pattern, last) = row.table_and_key();
        last == key && row.allows(layer) && table_exact(pattern, table)
    })
}

pub(super) fn known_table(rows: &[Row], layer: Layer, path: &[String]) -> bool {
    rows.iter().any(|row| {
        row.replacement.is_none() && row.allows(layer) && table_prefix(row.table_and_key().0, path)
    })
}

fn table_exact(pattern: &str, path: &[String]) -> bool {
    pattern
        .split('.')
        .filter(|segment| !segment.is_empty())
        .count()
        == path.len()
        && table_prefix(pattern, path)
}

pub(super) fn security_path(key: SecurityKey, cell_scoped: bool) -> Option<&'static str> {
    ROWS.iter()
        .find(|row| {
            row.rule == Check::Security(key) && (row.table_and_key().0 == "cells.*") == cell_scoped
        })
        .map(|row| row.path)
}

pub(super) fn known_child_table(rows: &[Row], layer: Layer, parent: &[String], key: &str) -> bool {
    rows.iter().any(|row| {
        let (pattern, _) = row.table_and_key();
        row.replacement.is_none()
            && row.allows(layer)
            && table_prefix(pattern, parent)
            && pattern
                .split('.')
                .nth(parent.len())
                .is_some_and(|segment| !segment.is_empty() && (segment == "*" || segment == key))
    })
}

pub(super) fn presence_bit_in(rows: &[Row], path: &str) -> Option<u32> {
    let index = rows
        .iter()
        .position(|row| row.path == path && row.requirable())?;
    1_u32.checked_shl(u32::try_from(index).ok()?)
}

/// A bit for an explicit setting within one successful policy source.
pub(super) fn presence_bit(path: &str) -> Option<u32> {
    presence_bit_in(ROWS, path)
}
