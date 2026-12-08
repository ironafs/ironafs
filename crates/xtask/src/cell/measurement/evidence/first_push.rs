// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Verify the exact frame bytes before any of them reach the job log.

use super::*;
use crate::cell::definition::Digest;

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
    if !lowercase_revision(revision)
        || !super::super::first_push::inputs::VENUES
            .iter()
            .any(|(name, _)| *name == venue)
    {
        return Err("unexpected header");
    }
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
            complete_identity(&frame)?;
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
            complete_identity(&frame)?;
            if record(&frame, "image_launch")? != "save_only" {
                return Err("save-only evidence");
            }
            Ok(Decision::Inconclusive)
        }
        _ => Err("frame decision"),
    }
}

fn complete_identity(frame: &[&str]) -> Result<(), &'static str> {
    for key in [
        "identity_cleanup",
        "scratch_cleanup",
        "cold_pull",
        "cold_repository",
        "cold_save",
        "warm_repository",
        "warm_save",
        "warm_reuse",
    ] {
        if record(frame, key)? != "pass" {
            return Err("identity evidence");
        }
    }
    Ok(())
}

fn complete_base(frame: &[&str]) -> Result<(), &'static str> {
    for (key, value) in [
        ("image_launch", "verified_stopped"),
        ("base_export", "verified"),
        ("base_verifier", "checked stopped then running"),
    ] {
        if record(frame, key)? != value {
            return Err("base evidence");
        }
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
