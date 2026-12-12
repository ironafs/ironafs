// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reviewed comparison inputs for native image measurements.

pub(in crate::cell::measurement) mod base;
mod config;

#[cfg(test)]
pub(in crate::cell::measurement) mod tests;

use std::collections::BTreeMap;

use super::super::{Arch, Digest, definition, identity, json::Value};
pub(in crate::cell::measurement) use config::Config;
use identity::{Field, member, string};

pub(super) const MANIFEST_LIMIT: usize = 256 << 10;
pub(super) const PINS_LIMIT: usize = 128 << 10;
const MAX_DEPTH: usize = 8;
const MEASURED_MANIFEST: &str = "482bcc58dc8033dfa99f49981d5830f2f48d17d6b7db8b86b2c90f73e13592af";
pub(in crate::cell::measurement) const MEASURED_PERL_PAIR: &str = "measured-perl-pair";

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(in crate::cell::measurement) enum Hardlinks {
    Global,
    MeasuredPerlPair,
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::cell::measurement) struct Inputs {
    pub(in crate::cell::measurement) digest: Digest,
    pub(in crate::cell::measurement) pins_digest: Digest,
    pub(in crate::cell::measurement) image_index: Digest,
    closure: Closure,
    images: BTreeMap<Arch, Image>,
    venues: BTreeMap<String, (Arch, Option<Venue>)>,
    hardlinks: Hardlinks,
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::cell::measurement) struct Image {
    pub(in crate::cell::measurement) arch: Arch,
    pub(in crate::cell::measurement) manifest: Digest,
    pub(in crate::cell::measurement) config_digest: Digest,
    pub(in crate::cell::measurement) config_bytes: u64,
    pub(in crate::cell::measurement) config: Config,
    pub(in crate::cell::measurement) base: base::Base,
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::cell::measurement) struct Venue {
    pub(in crate::cell::measurement) client: String,
    pub(in crate::cell::measurement) server: String,
    pub(in crate::cell::measurement) driver: String,
    pub(in crate::cell::measurement) discriminator: Option<String>,
    pub(in crate::cell::measurement) id_mode: IdMode,
    pub(in crate::cell::measurement) allow_omitted_platform: bool,
    pub(in crate::cell::measurement) saved_descriptor: Option<Digest>,
    pub(in crate::cell::measurement) save_only: bool,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(in crate::cell::measurement) enum IdMode {
    Config,
    Manifest,
}

impl Venue {
    pub(in crate::cell::measurement) fn store_discriminator(&self) -> String {
        self.discriminator
            .as_deref()
            .map_or_else(|| "absent".to_owned(), |value| format!("present {value}"))
    }
}

impl Image {
    pub(in crate::cell::measurement) fn reference(&self) -> String {
        format!("{}@sha256:{}", super::REPOSITORY, self.manifest)
    }
}

impl Inputs {
    pub(in crate::cell::measurement) fn closure_record(&self) -> (&'static str, String) {
        let digest = self
            .closure
            .digest
            .map_or_else(|| "none".to_owned(), |digest| digest.to_string());
        (self.closure.status, digest)
    }

    pub(in crate::cell::measurement) fn export_hardlinks(&self, venue: &Venue) -> Hardlinks {
        if venue.save_only {
            Hardlinks::Global
        } else {
            self.hardlinks
        }
    }

    #[cfg(test)]
    pub(super) fn replace_test_base(&mut self, base: base::Base) {
        self.images.get_mut(&Arch::Amd64).unwrap().base = base;
    }

    pub(in crate::cell::measurement) fn select(
        &self,
        venue: &str,
        native: Arch,
    ) -> Field<(&Venue, &Image)> {
        let (arch, entry) = self.venues.get(venue).ok_or("venue name")?;
        if *arch != native {
            return Err("venue platform");
        }
        let entry = entry.as_ref().ok_or("approved venue selector")?;
        let image = self.images.get(&native).ok_or("image record")?;
        Ok((entry, image))
    }
}

/// Hashes the exact bytes before decoding either document. The caller
/// supplies the expected manifest digest and a qualified host hasher.
pub(in crate::cell::measurement) fn load(
    manifest: &[u8],
    expected: Digest,
    pins: &[u8],
    hash: impl Fn(&[u8]) -> Field<Digest>,
) -> Field<Inputs> {
    if manifest.len() > MANIFEST_LIMIT {
        return Err("manifest length");
    }
    if checked_hash(&hash, manifest)? != expected {
        return Err("manifest digest");
    }
    let text = std::str::from_utf8(manifest).map_err(|_| "manifest UTF-8")?;
    check_depth(text)?;
    let value = identity::unique_json(text).map_err(|_| "manifest JSON")?;
    fields(
        &value,
        &[
            "format",
            "pins_sha256",
            "image_index_digest",
            "images",
            "venues",
            "snapshot",
            "closure_packet",
            "base_export_hardlinks",
        ],
    )?;
    if number(member(&value, "format")?) != Ok(1) {
        return Err("manifest format");
    }
    let hardlinks = match string(&value, "base_export_hardlinks")? {
        "global" => Hardlinks::Global,
        MEASURED_PERL_PAIR if Digest::parse_hex(MEASURED_MANIFEST) == Some(expected) => {
            Hardlinks::MeasuredPerlPair
        }
        _ => return Err("export hard links"),
    };
    let pins_digest = digest(member(&value, "pins_sha256")?)?;
    if pins.len() > PINS_LIMIT {
        return Err("pins length");
    }
    if checked_hash(&hash, pins)? != pins_digest {
        return Err("pins digest");
    }
    let pins = std::str::from_utf8(pins).map_err(|_| "pins UTF-8")?;
    let pinned = definition::parse(pins).map_err(|_| "pin definition")?;
    let image_index = digest(member(&value, "image_index_digest")?)?;
    if pinned.image.repository != "docker.io/library/debian" || pinned.image.index != image_index {
        return Err("image index association");
    }
    check_snapshot(member(&value, "snapshot")?, &pinned.snapshot)?;
    let closure = check_closure(member(&value, "closure_packet")?)?;
    let images = images(member(&value, "images")?, &pinned.image)?;
    let venues = venues(member(&value, "venues")?, &images)?;
    Ok(Inputs {
        digest: expected,
        pins_digest,
        image_index,
        closure,
        images,
        venues,
        hardlinks,
    })
}

fn checked_hash(hash: &impl Fn(&[u8]) -> Field<Digest>, bytes: &[u8]) -> Field<Digest> {
    hash(bytes).map_err(|error| {
        if error == "malformed" {
            "malformed host hash"
        } else {
            "input hash unavailable"
        }
    })
}

fn check_depth(text: &str) -> Field<()> {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for byte in text.bytes() {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' | b'[' => {
                depth += 1;
                if depth > MAX_DEPTH {
                    return Err("manifest depth");
                }
            }
            b'}' | b']' => depth = depth.checked_sub(1).ok_or("manifest JSON")?,
            _ => {}
        }
    }
    Ok(())
}

