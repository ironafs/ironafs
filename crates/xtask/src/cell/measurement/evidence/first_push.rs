// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Verify the exact frame bytes before any of them reach the job log.

use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::cell::definition::Digest;
use crate::cell::measurement::EngineDiagnostic;
use crate::cell::measurement::first_push::{REPOSITORY, inputs};
use crate::cell::measurement::readback::Rows;
use crate::cell::state;
use inputs::base;

#[cfg(test)]
mod tests;

pub(in crate::cell::measurement) const LIMIT: usize = 1 << 20;
pub(in crate::cell::measurement) const HARDLINK_KEY: &str = "base_export_hardlink";
pub(in crate::cell::measurement) use inputs::MEASURED_PERL_PAIR as HARDLINK_VALUE;
pub(in crate::cell::measurement) const VERIFIER_CONFIG_MISMATCH_KEY: &str =
    "base_verifier_config_mismatch";
pub(in crate::cell::measurement) const STDIN_ONCE_KEY: &str = "base_verifier_stdin_once";
pub(in crate::cell::measurement) const STDIN_ONCE_FALSE: &str = "false";
pub(in crate::cell::measurement) const STDIN_ONCE_ABSENT: &str = "absent";
pub(in crate::cell::measurement) const STDIN_ONCE_NULL: &str = "null";
pub(in crate::cell::measurement) const STDIN_ONCE_OTHER_TYPE: &str = "other-type";

// Emit the inspect labels and the publication allowlist from the same vocabulary.
macro_rules! verifier_labels {
    ($($label:ident => $word:literal,)+) => {
        $(pub(in crate::cell::measurement) const $label: &str = $word;)+
        const VERIFIER_LABELS: &[&str] = &[$($label,)+];
    };
}

verifier_labels! {
    PATH_LABEL => "Path",
    ARGS_LABEL => "Args",
    CONFIG_LABEL => "Config",
    ENTRYPOINT_LABEL => "Entrypoint",
    CMD_LABEL => "Cmd",
    USER_LABEL => "User",
    WORKING_DIR_LABEL => "WorkingDir",
    OPEN_STDIN_LABEL => "OpenStdin",
    STDIN_ONCE_LABEL => "StdinOnce",
    TTY_LABEL => "Tty",
    ENV_LABEL => "Env",
    ENV_COUNT_LABEL => "Env.count",
    ENV_PATH_LABEL => "Env.PATH",
    ENV_LC_ALL_LABEL => "Env.LC_ALL",
    ENV_FRONTEND_LABEL => "Env.DEBIAN_FRONTEND",
}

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
    load: impl FnOnce() -> Result<inputs::Inputs, &'static str>,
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
    let packet = verified_packet(&frame, input, expected, load)?;
    let decision = record(&frame, "decision")?;
    let result = record(&frame, "first_push_result")?;
    match (decision, result) {
        (decision @ ("qualify" | "inconclusive"), mode @ ("base" | "save_only")) => {
            let packet = packet.as_ref().ok_or("frame decision")?;
            if (decision, mode) != ("qualify", "base")
                && (decision, mode) != ("inconclusive", "save_only")
            {
                return Err("frame decision");
            }
            let (selected, image) = packet.select(venue, arch)?;
            if selected.save_only != (mode == "save_only") {
                return Err("frame venue mode");
            }
            complete_identity(&frame, packet, selected, image, paths)?;
            engine_diagnostics(&frame, Some(image))?;
            let measured = packet.export_hardlinks(selected) == inputs::Hardlinks::MeasuredPerlPair;
            observation(&frame, measured)?;
            if records(&frame, VERIFIER_CONFIG_MISMATCH_KEY)
                .next()
                .is_some()
                || records(&frame, STDIN_ONCE_KEY).next().is_some()
            {
                return Err("base verifier diagnostic");
            }
            if selected.save_only {
                if record(&frame, "image_launch")? != "save_only" {
                    return Err("save-only evidence");
                }
                Ok(Decision::Inconclusive)
            } else {
                complete_base(&frame, &image.base, paths)?;
                Ok(Decision::Qualify)
            }
        }
        ("reject" | "inconclusive", "refused") => {
            engine_diagnostics(&frame, None)?;
            observation(&frame, false)?;
            let refusal = record(&frame, "identity_refusal")?;
            if verifier_diagnostic(&frame, input, decision, refusal)? {
                let packet = packet.as_ref().ok_or("base verifier diagnostic")?;
                let (selected, _) = packet.select(venue, arch)?;
                if selected.save_only {
                    return Err("frame venue mode");
                }
            }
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
        _ => Err("frame decision"),
    }
}

