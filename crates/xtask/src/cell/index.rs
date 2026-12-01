// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The snapshot's signed index, read in code: the signers `sqv` reports
//! for the release file, the release text it verified, the `Packages`
//! index whose size and SHA-256 that text lists, and the index records a
//! package is looked up in.
//!
//! Nothing here trusts apt's exit status: the release text is the bytes
//! `sqv` verified against the image's archive keyring, and a `Packages`
//! index is used only after its size and SHA-256 match that text.

use std::collections::BTreeMap;
use std::fmt;

use super::definition::{Digest, hex_bytes};
use super::runtime::utf8_error_line;

#[cfg(test)]
pub(super) mod tests;

/// One way the signed index does not authenticate what was asked of it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum IndexError {
    /// `sqv` reported no signer, or a line that is not a fingerprint.
    NoSigner,
    /// The verified release text has a line that is not a field, or a
    /// malformed hash entry; the 1-based line.
    ReleaseMalformed { line: usize },
    /// The verified release is not the one the pins name.
    ReleaseNotPinned { expected: Digest, found: Digest },
    /// The release lists an index larger than the cell reads.
    TooLarge { path: String, size: u64, limit: u64 },
    /// The release is for another suite than the one pinned.
    WrongSuite {
        expected: String,
        found: Option<String>,
    },
    /// The release's `SHA256:` list has no entry, or more than one, for
    /// the index file.
    ReleaseEntry { path: String, count: usize },
    /// The index file apt wrote differs in size or SHA-256 from the
    /// release's entry for it.
    IndexMismatch {
        path: String,
        expected: (u64, Digest),
        found: (u64, Digest),
    },
    /// The `Packages` index has a malformed record; the 1-based line of
    /// the record or field.
    PackagesMalformed { line: usize },
    /// Two records name the same package, version and architecture.
    DuplicateRecord {
        package: String,
        version: String,
        architecture: String,
    },
}

impl fmt::Display for IndexError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSigner => write!(
                formatter,
                "sqv printed no signer of the snapshot's release file, or a line that is not a \
                 signer's fingerprint"
            ),
            Self::ReleaseMalformed { line } => {
                write!(
                    formatter,
                    "the verified release text is malformed at line {line}"
                )
            }
            Self::ReleaseNotPinned { expected, found } => write!(
                formatter,
                "the snapshot's verified release has SHA-256 {found}, but {expected} is pinned"
            ),
            Self::TooLarge { path, size, limit } => write!(
                formatter,
                "the signed release lists {path} as {size} bytes, more than the {limit} the \
                 cell reads"
            ),
            Self::WrongSuite { expected, found } => match found {
                Some(found) => write!(
                    formatter,
                    "the snapshot's release is for {found}, not {expected}"
                ),
                None => write!(formatter, "the snapshot's release names no suite"),
            },
            Self::ReleaseEntry { path, count } => write!(
                formatter,
                "the signed release lists {count} SHA-256 entries for {path}, not one"
            ),
            Self::IndexMismatch {
                path,
                expected,
                found,
            } => write!(
                formatter,
                "{path} is {} bytes with SHA-256 {}, but the signed release lists {} bytes \
                 with SHA-256 {}",
                found.0, found.1, expected.0, expected.1
            ),
            Self::PackagesMalformed { line } => {
                write!(formatter, "the package index is malformed at line {line}")
            }
            Self::DuplicateRecord {
                package,
                version,
                architecture,
            } => write!(
                formatter,
                "the package index lists {package} {version} {architecture} twice"
            ),
        }
    }
}

/// One package's record in a `Packages` index: the fields a package is
/// bound and checked by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Record {
    pub(crate) package: String,
    pub(crate) version: String,
    /// `all`, or the one architecture the index is for.
    pub(crate) architecture: String,
    /// The file's path in the archive's pool.
    pub(crate) filename: String,
    pub(crate) size: u64,
    /// Absent only if the index lists no SHA-256 for the package, which
    /// nothing then accepts.
    pub(crate) sha256: Option<Digest>,
    /// A cross-check only: it never selects a record or authenticates a
    /// file.
    pub(crate) md5: Option<[u8; 16]>,
}

/// Why the index holds no record of a pool file ([`Index::pool_file`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unbound {
    /// No record for the package, version and architecture.
    NoRecord,
    /// The record for them has another pool file name.
    OtherPoolFile,
}

/// A `Packages` index, verified against the signed release before it was
/// read, keyed by package, version and architecture.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Index {
    records: BTreeMap<(String, String, String), Record>,
}

/// The key a record is held and looked up by in an [`Index`]: its
/// package, version and architecture. [`Index::get`] and the reader that
/// fills the index both build it here, so a record is found by exactly
/// the fields it was stored under.
fn record_key(package: &str, version: &str, architecture: &str) -> (String, String, String) {
    (
        package.to_owned(),
        version.to_owned(),
        architecture.to_owned(),
    )
}

