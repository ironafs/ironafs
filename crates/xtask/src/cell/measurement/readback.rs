// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded inspection of engine archives and the clean committed image.

use std::collections::{BTreeMap, BTreeSet};

use super::*;

#[cfg(test)]
pub(super) mod tests;

pub(super) mod fresh;
pub(super) mod save;

const INVENTORY_LIMIT: usize = 100_000;
const NAME_BYTES_LIMIT: usize = 16 << 20;
const SELECTED_LIMIT: u64 = 64 << 20;
const FILE_LIMIT: u64 = 16 << 20;
const OCI_BLOBS: &str = "blobs/sha256/";
const OCI_MANIFEST: &str = "application/vnd.oci.image.manifest.v1+json";
const STATUS: &str = "var/lib/dpkg/status";
const POLICY: &str = "usr/sbin/policy-rc.d";
const KEYRINGS: &str = "usr/share/keyrings";
const EMPTY: &[&str] = &[
    "etc/apt/sources.list",
    "etc/apt/sources.list.d",
    "var/lib/apt/lists",
    "var/cache/apt",
    "ironafs-cell-work",
    "ironafs-cell-input",
    "var/lib/dpkg/updates",
    "var/lib/dpkg/triggers/Unincorp",
    "run/ironafs-cell-packages",
    "run/ironafs-cell-ca",
    "var/lib/krb5kdc",
    "var/lib/openafs/db",
    "var/lib/openafs/local",
];

const ABSENT: &[&str] = &[
    "etc/krb5.keytab",
    "etc/krb5kdc/stash",
    "etc/openafs/server/KeyFile",
    "etc/openafs/server/KeyFileExt",
    "etc/openafs/server-local/KeyFile",
    "etc/openafs/server-local/KeyFileExt",
];

fn within(path: &str, dir: &str) -> bool {
    path == dir
        || path
            .strip_prefix(dir)
            .is_some_and(|tail| tail.starts_with('/'))
}

fn selected(path: &str) -> bool {
    path == STATUS
        || path == POLICY
        || within(path, "etc/apt")
        || within(path, KEYRINGS)
        || EMPTY.iter().chain(ABSENT).any(|dir| within(path, dir))
}

fn ancestor(path: &str) -> bool {
    EMPTY
        .iter()
        .chain(ABSENT)
        .chain(&[STATUS, POLICY, "etc/apt", KEYRINGS])
        .any(|parent| within(parent, path))
}

#[derive(Debug, PartialEq, Eq)]
struct Entry {
    kind: u8,
    mode: u64,
    bytes: Vec<u8>,
    link: Option<String>,
}

impl Entry {
    fn json(&self) -> Option<json::Value> {
        json::parse(std::str::from_utf8(&self.bytes).ok()?).ok()
    }
}

#[derive(Default)]
struct Inventory {
    entries: BTreeMap<String, Entry>,
    bytes: u64,
    count: usize,
    extended: bool,
    measured_pair: bool,
}

fn bad() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn field(bytes: &[u8]) -> io::Result<&str> {
    std::str::from_utf8(bytes.split(|byte| *byte == 0).next().unwrap_or_default())
        .map_err(|_| bad())
}

fn octal(bytes: &[u8]) -> io::Result<u64> {
    u64::from_str_radix(field(bytes)?.trim(), 8).map_err(|_| bad())
}

fn archive_path(path: &str) -> io::Result<&str> {
    if matches!(path, "." | "./") {
        return Ok("");
    }
    if path.starts_with('/') || path.is_empty() {
        return Err(bad());
    }
    let path = path
        .strip_prefix("./")
        .unwrap_or(path)
        .trim_end_matches('/');
    if path.len() > 4096
        || path.split('/').any(|part| matches!(part, "" | "." | ".."))
        || path.contains('\0')
    {
        return Err(bad());
    }
    Ok(path)
}