/// A verified verdict commits even a refusal to the pinned packet.
/// Early input failures carry no closure evidence and need no loader.
fn verified_packet(
    frame: &[&str],
    input: &str,
    expected: Digest,
    load: impl FnOnce() -> Result<inputs::Inputs, &'static str>,
) -> Result<Option<inputs::Inputs>, &'static str> {
    let closure = record(frame, "closure_packet_status")?;
    let digest = record(frame, "closure_packet_sha256")?;
    match (input, closure, digest) {
        ("verified", _, _) => {
            let packet = load()?;
            if packet.digest != expected {
                return Err("publication manifest pin");
            }
            let (status, sha256) = packet.closure_record();
            if closure != status || digest != sha256 {
                return Err("frame packet status");
            }
            Ok(Some(packet))
        }
        ("unavailable" | "mismatch" | "invalid" | "not_checked", "not_checked", "not_checked") => {
            Ok(None)
        }
        _ => Err("frame packet status"),
    }
}

const DIAGNOSTIC_ERROR: &str = "engine diagnostic";

/// Recognise the reserved namespace even when the sequence would overflow.
fn numbered_step(key: &str) -> Option<&str> {
    let (sequence, step) = key.strip_prefix("engine_")?.split_once('_')?;
    (!sequence.is_empty() && sequence.bytes().all(|b| b.is_ascii_digit())).then_some(step)
}

fn engine_diagnostics(
    frame: &[&str],
    completed: Option<&inputs::Image>,
) -> Result<(), &'static str> {
    if let Some(image) = completed {
        complete_cold(frame, image)?;
    }
    for line in frame {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let numbered = numbered_step(key);
        let name = match numbered {
            Some(_) if completed.is_some() => return Err(DIAGNOSTIC_ERROR),
            Some(step) => step,
            None if key.starts_with("cold_presence_") => key,
            None => continue,
        };
        let (step, valid) = if let Some(step) = name.strip_suffix("_exit") {
            let canonical = value
                .strip_prefix("Some(")
                .and_then(|s| s.strip_suffix(')'))
                .is_some_and(|s| s.parse::<i32>().is_ok_and(|n| n.to_string() == s));
            (step, value == "None" || canonical)
        } else if let Some(step) = name.strip_suffix("_stderr") {
            // Completed cold stderr is bound to the selected image by complete_cold.
            (
                step,
                completed.is_some()
                    || matches!(
                        value,
                        EngineDiagnostic::WITHHELD
                            | EngineDiagnostic::UNAVAILABLE
                            | EngineDiagnostic::EMPTY
                            | EngineDiagnostic::NONEMPTY
                    ),
            )
        } else {
            let step = ["_stdout_bytes", "_stderr_bytes", "_stderr_lines"]
                .into_iter()
                .find_map(|suffix| name.strip_suffix(suffix))
                .ok_or(DIAGNOSTIC_ERROR)?;
            let count = !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit());
            (step, count || matches!(value, "withheld" | "unavailable"))
        };
        let valid_step = if numbered.is_some() {
            !step.is_empty()
        } else {
            step == "cold_presence"
        };
        if !valid_step || !valid {
            return Err(DIAGNOSTIC_ERROR);
        }
    }
    Ok(())
}