impl Index {
    /// The record for exactly this package, version and architecture.
    pub(crate) fn get(&self, package: &str, version: &str, architecture: &str) -> Option<&Record> {
        self.records
            .get(&record_key(package, version, architecture))
    }

    /// The record for exactly this package, version and architecture,
    /// whose pool file name is `filename`. Every caller that binds a pin
    /// or a printed row to the index looks it up here, then applies its
    /// own size and digest checks to the record.
    ///
    /// # Errors
    ///
    /// Returns [`Unbound::NoRecord`] if the index has no record for the
    /// package, version and architecture, and [`Unbound::OtherPoolFile`]
    /// if it has one with another pool file name.
    pub(crate) fn pool_file(
        &self,
        package: &str,
        version: &str,
        architecture: &str,
        filename: &str,
    ) -> Result<&Record, Unbound> {
        let record = self
            .get(package, version, architecture)
            .ok_or(Unbound::NoRecord)?;
        if record.filename == filename {
            Ok(record)
        } else {
            Err(Unbound::OtherPoolFile)
        }
    }
}

/// Reads the signers `sqv` printed on its standard output, one `OpenPGP`
/// fingerprint of 40 uppercase hexadecimal digits per line.
///
/// # Errors
///
/// Returns [`IndexError::NoSigner`] for no line, or for any line that is
/// not a fingerprint.
pub(crate) fn signers(stdout: &[u8]) -> Result<Vec<String>, IndexError> {
    let text = std::str::from_utf8(stdout).map_err(|_| IndexError::NoSigner)?;
    let signers: Vec<String> = text
        .lines()
        .map(|line| {
            let fingerprint = line.len() == 40
                && line
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'A'..=b'F').contains(&byte));
            fingerprint
                .then(|| line.to_owned())
                .ok_or(IndexError::NoSigner)
        })
        .collect::<Result<_, _>>()?;
    if signers.is_empty() {
        return Err(IndexError::NoSigner);
    }
    Ok(signers)
}

/// Reads, from the release text `sqv` verified, the size and SHA-256 its
/// `SHA256:` list gives for `path` (such as `main/binary-arm64/Packages`),
/// after checking that its `Codename` or `Suite` is `suite`.
///
/// # Errors
///
/// Returns [`IndexError::ReleaseMalformed`] naming the line where text that
/// is not UTF-8 starts, a line that is not a field or a well-formed hash
/// entry, a continuation line before the first field, or a `SHA256:` field
/// with a value on its own line, whose entries belong on the lines after
/// it,
/// [`IndexError::WrongSuite`] for another suite, and
/// [`IndexError::ReleaseEntry`] unless exactly one entry names `path`.
pub(crate) fn release_entry(
    text: &[u8],
    suite: &str,
    path: &str,
) -> Result<(u64, Digest), IndexError> {
    let text = std::str::from_utf8(text).map_err(|error| IndexError::ReleaseMalformed {
        line: utf8_error_line(text, error),
    })?;
    let mut names = Vec::new();
    let mut entries = Vec::new();
    let mut in_sha256 = false;
    let mut field_read = false;
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        // A line starting with a space or tab continues the field before
        // it, as in `parse_packages`.
        if let Some(entry) = line.strip_prefix([' ', '\t']) {
            if !field_read {
                return Err(IndexError::ReleaseMalformed { line: number });
            }
            if in_sha256 {
                let parsed =
                    hash_entry(entry).ok_or(IndexError::ReleaseMalformed { line: number })?;
                entries.push(parsed);
            }
            continue;
        }
        let (name, value) = line
            .split_once(':')
            .filter(|(name, _)| is_field_name(name.as_bytes()))
            .ok_or(IndexError::ReleaseMalformed { line: number })?;
        let value = value.trim();
        field_read = true;
        in_sha256 = name.eq_ignore_ascii_case("SHA256");
        if in_sha256 && !value.is_empty() {
            return Err(IndexError::ReleaseMalformed { line: number });
        }
        if name.eq_ignore_ascii_case("Codename") || name.eq_ignore_ascii_case("Suite") {
            names.push(value.to_owned());
        }
    }
    if !names.iter().any(|name| name == suite) {
        return Err(IndexError::WrongSuite {
            expected: suite.to_owned(),
            found: names.into_iter().next(),
        });
    }
    let matching: Vec<(u64, Digest)> = entries
        .into_iter()
        .filter(|(_, _, listed)| *listed == path)
        .map(|(size, digest, _)| (size, digest))
        .collect();
    match matching.as_slice() {
        [entry] => Ok(*entry),
        _ => Err(IndexError::ReleaseEntry {
            path: path.to_owned(),
            count: matching.len(),
        }),
    }
}

/// Reads one ` <sha256> <size> <path>` entry of a release's hash list.
fn hash_entry(entry: &str) -> Option<(u64, Digest, &str)> {
    let mut fields = entry.split_ascii_whitespace();
    let (Some(digest), Some(size), Some(path), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return None;
    };
    Some((size.parse().ok()?, Digest::parse_hex(digest)?, path))
}