fn discard(read: &mut impl Read, size: u64) -> io::Result<()> {
    if io::copy(&mut read.take(size), &mut io::sink())? != size {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(())
}

fn archive_bytes(read: &mut impl Read, size: u64) -> io::Result<Vec<u8>> {
    let len = usize::try_from(size).map_err(|_| bad())?;
    let mut bytes = vec![0; len];
    read.read_exact(&mut bytes)?;
    Ok(bytes)
}

#[derive(Default)]
struct Extended {
    path: Option<String>,
    link: Option<String>,
    size: Option<u64>,
}

impl Extended {
    fn pax(&mut self, bytes: &[u8]) -> io::Result<()> {
        let mut rest = std::str::from_utf8(bytes).map_err(|_| bad())?;
        while !rest.is_empty() {
            let (len, _) = rest.split_once(' ').ok_or_else(bad)?;
            let len: usize = len.parse().map_err(|_| bad())?;
            let (line, tail) = rest.split_at_checked(len).ok_or_else(bad)?;
            let (_, record) = line
                .strip_suffix('\n')
                .and_then(|line| line.split_once(' '))
                .ok_or_else(bad)?;
            let (key, value) = record.split_once('=').ok_or_else(bad)?;
            match key {
                "path" if self.path.is_none() => self.path = Some(value.to_owned()),
                "linkpath" if self.link.is_none() => self.link = Some(value.to_owned()),
                "size" if self.size.is_none() => {
                    self.size = Some(value.parse().map_err(|_| bad())?);
                }
                "mtime" | "atime" | "ctime" | "charset" | "comment" | "uid" | "gid" | "uname"
                | "gname" => {}
                _ => return Err(bad()),
            }
            rest = tail;
        }
        Ok(())
    }

    fn apply(&mut self, kind: u8, bytes: &[u8]) -> io::Result<()> {
        match kind {
            b'L' if self.path.is_none() => self.path = Some(field(bytes)?.to_owned()),
            b'K' if self.link.is_none() => self.link = Some(field(bytes)?.to_owned()),
            b'x' => self.pax(bytes)?,
            _ => return Err(bad()),
        }
        Ok(())
    }
}

type Select = fn(&str) -> bool;

fn tar_header(header: &[u8]) -> io::Result<(&[u8], u8, u64)> {
    let (front, rest) = header.split_at_checked(148).ok_or_else(bad)?;
    let (checksum, back) = rest.split_at_checked(8).ok_or_else(bad)?;
    let total: u64 = front
        .iter()
        .chain(back)
        .copied()
        .map(u64::from)
        .sum::<u64>()
        + 8 * 32;
    if octal(checksum)? != total {
        return Err(bad());
    }
    let magic = header.get(257..263).ok_or_else(bad)?;
    if !matches!(magic, b"ustar\0" | b"ustar ") {
        return Err(bad());
    }
    let kind = *header.get(156).ok_or_else(bad)?;
    let size = octal(header.get(124..136).ok_or_else(bad)?)?;
    Ok((magic, kind, size))
}

fn tar_path(header: &[u8], magic: &[u8], extended: Option<String>) -> io::Result<String> {
    let name = field(header.get(..100).ok_or_else(bad)?)?;
    let prefix = if magic == b"ustar\0" {
        field(header.get(345..500).ok_or_else(bad)?)?
    } else {
        ""
    };
    Ok(extended.unwrap_or_else(|| {
        if prefix.is_empty() {
            name.to_owned()
        } else {
            format!("{prefix}/{name}")
        }
    }))
}

fn end_records(read: &mut impl Read) -> io::Result<()> {
    let mut second = [0; 512];
    read.read_exact(&mut second)?;
    if second.iter().any(|byte| *byte != 0) {
        return Err(bad());
    }
    let mut buffer = [0; 8192];
    loop {
        let n = read.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        if !buffer
            .get(..n)
            .is_some_and(|slice| slice.iter().all(|byte| *byte == 0))
        {
            return Err(bad());
        }
    }
    Ok(())
}

fn require_ancestors(
    entries: &BTreeMap<String, Entry>,
    is_selected: &impl Fn(&str, Option<u64>) -> bool,
    is_ancestor: &impl Fn(&str) -> bool,
) -> io::Result<()> {
    for selected_path in entries.keys() {
        let mut part = selected_path.as_str();
        while let Some((parent, _)) = part.rsplit_once('/') {
            if (is_selected(parent, None) || is_ancestor(parent))
                && entries.get(parent).is_none_or(|entry| entry.kind != b'5')
            {
                return Err(bad());
            }
            part = parent;
        }
    }
    Ok(())
}

fn archive_link(
    path: &str,
    header: &[u8],
    target: Option<String>,
    lookup: bool,
) -> io::Result<String> {
    let target = match target {
        Some(target) => target,
        None => field(header.get(157..257).ok_or_else(bad)?)?.to_owned(),
    };
    if lookup && !within(path, KEYRINGS) {
        return Ok(target);
    }
    if !path
        .rsplit_once('/')
        .is_some_and(|(parent, _)| within(parent, KEYRINGS))
        || matches!(target.as_str(), "" | "." | "..")
        || target.contains(['/', '\0'])
    {
        return Err(bad());
    }
    Ok(target)
}

fn require_link_targets(entries: &BTreeMap<String, Entry>) -> io::Result<()> {
    for (path, entry) in entries {
        if let Some(target) = &entry.link
            && within(path, KEYRINGS)
        {
            let (parent, _) = path.rsplit_once('/').ok_or_else(bad)?;
            if entries
                .get(&format!("{parent}/{target}"))
                .is_none_or(|entry| entry.kind != b'0')
            {
                return Err(bad());
            }
        }
    }
    Ok(())
}

fn inventory(
    input: &mut dyn Read,
    is_selected: impl Fn(&str, Option<u64>) -> bool,
    is_ancestor: Select,
) -> io::Result<Inventory> {
    read_inventory(input, is_selected, is_ancestor, |_| false, false, |_| false)
}

fn read_inventory(
    input: &mut dyn Read,
    is_selected: impl Fn(&str, Option<u64>) -> bool,
    is_ancestor: impl Fn(&str) -> bool,
    optional_directory: Select,
    plain: bool,
    lookup_link: impl Fn(&str) -> bool,
) -> io::Result<Inventory> {
    read_stopped_inventory(
        input,
        is_selected,
        is_ancestor,
        optional_directory,
        plain,
        lookup_link,
        None,
    )
}

fn read_stopped_inventory(
    input: &mut dyn Read,
    is_selected: impl Fn(&str, Option<u64>) -> bool,
    is_ancestor: impl Fn(&str) -> bool,
    optional_directory: Select,
    plain: bool,
    lookup_link: impl Fn(&str) -> bool,
    stopped: Option<&super::first_push::StoppedExport<'_>>,
) -> io::Result<Inventory> {
    let mut pair = stopped
        .filter(|permit| permit.observes_pair())
        .map(|_| PerlPair::default());
    let mut read = input.take(STREAM_LIMIT + 1);
    let mut out = Inventory::default();
    let mut names = BTreeSet::new();
    let mut remaining = SELECTED_LIMIT;
    let mut name_bytes = NAME_BYTES_LIMIT;
    let mut ext = Extended::default();
    let mut pending = false;
    loop {
        let mut header = [0; 512];
        read.read_exact(&mut header)?;
        if header.iter().all(|byte| *byte == 0) {
            if pending {
                return Err(bad());
            }
            break;
        }
        out.count += 1;
        if out.count > INVENTORY_LIMIT {
            return Err(bad());
        }
        let (magic, kind, size) = tar_header(&header)?;
        if kind == b'1' && pair.is_none() {
            return Err(bad());
        }
        if plain
            && (header.get(257..265) != Some(b"ustar\x0000") || !matches!(kind, 0 | b'0' | b'5'))
        {
            return Err(bad());
        }
        if matches!(kind, b'K' | b'L' | b'x') {
            if size > 64 * 1024 {
                return Err(bad());
            }
            ext.apply(kind, &archive_bytes(&mut read, size)?)?;
            discard(&mut read, (512 - size % 512) % 512)?;
            out.extended = true;
            pending = true;
            continue;
        }
        if !matches!(kind, 0 | b'0' | b'1' | b'2' | b'5') {
            return Err(bad());
        }
        let path = tar_path(&header, magic, ext.path.take())?;
        if plain && kind != b'5' && (path == "." || path.ends_with('/')) {
            return Err(bad());
        }
        let path = archive_path(&path)?;
        name_bytes = name_bytes.checked_sub(path.len()).ok_or_else(bad)?;
        if !names.insert(path.to_owned()) {
            return Err(bad());
        }
        let size = ext.size.take().unwrap_or(size);
        let link = ext.link.take();
        let observed = if let Some(pair) = &mut pair {
            pair.observe(path, &header, kind, size, pending)?
        } else {
            false
        };
        pending = false;
        if optional_directory(path) && (kind != b'5' || size != 0) {
            return Err(bad());
        }
        let keep = is_selected(path, Some(size));
        if observed {
            if keep || is_ancestor(path) {
                return Err(bad());
            }
            discard(&mut read, size)?;
        } else if keep || is_ancestor(path) {
            if (is_ancestor(path) && !keep && kind != b'5')
                || !matches!(kind, 0 | b'0' | b'2' | b'5')
                || size > FILE_LIMIT
                || (matches!(kind, b'2' | b'5') && size != 0)
            {
                return Err(bad());
            }
            remaining = remaining.checked_sub(size).ok_or_else(bad)?;
            let entry = capture_entry(
                &mut read,
                &header,
                path,
                kind,
                size,
                link,
                lookup_link(path),
            )?;
            if let Some(target) = &entry.link {
                name_bytes = name_bytes.checked_sub(target.len()).ok_or_else(bad)?;
            }
            out.entries.insert(path.to_owned(), entry);
        } else {
            discard(&mut read, size)?;
        }
        discard(&mut read, (512 - size % 512) % 512)?;
    }
    finish_inventory(&mut read, out, pair, &is_selected, &is_ancestor)
}

fn capture_entry(
    read: &mut impl Read,
    header: &[u8],
    path: &str,
    kind: u8,
    size: u64,
    target: Option<String>,
    lookup: bool,
) -> io::Result<Entry> {
    let mode = octal(header.get(100..108).ok_or_else(bad)?)?;
    let link = if kind == b'2' {
        Some(archive_link(path, header, target, lookup)?)
    } else {
        None
    };
    Ok(Entry {
        kind: if kind == 0 { b'0' } else { kind },
        // Link comparisons use the path and target.
        mode: if kind == b'2' { 0 } else { mode },
        bytes: archive_bytes(read, size)?,
        link,
    })
}

fn finish_inventory(
    read: &mut io::Take<&mut dyn Read>,
    mut out: Inventory,
    pair: Option<PerlPair>,
    is_selected: &impl Fn(&str, Option<u64>) -> bool,
    is_ancestor: &impl Fn(&str) -> bool,
) -> io::Result<Inventory> {
    end_records(read)?;
    out.bytes = STREAM_LIMIT + 1 - read.limit();
    if out.bytes > STREAM_LIMIT || !out.bytes.is_multiple_of(512) {
        return Err(bad());
    }
    require_ancestors(&out.entries, is_selected, is_ancestor)?;
    require_link_targets(&out.entries)?;
    if let Some(pair) = pair {
        if !pair.complete() {
            return Err(bad());
        }
        out.measured_pair = true;
    }
    Ok(out)
}

const PERL_TARGET: &str = "usr/bin/perl";
const PERL_LINK: &str = "usr/bin/perl5.40.1";

fn touches_perl_pair(path: &str) -> bool {
    [PERL_TARGET, PERL_LINK]
        .into_iter()
        .any(|endpoint| within(path, endpoint))
}

#[derive(Default)]
struct PerlPair {
    usr: bool,
    bin: bool,
    members: PerlMembers,
}

#[derive(Default, PartialEq, Eq)]
enum PerlMembers {
    #[default]
    Missing,
    Target,
    Complete,
}

impl PerlPair {
    fn observe(
        &mut self,
        path: &str,
        header: &[u8],
        kind: u8,
        size: u64,
        pending: bool,
    ) -> io::Result<bool> {
        match path {
            "usr" | "usr/bin" if kind == b'5' && size == 0 => {
                if octal(header.get(124..136).ok_or_else(bad)?)? != 0 {
                    return Err(bad());
                }
                if path == "usr" {
                    self.usr = true;
                } else {
                    self.bin = true;
                }
            }
            PERL_TARGET | PERL_LINK => {
                let link = if path == PERL_TARGET && kind == b'0' {
                    ""
                } else if path == PERL_LINK
                    && kind == b'1'
                    && size == 0
                    && self.members == PerlMembers::Target
                {
                    PERL_TARGET
                } else {
                    return Err(bad());
                };
                if pending
                    || header.get(257..265) != Some(b"ustar\x0000")
                    || !zero_filled(header.get(..100), path)
                    || !zero_filled(header.get(157..257), link)
                    || !zero_filled(header.get(345..500), "")
                {
                    return Err(bad());
                }
                if path == PERL_TARGET {
                    self.members = PerlMembers::Target;
                } else {
                    self.members = PerlMembers::Complete;
                }
                return Ok(true);
            }
            "usr" | "usr/bin" => return Err(bad()),
            _ if kind == b'1' || touches_perl_pair(path) => return Err(bad()),
            _ => (),
        }
        Ok(false)
    }

    fn complete(&self) -> bool {
        self.usr && self.bin && self.members == PerlMembers::Complete
    }
}

fn zero_filled(field: Option<&[u8]>, expected: &str) -> bool {
    field
        .and_then(|field| field.strip_prefix(expected.as_bytes()))
        .is_some_and(|rest| rest.iter().all(|byte| *byte == 0))
}

fn stream<R: Run>(
    run: &mut Trace<R>,
    step: &Step,
    is_selected: impl Fn(&str, Option<u64>) -> bool + Send,
    is_ancestor: Select,
) -> Result<Inventory, Failure> {
    let value = archive_stream(
        run,
        step,
        |reader| inventory(reader, is_selected, is_ancestor),
        false,
    )?;
    run.note(
        "archive",
        format_args!(
            "{:?} bytes={} entries={} form={}",
            step.name,
            value.bytes,
            value.count,
            if value.extended {
                "ustar-with-extensions"
            } else {
                "ustar"
            }
        ),
    )?;
    Ok(value)
}

fn archive_stream<R: Run>(
    run: &mut Trace<R>,
    step: &Step,
    read: impl FnOnce(&mut dyn Read) -> io::Result<Inventory> + Send,
    clean_stderr: bool,
) -> Result<Inventory, Failure> {
    let mut parsed = None;
    let ran = run.stream(step, |reader| {
        let result = read(reader);
        let accepted = result.is_ok();
        parsed = Some(result);
        accepted
    })?;
    let value = parsed
        .ok_or_else(|| missing(step.name))?
        .map_err(Failure::io(
            "read the container engine's output",
            Path::new(step.name),
        ))?;
    crate::cell::runtime::require_success(step, &ran)?;
    if clean_stderr && !ran.stderr.is_empty() {
        return Err(missing(step.name));
    }
    Ok(value)
}

fn config_path(path: &str, id: &str) -> bool {
    path.strip_suffix(".json") == Some(id) || path.strip_prefix(OCI_BLOBS) == Some(id)
}

fn offline_config(value: &json::Value, arch: Arch, base: &Base) -> bool {
    let array = |key| value.get("config")?.get(key)?.as_array();
    let field = |key| value.get("config")?.get(key)?.as_str();
    value.get("os").and_then(json::Value::as_str) == Some("linux")
        && value.get("architecture").and_then(json::Value::as_str) == Some(arch.debian())
        && array("Env").is_some_and(|env| {
            env.iter().map(json::Value::as_str).eq([Some(
                "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
            )])
        })
        && array("Cmd").is_some_and(|cmd| {
            json::parse(&base.cmd).is_ok_and(|expected| expected.as_array() == Some(cmd))
        })
        && array("Entrypoint").is_none_or(<[_]>::is_empty)
        && field("User").is_none_or(|user| matches!(user, "" | "0"))
        && field("WorkingDir").is_none_or(str::is_empty)
        && value
            .get("config")
            .and_then(|config| config.get("Volumes"))
            .is_none_or(|volume| {
                matches!(volume, json::Value::Null)
                    || matches!(volume, json::Value::Object(members) if members.is_empty())
            })
}

fn descriptor_digest(value: &json::Value) -> Option<Digest> {
    Digest::parse_hex(value.get("digest")?.as_str()?.strip_prefix("sha256:")?)
}

fn oci_blob(entries: &BTreeMap<String, Entry>, digest: Digest) -> Option<&Entry> {
    entries
        .get(&format!("{OCI_BLOBS}{digest}"))
        .filter(|entry| entry.kind == b'0')
}

fn verified_manifest_config(
    run: &mut impl Run,
    blob: &Entry,
    digest: Digest,
    verifier: &str,
) -> Result<Option<Digest>, Failure> {
    if measure_bytes(run, "hash offline image manifest", verifier, &blob.bytes)? != digest {
        return Ok(None);
    }
    let Some(manifest) = blob.json() else {
        return Ok(None);
    };
    if !matches!(manifest.get("schemaVersion"), Some(json::Value::Number(version)) if version == "2")
        || manifest
            .get("mediaType")
            .is_some_and(|value| value.as_str() != Some(OCI_MANIFEST))
        || manifest
            .get("layers")
            .and_then(json::Value::as_array)
            .is_none()
    {
        return Ok(None);
    }
    Ok(manifest.get("config").and_then(descriptor_digest))
}

fn oci_index_platform(
    run: &mut impl Run,
    entries: &BTreeMap<String, Entry>,
    arch: Arch,
    config_digest: Digest,
    manifest_digest: Option<Digest>,
    verifier: &str,
) -> Result<Option<&'static str>, Failure> {
    let index = entries.get("index.json").and_then(Entry::json);
    let Some([descriptor]) = index
        .as_ref()
        .and_then(|index| index.get("manifests"))
        .and_then(json::Value::as_array)
    else {
        return Ok(None);
    };
    let basis = if let Some(platform) = descriptor.get("platform") {
        if platform.get("os").and_then(json::Value::as_str) != Some("linux")
            || platform.get("architecture").and_then(json::Value::as_str) != Some(arch.debian())
        {
            return Ok(None);
        }
        "descriptor"
    } else {
        "manifest-config"
    };
    let Some(digest) = descriptor_digest(descriptor) else {
        return Ok(None);
    };
    let Some(blob) = oci_blob(entries, digest) else {
        return Ok(None);
    };
    if manifest_digest.is_some_and(|expected| expected != digest)
        || descriptor
            .get("mediaType")
            .is_some_and(|value| value.as_str() != Some(OCI_MANIFEST))
        || descriptor.get("size").is_some_and(|value| {
            !matches!(value, json::Value::Number(size) if size.parse::<usize>() == Ok(blob.bytes.len()))
        })
    {
        return Ok(None);
    }
    // A manifest image ID has already had its hash and config digest verified.
    let matches = manifest_digest.is_some()
        || verified_manifest_config(run, blob, digest, verifier)? == Some(config_digest);
    Ok(matches.then_some(basis))
}