fn complete_cold(frame: &[&str], image: &inputs::Image) -> Result<(), &'static str> {
    let exit = record(frame, "cold_presence_exit")?;
    let stdout = record(frame, "cold_presence_stdout_bytes")?;
    let lines = record(frame, "cold_presence_stderr_lines")?;
    let stderr = record(frame, "cold_presence_stderr")?;
    let bytes = record(frame, "cold_presence_stderr_bytes")?
        .parse::<usize>()
        .map_err(|_| DIAGNOSTIC_ERROR)?;
    if exit != "Some(1)" || !matches!(stdout, "0" | "1") || lines != "1" {
        return Err(DIAGNOSTIC_ERROR);
    }
    // An archived preview must account for its own bytes, including
    // the optional terminal LF. A classification can match any spelling.
    if !state::cold_absences(&image.reference()).any(|spelling| {
        (stderr == EngineDiagnostic::NONEMPTY || stderr == spelling)
            && (bytes == spelling.len() || spelling.len().checked_add(1) == Some(bytes))
    }) {
        return Err(DIAGNOSTIC_ERROR);
    }
    Ok(())
}

fn observation(frame: &[&str], measured: bool) -> Result<(), &'static str> {
    let mut values = records(frame, HARDLINK_KEY);
    match (measured, values.next(), values.next()) {
        (true, Some(HARDLINK_VALUE), None) | (false, None, None) => Ok(()),
        _ => Err("base hard-link observation"),
    }
}

/// Returns true only for a validated configuration refusal requiring a base venue.
fn verifier_diagnostic(
    frame: &[&str],
    input: &str,
    decision: &str,
    refusal: &str,
) -> Result<bool, &'static str> {
    let mut classifications = records(frame, STDIN_ONCE_KEY);
    let mut mismatches = records(frame, VERIFIER_CONFIG_MISMATCH_KEY);
    let diagnostic_error = "base verifier diagnostic";
    let configuration_refusal = refusal == "reject verifier configuration";
    let Some(mismatch) = mismatches.next() else {
        return if !configuration_refusal && classifications.next().is_none() {
            Ok(false)
        } else {
            Err(diagnostic_error)
        };
    };
    if !configuration_refusal
        || input != "verified"
        || decision != "reject"
        || records(frame, "base_verifier").next().is_some()
        || mismatches.next().is_some()
    {
        return Err(diagnostic_error);
    }
    let (stage, labels) = mismatch.split_once(' ').ok_or(diagnostic_error)?;
    if !matches!(stage, "stopped" | "running") {
        return Err(diagnostic_error);
    }
    let mut fields = BTreeSet::new();
    for label in labels.split(',') {
        if !VERIFIER_LABELS.contains(&label) || !fields.insert(label) {
            return Err(diagnostic_error);
        }
    }
    match (
        stage == "stopped" && fields.contains(STDIN_ONCE_LABEL),
        classifications.next(),
        classifications.next(),
    ) {
        (false, None, None)
        | (
            true,
            Some(STDIN_ONCE_FALSE | STDIN_ONCE_ABSENT | STDIN_ONCE_NULL | STDIN_ONCE_OTHER_TYPE),
            None,
        ) => Ok(true),
        _ => Err(diagnostic_error),
    }
}

fn complete_identity(
    frame: &[&str],
    packet: &inputs::Inputs,
    venue: &inputs::Venue,
    image: &inputs::Image,
    paths: &Sanitizer,
) -> Result<(), &'static str> {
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
    for (key, value) in [
        ("client_version", venue.client.as_str()),
        ("server_version", venue.server.as_str()),
        ("engine_driver", venue.driver.as_str()),
        ("engine_store_discriminator", &venue.store_discriminator()),
        (
            "identity_platform",
            &format!("linux/{}", image.arch.debian()),
        ),
    ] {
        if record(frame, key)? != paths.single_line(value) {
            return Err("identity evidence");
        }
    }
    complete_image(frame, packet, venue, image)
}

