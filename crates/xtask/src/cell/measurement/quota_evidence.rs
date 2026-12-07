// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded parsing and classification of signed snapshot quota evidence.

use crate::cell::definition::Digest;
use crate::cell::index::{IndexError, release_entry};

use super::identity::Field;
use super::{Observation, WORK};

pub(super) const NORMAL: (u32, u32) = (512 * 1024, 8192);
pub(super) const FILE_BYTES: u64 = 256 << 20;
const EVENT_LIMIT: usize = 128;

#[derive(Clone, Copy)]
pub(super) struct Sample {
    pub(super) bytes: u64,
    pub(super) inodes: u64,
    pub(super) ms: u64,
    pub(super) free_blocks: u64,
    pub(super) free_inodes: u64,
    pub(super) block_size: u64,
    blocks: u64,
    total_inodes: u64,
}

impl Sample {
    fn parse(fields: &[&str]) -> Field<Self> {
        let [
            ms,
            block_size,
            blocks,
            free_blocks,
            total_inodes,
            free_inodes,
        ] = fields
        else {
            return Err("malformed");
        };
        let parse = |field: &str| field.parse::<u64>().map_err(|_| "malformed");
        let (block_size, blocks, free_blocks) =
            (parse(block_size)?, parse(blocks)?, parse(free_blocks)?);
        let (total_inodes, free_inodes) = (parse(total_inodes)?, parse(free_inodes)?);
        let bytes = blocks
            .checked_sub(free_blocks)
            .and_then(|n| n.checked_mul(block_size))
            .ok_or("malformed")?;
        let inodes = total_inodes.checked_sub(free_inodes).ok_or("malformed")?;
        if block_size == 0 {
            return Err("malformed");
        }
        Ok(Self {
            bytes,
            inodes,
            ms: parse(ms)?,
            free_blocks,
            free_inodes,
            block_size,
            blocks,
            total_inodes,
        })
    }

    pub(super) fn line(self, origin: u64) -> String {
        let ms = self.ms.saturating_sub(origin);
        format!(
            "ms={ms} bytes={} inodes={} block_size={} blocks={} free_blocks={} total_inodes={} free_inodes={}",
            self.bytes,
            self.inodes,
            self.block_size,
            self.blocks,
            self.free_blocks,
            self.total_inodes,
            self.free_inodes
        )
    }
}

pub(super) struct Peaks {
    pub(super) bytes: Sample,
    pub(super) inodes: Sample,
    pub(super) initial: Sample,
    pub(super) terminal: Sample,
}

pub(super) fn samples(text: &str) -> Field<Peaks> {
    let mut samples = text
        .lines()
        .filter_map(|line| line.strip_prefix("sample "))
        .map(|line| {
            let (phase, values) = line.split_once(' ').ok_or("malformed")?;
            let values: Vec<_> = values.split_ascii_whitespace().collect();
            Ok((phase, Sample::parse(&values)?))
        });
    let (first, initial) = samples.next().ok_or("missing")??;
    if first != "baseline" {
        return Err("malformed");
    }
    let mut peaks = Peaks {
        bytes: initial,
        inodes: initial,
        initial,
        terminal: initial,
    };
    let mut terminal = false;
    for sample in samples {
        let (phase, sample) = sample?;
        if terminal
            || !matches!(phase, "setup" | "update" | "terminal")
            || sample.ms < peaks.terminal.ms
            || (sample.block_size, sample.blocks, sample.total_inodes)
                != (initial.block_size, initial.blocks, initial.total_inodes)
        {
            return Err("malformed");
        }
        if sample.bytes > peaks.bytes.bytes {
            peaks.bytes = sample;
        }
        if sample.inodes > peaks.inodes.inodes {
            peaks.inodes = sample;
        }
        terminal = phase == "terminal";
        peaks.terminal = sample;
    }
    if !terminal {
        return Err("missing");
    }
    Ok(peaks)
}

#[derive(Clone, Copy)]
pub(super) struct Fetch<'a> {
    pub(super) path: &'a str,
    pub(super) event: &'static str,
    pub(super) bytes: Option<u64>,
    pub(super) local: Option<&'a str>,
    pub(super) origin: bool,
}

fn safe_relative(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 4096
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/._-+~".contains(&b))
        && !value.split('/').any(|part| matches!(part, "." | ".."))
}