fn evidence_json(entries: &BTreeMap<String, Entry>, name: &str) -> identity::Field<json::Value> {
    let entry = entries.get(name).ok_or("missing")?;
    if entry.kind != b'0' {
        return Err("malformed");
    }
    let text = std::str::from_utf8(&entry.bytes).map_err(|_| "malformed")?;
    identity::unique_json(text)
}

fn evidence_digest(value: &json::Value) -> identity::Field<Digest> {
    identity::string(value, "digest")?;
    descriptor_digest(value).ok_or("malformed")
}

fn evidence_size(value: &json::Value) -> identity::Field<u64> {
    match identity::member(value, "size")? {
        json::Value::Number(size) => size.parse().map_err(|_| "malformed"),
        _ => Err("malformed"),
    }
}

fn note_save_identity(
    image: &identity::ImageMeasure,
    output: &mut Evidence,
    saved: identity::Field<&Inventory>,
) -> Result<(), Failure> {
    let index = saved.and_then(|saved| evidence_json(&saved.entries, "index.json"));
    let descriptor = index
        .as_ref()
        .map_err(|&error| error)
        .and_then(identity::saved_descriptor);
    let digest = descriptor.and_then(evidence_digest);
    let size = descriptor.and_then(evidence_size);
    let platform = descriptor.and_then(identity::descriptor_platform);
    let manifest_blob =
        digest.and_then(|digest| oci_blob(&saved?.entries, digest).ok_or("missing"));
    let manifest =
        digest.and_then(|digest| evidence_json(&saved?.entries, &format!("{OCI_BLOBS}{digest}")));
    let config = manifest
        .as_ref()
        .map_err(|&error| error)
        .and_then(|value| identity::member(value, "config"));
    let config_digest = config.and_then(evidence_digest);
    let config_size = config.and_then(evidence_size);
    let config_blob =
        config_digest.and_then(|digest| oci_blob(&saved?.entries, digest).ok_or("missing"));
    let docker_manifest = saved.and_then(|saved| evidence_json(&saved.entries, "manifest.json"));
    let docker_config = docker_manifest
        .as_ref()
        .map_err(|&error| error)
        .and_then(|value| match value.as_array() {
            Some([row]) => identity::string(row, "Config"),
            Some([]) => Err("missing"),
            _ => Err("malformed"),
        })
        .and_then(|path| identity::config_member_digest(path).map(|_| path));

    let hash = |blob: identity::Field<&Entry>| {
        let blob = blob?;
        image.hash.as_ref().ok_or("missing")?.hash(&blob.bytes)
    };
    let size_matches = |blob: identity::Field<&Entry>, expected: identity::Field<u64>| {
        Ok(u64::try_from(blob?.bytes.len()).map_err(|_| "malformed")? == expected?)
    };
    let manifest_hash = hash(manifest_blob);
    let config_hash = hash(config_blob);
    // Config pins must come from independent distribution evidence. Preserve
    // field errors even while that input is unavailable.
    let pinned_config = |_: Digest| -> identity::Field<bool> { Err("missing") };

    image.note(output, "saved_descriptor_digest", digest)?;
    image.note(output, "saved_descriptor_size", size)?;
    image.note(output, "saved_descriptor_platform", platform)?;
    image.note(
        output,
        "saved_descriptor_matches_pin",
        digest.map(|digest| digest == image.manifest),
    )?;
    image.note(
        output,
        "saved_descriptor_size_matches_blob",
        size_matches(manifest_blob, size),
    )?;
    image.note(output, "saved_manifest_blob_digest", manifest_hash)?;
    image.note(
        output,
        "saved_manifest_blob_matches_descriptor",
        manifest_hash.and_then(|hash| Ok(hash == digest?)),
    )?;
    image.note(
        output,
        "saved_manifest_blob_matches_pin",
        manifest_hash.map(|hash| hash == image.manifest),
    )?;
    image.note(output, "saved_manifest_config_digest", config_digest)?;
    image.note(
        output,
        "saved_manifest_config_matches_pin",
        config_digest.and_then(pinned_config),
    )?;
    image.note(output, "saved_config_size", config_size)?;
    image.note(
        output,
        "saved_config_size_matches_blob",
        size_matches(config_blob, config_size),
    )?;
    image.note(output, "saved_config_blob_digest", config_hash)?;
    image.note(
        output,
        "saved_config_blob_matches_manifest",
        config_hash.and_then(|hash| Ok(hash == config_digest?)),
    )?;
    image.note(
        output,
        "saved_config_blob_matches_pin",
        config_hash.and_then(pinned_config),
    )?;
    image.note(output, "docker_config_member", docker_config)?;
    image.note(
        output,
        "docker_config_matches_saved_manifest",
        docker_config.and_then(|path| Ok(identity::config_matches(path, config_digest?))),
    )?;
    image.note(
        output,
        "docker_config_matches_pin",
        docker_config
            .and_then(identity::config_member_digest)
            .and_then(pinned_config),
    )
}

