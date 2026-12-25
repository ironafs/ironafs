// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `fuzz/decoders.tsv`, the fuzz registry (testing.md D9 and 5.5, point
//! 5): each workspace crate's classification, each declared decoder and
//! OS site or property with its fuzz target, and each target's input-length
//! bound and optional per-allocation limit.
//!
//! Tab-separated, one row per line; an empty line or one starting with
//! `#` is a comment. Every other line is a row whose first field names its
//! kind. A row this reader cannot read exactly is refused with its line,
//! never skipped: a skipped row would leave a target unbounded or a
//! decoder undeclared while the checks still passed.

use std::collections::BTreeMap;
use std::fmt;

#[cfg(test)]
mod tests;

/// The registry, relative to the workspace root.
pub(crate) const FILE: &str = "fuzz/decoders.tsv";

/// The largest bound a target may declare (D9: 1 to 2^32).
const MAX_BOUND: u64 = 1 << 32;

/// The largest per-allocation limit in MiB a target may declare (D9).
const MAX_MALLOC_LIMIT_MB: u64 = 2_147_483_647;

/// What a crate holds for the fuzz census.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Classification {
    /// It declares decoders, each with a `decoder` row.
    Decoders,
    /// It holds the OS sites, each with a `site` row.
    Sites,
    /// It holds no decoder of outside input, for the reason given.
    None(String),
    /// It is never built into a shipped binary, for the reason given.
    Tooling(String),
}

impl Classification {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Decoders => "decoders",
            Self::Sites => "sites",
            Self::None(_) => "none",
            Self::Tooling(_) => "tooling",
        }
    }
}

/// A `crate` row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CrateRow {
    pub(crate) line: usize,
    pub(crate) name: String,
    pub(crate) class: Classification,
}

/// A `decoder` row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DecoderRow {
    pub(crate) line: usize,
    pub(crate) krate: String,
    /// Repository-relative.
    pub(crate) path: String,
    pub(crate) item: String,
    pub(crate) target: String,
}

/// A `property` row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PropertyRow {
    pub(crate) line: usize,
    pub(crate) krate: String,
    pub(crate) target: String,
    pub(crate) reason: String,
}

/// A site's classification: its target, or `none` with the reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SiteTarget {
    Target(String),
    None(String),
}

impl SiteTarget {
    /// The target, or `none`.
    pub(crate) fn name(&self) -> &str {
        match self {
            Self::Target(target) => target,
            Self::None(_) => "none",
        }
    }
}

/// A `site` row. A site has one `none` row, or one row for each target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SiteRow {
    pub(crate) line: usize,
    pub(crate) id: String,
    pub(crate) target: SiteTarget,
    /// Repository-relative path of the validator included by a target.
    pub(crate) validator: Option<String>,
}

/// A target's one input-length bound (testing.md D9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bound {
    /// Seeds of N and N+1 bytes; the engine limit is N+1.
    Cap(u64),
    /// A seed of N bytes; the engine limit is N.
    FixedWidth(u64),
}

impl Bound {
    /// The engine's `-max_len`.
    pub(crate) fn engine_limit(self) -> u64 {
        match self {
            // At most 2^32 + 1: the grammar refuses a larger N.
            Self::Cap(n) => n.saturating_add(1),
            Self::FixedWidth(n) => n,
        }
    }
}

impl fmt::Display for Bound {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cap(n) => write!(formatter, "cap {n}"),
            Self::FixedWidth(n) => write!(formatter, "fixed_width {n}"),
        }
    }
}

/// A `target` row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TargetRow {
    pub(crate) line: usize,
    pub(crate) name: String,
    pub(crate) bound: Bound,
    /// Omission lets the engine use its default allocation limit.
    pub(crate) malloc_limit_mb: Option<u64>,
}

/// The whole registry, its rows in file order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Registry {
    pub(crate) crates: Vec<CrateRow>,
    pub(crate) decoders: Vec<DecoderRow>,
    pub(crate) properties: Vec<PropertyRow>,
    pub(crate) sites: Vec<SiteRow>,
    pub(crate) targets: Vec<TargetRow>,
}

impl Registry {
    /// The row that declares `target`'s limits, if it exists.
    pub(crate) fn target(&self, target: &str) -> Option<&TargetRow> {
        self.targets.iter().find(|row| row.name == target)
    }

    /// The bound `target` declares, if it has a row.
    pub(crate) fn bound(&self, target: &str) -> Option<Bound> {
        self.target(target).map(|row| row.bound)
    }
}

/// Why a line is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// Not `crate`, `decoder`, `property`, `site` or `target`.
    UnknownKind,
    /// Too few or too many fields for its kind.
    FieldCount,
    /// A required field is empty.
    EmptyField,
    /// A field with whitespace before or after it.
    Space,
    /// A crate classification other than the four.
    Classification,
    /// A `none` or `tooling` classification or allocation limit without its reason.
    MissingReason,
    /// A reason on a row whose classification takes none.
    UnexpectedReason,
    /// A bound kind other than `cap` and `fixed_width`.
    BoundKind,
    /// A bound that is not a decimal from 1 to 2^32.
    BoundValue,
    /// An optional target suffix key other than `malloc_limit_mb`.
    TargetSuffixKey,
    /// An allocation limit outside the range in D9 or containing a nondigit.
    MallocLimitValue,
    /// A key another row already has, first at that line.
    Duplicate { first: usize },
    /// A site's `none` row beside a target's row of the same site, first at
    /// that line.
    NoneBesideTarget { first: usize },
}