pub(super) fn fetches<'a>(text: &'a str, root: &str) -> Field<Vec<Fetch<'a>>> {
    let mut events = Vec::new();
    for line in text.lines().map(str::trim) {
        let Some((header, tags)) = line.split_once("%0a").or_else(|| line.split_once("%0A")) else {
            continue;
        };
        let header = header.replace("%20", " ");
        let event = match header.as_str() {
            "-> https:600 URI Acquire" | "-> http:600 URI Acquire" => "attempt",
            "<- https:200 URI Start" | "<- http:200 URI Start" => "start",
            "<- https:201 URI Done" | "<- http:201 URI Done" => "done",
            "<- https:400 URI Failure" | "<- http:400 URI Failure" => "failed",
            "<- https:103 Redirect" | "<- http:103 Redirect" => "redirect",
            _ => continue,
        };
        let get = |field: &'static str| {
            tags.split("%0a")
                .flat_map(|part| part.split("%0A"))
                .filter_map(move |part| worker_tag(part, field))
        };
        let mut uri = get("URI:");
        let (Some(uri), None) = (uri.next(), uri.next()) else {
            return Err("malformed");
        };
        let pinned = uri.strip_prefix(root).filter(|path| path.starts_with('/'));
        let path = pinned
            .or_else(|| {
                uri.split_once("://")
                    .and_then(|(_, rest)| rest.find('/').and_then(|offset| rest.get(offset..)))
            })
            .ok_or("malformed")?;
        if !safe_relative(path) || uri.contains(['@', '?', '#']) || events.len() >= EVENT_LIMIT {
            return Err("malformed");
        }
        let bytes = get("Size:")
            .next()
            .map(|size| size.parse().map_err(|_| "malformed"))
            .transpose()?;
        let local = get("Filename:")
            .next()
            .and_then(|name| name.strip_prefix(WORK))
            .filter(|name| name.starts_with('/') && safe_relative(name));
        events.push(Fetch {
            path,
            event,
            bytes,
            local,
            origin: pinned.is_some(),
        });
    }
    if events.is_empty() {
        Err("missing")
    } else {
        Ok(events)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Expected {
    Fit,
    Exhaustion,
}

pub(super) fn boundary_result(
    expected: Expected,
    exit: Option<i32>,
    enospc: bool,
    verified: bool,
    exhausted: bool,
) -> Observation {
    use Expected::{Exhaustion, Fit};
    match (expected, exit, enospc, verified, exhausted) {
        (Exhaustion, _, _, true, _)
        | (Exhaustion, Some(0), _, _, _)
        | (Fit, Some(0), true, _, _) => Observation::Reject,
        (Exhaustion, Some(100), true, false, true) | (Fit, Some(0), false, true, _) => {
            Observation::Pass
        }
        _ => Observation::Missing,
    }
}

pub(super) type Limits = (u32, u32);
type Bracket = (Limits, Limits);

pub(super) fn brackets(bytes: u64, inodes: u64, block_size: u64) -> Option<[Bracket; 2]> {
    let kib = u32::try_from(bytes.div_ceil(1024)).ok()?;
    let inodes = u32::try_from(inodes).ok()?;
    let page = u32::try_from(block_size.checked_div(1024)?).ok()?;
    if !(1..NORMAL.0).contains(&kib)
        || !(5..NORMAL.1 - 1).contains(&inodes)
        || !block_size.is_multiple_of(1024)
        || !(1..NORMAL.0).contains(&page)
    {
        return None;
    }
    let slack = (kib / 50).max(16).next_multiple_of(page);
    let lower = kib
        .checked_sub(slack)?
        .checked_div(page)?
        .checked_mul(page)?;
    let upper = kib.checked_add(slack)?.next_multiple_of(page);
    if lower == 0 || upper > NORMAL.0 {
        return None;
    }
    Some([
        ((upper, NORMAL.1), (lower, NORMAL.1)),
        ((NORMAL.0, inodes + 2), (NORMAL.0, inodes - 2)),
    ])
}

pub(super) fn counter_delta(text: &str, key: &str, before: &str, after: &str) -> Option<u64> {
    let get = |phase| {
        let mut values = text.lines().filter_map(|line| {
            let (kind, rest) = line.split_once(' ')?;
            let (found, value) = rest.split_once(' ')?;
            (kind == key && phase == found).then_some(value)
        });
        let value = values.next()?.parse::<u64>().ok()?;
        values.next().is_none().then_some(value)
    };
    get(after)?.checked_sub(get(before)?)
}

pub(super) fn materialized(value: &str) -> Field<(&str, u64)> {
    let (path, size) = value.rsplit_once(' ').ok_or("malformed")?;
    let path = path
        .strip_prefix(WORK)
        .filter(|name| name.starts_with('/') && safe_relative(name))
        .ok_or("malformed")?;
    Ok((path, size.parse().map_err(|_| "malformed")?))
}

type TraceEvent<'a> = (&'a str, &'static str, Vec<&'a str>, &'static str);

pub(super) fn trace_event(line: &str) -> Option<TraceEvent<'_>> {
    let body = line
        .strip_prefix("[pid")
        .and_then(|line| line.split_once(']').map(|(_, text)| text.trim()))
        .unwrap_or(line);
    let (op, args) = body.split_once('(')?;
    if !matches!(
        op,
        "write"
            | "writev"
            | "pwrite64"
            | "copy_file_range"
            | "open"
            | "openat"
            | "openat2"
            | "creat"
            | "rename"
            | "renameat"
            | "renameat2"
            | "unlink"
            | "unlinkat"
            | "mkdir"
            | "mkdirat"
    ) {
        return None;
    }
    if matches!(op, "open" | "openat" | "openat2")
        && !["O_RDWR", "O_WRONLY", "O_CREAT", "O_TRUNC"]
            .iter()
            .any(|flag| args.contains(flag))
    {
        return None;
    }
    let (_, result) = args.rsplit_once(" = ")?;
    let paths: Vec<_> = args
        .split(['"', '<', '>'])
        .filter(|value| value.starts_with('/') && safe_relative(value))
        .collect();
    if paths.is_empty() {
        return None;
    }
    let zone = if paths.iter().all(|path| {
        path.strip_prefix(WORK)
            .is_some_and(|suffix| suffix.starts_with('/'))
    }) {
        "work"
    } else {
        "outside_or_crossing"
    };
    let outcome = if result.starts_with("-1 ENOSPC") {
        "enospc"
    } else if result.starts_with("-1 ") {
        "refused"
    } else {
        "success"
    };
    Some((op, zone, paths, outcome))
}

