// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The run-local CA bundle APT trusts for the snapshot's host, built from
//! the pinned `ca-certificates` package in the builder container.
//!
//! The pinned image ships no CA data, so APT cannot check the snapshot
//! host's certificate until the bundle exists. The package is fetched once
//! without that check, and nothing it holds is used until its size and
//! SHA-256 match the cell's own pin, which does not come from the index of
//! the snapshot being fetched: the transport carries no trust. The bundle
//! is then exactly the pinned certificate files, concatenated in the
//! pinned order, checked against the pinned digest. The package is never
//! installed and `update-ca-certificates` never runs. The bundle is given
//! to APT for the snapshot's host only.
//!
//! Once the signed index is read, [`check_index`] also requires the
//! snapshot to list the pinned package, so the bundle comes from the same
//! signed snapshot as every other package.

use std::fmt;

use super::Failure;
use super::archive::{self, check_apt, fresh_download_dir, measure_one, measure_staged};
use super::definition::{CaPin, Definition, Digest};
use super::index::Index;
use super::runtime::{Run, Step, run_step};

#[cfg(test)]
mod tests;

// The CA paths as literals, each written once, here: the constants below
// and the scripts' text are both built from them, with `concat!`.
macro_rules! trust_dir {
    () => {
        "/run/ironafs-cell-trust"
    };
}
macro_rules! bundle {
    () => {
        concat!(trust_dir!(), "/ca.pem")
    };
}
macro_rules! downloads {
    () => {
        "/var/cache/ironafs-cell-ca"
    };
}
macro_rules! stage {
    () => {
        "/run/ironafs-cell-ca"
    };
}
macro_rules! package_file {
    () => {
        "ca.deb"
    };
}
macro_rules! member_prefix {
    () => {
        "./usr/share/ca-certificates/"
    };
}

/// The run-local directory, root-owned and readable by apt's `_apt` user,
/// that holds the bundle.
pub(crate) const TRUST_DIR: &str = trust_dir!();

/// The bundle given to APT.
pub(crate) const BUNDLE: &str = bundle!();

/// Where the CA package is downloaded, writable by `_apt`: nothing is read
/// from it but the copy into [`STAGE`].
pub(crate) const DOWNLOADS: &str = downloads!();

/// The private, root-owned copy of the download, which everything after
/// the download reads.
pub(crate) const STAGE: &str = stage!();

/// The staged CA package's name, the one file its directory may hold.
const PACKAGE_FILE: &str = package_file!();

/// The package's directory of certificate files, as `tar` lists it.
const MEMBER_PREFIX: &str = member_prefix!();

/// Downloads the CA package, `sh <script> <host> <url> <sha256> <size>`,
/// with peer and host verification off for the snapshot's host only,
/// because the bundle that would verify it is built from this package. No
/// file the download writes may grow past the pinned size.
pub(super) const FETCH: &str = concat!(
    "set -eu
host=$1
url=$2
sha256=$3
size=$4
",
    fresh_download_dir!(downloads),
    "prlimit --fsize=\"$size\" /usr/lib/apt/apt-helper \\
    -o \"Acquire::https::$host::Verify-Peer=false\" \\
    -o \"Acquire::https::$host::Verify-Host=false\" \\
    download-file \"$url\" ",
    downloads!(),
    "/",
    package_file!(),
    " \"SHA256:$sha256\"
"
);

/// Lists the package's file system members in `tar`'s escape quoting.
pub(super) const LIST: &str = concat!(
    "set -eu
set -o pipefail
dpkg-deb --fsys-tarfile ",
    stage!(),
    "/",
    package_file!(),
    " | tar -t --quoting-style=escape -f -
"
);

/// Writes the bundle: each member named as an argument, in argument
/// order, into a fresh root-owned directory, mode 0644. A member missing
/// from the package stops the script.
pub(super) const BUILD: &str = concat!(
    "set -eu
set -o pipefail
umask 022
rm -rf ",
    trust_dir!(),
    "
mkdir -m 0755 ",
    trust_dir!(),
    "
for member in \"$@\"; do
    dpkg-deb --fsys-tarfile ",
    stage!(),
    "/",
    package_file!(),
    " |
        tar -x -O -f - -- \"",
    member_prefix!(),
    "$member\"
done > ",
    bundle!(),
    "
chmod 0644 ",
    bundle!(),
    "
"
);

/// The name of the step that runs [`FETCH`].
const FETCH_STEP: &str = "fetch ca package";

/// One way the CA data differs from the cell's pin.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CaError {
    /// The downloaded package's size and SHA-256 differ from the pin.
    Package {
        expected: (u64, Digest),
        found: (u64, Digest),
    },
    /// The package's certificate files differ from the pinned ones.
    Members {
        missing: Vec<String>,
        extra: Vec<String>,
    },
    /// The private copy of the download holds no file, or files other than
    /// the package alone; every staged file listed.
    Staged { files: Vec<String> },
    /// The bundle's SHA-256 differs from the pin.
    Bundle { expected: Digest, found: Digest },
    /// The snapshot's signed index does not list the pinned package with
    /// its pinned pool file name, size and SHA-256.
    NotInIndex,
}

