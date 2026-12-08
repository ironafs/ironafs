// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Verify the exact frame bytes before any of them reach the job log.

use super::*;
use crate::cell::definition::{Arch, Digest};
use crate::cell::measurement::first_push::{REPOSITORY, inputs};

#[cfg(test)]
mod tests;

pub(in crate::cell::measurement) const LIMIT: usize = 1 << 20;

pub(in crate::cell::measurement) fn lowercase_revision(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub(in crate::cell::measurement) fn validate(
    bytes: &[u8],
    revision: &str,
    venue: &str,
    expected: Digest,
    paths: &Sanitizer,
) -> Result<Decision, &'static str> {
    if bytes.len() > LIMIT {
        return Err("frame limit");
    }
    if !lowercase_revision(revision) {
        return Err("unexpected header");
    }
    let arch = inputs::VENUES
        .iter()
        .find_map(|(name, arch)| (*name == venue).then_some(*arch))
        .ok_or("unexpected header")?;
    if !bytes.ends_with(b"\n") {
        return Err("incomplete frame");
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "frame encoding")?;
    let frame = verify(text, revision, venue)?;
    // The archival verifier can strip timestamps or ignore surrounding job
    // messages. A publishable file must already be exactly one raw frame.
    if !frame.iter().copied().eq(text.split_terminator('\n')) {
        return Err("surrounding frame text");
    }
    if paths.paths.iter().any(|(path, _)| exposes(text, path)) {
        return Err("private path");
    }
    if record(&frame, "measurement_mode")? != "first_push"
        || Digest::parse_hex(record(&frame, "input_manifest_sha256")?) != Some(expected)
    {
        return Err("frame input identity");
    }
    let input = record(&frame, "input_manifest_check")?;
    let closure = record(&frame, "closure_packet_status")?;
    let digest = record(&frame, "closure_packet_sha256")?;
    match (input, closure, digest) {
        ("verified", "pending", "none")
        | ("unavailable" | "mismatch" | "invalid" | "not_checked", "not_checked", "not_checked") => {
        }
        ("verified", "pending" | "ready", digest) if Digest::parse_hex(digest).is_some() => {}
        _ => return Err("frame packet status"),
    }
    match (
        record(&frame, "decision")?,
        record(&frame, "first_push_result")?,
    ) {
        ("qualify", "base") if input == "verified" => {
            complete_identity(&frame, arch)?;
            complete_base(&frame)?;
            Ok(Decision::Qualify)
        }
        ("reject" | "inconclusive", "refused") => {
            let decision = record(&frame, "decision")?;
            let refusal = record(&frame, "identity_refusal")?;
            if let Some(reason) = refusal
                .strip_prefix(decision)
                .and_then(|s| s.strip_prefix(' '))
                && !reason.is_empty()
            {
                Ok(if decision == "reject" {
                    Decision::Reject
                } else {
                    Decision::Inconclusive
                })
            } else {
                Err("frame refusal")
            }
        }
        ("inconclusive", "save_only") if input == "verified" => {
            complete_identity(&frame, arch)?;
            if record(&frame, "image_launch")? != "save_only" {
                return Err("save-only evidence");
            }
            Ok(Decision::Inconclusive)
        }
        _ => Err("frame decision"),
    }
}

