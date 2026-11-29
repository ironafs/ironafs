// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The verified install: the pinned packages fetched from the snapshot
//! through the signature-checked archive, checked against their pinned
//! hashes, the sizes the signed index lists, and their pinned versions,
//! installed offline, and committed to a run-local image.

use std::ffi::OsString;
use std::fmt;

use super::Failure;
use super::archive::{CELL_SOURCES, MEASURE, Measured, parse_measured, prepare};
use super::ca;
use super::definition::{Arch, Definition, Digest, PackagePin};
use super::index::Index;
use super::runtime::{Run, Step, run_step};
use super::state::{Object, RunDir, State};

#[cfg(test)]
mod tests;

/// One way the installed bytes or versions differ from the pins.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum InstallViolation {
    HashMismatch {
        file: String,
        expected: Digest,
        found: Digest,
    },
    SizeMismatch {
        file: String,
        expected: u64,
        found: u64,
    },
    NotDownloaded {
        file: String,
    },
    /// The signed index lists no record for the pin, or one with another
    /// pool file name or SHA-256.
    NotInIndex {
        file: String,
    },
    /// Something that can fetch, or the run-local trust data, is still in
    /// the builder after the sources were removed.
    LeftBehind {
        path: String,
    },
    Unexpected {
        file: String,
    },
    VersionMismatch {
        package: String,
        expected: String,
        found: String,
    },
    NotInstalled {
        package: String,
    },
    Unpinned {
        package: String,
        version: String,
    },
}

impl fmt::Display for InstallViolation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HashMismatch {
                file,
                expected,
                found,
            } => write!(
                formatter,
                "{file} has SHA-256 {found}, but {expected} is pinned"
            ),
            Self::SizeMismatch {
                file,
                expected,
                found,
            } => write!(
                formatter,
                "{file} is {found} bytes, but the signed index lists {expected}"
            ),
            Self::NotDownloaded { file } => write!(formatter, "{file} was not downloaded"),
            Self::NotInIndex { file } => write!(
                formatter,
                "the snapshot's signed index does not list {file} as pinned"
            ),
            Self::LeftBehind { path } => write!(
                formatter,
                "{path} is still in the builder after the sources were removed"
            ),
            Self::Unexpected { file } => {
                write!(formatter, "{file} was downloaded but is not pinned")
            }
            Self::VersionMismatch {
                package,
                expected,
                found,
            } => write!(
                formatter,
                "{package} {found} is installed, but {expected} is pinned"
            ),
            Self::NotInstalled { package } => write!(formatter, "{package} is not installed"),
            Self::Unpinned { package, version } => {
                write!(
                    formatter,
                    "{package} {version} was installed but is not pinned"
                )
            }
        }
    }
}

/// Downloads the packages named as `name=version` arguments, after the
/// apt options that are the arguments before them.
pub(super) const DOWNLOAD: &str = "set -eu
mkdir -p /var/cache/cell
chown _apt /var/cache/cell
cd /var/cache/cell
apt-get download \"$@\"
";

/// The downloaded packages, as [`MEASURE`]'s arguments.
const PACKAGES: &str = "set -- /var/cache/cell/*.deb\n";