fn save_inventory<R: Run>(
    run: &mut Trace<R>,
    image: &str,
    phase: &'static str,
) -> Result<Inventory, Failure> {
    let id = image.strip_prefix("sha256:").unwrap_or(image);
    let step = Step::new(phase, ["image", "save", image]);
    stream(
        run,
        &step,
        |path, size| save_member(path, size, id),
        |_| false,
    )
}

fn save_member(path: &str, size: Option<u64>, id: &str) -> bool {
    // The manifest blob can come before the index, among the layer blobs.
    matches!(path, "manifest.json" | "oci-layout" | "index.json")
        || config_path(path, id)
        || (size.is_none_or(|size| size <= FILE_LIMIT)
            && path
                .strip_prefix(OCI_BLOBS)
                .and_then(Digest::parse_hex)
                .is_some())
}

fn measure_saved_identity<R: Run>(
    run: &mut Trace<R>,
    base_id: &str,
    saved: &Result<Inventory, Failure>,
) -> Result<(), Failure> {
    let different_id = run
        .image_measure
        .as_ref()
        .and_then(|image| {
            image
                .inspected_id
                .as_ref()
                .filter(|id| identity::launch_match(id, base_id) == Ok(false))
        })
        .cloned();
    // Keep the isolation save by base ID, even if the later observational
    // inspect selected a different image.
    let additional = different_id
        .as_ref()
        .map(|id| save_inventory(run, id, "save separately observed image identity"));
    if let Some(image) = &run.image_measure {
        image.note(
            &mut run.output,
            "saved_image_id",
            Ok(different_id.as_deref().unwrap_or(base_id)),
        )?;
        let inventory =
            additional
                .as_ref()
                .unwrap_or(saved)
                .as_ref()
                .map_err(|error| match error {
                    Failure::Io { .. }
                    | Failure::OutputLimit { .. }
                    | Failure::UnexpectedOutput { .. } => "malformed",
                    _ => "missing",
                });
        note_save_identity(image, &mut run.output, inventory)?;
    }
    Ok(())
}

