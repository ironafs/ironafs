// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The verified install: the pinned packages fetched from the snapshot
//! through the signature-checked archive, checked against their pinned
//! hashes, the sizes the signed index lists, and their pinned versions,
//! installed with `dpkg` from those checked local files once the apt
//! sources are removed, and committed from the stopped builder to an image
//! with no name, whose package table is then checked.
//!
//! The install is not isolated from the network: removing the sources
//! leaves apt nothing to fetch from, but the packages' maintainer scripts
//! run with the builder's network. The checks of the sources and of apt's
//! configuration read the running builder, not the committed image. The
//! package table is read with the image's own tools: that catches a
//! mistake, not a hostile script (test cell specification, section 8).
//!
//! The steps cited are those of
//! `docs/reviews/evidence/269/cell-bring-up.txt`, recorded with Docker
//! 29.1.3.

use std::ffi::OsString;
use std::fmt;

use super::archive::{
    CELL_SOURCES, Measured, apt_lists, check_apt, every_entry, fresh_download_dir, measure_staged,
    prepare_owned, require_apt_config, require_sources, stage,
};
use super::ca;
use super::definition::{Arch, Definition, Digest, PackagePin, is_word};
use super::index::Index;
use super::machine::BootId;
use super::owned::Owned;
use super::runtime::{Run, Step, checked_output, run_bytes, run_step};
use super::{Failure, is_plain};

#[cfg(test)]
pub(super) mod tests;

/// One way the downloads, the builder or the image differ from the pins, or
/// the image from its base.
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
    /// The staged files were measured with a pinned file name more than
    /// once.
    Repeated {
        file: String,
    },
    /// The signed index lists no record for the pin, or one with another
    /// pool file name or SHA-256.
    NotInIndex {
        file: String,
    },
    /// The signed index lists the pin as larger than the cell downloads.
    TooLarge {
        file: String,
        size: u64,
    },
    /// Something that can fetch, or the run-local trust data, is still in
    /// the builder after the sources were removed.
    LeftBehind {
        path: String,
    },
    Unexpected {
        file: String,
    },
    /// The pin has a row that is not the one it must have.
    WrongRow {
        expected: Row,
        found: Row,
    },
    NotInstalled {
        package: String,
    },
    /// The pin has more than one row.
    RepeatedRow {
        package: String,
    },
    /// The row is neither a pin's nor one of the base image's.
    Unpinned(Row),
    /// The base image's row is not there any more.
    BaseChanged(Row),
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
            Self::Repeated { file } => write!(formatter, "{file} was measured more than once"),
            Self::NotInIndex { file } => write!(
                formatter,
                "the snapshot's signed index does not list {file} as pinned"
            ),
            Self::TooLarge { file, size } => write_too_large(formatter, file, *size),
            Self::LeftBehind { path } => write!(
                formatter,
                "{path} is still in the builder after the sources were removed"
            ),
            Self::Unexpected { file } => {
                write!(formatter, "{file} was downloaded but is not pinned")
            }
            Self::WrongRow { expected, found } => {
                write!(formatter, "the image has {found}, but {expected} is pinned")
            }
            Self::NotInstalled { package } => write!(formatter, "{package} is not installed"),
            Self::RepeatedRow { package } => {
                write!(formatter, "{package} is listed more than once")
            }
            Self::Unpinned(row) => write!(formatter, "{row} was installed but is not pinned"),
            Self::BaseChanged(row) => {
                write!(formatter, "the base image's {row} was changed or removed")
            }
        }
    }
}

/// The largest package the cell downloads: a pin the signed index lists
/// as larger is refused before any download, and `cell pin` refuses to
/// pin one. Both decide by [`over_package_limit`].
pub(crate) const PACKAGE_LIMIT: u64 = 256 << 20;

/// Whether a package the signed index lists as `size` bytes is larger
/// than the cell downloads, [`PACKAGE_LIMIT`]: one of exactly the limit
/// is not. The installer's [`sizes`] and `cell pin`'s
/// [`resolve`](super::pin::resolve) both decide by it, so the two cannot
/// disagree at the limit.
pub(crate) fn over_package_limit(size: u64) -> bool {
    size > PACKAGE_LIMIT
}