/// Removes the apt lists and the paths given as arguments: the apt
/// source and the run-local trust data, so nothing after the hash check
/// can fetch and nothing of the bootstrap reaches the image. Then prints
/// each of them, and each list, that is still there.
pub(super) const REMOVE_SOURCES: &str = "set -eu
rm -rf /var/lib/apt/lists/*
for path in \"$@\"; do
    rm -rf -- \"$path\"
done
for path in \"$@\" /var/lib/apt/lists/*; do
    if [ -e \"$path\" ] || [ -L \"$path\" ]; then
        printf '%s\\n' \"$path\"
    fi
done
";

/// Installs the checked packages offline: a package missing from the
/// closure fails here.
pub(super) const INSTALL: &str = "set -eu
dpkg -i /var/cache/cell/*.deb
rm -rf /var/cache/cell
";

/// The `dpkg-query` format: one `<package> <version>` line per package.
const QUERY_FORMAT: &str = "${Package} ${Version}\\n";

/// Reads `dpkg-query` output in [`QUERY_FORMAT`].
///
/// # Errors
///
/// Returns [`Failure::UnexpectedOutput`] for a line that is not a package
/// and a version.
pub(crate) fn parse_dpkg_query(text: &str) -> Result<Vec<(String, String)>, Failure> {
    text.lines()
        .enumerate()
        .map(|(index, line)| {
            line.split_once(' ')
                .filter(|(package, version)| {
                    !package.is_empty() && !version.is_empty() && !version.contains(' ')
                })
                .map(|(package, version)| (package.to_owned(), version.to_owned()))
                .ok_or(Failure::UnexpectedOutput {
                    step: "dpkg-query",
                    line: index + 1,
                })
        })
        .collect()
}

/// Looks each pin up in the signed index, by its name, version and the
/// architecture its pool file name carries, and returns it with the size
/// the index lists.
///
/// # Errors
///
/// Returns [`InstallViolation::NotInIndex`] for every pin the index does
/// not list with its pool file name and SHA-256.
pub(crate) fn sizes<'pin>(
    pins: &[&'pin PackagePin],
    index: &Index,
) -> Result<Vec<(&'pin PackagePin, u64)>, Vec<InstallViolation>> {
    let mut sized = Vec::new();
    let mut violations = Vec::new();
    for pin in pins {
        match index.get(&pin.name, &pin.version, pin.deb_arch()) {
            Some(record)
                if record.filename == pin.filename && record.sha256 == Some(pin.sha256) =>
            {
                sized.push((*pin, record.size));
            }
            _ => violations.push(InstallViolation::NotInIndex {
                file: pin.local_file(),
            }),
        }
    }
    if violations.is_empty() {
        Ok(sized)
    } else {
        Err(violations)
    }
}

/// Compares the downloaded files with the pins: every pinned file must be
/// present with its pinned digest and the size the signed index lists,
/// and nothing else may be.
pub(crate) fn compare_downloads(
    expected: &[(&PackagePin, u64)],
    measured: &[Measured],
) -> Vec<InstallViolation> {
    let mut violations = Vec::new();
    for (pin, size) in expected {
        let file = pin.local_file();
        match measured.iter().find(|measured| measured.file == file) {
            None => violations.push(InstallViolation::NotDownloaded { file }),
            Some(found) if found.sha256 != pin.sha256 => {
                violations.push(InstallViolation::HashMismatch {
                    file,
                    expected: pin.sha256,
                    found: found.sha256,
                });
            }
            Some(found) if found.size != *size => {
                violations.push(InstallViolation::SizeMismatch {
                    file,
                    expected: *size,
                    found: found.size,
                });
            }
            Some(_) => {}
        }
    }
    for measured in measured {
        if !expected
            .iter()
            .any(|(pin, _)| pin.local_file() == measured.file)
        {
            violations.push(InstallViolation::Unexpected {
                file: measured.file.clone(),
            });
        }
    }
    violations
}

/// Compares the packages installed with the pins: every pin is installed
/// at its version, and every package new or changed since `base` is
/// pinned.
pub(crate) fn compare_installed(
    pins: &[&PackagePin],
    base: &[(String, String)],
    after: &[(String, String)],
) -> Vec<InstallViolation> {
    let mut violations = Vec::new();
    for pin in pins {
        match after.iter().find(|(package, _)| *package == pin.name) {
            None => violations.push(InstallViolation::NotInstalled {
                package: pin.name.clone(),
            }),
            Some((_, found)) if *found != pin.version => {
                violations.push(InstallViolation::VersionMismatch {
                    package: pin.name.clone(),
                    expected: pin.version.clone(),
                    found: found.clone(),
                });
            }
            Some(_) => {}
        }
    }
    for (package, version) in after {
        let unchanged = base
            .iter()
            .any(|entry| entry.0 == *package && entry.1 == *version);
        if !unchanged && !pins.iter().any(|pin| pin.name == *package) {
            violations.push(InstallViolation::Unpinned {
                package: package.clone(),
                version: version.clone(),
            });
        }
    }
    violations
}

/// Installs `arch`'s pins into a builder container and commits it as the
/// image `ironafs-cell:<run id>`, which it returns.
///
/// [`prepare`] returns the snapshot's signed index, verified in code, and
/// every pin must be listed in it. The packages are downloaded through
/// apt, over the run-local CA bundle; then their sizes and SHA-256
/// digests, taken from the bytes `dpkg` will install, are compared with
/// the index's sizes and the pins. Only then are the sources, the lists
/// and the run-local trust data removed, and checked gone, and the
/// packages installed offline. The installed versions are compared with
/// the pins before the image is committed. Every container and image is
/// recorded in `state` before it is created.
///
/// # Errors
///
/// Returns [`Failure::Install`] listing every index, size, hash, removal
/// or version violation, and the first failed step or check otherwise.
pub(crate) fn install(
    run: &mut impl Run,
    def: &Definition,
    arch: Arch,
    dir: &RunDir,
    state: &mut State,
) -> Result<String, Failure> {
    let container = format!("ironafs-cell-{}-builder", dir.id);
    let pins: Vec<&PackagePin> = def.packages.iter().filter(|pin| pin.arch == arch).collect();
    let index = prepare(run, def, arch, dir, state, &container)?;
    let expected = sizes(&pins, &index).map_err(Failure::Install)?;
    let query = [
        "exec",
        container.as_str(),
        "dpkg-query",
        "-W",
        "-f",
        QUERY_FORMAT,
    ];
    let base = parse_dpkg_query(&run_step(run, &Step::new("list base packages", query))?)?;

    let mut download = Step::new(
        "apt-get download",
        ["exec", &container, "sh", "-c", DOWNLOAD, "sh"],
    );
    download
        .args
        .extend(ca::apt_options(def).into_iter().map(OsString::from));
    download.args.extend(
        pins.iter()
            .map(|pin| OsString::from(format!("{}={}", pin.name, pin.version))),
    );
    run_step(run, &download)?;
    let script = format!("{PACKAGES}{MEASURE}");
    let measured = parse_measured(
        "measure packages",
        &run_step(
            run,
            &Step::new(
                "measure packages",
                ["exec", &container, "sh", "-c", &script],
            ),
        )?,
    )?;
    let violations = compare_downloads(&expected, &measured);
    if !violations.is_empty() {
        return Err(Failure::Install(violations));
    }

    let left = run_step(
        run,
        &Step::new(
            "remove sources",
            [
                "exec",
                &container,
                "sh",
                "-c",
                REMOVE_SOURCES,
                "sh",
                CELL_SOURCES,
                ca::TRUST_DIR,
                ca::DOWNLOADS,
                ca::STAGE,
            ],
        ),
    )?;
    if !left.is_empty() {
        return Err(Failure::Install(
            left.lines()
                .map(|path| InstallViolation::LeftBehind {
                    path: path.to_owned(),
                })
                .collect(),
        ));
    }
    run_step(
        run,
        &Step::new("dpkg -i", ["exec", &container, "sh", "-c", INSTALL]),
    )?;
    let after = parse_dpkg_query(&run_step(
        run,
        &Step::new("list installed packages", query),
    )?)?;
    let violations = compare_installed(&pins, &base, &after);
    if !violations.is_empty() {
        return Err(Failure::Install(violations));
    }

    let image = format!("ironafs-cell:{}", dir.id);
    state.record(dir, Object::Image(image.clone()))?;
    run_step(
        run,
        &Step::new("commit image", ["commit", &container, &image]),
    )?;
    Ok(image)
}