pub(super) fn image_save<R: Run>(
    run: &mut Trace<R>,
    base: &Base,
    arch: Arch,
    verifier: &str,
    phase: &'static str,
) -> Result<Observation, Failure> {
    let id = base.id.strip_prefix("sha256:").unwrap_or(&base.id);
    let saved = save_inventory(run, &base.id, phase);
    measure_saved_identity(run, &base.id, &saved)?;
    let saved = saved?;
    if saved.entries.contains_key("oci-layout") {
        run.note("image_save_form", "oci with Docker manifest")?;
    } else if saved.entries.contains_key("manifest.json") {
        run.note("image_save_form", "docker-archive")?;
    }
    let manifest = saved.entries.get("manifest.json").and_then(Entry::json);
    let Some([row]) = manifest.as_ref().and_then(json::Value::as_array) else {
        return Ok(Observation::Missing);
    };
    let Some(path) = row.get("Config").and_then(json::Value::as_str) else {
        return Ok(Observation::Missing);
    };
    let Some(image_digest) = Digest::parse_hex(id) else {
        return Ok(Observation::Missing);
    };
    let (config_digest, manifest_digest) = if config_path(path, id) {
        (image_digest, None)
    } else {
        let Some(blob) = oci_blob(&saved.entries, image_digest) else {
            return Ok(Observation::Missing);
        };
        let Some(config_digest) = verified_manifest_config(run, blob, image_digest, verifier)?
        else {
            return Ok(Observation::Missing);
        };
        if path != format!("{OCI_BLOBS}{config_digest}") {
            return Ok(Observation::Missing);
        }
        (config_digest, Some(image_digest))
    };
    let Some(config) = saved.entries.get(path).filter(|entry| entry.kind == b'0') else {
        return Ok(Observation::Missing);
    };
    let digest = measure_bytes(run, "hash offline base config", verifier, &config.bytes)?;
    let image_config = config.json();
    if digest != config_digest
        || image_config
            .as_ref()
            .is_none_or(|value| !offline_config(value, arch, base))
    {
        return Ok(Observation::Missing);
    }
    run.note(
        "image_save_platforms",
        format_args!("linux/{}", arch.debian()),
    )?;
    if saved.entries.contains_key("oci-layout") || saved.entries.contains_key("index.json") {
        let basis = oci_index_platform(
            run,
            &saved.entries,
            arch,
            config_digest,
            manifest_digest,
            verifier,
        )?;
        run.note("oci_index_platform_verified", basis.unwrap_or("false"))?;
        if basis.is_none() {
            return Ok(Observation::Missing);
        }
    }
    let semantics = if manifest_digest.is_some() {
        "manifest"
    } else {
        "config"
    };
    run.note("image_id_semantics", semantics)?;
    run.note(
        "image_save_offline_config",
        "matches pinned platform and inspected base fields",
    )?;
    Ok(Observation::Pass)
}