/// Writes the refusal of `file`, which the signed index lists as `size`
/// bytes, over [`PACKAGE_LIMIT`]: [`InstallViolation::TooLarge`] and
/// [`BindError::TooLarge`](super::pin::BindError::TooLarge) report it in
/// the same words.
pub(crate) fn write_too_large(
    formatter: &mut fmt::Formatter<'_>,
    file: &str,
    size: u64,
) -> fmt::Result {
    write!(
        formatter,
        "the signed index lists {file} as {size} bytes, more than the {PACKAGE_LIMIT} the \
         cell downloads"
    )
}

// The package paths as literals, each written once, here: the constants
// below and the scripts' text are both built from them, with `concat!`.
macro_rules! downloads {
    () => {
        "/var/cache/cell"
    };
}
macro_rules! package_stage {
    () => {
        "/run/ironafs-cell-packages"
    };
}

/// Where apt downloads the packages, writable by `_apt`: nothing is read
/// from it but the copy into [`PACKAGE_STAGE`].
const DOWNLOADS: &str = downloads!();

/// The private, root-owned copy of the downloads, which is measured and
/// installed.
const PACKAGE_STAGE: &str = package_stage!();

/// Downloads the packages, `sh <script> <limit> <apt options>
/// <name>=<version>...`: no file the download writes may grow past
/// `limit` bytes.
pub(super) const DOWNLOAD: &str = concat!(
    "set -eu
limit=$1
shift
",
    fresh_download_dir!(downloads),
    "cd ",
    downloads!(),
    "
prlimit --fsize=\"$limit\" apt-get download \"$@\"
"
);

/// The name of the step that runs [`DOWNLOAD`].
const DOWNLOAD_STEP: &str = "apt-get download";

/// The line that names apt's lists directory, `$lists`, which every
/// script that removes or checks the lists starts with: the scripts read
/// the directory from the variable, quoted, and never splice a path into
/// their text.
macro_rules! set_lists {
    () => {
        concat!("lists=", apt_lists!(), "\n")
    };
}

/// [`set_lists!`]'s line, for the tests that run the list scripts
/// elsewhere.
#[cfg(test)]
pub(super) const SET_LISTS: &str = set_lists!();

/// Prints each path given as an argument, and each apt list, hidden or
/// not, that exists.
macro_rules! left_behind {
    () => {
        concat!(
            "set -eu
for path in \"$@\" ",
            every_entry!("lists"),
            "; do
    if [ -e \"$path\" ] || [ -L \"$path\" ]; then
        printf '%s\\n' \"$path\"
    fi
done
"
        )
    };
}

/// Removes every apt list, hidden or not, and the paths given as
/// arguments: the apt source, the run-local trust data and the downloads,
/// so apt has no source to fetch from after the hash check and nothing of
/// the bootstrap is left in the running builder. Then prints what is
/// still there, as [`LEFT_BEHIND`] does.
pub(super) const REMOVE_SOURCES: &str = concat!(
    set_lists!(),
    "set -eu
for path in \"$@\" ",
    every_entry!("lists"),
    "; do
    rm -rf -- \"$path\"
done
",
    left_behind!()
);

/// Prints each path given as an argument, and each apt list, hidden or
/// not, that exists.
pub(super) const LEFT_BEHIND: &str = concat!(set_lists!(), left_behind!());

/// Installs the checked packages, the staged paths given as arguments,
/// with `dpkg` alone, which fetches nothing: a package missing from the
/// closure fails here. Their maintainer scripts still run with the
/// builder's network.
pub(super) const INSTALL: &str = concat!(
    "set -eu
dpkg -i -- \"$@\"
rm -rf ",
    package_stage!(),
    "
"
);

/// The `dpkg-query` format: one line per package, its fields those of
/// [`Row`], with a tab between them (steps 37 and 47).
const QUERY_FORMAT: &str = "${Package}\\t${Version}\\t${Architecture}\\t${Status}\\n";

/// The most bytes read of a package listing.
const LISTING_LIMIT: usize = 256 << 10;

/// The most bytes read of the builder's state, one short line, or of the
/// engine's error in its place.
const STATE_LIMIT: usize = 4 << 10;

/// The status of a package that is wholly installed.
const INSTALLED: &str = "install ok installed";

/// One package's row in the package table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) package: String,
    pub(crate) version: String,
    pub(crate) arch: String,
    pub(crate) status: String,
}

impl Row {
    /// The row `pin` must have once it is installed.
    fn pinned(pin: &PackagePin) -> Self {
        Self {
            package: pin.name.clone(),
            version: pin.version.clone(),
            arch: pin.deb_arch().to_owned(),
            status: INSTALLED.to_owned(),
        }
    }
}

impl fmt::Display for Row {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} {} {} ({})",
            self.package, self.version, self.arch, self.status
        )
    }
}