/// A refused line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Refused {
    pub(crate) line: usize,
    /// The row's kind as written, when it is recognized.
    pub(crate) kind: Option<&'static str>,
    pub(crate) refusal: Refusal,
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let row = self.kind.unwrap_or("row");
        write!(formatter, "{FILE}:{}: ", self.line)?;
        match self.refusal {
            Refusal::UnknownKind => write!(
                formatter,
                "a row whose first field is not crate, decoder, property, site or target"
            ),
            Refusal::FieldCount => write!(
                formatter,
                "a {row} row has the wrong number of tab-separated fields"
            ),
            Refusal::EmptyField => write!(formatter, "a {row} row has an empty field"),
            Refusal::Space => write!(
                formatter,
                "a field has whitespace before or after it; fields are separated by one tab"
            ),
            Refusal::Classification => write!(
                formatter,
                "a crate classification other than decoders, sites, none or tooling"
            ),
            Refusal::MissingReason if self.kind == Some("target") => {
                write!(formatter, "a malloc_limit_mb suffix without its reason")
            }
            Refusal::MissingReason => write!(
                formatter,
                "a none or tooling classification without its reason"
            ),
            Refusal::UnexpectedReason => write!(
                formatter,
                "a reason on a {row} row whose classification takes no reason"
            ),
            Refusal::BoundKind => write!(formatter, "a bound kind other than cap or fixed_width"),
            Refusal::BoundValue => write!(
                formatter,
                "a bound that is not a decimal number from 1 to {MAX_BOUND}"
            ),
            Refusal::TargetSuffixKey => write!(
                formatter,
                "a target row with a suffix key other than malloc_limit_mb"
            ),
            Refusal::MallocLimitValue => write!(
                formatter,
                "a malloc_limit_mb limit that is not a decimal number from 1 to {MAX_MALLOC_LIMIT_MB}"
            ),
            Refusal::Duplicate { first } => {
                write!(formatter, "a {row} row repeating the key of line {first}")
            }
            Refusal::NoneBesideTarget { first } => write!(
                formatter,
                "a site classified both none and with a target, first at line {first}"
            ),
        }
    }
}