pub(super) fn effective_settings(text: &str) -> Field<Vec<(&str, &str)>> {
    use std::collections::BTreeMap;
    const KEYS: &[&str] = &[
        "APT::Sandbox::User",
        "APT::Update::Error-Mode",
        "Acquire::Retries",
        "Acquire::Languages",
        "Acquire::PDiffs",
        "Acquire::By-Hash",
        "Acquire::Check-Date",
        "Acquire::Check-Valid-Until",
        "Acquire::https::Timeout",
        "Acquire::IndexTargets::deb::DEP-11::DefaultEnabled",
        "Dir::State::lists",
        "Dir::Etc::netrc",
        "Dir::Etc::netrcparts",
        "Dir::Cache::pkgcache",
        "Dir::Cache::srcpkgcache",
        "Dir::Log",
    ];
    let mut settings = BTreeMap::new();
    for line in text.lines().map(str::trim).filter(|line| {
        line.starts_with("-> https:601 Configuration")
            || line.starts_with("-> https:601%20Configuration")
    }) {
        for part in line.split("%0a").flat_map(|part| part.split("%0A")) {
            let Some((name, value)) =
                worker_tag(part, "Config-Item:").and_then(|part| part.split_once('='))
            else {
                continue;
            };
            if KEYS.contains(&name)
                && (value.is_empty() || safe_relative(value))
                && settings.insert(name, value).is_some_and(|old| old != value)
            {
                return Err("malformed");
            }
        }
    }
    if settings.is_empty() {
        Err("missing")
    } else {
        Ok(settings.into_iter().collect())
    }
}

fn worker_tag<'a>(part: &'a str, field: &str) -> Option<&'a str> {
    let value = part.strip_prefix(field)?;
    value
        .strip_prefix("%20")
        .or_else(|| value.strip_prefix(' '))
}

pub(super) fn uptime_seconds(text: &str) -> Option<u64> {
    let (seconds, fraction) = text.split_ascii_whitespace().next()?.split_once('.')?;
    if seconds.is_empty()
        || fraction.is_empty()
        || !seconds
            .bytes()
            .chain(fraction.bytes())
            .all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    seconds.parse().ok()
}

pub(super) fn verifier_samples(text: &[u8]) -> (Vec<u8>, Field<Peaks>) {
    let mut signers = Vec::new();
    let mut metrics = String::new();
    for line in text.split_inclusive(|&byte| byte == b'\n') {
        if let Some(sample) = line.strip_prefix(b"quota_verify_sample ") {
            if let Ok(sample) = std::str::from_utf8(sample) {
                metrics.push_str("sample ");
                metrics.push_str(sample);
            } else {
                // Keep the signer's stream independent of malformed observations.
                metrics.push_str("sample malformed\n");
            }
        } else {
            signers.extend_from_slice(line);
        }
    }
    (signers, samples(&metrics))
}

pub(super) struct SignedPackageIndex {
    pub(super) compression: &'static str,
    pub(super) filename: &'static str,
    pub(super) digest: Digest,
}

pub(super) fn signed_package_indexes(
    release: &[u8],
    suite: &str,
    directory: &str,
) -> Field<Vec<SignedPackageIndex>> {
    let mut signed = Vec::new();
    for (compression, filename) in [
        ("xz", "Packages.xz"),
        ("gz", "Packages.gz"),
        ("bz2", "Packages.bz2"),
        ("lzma", "Packages.lzma"),
        ("zst", "Packages.zst"),
        ("lz4", "Packages.lz4"),
        ("plain", "Packages"),
    ] {
        match release_entry(release, suite, &format!("{directory}/{filename}")) {
            Ok((_, digest)) => signed.push(SignedPackageIndex {
                compression,
                filename,
                digest,
            }),
            Err(IndexError::ReleaseEntry { count: 0, .. }) => {}
            Err(_) => return Err("malformed"),
        }
    }
    Ok(signed)
}

pub(super) fn package_compression(
    release: &[u8],
    suite: &str,
    directory: &str,
    name: &str,
) -> Option<&'static str> {
    let by_hash = name
        .strip_prefix("by-hash/SHA256/")
        .and_then(Digest::parse_hex);
    signed_package_indexes(release, suite, directory)
        .ok()?
        .into_iter()
        .find(|index| name == index.filename || by_hash == Some(index.digest))
        .map(|index| index.compression)
}