/// Reads `dpkg-query` output in [`QUERY_FORMAT`], printed by the step
/// `step`.
///
/// # Errors
///
/// Returns [`Failure::UnexpectedOutput`] naming `step` for a line that is
/// not a [`Row`]'s four fields, each with text and all of it plain
/// ([`is_plain`]).
pub(crate) fn parse_dpkg_query(step: &'static str, text: &str) -> Result<Vec<Row>, Failure> {
    text.split_terminator('\n')
        .enumerate()
        .map(|(index, line)| {
            let fields: Vec<&str> = line.split('\t').collect();
            match fields.as_slice() {
                [package, version, arch, status]
                    if fields.iter().all(|field| is_word(field, is_plain)) =>
                {
                    Ok(Row {
                        package: (*package).to_owned(),
                        version: (*version).to_owned(),
                        arch: (*arch).to_owned(),
                        status: (*status).to_owned(),
                    })
                }
                _ => Err(Failure::UnexpectedOutput {
                    step,
                    line: index + 1,
                }),
            }
        })
        .collect()
}

/// Lists the packages installed in `container` with the step `step`, and
/// reads the listing ([`parse_dpkg_query`]) under the same step's name.
///
/// # Errors
///
/// Returns the step's failure ([`checked_output`]), or
/// [`Failure::UnexpectedOutput`] naming `step` for a line of the listing
/// that is not a [`Row`].
fn list_packages(
    run: &mut impl Run,
    step: &'static str,
    container: &str,
) -> Result<Vec<Row>, Failure> {
    let query = Step {
        limit: LISTING_LIMIT,
        ..Step::new(
            step,
            ["exec", container, "dpkg-query", "-W", "-f", QUERY_FORMAT],
        )
    };
    parse_dpkg_query(step, &checked_output(run, &query)?)
}

