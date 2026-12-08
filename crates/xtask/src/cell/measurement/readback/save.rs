// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checked immutable-ID saves for pre-launch identity.

#[cfg(test)]
mod tests;

use super::*;
use crate::cell::measurement::first_push::{
    Refusal,
    inputs::{Config, IdMode, Image, Venue},
};

/// Verify an entire plain ustar save before the caller may use the image.
pub(in crate::cell::measurement) fn checked_save<R: Run>(
    run: &mut Trace<R>,
    id: &str,
    phase: &'static str,
    venue: &Venue,
    image: &Image,
    hash: &impl Fn(&[u8]) -> identity::Field<Digest>,
) -> Result<Digest, Refusal> {
    let step = Step::new(phase, ["image", "save", id]);
    if id
        .strip_prefix("sha256:")
        .and_then(Digest::parse_hex)
        .is_none()
    {
        return Err(Refusal::Reject("save ID"));
    }
    let config_id = image.config_digest.to_string();
    let mut parse_error = None;
    let result = archive_stream(
        run,
        &step,
        |reader| {
            read_inventory(
                reader,
                |path, size| {
                    (size.is_some() && matches!(path, "blobs" | "blobs/sha256"))
                        || save_member(path, size, &config_id)
                },
                |_| false,
                true,
            )
            .inspect_err(|error| parse_error = Some(error.kind()))
        },
        true,
    );
    let archive = result.map_err(|_| match parse_error {
        Some(io::ErrorKind::InvalidData) => Refusal::Reject("save archive"),
        _ => Refusal::Missing("save archive"),
    })?;
    check_saved_archive(&archive, venue, image, hash)
}

fn check_saved_archive(
    archive: &Inventory,
    venue: &Venue,
    image: &Image,
    hash: &impl Fn(&[u8]) -> identity::Field<Digest>,
) -> Result<Digest, Refusal> {
    let entries = &archive.entries;
    if ["blobs", "blobs/sha256"]
        .into_iter()
        .any(|path| entries.get(path).is_some_and(|entry| entry.kind != b'5'))
    {
        return Err(Refusal::Reject("save blob ancestor"));
    }
    let layout = saved_json(entries, "oci-layout", "save layout")?;
    if identity::string(&layout, "imageLayoutVersion") != Ok("1.0.0") {
        return Err(Refusal::Reject("save layout"));
    }
    let index = saved_json(entries, "index.json", "save index")?;
    if !schema_two(&index) || !media_type(&index, "application/vnd.oci.image.index.v1+json") {
        return Err(Refusal::Reject("save index"));
    }
    let descriptor =
        identity::saved_descriptor(&index).map_err(|_| Refusal::Reject("save descriptor"))?;
    if !media_type(descriptor, OCI_MANIFEST) {
        return Err(Refusal::Reject("save descriptor"));
    }
    if descriptor.get("platform").is_some() {
        if !saved_platform(descriptor.get("platform"), image.arch) {
            return Err(Refusal::Reject("saved descriptor platform"));
        }
    } else if !venue.allow_omitted_platform {
        return Err(Refusal::Reject("saved descriptor platform"));
    }
    let expected = match venue.id_mode {
        IdMode::Manifest => Some(image.manifest),
        IdMode::Config => venue.saved_descriptor,
    };
    let digest =
        evidence_digest(descriptor).map_err(|_| Refusal::Reject("save descriptor digest"))?;
    if expected.is_some_and(|expected| expected != digest) {
        return Err(Refusal::Reject("saved descriptor mapping"));
    }
    let manifest = saved_blob(entries, descriptor, digest, "saved manifest digest", hash)?;
    let manifest = identity::unique_json(
        std::str::from_utf8(&manifest.bytes).map_err(|_| Refusal::Reject("saved manifest JSON"))?,
    )
    .map_err(|_| Refusal::Reject("saved manifest JSON"))?;
    if !schema_two(&manifest)
        || !media_type(&manifest, OCI_MANIFEST)
        || manifest
            .get("layers")
            .and_then(json::Value::as_array)
            .is_none()
    {
        return Err(Refusal::Reject("saved manifest JSON"));
    }
    let config = identity::member(&manifest, "config")
        .map_err(|_| Refusal::Reject("saved config reference"))?;
    if evidence_digest(config) != Ok(image.config_digest)
        || evidence_size(config) != Ok(image.config_bytes)
        || identity::string(config, "mediaType") != Ok("application/vnd.oci.image.config.v1+json")
    {
        return Err(Refusal::Reject("saved config reference"));
    }
    let config_blob = saved_blob(
        entries,
        config,
        image.config_digest,
        "saved config digest",
        hash,
    )?;
    let config = identity::unique_json(
        std::str::from_utf8(&config_blob.bytes)
            .map_err(|_| Refusal::Reject("saved config JSON"))?,
    )
    .map_err(|_| Refusal::Reject("saved config JSON"))?;
    if !saved_platform(Some(&config), image.arch) {
        return Err(Refusal::Reject("saved config platform"));
    }
    if config
        .get("config")
        .and_then(|value| Config::observed(value).ok())
        .as_ref()
        != Some(&image.config)
    {
        return Err(Refusal::Reject("saved config projection"));
    }
    let docker = saved_json(entries, "manifest.json", "Docker save manifest")?;
    let Some([row]) = docker.as_array() else {
        return Err(Refusal::Reject("Docker save manifest"));
    };
    let pointer =
        identity::string(row, "Config").map_err(|_| Refusal::Reject("Docker config pointer"))?;
    if !identity::config_matches(pointer, image.config_digest)
        || !entries
            .get(pointer)
            .is_some_and(|entry| entry.kind == b'0' && entry.bytes == config_blob.bytes)
    {
        return Err(Refusal::Reject("Docker config pointer"));
    }
    Ok(digest)
}

fn saved_json(
    entries: &BTreeMap<String, Entry>,
    name: &str,
    why: &'static str,
) -> Result<json::Value, Refusal> {
    evidence_json(entries, name).map_err(|_| Refusal::Reject(why))
}

fn schema_two(value: &json::Value) -> bool {
    matches!(value.get("schemaVersion"), Some(json::Value::Number(version)) if version == "2")
}

fn media_type(value: &json::Value, expected: &str) -> bool {
    value
        .get("mediaType")
        .is_none_or(|media| media.as_str() == Some(expected))
}

fn saved_platform(value: Option<&json::Value>, arch: Arch) -> bool {
    value.is_some_and(|value| {
        identity::string(value, "os") == Ok("linux")
            && identity::string(value, "architecture") == Ok(arch.debian())
            && value
                .get("variant")
                .is_none_or(|variant| arch == Arch::Arm64 && variant.as_str() == Some("v8"))
    })
}

fn saved_blob<'a>(
    entries: &'a BTreeMap<String, Entry>,
    reference: &json::Value,
    digest: Digest,
    reason: &'static str,
    hash: &impl Fn(&[u8]) -> identity::Field<Digest>,
) -> Result<&'a Entry, Refusal> {
    let entry = oci_blob(entries, digest).ok_or(Refusal::Reject(reason))?;
    if evidence_size(reference) != Ok(entry.bytes.len() as u64) {
        return Err(Refusal::Reject(reason));
    }
    let found = hash(&entry.bytes).map_err(|error| {
        if error == "malformed" {
            Refusal::Reject("malformed host hash")
        } else {
            Refusal::Missing("host hash")
        }
    })?;
    if found != digest {
        return Err(Refusal::Reject(reason));
    }
    Ok(entry)
}
