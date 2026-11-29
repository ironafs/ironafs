// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `cargo xtask cell pin`: resolves the required packages' closure in the
//! pinned image against the pinned snapshot, binds every package apt would
//! fetch to the snapshot's signed index, and writes the closure into the
//! pin file as exact versions and the index's SHA-256 digests.

use std::ffi::OsString;
use std::fmt;

use super::Failure;
use super::archive::prepare;
use super::definition::{Arch, Definition, Digest, PackagePin, REQUIRED, hex_bytes};
use super::index::Index;
use super::runtime::{Run, Step, require_success};
use super::state::{RunDir, State};

#[cfg(test)]
mod tests;

/// The hash apt printed for a package: whatever its configuration makes
/// it print. Neither is trusted: a row only looks up its index record,
/// and its hash is compared with that record's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PrintedHash {
    Sha256(Digest),
    Md5([u8; 16]),
}

/// One package apt would fetch, as `--print-uris` printed it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Printed {
    /// The file's path in the archive's pool.
    pub(crate) pool: String,
    pub(crate) name: String,
    pub(crate) version: String,
    /// The package's own architecture, `all` or one the index is for.
    pub(crate) architecture: String,
    pub(crate) size: u64,
    pub(crate) hash: PrintedHash,
}

/// A printed package bound to its record in the signed index: every
/// field but the name, version and architecture that selected it is the
/// record's, and the SHA-256 is never the printed row's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Resolved {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) architecture: String,
    pub(crate) filename: String,
    pub(crate) size: u64,
    pub(crate) sha256: Digest,
}

/// One way a printed package is not bound to exactly one record of the
/// signed index; `file` is the name apt printed for it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum BindError {
    /// apt printed the same package twice.
    DuplicateRow { file: String },
    /// The package is for an architecture other than `all` or the one
    /// being resolved.
    ForeignArchitecture { file: String, architecture: String },
    /// The index lists no record for the package, version and
    /// architecture.
    NoRecord { file: String },
    /// The record's pool file name or size differs from the row's.
    RecordDiffers { file: String, field: &'static str },
    /// The record has no SHA-256.
    MissingSha256 { file: String },
    /// The row's hash differs from the record's, or the record has none of
    /// the row's kind.
    HashDiffers {
        file: String,
        algorithm: &'static str,
    },
    /// An architecture-independent package is not in both architectures'
    /// closures, or not as the same build.
    SharedDiffers { package: String },
}

impl fmt::Display for BindError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateRow { file } => write!(formatter, "apt printed {file} twice"),
            Self::ForeignArchitecture { file, architecture } => write!(
                formatter,
                "{file} is for architecture {architecture}, which is not being resolved"
            ),
            Self::NoRecord { file } => {
                write!(
                    formatter,
                    "the snapshot's signed index has no record for {file}"
                )
            }
            Self::RecordDiffers { file, field } => write!(
                formatter,
                "the {field} apt printed for {file} differs from the signed index's"
            ),
            Self::MissingSha256 { file } => write!(
                formatter,
                "the snapshot's signed index lists no SHA-256 for {file}"
            ),
            Self::HashDiffers { file, algorithm } => write!(
                formatter,
                "the {algorithm} apt printed for {file} differs from the signed index's"
            ),
            Self::SharedDiffers { package } => write!(
                formatter,
                "the architecture-independent package {package} differs between the \
                 architectures' closures"
            ),
        }
    }
}

/// The step that prints the closure's download locations.
const PRINT_URIS: &str = "apt-get print uris";

/// Reads `apt-get --print-uris` output: one line per package,
/// `'<url>' <file> <size> <hash>`, where the hash is `SHA256:<hex>` or
/// `MD5Sum:<hex>`. The URL must lie in the snapshot's pool under
/// `base_url`, with no query, fragment or `.` or `..` segment; the URL and
/// the file name are percent-decoded, and the file name, which gives the
/// package's name, version and architecture
/// (`<name>_<version>_<arch>.deb`, the epoch's colon written `%3a`), must
/// name the pool file.
///
/// # Errors
///
/// Returns [`Failure::UnexpectedOutput`] for any other line.
pub(crate) fn parse_print_uris(text: &str, base_url: &str) -> Result<Vec<Printed>, Failure> {
    text.lines()
        .enumerate()
        .map(|(index, line)| {
            printed(line, base_url).ok_or(Failure::UnexpectedOutput {
                step: PRINT_URIS,
                line: index + 1,
            })
        })
        .collect()
}