impl fmt::Display for CaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Package { expected, found } => write!(
                formatter,
                "the CA package is {} bytes with SHA-256 {}, but {} bytes with SHA-256 {} is \
                 pinned",
                found.0, found.1, expected.0, expected.1
            ),
            Self::Members { missing, extra } => write!(
                formatter,
                "the CA package's certificate files differ from the pins: missing {missing:?}, \
                 not pinned {extra:?}"
            ),
            Self::Staged { files } if files.is_empty() => write!(
                formatter,
                "the private copy of the CA download holds no file"
            ),
            Self::Staged { files } => write!(
                formatter,
                "the private copy of the CA download holds {files:?}, not the one file \
                 {PACKAGE_FILE}"
            ),
            Self::Bundle { expected, found } => write!(
                formatter,
                "the CA bundle has SHA-256 {found}, but {expected} is pinned"
            ),
            Self::NotInIndex => write!(
                formatter,
                "the snapshot's signed index does not list the pinned CA package"
            ),
        }
    }
}

/// The certificate files a package listing names: the entries under
/// [`MEMBER_PREFIX`], without it, other than directories.
pub(crate) fn listed_members(listing: &str) -> Vec<String> {
    listing
        .lines()
        .filter_map(|line| line.strip_prefix(MEMBER_PREFIX))
        .filter(|member| !member.is_empty() && !member.ends_with('/'))
        .map(str::to_owned)
        .collect()
}

/// Compares the listed certificate files with the pinned ones: each
/// pinned file must be listed once, and nothing else.
///
/// # Errors
///
/// Returns [`CaError::Members`] naming every missing and every unpinned
/// or repeated file.
pub(crate) fn compare_members(pin: &CaPin, listed: &[String]) -> Result<(), CaError> {
    let missing: Vec<String> = pin
        .members
        .iter()
        .filter(|member| !listed.contains(member))
        .cloned()
        .collect();
    let mut extra = Vec::new();
    for (index, member) in listed.iter().enumerate() {
        let repeated = listed
            .get(..index)
            .is_some_and(|before| before.contains(member));
        if repeated || !pin.members.contains(member) {
            extra.push(member.clone());
        }
    }
    if missing.is_empty() && extra.is_empty() {
        Ok(())
    } else {
        Err(CaError::Members { missing, extra })
    }
}

/// Requires the snapshot's signed index to list the pinned CA package, as
/// an architecture-independent package, with its pinned pool file name,
/// size and SHA-256.
///
/// # Errors
///
/// Returns [`CaError::NotInIndex`] otherwise.
pub(crate) fn check_index(pin: &CaPin, index: &Index) -> Result<(), CaError> {
    match index.pool_file(&pin.name, &pin.version, "all", &pin.filename) {
        Ok(record) if record.size == pin.size && record.sha256 == Some(pin.sha256) => Ok(()),
        _ => Err(CaError::NotInIndex),
    }
}

/// The apt options that give the bundle to APT for the snapshot's host
/// only, with peer and host verification on.
pub(crate) fn apt_options(def: &Definition) -> Vec<String> {
    let host = def.snapshot.host();
    [
        format!("Acquire::https::{host}::CaInfo={BUNDLE}"),
        format!("Acquire::https::{host}::Verify-Peer=true"),
        format!("Acquire::https::{host}::Verify-Host=true"),
    ]
    .into_iter()
    .flat_map(|option| ["-o".to_owned(), option])
    .collect()
}

/// Builds the bundle in `container`: downloads the pinned CA package from
/// the snapshot, no larger than its pinned size, copies it into a private
/// directory ([`archive::stage`]), requires the copy to be the package
/// alone and checks its size and SHA-256 before anything reads it, checks its certificate files against the
/// pins, concatenates them, and checks the bundle's SHA-256.
///
/// # Errors
///
/// Returns [`Failure::NotRegular`] for a download that is a link or not a
/// regular file, [`Failure::Ca`] for a package, file list or bundle that
/// differs from the pins, and the first failed step otherwise.
pub(crate) fn build(run: &mut impl Run, def: &Definition, container: &str) -> Result<(), Failure> {
    let pin = &def.ca;
    let url = format!("{}/{}", def.snapshot.url(), pin.filename);
    let host = def.snapshot.host();
    let sha256 = pin.sha256.to_string();
    let size = pin.size.to_string();
    let ran = run.run(&Step::new(
        FETCH_STEP,
        [
            "exec", container, "sh", "-c", FETCH, "sh", host, &url, &sha256, &size,
        ],
    ))?;
    check_apt(FETCH_STEP, &ran)?;
    archive::stage(run, "stage ca package", container, DOWNLOADS, STAGE)?;
    let staged = measure_staged(run, "measure ca package", container, STAGE)?;
    let package = match staged.as_slice() {
        [package] if package.file == PACKAGE_FILE => package,
        _ => {
            return Err(Failure::Ca(CaError::Staged {
                files: staged.into_iter().map(|measured| measured.file).collect(),
            }));
        }
    };
    if (package.size, package.sha256) != (pin.size, pin.sha256) {
        return Err(Failure::Ca(CaError::Package {
            expected: (pin.size, pin.sha256),
            found: (package.size, package.sha256),
        }));
    }
    let listing = run_step(
        run,
        &Step::new("list ca members", ["exec", container, "sh", "-c", LIST]),
    )?;
    compare_members(pin, &listed_members(&listing)).map_err(Failure::Ca)?;
    let mut build = Step::new(
        "build ca bundle",
        ["exec", container, "sh", "-c", BUILD, "sh"],
    );
    build.args.extend(pin.members.iter().map(Into::into));
    run_step(run, &build)?;
    let bundle = measure_one(run, "measure ca bundle", container, BUNDLE)?;
    if bundle.sha256 != pin.bundle {
        return Err(Failure::Ca(CaError::Bundle {
            expected: pin.bundle,
            found: bundle.sha256,
        }));
    }
    Ok(())
}