fn complete_image(
    frame: &[&str],
    packet: &inputs::Inputs,
    venue: &inputs::Venue,
    image: &inputs::Image,
) -> Result<(), &'static str> {
    for (key, expected) in [
        ("original_pin_digest", packet.pins_digest),
        ("pinned_index_digest", packet.image_index),
        ("pinned_config_digest", image.config_digest),
    ] {
        if Digest::parse_hex(record(frame, key)?) != Some(expected) {
            return Err("identity evidence");
        }
    }
    if record(frame, "input_manifest")?
        .strip_prefix(REPOSITORY)
        .and_then(|reference| reference.strip_prefix('@'))
        .and_then(image_id)
        != Some(image.manifest)
    {
        return Err("identity evidence");
    }
    let (id, saved) = match venue.id_mode {
        inputs::IdMode::Config => (image.config_digest, venue.saved_descriptor),
        inputs::IdMode::Manifest => (image.manifest, Some(image.manifest)),
    };
    for key in ["cold_inspect_id", "warm_inspect_id"] {
        if image_id(record(frame, key)?) != Some(id) {
            return Err("identity evidence");
        }
    }
    let cold = Digest::parse_hex(record(frame, "cold_saved_descriptor_digest")?);
    let warm = Digest::parse_hex(record(frame, "warm_saved_descriptor_digest")?);
    if cold.is_none() || cold != warm || saved.is_some_and(|digest| cold != Some(digest)) {
        return Err("identity evidence");
    }
    Ok(())
}

fn image_id(value: &str) -> Option<Digest> {
    Digest::parse_hex(value.strip_prefix("sha256:")?)
}

fn complete_base(frame: &[&str], base: &base::Base, paths: &Sanitizer) -> Result<(), &'static str> {
    for (key, value) in [
        ("image_launch", "verified_stopped"),
        ("base_export", "verified"),
        ("base_verifier", "checked stopped then running"),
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
    let digest = base.status.digest.ok_or("base evidence")?;
    if base.incomplete
        || record(frame, "base_status")?
            != paths.single_line(&format!("{} bytes {digest}", base.status.bytes))
        || record(frame, "base_pending")?
            != paths.single_line(&format!("verified {} paths", base.pending.len()))
    {
        return Err("base evidence");
    }
    for (key, mut expected) in base_inventory(&base.tools, &base.keyrings, &base.rows) {
        let mut observed: Vec<_> = records(frame, key).collect();
        for value in &mut expected {
            *value = paths.single_line(value);
        }
        expected.sort_unstable();
        observed.sort_unstable();
        // Distinct inventory identities must remain distinguishable after redaction.
        if observed != expected || !expected.is_sorted_by(|a, b| a < b) {
            return Err("base evidence");
        }
    }
    Ok(())
}

/// Base identities before publication sanitization, shared by measurement and validation.
pub(in crate::cell::measurement) fn base_inventory(
    tools: &BTreeMap<&str, base::Tool>,
    keyrings: &base::Inventory,
    rows: &Rows,
) -> [(&'static str, Vec<String>); 3] {
    let tools = tools
        .iter()
        .map(|(role, tool)| format!("{role} {} {}", tool.path, tool.digest))
        .collect();
    let keyrings = keyrings
        .iter()
        .map(|(path, entry)| match entry {
            base::Entry::File(digest) => format!("{path} file {digest}"),
            base::Entry::Directory => format!("{path} directory"),
            base::Entry::Absent => format!("{path} absent"),
            base::Entry::Symlink(target) => format!("{path} symlink {target}"),
        })
        .collect();
    let packages = rows
        .iter()
        .map(|((name, architecture), (version, status))| {
            format!("{name} {architecture} {version} {status}")
        })
        .collect();
    [
        ("base_tool", tools),
        ("base_keyring", keyrings),
        ("base_package", packages),
    ]
}

fn record<'a>(frame: &[&'a str], key: &str) -> Result<&'a str, &'static str> {
    let mut values = records(frame, key);
    match (values.next(), values.next()) {
        (Some(value), None) => Ok(value),
        _ => Err("frame singleton"),
    }
}

fn records<'a>(frame: &[&'a str], key: &str) -> impl Iterator<Item = &'a str> {
    frame.iter().filter_map(move |line| {
        let (name, value) = line.split_once('=')?;
        (name == key).then_some(value)
    })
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