/// Reads the registry.
///
/// # Errors
///
/// Returns every refused line, in order.
pub(crate) fn parse(text: &str) -> Result<Registry, Vec<Refused>> {
    let mut registry = Registry::default();
    let mut refused = Vec::new();
    // Each kind's keys, with the line that first had each.
    let mut keys: BTreeMap<(&'static str, Vec<&str>), usize> = BTreeMap::new();
    for (line, text) in (1..).zip(text.split('\n')) {
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        match row(line, text, &mut registry) {
            Ok((kind, key)) => {
                if let Some(first) = keys.get(&(kind, key.clone())) {
                    refused.push(Refused {
                        line,
                        kind: Some(kind),
                        refusal: Refusal::Duplicate { first: *first },
                    });
                    remove_last(&mut registry, kind);
                } else {
                    keys.insert((kind, key), line);
                }
            }
            Err(found) => refused.push(found),
        }
    }
    if refused.is_empty() {
        Ok(registry)
    } else {
        Err(refused)
    }
}

/// Drops the row just read of `kind`, refused as a duplicate.
fn remove_last(registry: &mut Registry, kind: &str) {
    match kind {
        "crate" => drop(registry.crates.pop()),
        "decoder" => drop(registry.decoders.pop()),
        "property" => drop(registry.properties.pop()),
        "site" => drop(registry.sites.pop()),
        _ => drop(registry.targets.pop()),
    }
}

/// Reads one row into `registry`, returning its kind and key.
fn row<'t>(
    line: usize,
    text: &'t str,
    registry: &mut Registry,
) -> Result<(&'static str, Vec<&'t str>), Refused> {
    let fields: Vec<&str> = text.split('\t').collect();
    let refuse = |kind: Option<&'static str>, refusal| Refused {
        line,
        kind,
        refusal,
    };
    if fields.iter().any(|field| field.trim() != *field) {
        return Err(refuse(None, Refusal::Space));
    }
    let (kind, rest) = match fields.split_first() {
        Some((&"crate", rest)) => ("crate", rest),
        Some((&"decoder", rest)) => ("decoder", rest),
        Some((&"property", rest)) => ("property", rest),
        Some((&"site", rest)) => ("site", rest),
        Some((&"target", rest)) => ("target", rest),
        _ => return Err(refuse(None, Refusal::UnknownKind)),
    };
    let refuse = |refusal| refuse(Some(kind), refusal);
    let required_count = match (kind, rest) {
        ("crate", [_, _] | [_, _, _]) => 2,
        ("site", [_, "none"]) => return Err(refuse(Refusal::MissingReason)),
        ("decoder", [_, _, _, _]) => 4,
        ("site" | "property", [_, _, _]) | ("target", _) => 3,
        _ => return Err(refuse(Refusal::FieldCount)),
    };
    let (required, trailing) = rest
        .split_at_checked(required_count)
        .ok_or_else(|| refuse(Refusal::FieldCount))?;
    if required.iter().any(|field| field.is_empty()) {
        return Err(refuse(Refusal::EmptyField));
    }
    match (kind, required) {
        ("crate", [name, class]) => {
            let class = classify(class, trailing.first().copied()).map_err(refuse)?;
            registry.crates.push(CrateRow {
                line,
                name: (*name).to_owned(),
                class,
            });
            Ok((kind, vec![*name]))
        }
        ("decoder", [krate, path, item, target]) => {
            registry.decoders.push(DecoderRow {
                line,
                krate: (*krate).to_owned(),
                path: (*path).to_owned(),
                item: (*item).to_owned(),
                target: (*target).to_owned(),
            });
            Ok((kind, vec![*krate, *path, *item]))
        }
        ("property", [krate, target, reason]) => {
            registry.properties.push(PropertyRow {
                line,
                krate: (*krate).to_owned(),
                target: (*target).to_owned(),
                reason: (*reason).to_owned(),
            });
            Ok((kind, vec![*target]))
        }
        ("site", [id, class, detail]) => {
            let target = if *class == "none" {
                SiteTarget::None((*detail).to_owned())
            } else {
                SiteTarget::Target((*class).to_owned())
            };
            let is_none = |target: &SiteTarget| matches!(target, SiteTarget::None(_));
            if let Some(first) = registry
                .sites
                .iter()
                .find(|row| row.id == *id && is_none(&row.target) != is_none(&target))
            {
                return Err(refuse(Refusal::NoneBesideTarget { first: first.line }));
            }
            registry.sites.push(SiteRow {
                line,
                id: (*id).to_owned(),
                validator: (!is_none(&target)).then(|| (*detail).to_owned()),
                target,
            });
            Ok((kind, vec![*id, *class]))
        }
        ("target", [name, bound, value]) => {
            let bound = parse_bound(bound, value).map_err(refuse)?;
            let malloc_limit_mb = parse_malloc_limit(trailing).map_err(refuse)?;
            registry.targets.push(TargetRow {
                line,
                name: (*name).to_owned(),
                bound,
                malloc_limit_mb,
            });
            Ok((kind, vec![*name]))
        }
        _ => Err(refuse(Refusal::FieldCount)),
    }
}

/// A crate's classification, and its reason where it takes one.
fn classify(class: &str, reason: Option<&str>) -> Result<Classification, Refusal> {
    match class {
        "decoders" | "sites" if reason.is_some() => Err(Refusal::UnexpectedReason),
        "decoders" => Ok(Classification::Decoders),
        "sites" => Ok(Classification::Sites),
        "none" => Ok(Classification::None(reason_of(reason)?.to_owned())),
        "tooling" => Ok(Classification::Tooling(reason_of(reason)?.to_owned())),
        _ => Err(Refusal::Classification),
    }
}

/// A required reason: present and not empty.
fn reason_of(reason: Option<&str>) -> Result<&str, Refusal> {
    match reason {
        None => Err(Refusal::MissingReason),
        Some("") => Err(Refusal::EmptyField),
        Some(reason) => Ok(reason),
    }
}

/// A bound from its kind and its value, as a `target` row spells them.
///
/// # Errors
///
/// Returns why the kind or the value is refused.
pub(crate) fn parse_bound(kind: &str, value: &str) -> Result<Bound, Refusal> {
    let n = decimal_in_range(value, MAX_BOUND).ok_or(Refusal::BoundValue);
    match kind {
        "cap" => Ok(Bound::Cap(n?)),
        "fixed_width" => Ok(Bound::FixedWidth(n?)),
        _ => Err(Refusal::BoundKind),
    }
}

/// An optional per-allocation limit, with its required reason checked.
fn parse_malloc_limit(suffix: &[&str]) -> Result<Option<u64>, Refusal> {
    let (value, reason) = match suffix {
        [] => return Ok(None),
        [key, ..] if *key != "malloc_limit_mb" => return Err(Refusal::TargetSuffixKey),
        [_, value] => (*value, None),
        [_, value, reason] => (*value, Some(*reason)),
        _ => return Err(Refusal::FieldCount),
    };
    let limit = decimal_in_range(value, MAX_MALLOC_LIMIT_MB).ok_or(Refusal::MallocLimitValue)?;
    reason_of(reason)?;
    Ok(Some(limit))
}

/// An ASCII decimal number from 1 to `maximum`.
fn decimal_in_range(value: &str, maximum: u64) -> Option<u64> {
    if !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value
        .parse::<u64>()
        .ok()
        .filter(|n| (1..=maximum).contains(n))
}