fn fields(value: &Value, names: &[&str]) -> Field<()> {
    match value {
        Value::Object(members)
            if members.len() == names.len()
                && members
                    .iter()
                    .all(|(name, _)| names.contains(&name.as_str())) =>
        {
            Ok(())
        }
        _ => Err("manifest fields"),
    }
}

fn array<'a>(value: &'a Value, min: usize, max: usize, error: &'static str) -> Field<&'a [Value]> {
    value
        .as_array()
        .filter(|items| (min..=max).contains(&items.len()))
        .ok_or(error)
}

fn number(value: &Value) -> Field<u64> {
    match value {
        Value::Number(text)
            if !text.is_empty()
                && text.bytes().all(|b| b.is_ascii_digit())
                && (text == "0" || !text.starts_with('0')) =>
        {
            text.parse().map_err(|_| "manifest integer")
        }
        _ => Err("manifest integer"),
    }
}

fn digest(value: &Value) -> Field<Digest> {
    value
        .as_str()
        .and_then(Digest::parse_hex)
        .ok_or("manifest digest format")
}

fn optional_digest(value: &Value) -> Field<Option<Digest>> {
    match value {
        Value::Null => Ok(None),
        _ => digest(value).map(Some),
    }
}

fn platform(value: &str) -> Field<Arch> {
    match value {
        "linux/amd64" => Ok(Arch::Amd64),
        "linux/arm64" => Ok(Arch::Arm64),
        _ => Err("platform"),
    }
}

fn check_snapshot(snapshot: &Value, pin: &definition::Snapshot) -> Field<()> {
    fields(
        snapshot,
        &[
            "origin",
            "timestamp",
            "suite",
            "component",
            "release_sha256",
        ],
    )?;
    if string(snapshot, "origin")? != pin.base
        || string(snapshot, "timestamp")? != pin.timestamp
        || string(snapshot, "suite")? != pin.suite
        || string(snapshot, "component")? != pin.component
        || digest(member(snapshot, "release_sha256")?)? != pin.release
    {
        return Err("snapshot pin association");
    }
    Ok(())
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
struct Closure {
    status: &'static str,
    digest: Option<Digest>,
}

fn check_closure(closure: &Value) -> Field<Closure> {
    fields(closure, &["status", "sha256"])?;
    let digest = optional_digest(member(closure, "sha256")?)?;
    let status = match (string(closure, "status")?, digest) {
        ("pending", _) => "pending",
        ("ready", Some(_)) => "ready",
        _ => return Err("closure record"),
    };
    Ok(Closure { status, digest })
}

fn images(value: &Value, pins: &definition::ImagePin) -> Field<BTreeMap<Arch, Image>> {
    let mut images = BTreeMap::new();
    for entry in array(value, 2, 2, "image count")? {
        fields(
            entry,
            &[
                "platform",
                "manifest_digest",
                "config_digest",
                "config_bytes",
                "config",
                "tools",
                "helpers",
                "lookups",
                "apt_inputs",
                "keyrings",
                "status",
                "pending",
                "base_rows",
            ],
        )?;
        let arch = platform(string(entry, "platform")?)?;
        let manifest = digest(member(entry, "manifest_digest")?)?;
        if !pins.platforms.contains(&(arch, manifest)) {
            return Err("image pin association");
        }
        let config_bytes = number(member(entry, "config_bytes")?)?;
        if !(1..=16 << 20).contains(&config_bytes) {
            return Err("config length");
        }
        let image = Image {
            arch,
            manifest,
            config_bytes,
            config_digest: digest(member(entry, "config_digest")?)?,
            config: Config::expected(member(entry, "config")?)?,
            base: base::parse(entry, arch)?,
        };
        if images.insert(arch, image).is_some() {
            return Err("duplicate image platform");
        }
    }
    Ok(images)
}

pub(in crate::cell::measurement) const VENUES: [(&str, Arch); 4] = [
    ("ubuntu-24.04", Arch::Amd64),
    ("ubuntu-24.04-arm", Arch::Arm64),
    ("ubuntu-26.04", Arch::Amd64),
    ("ubuntu-26.04-arm", Arch::Arm64),
];

pub(in crate::cell::measurement) fn selector_token(value: &str, plus: bool) -> bool {
    (1..=64).contains(&value.len())
        && value
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b) || (plus && b == b'+'))
}