fn view<R: Run>(
    run: &mut Trace<R>,
    dir: &RunDir,
    state: &mut State<files::Disk>,
    image: &str,
    role: &str,
) -> Result<(String, Inventory), Failure> {
    let name = format!("ironafs-cell-{}-{role}-view", dir.id);
    state.record(dir, Object::Container(name.clone()))?;
    let created = run_step(
        run,
        &Step::new(
            "create stopped readback view",
            [
                "create",
                "--name",
                &name,
                "--pull=never",
                "--network=none",
                image,
            ],
        ),
    )?;
    let id = object_id(&created).ok_or_else(|| missing("readback view ID"))?;
    let mode = inspect(
        run,
        "inspect readback view",
        "container",
        id,
        concat!(
            "{{.Image}} {{.HostConfig.NetworkMode}} {{.State.Status}} {{.State.Running}} ",
            "{{len .Mounts}} {{len .HostConfig.Binds}} {{len .HostConfig.Tmpfs}}",
        ),
    )?;
    let mut fields = mode.split_ascii_whitespace();
    if fields.next().and_then(object_id) != Some(image)
        || !fields.eq(["none", "created", "false", "0", "0", "0"])
    {
        return Err(missing("fresh, stopped and mount-free image view"));
    }
    run.note(
        "readback_view",
        format_args!("{role} {id} {image} none created false mounts=0"),
    )?;
    let archive = stream(
        run,
        &Step::new("export stopped readback view", ["export", id]),
        |path, _| selected(path),
        ancestor,
    )?;
    Ok((id.to_owned(), archive))
}