fn printed(line: &str, base_url: &str) -> Option<Printed> {
    let (url, rest) = line.strip_prefix('\'')?.split_once("' ")?;
    let tail = url.strip_prefix(base_url)?.strip_prefix('/')?;
    if tail.contains(['?', '#', '@', '\'']) {
        return None;
    }
    let pool = percent_decode(tail)?;
    let pool_ok = pool.starts_with("pool/")
        && !pool
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..");
    if !pool_ok {
        return None;
    }
    let mut fields = rest.split(' ');
    let (Some(file), Some(size), Some(hash), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return None;
    };
    let size = size.parse::<u64>().ok()?;
    let hash = if let Some(hex) = hash.strip_prefix("SHA256:") {
        PrintedHash::Sha256(Digest::parse_hex(hex)?)
    } else {
        PrintedHash::Md5(hex_bytes(hash.strip_prefix("MD5Sum:")?)?)
    };
    let file = percent_decode(file)?;
    let mut parts = file.strip_suffix(".deb")?.split('_');
    let (Some(name), Some(version), Some(architecture), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    let upstream = version.split_once(':').map_or(version, |(_, rest)| rest);
    let pool_file = pool.rsplit('/').next()?;
    if pool_file != format!("{name}_{upstream}_{architecture}.deb") {
        return None;
    }
    Some(Printed {
        pool,
        name: name.to_owned(),
        version: version.to_owned(),
        architecture: architecture.to_owned(),
        size,
        hash,
    })
}

/// Binds each printed package to its record in `index`, the signed index
/// for `arch`: the record is selected by exact name, version and
/// architecture, and must have the printed pool file name and size, a
/// SHA-256, and the printed hash. The resolved size and SHA-256 are the
/// record's. An MD5 only ever rejects: it never selects a record or
/// authenticates a file.
///
/// # Errors
///
/// Returns [`Failure::Bind`] for the first package that is printed twice,
/// is for another architecture, or is not bound.
pub(crate) fn resolve(
    printed: &[Printed],
    index: &Index,
    arch: Arch,
) -> Result<Vec<Resolved>, Failure> {
    let mut resolved = Vec::new();
    for (position, row) in printed.iter().enumerate() {
        let file = format!("{}_{}_{}.deb", row.name, row.version, row.architecture);
        let bind = |error| Failure::Bind(error);
        if printed
            .get(..position)
            .is_some_and(|before| before.iter().any(|other| other.name == row.name))
        {
            return Err(bind(BindError::DuplicateRow { file }));
        }
        if row.architecture != "all" && row.architecture != arch.debian() {
            return Err(bind(BindError::ForeignArchitecture {
                file,
                architecture: row.architecture.clone(),
            }));
        }
        let Some(record) = index.get(&row.name, &row.version, &row.architecture) else {
            return Err(bind(BindError::NoRecord { file }));
        };
        if record.filename != row.pool {
            return Err(bind(BindError::RecordDiffers {
                file,
                field: "pool file name",
            }));
        }
        if record.size != row.size {
            return Err(bind(BindError::RecordDiffers {
                file,
                field: "size",
            }));
        }
        let Some(sha256) = record.sha256 else {
            return Err(bind(BindError::MissingSha256 { file }));
        };
        let (matches, algorithm) = match row.hash {
            PrintedHash::Sha256(printed) => (printed == sha256, "SHA-256"),
            PrintedHash::Md5(printed) => (record.md5 == Some(printed), "MD5"),
        };
        if !matches {
            return Err(bind(BindError::HashDiffers { file, algorithm }));
        }
        resolved.push(Resolved {
            name: row.name.clone(),
            version: row.version.clone(),
            architecture: record.architecture.clone(),
            filename: record.filename.clone(),
            size: record.size,
            sha256,
        });
    }
    Ok(resolved)
}

/// Requires every architecture-independent package to be in each
/// closure, as the same build: `closures` holds each architecture's.
///
/// # Errors
///
/// Returns [`Failure::Bind`] naming the first that is not.
pub(crate) fn check_shared(closures: &[(Arch, Vec<Resolved>)]) -> Result<(), Failure> {
    for (_, closure) in closures {
        for shared in closure
            .iter()
            .filter(|resolved| resolved.architecture == "all")
        {
            let everywhere = closures.iter().all(|(_, other)| other.contains(shared));
            if !everywhere {
                return Err(Failure::Bind(BindError::SharedDiffers {
                    package: shared.name.clone(),
                }));
            }
        }
    }
    Ok(())
}

/// Decodes `%XX` escapes; `None` for a malformed escape or a result that
/// is not UTF-8.
fn percent_decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((first, tail)) = rest.split_first() {
        if *first == b'%' {
            let (escape, tail) = tail.split_at_checked(2)?;
            let escape = std::str::from_utf8(escape).ok()?;
            bytes.push(u8::from_str_radix(escape, 16).ok()?);
            rest = tail;
        } else {
            bytes.push(*first);
            rest = tail;
        }
    }
    String::from_utf8(bytes).ok()
}