fn venues(
    value: &Value,
    images: &BTreeMap<Arch, Image>,
) -> Field<BTreeMap<String, (Arch, Option<Venue>)>> {
    let mut venues = BTreeMap::new();
    for entry in array(value, 4, 4, "venue count")? {
        fields(
            entry,
            &[
                "venue",
                "platform",
                "platform_manifest_digest",
                "kind",
                "client_version",
                "server_version",
                "driver",
                "driver_status",
                "id_mode",
                "save_form",
                "descriptor_platform",
                "repository_rule",
                "mode",
                "saved_descriptor_digest",
            ],
        )?;
        let name = string(entry, "venue")?;
        let (_, expected) = VENUES
            .iter()
            .find(|(label, _)| *label == name)
            .ok_or("venue name")?;
        let arch = platform(string(entry, "platform")?)?;
        if arch != *expected {
            return Err("venue platform");
        }
        let image = images.get(&arch).ok_or("image record")?;
        if digest(member(entry, "platform_manifest_digest")?)? != image.manifest {
            return Err("venue pin association");
        }
        let venue = venue(entry)?;
        if venues.insert(name.to_owned(), (arch, venue)).is_some() {
            return Err("duplicate venue");
        }
    }
    Ok(venues)
}

fn venue(entry: &Value) -> Field<Option<Venue>> {
    if string(entry, "kind")? != "docker"
        || string(entry, "save_form")? != "oci-single-with-docker-manifest-ustar"
        || string(entry, "repository_rule")? != "debian-docker-hub-v5"
    {
        return Err("venue rule");
    }
    let mode = string(entry, "mode")?;
    if mode == "MISSING" {
        for field in [
            "client_version",
            "server_version",
            "driver",
            "driver_status",
            "id_mode",
            "descriptor_platform",
            "saved_descriptor_digest",
        ] {
            if member(entry, field)?.as_str() != Some("MISSING") {
                return Err("pending venue selector");
            }
        }
        return Ok(None);
    }
    let client = string(entry, "client_version")?;
    let server = string(entry, "server_version")?;
    let driver = string(entry, "driver")?;
    let status = member(entry, "driver_status")?;
    fields(status, &["shape", "key", "value"])?;
    if string(status, "shape")? != "pairs"
        || string(status, "key")? != "driver-type"
        || [client, server, driver].contains(&"MISSING")
        || !selector_token(client, true)
        || !selector_token(server, true)
        || !selector_token(driver, false)
    {
        return Err("store selector");
    }
    let discriminator = match member(status, "value")? {
        Value::Null => None,
        Value::String(value) if value != "MISSING" && safe_text(value, 1, 256) => {
            Some(value.clone())
        }
        _ => return Err("store selector"),
    };
    let saved_descriptor = optional_digest(member(entry, "saved_descriptor_digest")?)?;
    let (id_mode, save_only) = match (string(entry, "id_mode")?, mode, saved_descriptor) {
        ("config", "save-only", None) => (IdMode::Config, true),
        ("config", "base", Some(_)) => (IdMode::Config, false),
        ("manifest", "base", None) => (IdMode::Manifest, false),
        _ => return Err("venue mode"),
    };
    let allow_omitted_platform = match string(entry, "descriptor_platform")? {
        "allow-omitted" => true,
        "required" => false,
        _ => return Err("descriptor platform rule"),
    };
    Ok(Some(Venue {
        client: client.to_owned(),
        server: server.to_owned(),
        driver: driver.to_owned(),
        discriminator,
        id_mode,
        allow_omitted_platform,
        saved_descriptor,
        save_only,
    }))
}

pub(super) fn safe_text(value: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&value.len()) && !value.chars().any(char::is_control)
}

fn path(value: &str) -> Field<&str> {
    if !safe_text(value, 1, 4096)
        || value.contains('\\')
        || value
            .split('/')
            .any(|part| matches!(part, "" | "." | "..") || part.len() > 255)
    {
        return Err("manifest path");
    }
    Ok(value)
}