pub(in crate::cell::measurement) type Rows = BTreeMap<(String, String), (String, String)>;

const QUERY: &str = r#"set -eu
dir=$(mktemp -d)
trap 'rm -rf -- "$dir"' EXIT
cat > "$dir/status"
dpkg-query --admindir="$dir" -W -f='${Package}\t${Architecture}\t${Version}\t${Status}\n'
"#;

fn packages(run: &mut impl Run, container: &str, status: &[u8]) -> Result<Rows, Failure> {
    let mut step = exec(
        container,
        "query archive package database with base dpkg-query",
        &["sh", "-c", QUERY],
    );
    step.args.insert(1, "-i".into());
    step.stdin = Some(status.to_vec());
    let output = run_step(run, &step)?;
    package_rows(&output)
}

pub(in crate::cell::measurement) fn package_rows(output: &str) -> Result<Rows, Failure> {
    let mut rows = Rows::new();
    for line in output.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [name, arch, version, status] = fields.as_slice() else {
            return Err(missing("archived package inventory"));
        };
        if rows
            .insert(
                ((*name).to_owned(), (*arch).to_owned()),
                ((*version).to_owned(), (*status).to_owned()),
            )
            .is_some()
        {
            return Err(missing("duplicate archived package row"));
        }
    }
    if rows.is_empty() {
        return Err(missing("empty archived package inventory"));
    }
    Ok(rows)
}