/// Resolves, for each architecture, the closure apt would install for the
/// [`REQUIRED`] packages at their pinned versions, in a builder container
/// started from that platform's pinned image with the snapshot as its only,
/// signature-checked source, and binds each package to the snapshot's
/// signed index ([`resolve`]). An architecture-independent package must be
/// in both closures as the same build. Returns the pins sorted by
/// architecture and name. The builders are recorded in `state`; the caller
/// tears them down.
///
/// A foreign architecture's container runs under the engine's emulation.
///
/// # Errors
///
/// Returns the first failed step or check. Output on the print step's
/// error stream is [`Failure::Stderr`], whatever its exit status.
pub(crate) fn pin(
    run: &mut impl Run,
    def: &Definition,
    dir: &RunDir,
    state: &mut State,
) -> Result<Vec<PackagePin>, Failure> {
    let base_url = def.snapshot.url();
    let mut closures = Vec::new();
    for arch in Arch::ALL {
        let container = format!("ironafs-cell-{}-pin-{}", dir.id, arch.debian());
        let index = prepare(run, def, arch, dir, state, &container)?;
        let mut step = Step::new(
            PRINT_URIS,
            [
                "exec",
                &container,
                "apt-get",
                "install",
                "-y",
                "--no-install-recommends",
                "--print-uris",
                "-qq",
            ],
        );
        step.args.extend(
            REQUIRED
                .iter()
                .map(|(name, version)| OsString::from(format!("{name}={version}"))),
        );
        let text = checked_output(run, &step)?;
        let printed = parse_print_uris(&text, &base_url)?;
        closures.push((arch, resolve(&printed, &index, arch)?));
    }
    check_shared(&closures)?;
    let mut packages: Vec<PackagePin> = closures
        .into_iter()
        .flat_map(|(arch, closure)| {
            closure.into_iter().map(move |resolved| PackagePin {
                arch,
                name: resolved.name,
                version: resolved.version,
                sha256: resolved.sha256,
                filename: resolved.filename,
            })
        })
        .collect();
    packages.sort_by(|left, right| (left.arch, &left.name).cmp(&(right.arch, &right.name)));
    Ok(packages)
}

/// Runs `step` and requires it to succeed with nothing on its error stream
/// and UTF-8 on its output; returns the output.
///
/// # Errors
///
/// Returns the failed step, [`Failure::Stderr`] with the first line of
/// any error output, and [`Failure::UnexpectedOutput`] naming the line
/// where output that is not UTF-8 starts.
fn checked_output(run: &mut impl Run, step: &Step) -> Result<String, Failure> {
    let ran = run.run(step)?;
    require_success(step, &ran)?;
    if !ran.stderr.is_empty() {
        let stderr = String::from_utf8_lossy(&ran.stderr);
        return Err(Failure::Stderr {
            step: step.name,
            line: stderr.lines().next().unwrap_or_default().to_owned(),
        });
    }
    String::from_utf8(ran.stdout).map_err(|error| {
        let valid = error.as_bytes().get(..error.utf8_error().valid_up_to());
        Failure::UnexpectedOutput {
            step: step.name,
            line: valid.map_or(1, |valid| valid.split(|byte| *byte == b'\n').count()),
        }
    })
}

/// Writes `packages` into the pin file `text`: every `package` line is
/// replaced by the new ones, sorted, at the place of the first, or at the
/// end if there was none. Every other line is kept as it was. The same
/// inputs give the same bytes.
///
/// An architecture-independent build pinned alike for every architecture
/// is written once, as `all`; the pin file's reader expands it again.
pub(crate) fn render(text: &str, packages: &[PackagePin]) -> String {
    let shared = |pin: &PackagePin| {
        pin.filename.ends_with("_all.deb")
            && Arch::ALL.iter().all(|arch| {
                packages.iter().any(|other| {
                    other.arch == *arch
                        && other.name == pin.name
                        && other.version == pin.version
                        && other.sha256 == pin.sha256
                        && other.filename == pin.filename
                })
            })
    };
    let mut sorted: Vec<(&str, &PackagePin)> = packages
        .iter()
        .filter_map(|pin| {
            if !shared(pin) {
                Some((pin.arch.debian(), pin))
            } else if Some(&pin.arch) == Arch::ALL.first() {
                Some(("all", pin))
            } else {
                None
            }
        })
        .collect();
    sorted.sort_by(|left, right| (left.0, &left.1.name).cmp(&(right.0, &right.1.name)));
    let lines = sorted.iter().fold(String::new(), |text, (arch, pin)| {
        text + &format!(
            "package {arch} {} {} {} {}\n",
            pin.name, pin.version, pin.sha256, pin.filename
        )
    });
    let mut rendered = String::new();
    let mut placed = false;
    for line in text.lines() {
        if line.split_ascii_whitespace().next() == Some("package") {
            if !placed {
                rendered.push_str(&lines);
                placed = true;
            }
        } else {
            rendered.push_str(line);
            rendered.push('\n');
        }
    }
    if !placed {
        rendered.push_str(&lines);
    }
    rendered
}
