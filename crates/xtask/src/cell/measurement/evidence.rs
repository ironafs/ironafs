// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Redaction, framing and capture verification for measurement evidence.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

pub(super) mod first_push;

use super::sha256::Sha256;
use super::{Decision, Failure, missing};

const HEADER: &str = "evidence-begin";
const FOOTER: &str = "evidence-sha256=";
const FILE: &str = "evidence";
const TIMESTAMP_PATTERN: &[u8] = b"0000-00-00T00:00:00.0000000Z ";

#[derive(Clone, Default)]
pub(super) struct Sanitizer {
    paths: Vec<(String, &'static str)>,
}

impl Sanitizer {
    pub(super) fn host(target: Option<&Path>) -> Self {
        let mut sanitizer = Self::default();
        if let Some(target) = target {
            sanitizer.add_path(target, "<private-target>");
        }
        for (variable, placeholder) in [
            ("GITHUB_WORKSPACE", "<private-workspace>"),
            ("HOME", "<private-home>"),
            ("USERPROFILE", "<private-home>"),
        ] {
            if let Some(path) = std::env::var_os(variable) {
                sanitizer.add_path(Path::new(&path), placeholder);
            }
        }
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        if let Some(root) = manifest.ancestors().nth(2) {
            sanitizer.add_path(root, "<private-workspace>");
        }
        for temp in [std::env::temp_dir(), PathBuf::from("/tmp")] {
            sanitizer.add_path(&temp, "<private-temp>");
        }
        sanitizer
    }

    pub(super) fn add_path(&mut self, path: &Path, placeholder: &'static str) {
        let canonical = fs::canonicalize(path).ok();
        for path in std::iter::once(path).chain(canonical.as_deref()) {
            if path.parent().is_none() || path.as_os_str().is_empty() {
                continue;
            }
            let prefix = path.to_string_lossy();
            let prefix = prefix.trim_end_matches(std::path::is_separator);
            if !prefix.is_empty() && !self.paths.iter().any(|(known, _)| known == prefix) {
                self.paths.push((prefix.to_owned(), placeholder));
            }
        }
        self.paths
            .sort_by_key(|(prefix, _)| std::cmp::Reverse(prefix.len()));
    }

    pub(super) fn redact(&self, mut value: &str) -> String {
        let mut result = String::new();
        while let Some((offset, prefix, placeholder)) = self
            .paths
            .iter()
            .filter_map(|(prefix, placeholder)| {
                value
                    .find(prefix)
                    .map(|offset| (offset, prefix, placeholder))
            })
            .min_by_key(|&(offset, _, _)| offset)
        {
            // find reports a UTF-8 boundary and prefix is itself valid UTF-8.
            let (before, matched) = value.split_at(offset);
            result.push_str(before);
            result.push_str(placeholder);
            value = matched.split_at(prefix.len()).1;
        }
        result.push_str(value);
        result
    }

    pub(super) fn single_line(&self, value: &str) -> String {
        self.bounded_line(value, usize::MAX)
    }

    pub(super) fn bounded_line(&self, value: &str, limit: usize) -> String {
        let mut line = String::new();
        // Redact the complete input so no path can be cut before it matches.
        for ch in self.redact(value).chars() {
            let start = line.len();
            match ch {
                ' '..='~' => line.push(ch),
                ch if ch.is_ascii() => line.extend(ch.escape_debug()),
                ch => line.extend(ch.escape_unicode()),
            }
            if line.len() > limit {
                line.truncate(start);
                break;
            }
        }
        line
    }
}

pub(super) fn public_token(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 100
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._+-:".contains(&byte))
}

pub(super) fn header(revision: &str, venue: &str) -> Option<String> {
    (revision.len() == 40 && revision.bytes().all(|b| b.is_ascii_hexdigit()) && public_token(venue))
        .then(|| format!("{HEADER} format=1 harness_revision={revision} venue={venue}"))
}

pub(super) fn valid_record(key: &str, value: &str) -> bool {
    key.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        && value.bytes().all(|b| (b' '..=b'~').contains(&b))
}

pub(super) struct Evidence {
    file: File,
    // Cleared on an invalid record or a failed write, and consumed by the
    // footer. Once cleared, no later call can complete the frame.
    digest: Option<Sha256>,
    pub(super) sanitizer: Sanitizer,
}

impl Evidence {
    pub(super) fn begin(
        file: File,
        revision: &str,
        venue: &str,
        sanitizer: Sanitizer,
    ) -> Result<Self, Failure> {
        let header = header(revision, venue).ok_or_else(|| missing("harness revision or venue"))?;
        let mut evidence = Self {
            file,
            digest: Some(Sha256::new()),
            sanitizer,
        };
        evidence.line(&header)?;
        Ok(evidence)
    }