fn complete_identity(frame: &[&str], arch: Arch) -> Result<(), &'static str> {
    if frame
        .iter()
        .any(|line| line.starts_with("identity_refusal="))
    {
        return Err("frame refusal");
    }
    for key in [
        "identity_cleanup",
        "scratch_cleanup",
        "cold_pull",
        "cold_repository",
        "cold_save",
        "warm_repository",
        "warm_save",
        "warm_reuse",
        "host_sha256_known_bytes",
        "host_sha256_changed_byte",
        "host_sha256_inherited_environment",
    ] {
        if record(frame, key)? != "pass" {
            return Err("identity evidence");
        }
    }
    for (key, value) in [
        ("engine", "docker"),
        ("engine_driver_status_shape", "pairs"),
        ("cold_presence", "absent"),
    ] {
        if record(frame, key)? != value {
            return Err("identity evidence");
        }
    }
    for (key, plus) in [
        ("client_version", true),
        ("server_version", true),
        ("engine_driver", false),
    ] {
        if !inputs::selector_token(record(frame, key)?, plus) {
            return Err("identity evidence");
        }
    }
    let discriminator = record(frame, "engine_store_discriminator")?;
    if discriminator != "absent"
        && !discriminator
            .strip_prefix("present ")
            .is_some_and(|value| (1..=256).contains(&value.len()))
    {
        return Err("identity evidence");
    }
    if record(frame, "identity_platform")?.strip_prefix("linux/") != Some(arch.debian()) {
        return Err("identity evidence");
    }
    complete_image(frame)
}

fn complete_image(frame: &[&str]) -> Result<(), &'static str> {
    for key in [
        "original_pin_digest",
        "pinned_index_digest",
        "pinned_config_digest",
    ] {
        if Digest::parse_hex(record(frame, key)?).is_none() {
            return Err("identity evidence");
        }
    }
    if record(frame, "input_manifest")?
        .strip_prefix(REPOSITORY)
        .and_then(|reference| reference.strip_prefix('@'))
        .and_then(image_id)
        .is_none()
    {
        return Err("identity evidence");
    }
    for (cold, warm, digest) in [
        (
            "cold_inspect_id",
            "warm_inspect_id",
            image_id as fn(&str) -> Option<Digest>,
        ),
        (
            "cold_saved_descriptor_digest",
            "warm_saved_descriptor_digest",
            Digest::parse_hex,
        ),
    ] {
        let cold = digest(record(frame, cold)?);
        let warm = digest(record(frame, warm)?);
        if cold.is_none() || cold != warm {
            return Err("identity evidence");
        }
    }
    Ok(())
}

fn image_id(value: &str) -> Option<Digest> {
    Digest::parse_hex(value.strip_prefix("sha256:")?)
}

fn complete_base(frame: &[&str]) -> Result<(), &'static str> {
    for (key, value) in [
        ("image_launch", "verified_stopped"),
        ("base_export", "verified"),
        ("base_verifier", "checked stopped then running"),
        ("base_pending", "verified 6 paths"),
        ("base_cp_selection", "verified image PATH cp -P"),
        (
            "base_https_selection",
            "verified apt-get and apt-helper methods",
        ),
    ] {
        if record(frame, key)? != value {
            return Err("base evidence");
        }
    }
    let status = record(frame, "base_status")?;
    if !status.split_once(" bytes ").is_some_and(|(bytes, digest)| {
        bytes
            .parse::<u64>()
            .is_ok_and(|size| (1..=16 << 20).contains(&size))
            && Digest::parse_hex(digest).is_some()
    }) {
        return Err("base evidence");
    }
    for (prefix, count) in [
        ("base_tool=", 17),
        ("base_keyring=", 35),
        ("base_package=", 78),
    ] {
        if frame.iter().filter(|line| line.starts_with(prefix)).count() != count {
            return Err("base evidence");
        }
    }
    Ok(())
}

fn record<'a>(frame: &[&'a str], key: &str) -> Result<&'a str, &'static str> {
    let mut values = frame.iter().filter_map(|line| {
        let (name, value) = line.split_once('=')?;
        (name == key).then_some(value)
    });
    match (values.next(), values.next()) {
        (Some(value), None) => Ok(value),
        _ => Err("frame singleton"),
    }
}

fn exposes(text: &str, path: &str) -> bool {
    let debug = format!("{path:?}");
    let escaped = debug
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(path);
    let printable = Sanitizer::default().single_line(path);
    let printable_escaped = Sanitizer::default().single_line(escaped);
    [path, escaped, &printable, &printable_escaped]
        .into_iter()
        .any(|spelling| text.contains(spelling))
}