fn empty_or_absent(inv: &Inventory, path: &str) -> bool {
    inv.entries
        .iter()
        .all(|(name, entry)| !within(name, path) || (name == path && entry.bytes.is_empty()))
}

fn checked_apt(path: &str) -> bool {
    (within(path, "etc/apt") || within(path, KEYRINGS))
        && !within(path, "etc/apt/sources.list")
        && !within(path, "etc/apt/sources.list.d")
}

fn filesystem_matches(base: &Inventory, installed: &Inventory) -> bool {
    let configuration = |path: &String| checked_apt(path);
    EMPTY.iter().all(|path| empty_or_absent(installed, path))
        && ABSENT
            .iter()
            .all(|path| !installed.entries.keys().any(|entry| within(entry, path)))
        && installed.entries.get(POLICY).is_some_and(|entry| {
            entry.kind == b'0'
                && entry.mode & 0o777 == 0o755
                && entry.bytes == b"#!/bin/sh\nexit 101\n"
        })
        && base
            .entries
            .iter()
            .filter(|(path, _)| configuration(path))
            .eq(installed
                .entries
                .iter()
                .filter(|(path, _)| configuration(path)))
}

fn verify_apt<R: Run>(run: &mut Trace<R>, name: &str) -> Result<bool, Failure> {
    let apt_config = run_step(
        run,
        &exec(
            name,
            "verify effective APT config from trusted base",
            &["apt-config", "dump"],
        ),
    )?;
    if crate::cell::archive::check_apt_config(
        "verify effective APT config from trusted base",
        &apt_config,
    )
    .is_err()
    {
        run.note("readback_apt", "effective config check failed")?;
        return Ok(false);
    }
    run.note(
        "readback_apt",
        "trusted apt-config passed with byte-matched selected configuration",
    )?;
    Ok(true)
}

pub(super) fn measure<R: Run>(
    run: &mut Trace<R>,
    dir: &RunDir,
    state: &mut State<files::Disk>,
    base: &Base,
    stopped: &str,
    arch: Arch,
    definition: &Definition,
) -> Result<Observation, Failure> {
    let tag = format!("ironafs-cell:{}-experiment", dir.id);
    state.record(dir, Object::Image(tag.clone()))?;
    let command = format!("CMD {}", base.cmd);
    let committed = run_step(
        run,
        &Step::new(
            "commit stopped installer",
            ["commit", "--change", &command, stopped, &tag],
        ),
    )?;
    let id = object_id(&committed).ok_or_else(|| missing("immutable candidate image ID"))?;
    let config = inspect(
        run,
        "inspect candidate image config",
        "image",
        id,
        Base::CONFIG,
    )?;
    if config != base.config {
        run.note("readback_config", "mismatch")?;
        return Ok(Observation::Reject);
    }
    run.note("readback_config", "base fields match")?;

    let (_, baseline) = view(run, dir, state, &base.id, "base")?;
    let (_, installed) = view(run, dir, state, id, "candidate")?;
    if !filesystem_matches(&baseline, &installed) {
        run.note("readback_filesystem", "mismatch")?;
        return Ok(Observation::Reject);
    }
    run.note(
        "readback_filesystem",
        "selected paths match baseline or expected empty/policy state",
    )?;
    let statuses = [&baseline, &installed].map(|inv| {
        inv.entries
            .get(STATUS)
            .filter(|entry| entry.kind == b'0')
            .map(|entry| entry.bytes.as_slice())
    });
    let [Some(base_status), Some(after_status)] = statuses else {
        return Ok(Observation::Reject);
    };
    let name = format!("ironafs-cell-{}-query", dir.id);
    state.record(dir, Object::Container(name.clone()))?;
    run_step(
        run,
        &Step::new(
            "launch trusted package query verifier",
            [
                "run",
                "-d",
                "--name",
                &name,
                "--pull=never",
                "--network=none",
                &base.id,
                "sleep",
                "infinity",
            ],
        ),
    )?;
    if !verify_apt(run, &name)? {
        return Ok(Observation::Missing);
    }
    let mut expected = packages(run, &name, base_status)?;
    let actual = packages(run, &name, after_status)?;
    let base_count = expected.len();
    let mut pins = 0;
    for pin in definition.packages.iter().filter(|pin| pin.arch == arch) {
        expected.insert(
            (pin.name.clone(), pin.deb_arch().to_owned()),
            (pin.version.clone(), "install ok installed".to_owned()),
        );
        pins += 1;
    }
    let matches = expected == actual;
    run.note(
        "readback_packages",
        format_args!(
            "base={base_count} pins={pins} expected={} actual={} match={matches}",
            expected.len(),
            actual.len()
        ),
    )?;
    Ok(if matches {
        Observation::Pass
    } else {
        Observation::Reject
    })
}