/// Looks each pin up in the signed index, by its name, version and the
/// architecture its pool file name carries, and returns it with the size
/// the index lists.
///
/// # Errors
///
/// Returns [`InstallViolation::NotInIndex`] for every pin the index does
/// not list with its pool file name and SHA-256, and
/// [`InstallViolation::TooLarge`] for every one it lists as larger than
/// [`PACKAGE_LIMIT`].
pub(crate) fn sizes<'pin>(
    pins: &[&'pin PackagePin],
    index: &Index,
) -> Result<Vec<(&'pin PackagePin, u64)>, Vec<InstallViolation>> {
    let mut sized = Vec::new();
    let mut violations = Vec::new();
    for pin in pins {
        match index.pool_file(&pin.name, &pin.version, pin.deb_arch(), &pin.filename) {
            Ok(record) if record.sha256 == Some(pin.sha256) => {
                if over_package_limit(record.size) {
                    violations.push(InstallViolation::TooLarge {
                        file: pin.local_file(),
                        size: record.size,
                    });
                } else {
                    sized.push((*pin, record.size));
                }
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
/// present once, with its pinned digest and the size the signed index
/// lists, and nothing else may be. Every violation is reported: a wrong
/// digest and a wrong size of the same file both, and those of each
/// measurement of a file measured more than once.
pub(crate) fn compare_downloads(
    expected: &[(&PackagePin, u64)],
    measured: &[Measured],
) -> Vec<InstallViolation> {
    let mut violations = Vec::new();
    for (pin, size) in expected {
        let file = pin.local_file();
        let rows: Vec<&Measured> = measured
            .iter()
            .filter(|measured| measured.file == file)
            .collect();
        match rows.as_slice() {
            [] => violations.push(InstallViolation::NotDownloaded { file: file.clone() }),
            [_] => {}
            _ => violations.push(InstallViolation::Repeated { file: file.clone() }),
        }
        for found in rows {
            if found.sha256 != pin.sha256 {
                violations.push(InstallViolation::HashMismatch {
                    file: file.clone(),
                    expected: pin.sha256,
                    found: found.sha256,
                });
            }
            if found.size != *size {
                violations.push(InstallViolation::SizeMismatch {
                    file: file.clone(),
                    expected: *size,
                    found: found.size,
                });
            }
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

/// Compares the package table `after` with the pins and with the base
/// image's table `base`: each pin has one row, exactly the one it must
/// have ([`Row::pinned`]), and the other packages' rows are the base
/// image's, no more and no fewer. Every violation is reported.
pub(crate) fn compare_installed(
    pins: &[&PackagePin],
    base: &[Row],
    after: &[Row],
) -> Vec<InstallViolation> {
    let mut violations = Vec::new();
    for pin in pins {
        let rows: Vec<&Row> = after.iter().filter(|row| row.package == pin.name).collect();
        match rows.as_slice() {
            [] => violations.push(InstallViolation::NotInstalled {
                package: pin.name.clone(),
            }),
            [_] => {}
            _ => violations.push(InstallViolation::RepeatedRow {
                package: pin.name.clone(),
            }),
        }
        let expected = Row::pinned(pin);
        for found in rows.into_iter().filter(|found| **found != expected) {
            violations.push(InstallViolation::WrongRow {
                expected: expected.clone(),
                found: found.clone(),
            });
        }
    }
    let unpinned = |row: &&Row| !pins.iter().any(|pin| pin.name == row.package);
    let mut unmatched: Vec<&Row> = base.iter().filter(unpinned).collect();
    for row in after.iter().filter(unpinned) {
        match unmatched.iter().position(|entry| *entry == row) {
            Some(index) => {
                unmatched.remove(index);
            }
            None => violations.push(InstallViolation::Unpinned(row.clone())),
        }
    }
    violations.extend(
        unmatched
            .into_iter()
            .map(|row| InstallViolation::BaseChanged(row.clone())),
    );
    violations
}

/// Stops `container` and requires the engine to show it stopped (steps 40
/// and 41).
///
/// # Errors
///
/// Returns [`Failure::NotStopped`] for any other state,
/// [`Failure::UnexpectedOutput`] for a state that is not one line of plain
/// text ([`is_plain`]), and the failed step otherwise.
fn stop(run: &mut impl Run, container: &str) -> Result<(), Failure> {
    run_step(
        run,
        &Step::new("stop builder", ["stop", "-t", "5", container]),
    )?;
    let format = "{{.State.Status}} {{.State.Running}} {{.State.Pid}}";
    let inspect = Step {
        limit: STATE_LIMIT,
        ..Step::new("builder's state", ["inspect", "-f", format, container])
    };
    let shown = run_bytes(run, &inspect)?;
    let state = str::from_utf8(shown.strip_suffix(b"\n").unwrap_or(&shown))
        .ok()
        .filter(|state| state.chars().all(is_plain))
        .ok_or(Failure::UnexpectedOutput {
            step: inspect.name,
            line: 1,
        })?;
    if state == "exited false 0" {
        Ok(())
    } else {
        Err(Failure::NotStopped(state.to_owned()))
    }
}

/// Prints each path in `paths` that is still in `container`, and each apt
/// list, with the step `step` ([`LEFT_BEHIND`]).
///
/// # Errors
///
/// Returns [`Failure::Install`] with a [`InstallViolation::LeftBehind`] for
/// each, and the failed step otherwise.
fn left_behind(
    run: &mut impl Run,
    step: &'static str,
    container: &str,
    script: &str,
    paths: &[&str],
) -> Result<(), Failure> {
    let mut check = Step::new(step, ["exec", container, "sh", "-c", script, "sh"]);
    check.args.extend(paths.iter().map(OsString::from));
    let left = run_step(run, &check)?;
    if left.is_empty() {
        Ok(())
    } else {
        Err(Failure::Install(
            left.lines()
                .map(|path| InstallViolation::LeftBehind {
                    path: path.to_owned(),
                })
                .collect(),
        ))
    }
}

/// Installs `arch`'s pins into a builder container, stops it, commits it to
/// an image with no name, and returns the image's id once a container
/// started from that id, with no network, shows the right package table.
/// It performs steps 2 to 6 of section 4 of the test cell specification
/// (`docs/specs/test-cell.md`); [`prepare_owned`] makes step 2's check 7
/// against `host`, the host's boot id.
///
/// [`prepare_owned`] returns the snapshot's signed index, verified in code, and
/// every pin must be listed in it. The packages are downloaded through
/// apt, over the run-local CA bundle, each no larger than the largest the
/// index lists for them, and apt's output must report no warning; then
/// they are copied into a directory private to root ([`stage`]), and the
/// copies' sizes and SHA-256 digests are compared with the index's sizes
/// and the pins. Only then are the sources, the lists, the run-local trust
/// data and the downloads removed, and checked gone, with no apt source
/// listed at the default paths, and exactly the checked copies installed
/// with `dpkg`. Then, immediately before the builder is stopped, it is
/// checked again: everything removed is gone, apt's configuration still
/// passes the check [`prepare_owned`] makes, and no apt source is listed
/// there. That configuration check reads only the
/// settings `archive::check_apt_config` names: the source, list and
/// download directories at their defaults, no root or one tool's own
/// directories, peer and host verification not turned off, none of the
/// options that let apt accept an unsigned, insecure or weakly signed
/// archive turned on, no proxy or TLS material, and, under the keys it
/// recognizes as hooks, no hook command beyond the image's own. It reads
/// settings, not what apt accepts. It does not read where apt finds its
/// signature verifier, its methods or `dpkg` (the top-level `Dir::Bin`
/// settings), so it does not establish that signature verification is
/// intact. These checks observe the live builder, not the committed
/// image, and do not inspect trust material such as keyrings at their
/// existing paths. The committed image's package table is compared with
/// the pins and with the table the builder started with
/// ([`compare_installed`]). `owned` lists every container and image before
/// it is created; the caller removes them, whatever this returns.
///
/// # Errors
///
/// Returns [`Failure::Install`] listing every index, size, hash, removal
/// or package table violation, [`Failure::NotStopped`] for a builder that
/// still runs when it is to be committed, [`Failure::OtherSources`] for an apt source
/// present after the removal or before the commit, [`Failure::AptConfig`]
/// for a configuration that weakens a check and [`Failure::AptUnset`] for
/// one that leaves a required directory unset, before or after the
/// install,
/// [`Failure::AptReported`] for a download that warns,
/// [`Failure::NotRegular`] for a download that is a link or not a regular
/// file, and the first failed step or check otherwise.
pub(crate) fn install(
    run: &mut impl Run,
    def: &Definition,
    arch: Arch,
    host: BootId,
    owned: &mut Owned,
) -> Result<String, Failure> {
    let pins: Vec<&PackagePin> = def.packages.iter().filter(|pin| pin.arch == arch).collect();
    let (container, index) = prepare_owned(run, def, arch, host, owned)?;
    let expected = sizes(&pins, &index).map_err(Failure::Install)?;
    let base = list_packages(run, "list base packages", &container)?;

    let largest = expected.iter().map(|(_, size)| *size).max().unwrap_or(0);
    let mut download = Step::new(
        DOWNLOAD_STEP,
        ["exec", &container, "sh", "-c", DOWNLOAD, "sh"],
    );
    download.args.push(largest.to_string().into());
    download
        .args
        .extend(ca::apt_options(def).into_iter().map(OsString::from));
    download.args.extend(
        pins.iter()
            .map(|pin| OsString::from(format!("{}={}", pin.name, pin.version))),
    );
    check_apt(DOWNLOAD_STEP, &run.run(&download)?)?;
    stage(run, "stage packages", &container, DOWNLOADS, PACKAGE_STAGE)?;
    let measured = measure_staged(run, "measure packages", &container, PACKAGE_STAGE)?;
    let violations = compare_downloads(&expected, &measured);
    if !violations.is_empty() {
        return Err(Failure::Install(violations));
    }

    let removed = [
        CELL_SOURCES,
        ca::TRUST_DIR,
        ca::DOWNLOADS,
        ca::STAGE,
        DOWNLOADS,
    ];
    left_behind(run, "remove sources", &container, REMOVE_SOURCES, &removed)?;
    require_sources(run, "list sources after removal", &container, &[])?;
    let mut dpkg = Step::new("dpkg -i", ["exec", &container, "sh", "-c", INSTALL, "sh"]);
    dpkg.args.extend(
        expected
            .iter()
            .map(|(pin, _)| OsString::from(format!("{PACKAGE_STAGE}/{}", pin.local_file()))),
    );
    run_step(run, &dpkg)?;

    let mut gone = removed.to_vec();
    gone.push(PACKAGE_STAGE);
    left_behind(run, "check removed", &container, LEFT_BEHIND, &gone)?;
    // A package may have changed apt's configuration: check that it still
    // reads its sources from the default paths, with the checks the cell's
    // source relies on, before listing those paths.
    require_apt_config(run, "apt-config dump after install", &container)?;
    require_sources(run, "list sources before commit", &container, &[])?;

    stop(run, &container)?;
    let image = owned.commit(run, &container)?;
    let check = owned.container(run, "start check", "check", &["--network", "none"], &image)?;
    let after = list_packages(run, "list installed packages", &check)?;
    let violations = compare_installed(&pins, &base, &after);
    if violations.is_empty() {
        Ok(image)
    } else {
        Err(Failure::Install(violations))
    }
}