/// Whether `name` is a deb822 field name: printable ASCII other than a
/// colon or space, not starting with `#` or `-`.
fn is_field_name(name: &[u8]) -> bool {
    name.first()
        .is_some_and(|first| *first != b'#' && *first != b'-')
        && name
            .iter()
            .all(|byte| byte.is_ascii_graphic() && *byte != b':')
}

/// The fields a record is read for.
#[derive(Default)]
struct Fields {
    package: Option<String>,
    version: Option<String>,
    architecture: Option<String>,
    filename: Option<String>,
    size: Option<String>,
    sha256: Option<String>,
    md5: Option<String>,
}

impl Fields {
    /// The slot for field `name`, if the record is read for it.
    fn slot(&mut self, name: &[u8]) -> Option<&mut Option<String>> {
        let name = std::str::from_utf8(name).ok()?;
        [
            ("Package", &mut self.package),
            ("Version", &mut self.version),
            ("Architecture", &mut self.architecture),
            ("Filename", &mut self.filename),
            ("Size", &mut self.size),
            ("SHA256", &mut self.sha256),
            ("MD5sum", &mut self.md5),
        ]
        .into_iter()
        .find(|(field, _)| field.eq_ignore_ascii_case(name))
        .map(|(_, slot)| slot)
    }

    /// The record, if every required field is present and well formed.
    fn record(self) -> Option<Record> {
        let md5 = match self.md5 {
            Some(md5) => Some(hex_bytes(&md5)?),
            None => None,
        };
        let sha256 = match self.sha256 {
            Some(sha256) => Some(Digest::parse_hex(&sha256)?),
            None => None,
        };
        Some(Record {
            package: self.package?,
            version: self.version?,
            architecture: self.architecture?,
            filename: self.filename?,
            size: self.size?.parse().ok()?,
            sha256,
            md5,
        })
    }
}

/// Parses a `Packages` index, already checked against the signed release.
///
/// Records are separated by empty lines. A field line is `<name>: <value>`
/// and a line starting with a space or tab continues the field before it;
/// a record cannot start with one.
/// Field names are matched without regard to case. Only the fields
/// [`Record`] holds are read; each of those must appear at most once in a
/// record, on one line, as one word.
///
/// # Errors
///
/// Returns [`IndexError::PackagesMalformed`] naming the line of a field
/// that is not well formed, of a continuation line with no field before it
/// in its record, or of a record missing a required field or
/// holding a malformed one, and [`IndexError::DuplicateRecord`] for a
/// package, version and architecture listed twice.
pub(crate) fn parse_packages(bytes: &[u8]) -> Result<Index, IndexError> {
    let mut index = Index::default();
    let mut fields = Fields::default();
    let mut start = None;
    // Whether the last field line read was one of the record's own, which
    // may not continue, and whether the record has a field line yet.
    let mut held = false;
    let mut field_read = false;
    for (offset, line) in bytes.split(|byte| *byte == b'\n').enumerate() {
        let number = offset + 1;
        if line.is_empty() {
            if let Some(first) = start.take() {
                finish_record(&mut index, std::mem::take(&mut fields), first)?;
            }
            held = false;
            field_read = false;
            continue;
        }
        start.get_or_insert(number);
        if line
            .first()
            .is_some_and(|byte| *byte == b' ' || *byte == b'\t')
        {
            if held || !field_read {
                return Err(IndexError::PackagesMalformed { line: number });
            }
            continue;
        }
        let malformed = IndexError::PackagesMalformed { line: number };
        let colon = line
            .iter()
            .position(|byte| *byte == b':')
            .ok_or(IndexError::PackagesMalformed { line: number })?;
        let (name, rest) = line.split_at(colon);
        if !is_field_name(name) {
            return Err(malformed);
        }
        held = false;
        field_read = true;
        if let Some(slot) = fields.slot(name) {
            let value = rest
                .get(1..)
                .and_then(|value| std::str::from_utf8(value).ok())
                .map(|value| value.trim_matches([' ', '\t']))
                .filter(|value| !value.is_empty() && !value.contains(char::is_whitespace))
                .ok_or(IndexError::PackagesMalformed { line: number })?;
            if slot.is_some() {
                return Err(malformed);
            }
            *slot = Some(value.to_owned());
            held = true;
        }
    }
    if let Some(first) = start {
        finish_record(&mut index, fields, first)?;
    }
    Ok(index)
}

fn finish_record(index: &mut Index, fields: Fields, line: usize) -> Result<(), IndexError> {
    let record = fields
        .record()
        .ok_or(IndexError::PackagesMalformed { line })?;
    let key = record_key(&record.package, &record.version, &record.architecture);
    if index.records.contains_key(&key) {
        return Err(IndexError::DuplicateRecord {
            package: key.0,
            version: key.1,
            architecture: key.2,
        });
    }
    index.records.insert(key, record);
    Ok(())
}