    fn line(&mut self, text: &str) -> Result<(), Failure> {
        let mut digest = self
            .digest
            .take()
            .ok_or_else(|| missing("evidence closed"))?;
        let line = format!("{text}\n");
        self.file
            .write_all(line.as_bytes())
            .map_err(Failure::io("write evidence", Path::new(FILE)))?;
        digest.update(line.as_bytes());
        self.digest = Some(digest);
        Ok(())
    }

    pub(super) fn note(&mut self, key: &str, value: impl std::fmt::Display) -> Result<(), Failure> {
        let value = self.sanitizer.single_line(&value.to_string());
        self.note_sanitized(key, &value)
    }

    /// Records a value already processed by the sanitizer.
    pub(super) fn note_sanitized(&mut self, key: &str, value: &str) -> Result<(), Failure> {
        if !valid_record(key, value) {
            self.digest = None;
            return Err(missing("invalid evidence record"));
        }
        self.line(&format!("{key}={value}"))
    }

    pub(super) fn finish(&mut self, decision: Decision) -> Result<(), Failure> {
        self.note("decision", decision.text())?;
        let digest = self
            .digest
            .take()
            .ok_or_else(|| missing("evidence closed"))?;
        writeln!(self.file, "{FOOTER}{}", digest.finish())
            .map_err(Failure::io("write evidence footer", Path::new(FILE)))
    }
}

fn without_timestamp(line: &str) -> &str {
    let Some((prefix, remainder)) = line.split_at_checked(TIMESTAMP_PATTERN.len()) else {
        return line;
    };
    if prefix
        .bytes()
        .zip(TIMESTAMP_PATTERN)
        .all(|(actual, pattern)| {
            if *pattern == b'0' {
                actual.is_ascii_digit()
            } else {
                actual == *pattern
            }
        })
    {
        remainder
    } else {
        line
    }
}

fn capture_lines(log: &str) -> impl Iterator<Item = (&str, bool)> + Clone {
    log.split_inclusive('\n').map(|line| {
        let (text, terminated) = line
            .strip_suffix('\n')
            .map_or((line, false), |text| (text, true));
        (without_timestamp(text), terminated)
    })
}

fn is_header(line: &str) -> bool {
    line == HEADER
        || line
            .strip_prefix(HEADER)
            .is_some_and(|tail| tail.starts_with(' '))
}

/// Returns the header, evidence lines and footer, with log timestamps removed.
pub(super) fn verify<'a>(
    log: &'a str,
    revision: &str,
    venue: &str,
) -> Result<Vec<&'a str>, &'static str> {
    let mut lines = capture_lines(log);
    let Some((first, terminated)) = lines.find(|(line, _)| is_header(line)) else {
        return Err("no-header");
    };
    if lines.clone().any(|(line, _)| is_header(line)) {
        return Err("multiple-headers");
    }
    if first.contains("***") {
        return Err("masked");
    }
    if header(revision, venue).as_deref() != Some(first) {
        return Err("unexpected-header");
    }
    if !terminated {
        return Err("missing-footer");
    }
    let mut digest = Sha256::new();
    digest.update(first.as_bytes());
    digest.update(b"\n");
    let mut block = vec![first];
    for (line, terminated) in lines {
        if line.contains("***") {
            return Err("masked");
        }
        if !terminated {
            break;
        }
        if let Some(actual) = line.strip_prefix(FOOTER) {
            if digest.finish().to_string() != actual {
                return Err("digest-mismatch");
            }
            if !matches!(
                block.last().copied(),
                Some("decision=qualify" | "decision=reject" | "decision=inconclusive")
            ) {
                return Err("missing-decision");
            }
            block.push(line);
            return Ok(block);
        }
        if !line
            .split_once('=')
            .is_some_and(|(key, value)| valid_record(key, value))
        {
            return Err("interleaved");
        }
        digest.update(line.as_bytes());
        digest.update(b"\n");
        block.push(line);
    }
    Err("missing-footer")
}
