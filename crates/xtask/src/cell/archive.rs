// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pinned archive as the only apt source of a builder container: the
//! sources text is generated, never configured; the image's apt
//! configuration is checked for the settings [`check_apt_config`] reads
//! that would weaken TLS or the signature check, which are not all the
//! settings apt reads; APT reaches the snapshot's host through the run-local
//! CA bundle; and the signed index is verified in code, with `sqv` and the
//! image's archive keyring, before any package is looked up in it.

use super::Failure;
use super::ca;
use super::definition::{Arch, Definition, DefinitionError, Digest};
use super::index::{self, Index, IndexError};
use super::runtime::{Ran, Run, Step, checked_output, require_success, run_bytes, run_step};
use super::state::{Object, RunDir, State, inspect_absence_message, named_image_absence};
use crate::files::Staging;

#[cfg(test)]
pub(super) mod tests;

/// Check each leaf and its parents before any change. Require the
/// absolute spelling used by Linux mountinfo so a bind mount at or below
/// a leaf cannot hide behind a path alias. The mount check also covers
/// same-device binds, which GNU rm's `--one-file-system` can cross.
/// A fetch fails the step. [`STAGE`] prints the refused path for [`stage`].
macro_rules! guard_dirs {
    ($paths:expr, $refuse:literal) => {
        concat!(
            "refuse_dir() { ",
            $refuse,
            "; }\nfor dir in ",
            $paths,
            r#"; do
    case "$dir/" in
        *//*|*/./*|*/../*) refuse_dir ;;
        /?*) ;;
        *) refuse_dir ;;
    esac
    if [ -e "$dir" ] && [ ! -d "$dir" ]; then refuse_dir; fi
    if ! awk '
        BEGIN { path = ARGV[1]; delete ARGV[1] }
        {
            gsub(/\\040/, " ", $5)
            gsub(/\\011/, "\t", $5)
            gsub(/\\012/, "\n", $5)
            gsub(/\\134/, "\\", $5)
            if ($5 == path || index($5, path "/") == 1) exit 1
        }
        END { if (!NR) exit 1 }
    ' "$dir" /proc/self/mountinfo
    then
        refuse_dir
    fi
    while [ -n "$dir" ]; do
        if [ -L "$dir" ]; then refuse_dir; fi
        dir=${dir%/*}
    done
done
"#
        )
    };
}
pub(super) use guard_dirs;

/// Check the path before recreating the download directory named by
/// `$dir!()`, owned by apt's `_apt` user. A directory the image left
/// there is never reused.
macro_rules! fresh_download_dir {
    ($dir:ident) => {
        concat!(
            "download='",
            $dir!(),
            "'\n",
            $crate::cell::archive::guard_dirs!(
                "\"$download\"",
                "printf '%s\\n' \"$dir\" >&2; exit 1"
            ),
            r#"rm -rf --one-file-system -- "$download"
mkdir -- "$download"
chown -- _apt "$download"
"#
        )
    };
}
pub(super) use fresh_download_dir;

/// Where apt keeps the lists it fetched, as a literal for the scripts to
/// be built from.
macro_rules! apt_lists {
    () => {
        "/var/lib/apt/lists"
    };
}
pub(super) use apt_lists;

/// Every entry of the directory the shell variable named `$var` holds,
/// hidden or not, as the shell globs it: `"$<var>"/*`, `"$<var>"/.[!.]*`
/// and `"$<var>"/..?*`, which between them name every entry but `.` and
/// `..`. A pattern that matches nothing stays as written and names no
/// file, so each script that loops over them skips a path that does not
/// exist.
macro_rules! every_entry {
    ($var:literal) => {
        concat!(
            "\"$",
            $var,
            "\"/* \"$",
            $var,
            "\"/.[!.]* \"$",
            $var,
            "\"/..?*"
        )
    };
}
pub(super) use every_entry;

/// The archive keyring the pinned image ships, which apt checks the
/// snapshot's signed `InRelease` against.
const KEYRING: &str = "/usr/share/keyrings/debian-archive-keyring.gpg";

// Where apt reads its sources, as literals, each written once, here: the
// cell's source path, its name and the scripts' text are all built from
// them, with `concat!`. `DIRECTORIES` states apt's own defaults for the
// same settings and is kept apart from these on purpose.
macro_rules! apt_etc {
    () => {
        "/etc/apt"
    };
}
macro_rules! source_list {
    () => {
        "sources.list"
    };
}
macro_rules! source_parts {
    () => {
        "sources.list.d"
    };
}
macro_rules! cell_source {
    () => {
        "cell.sources"
    };
}
macro_rules! cell_sources {
    () => {
        concat!(apt_etc!(), "/", source_parts!(), "/", cell_source!())
    };
}

/// The one apt source, written by [`WRITE_SOURCES`].
pub(crate) const CELL_SOURCES: &str = cell_sources!();

/// Removes every apt source the image has, writes the cell's from standard
/// input, and stops packages from starting services while they install.
pub(super) const WRITE_SOURCES: &str = concat!(
    "set -eu
rm -rf ",
    apt_etc!(),
    "/",
    source_list!(),
    " ",
    apt_etc!(),
    "/",
    source_parts!(),
    "
mkdir ",
    apt_etc!(),
    "/",
    source_parts!(),
    "
cat > ",
    cell_sources!(),
    "
printf '#!/bin/sh\\nexit 101\\n' > /usr/sbin/policy-rc.d
chmod 0755 /usr/sbin/policy-rc.d
"
);

/// The line that names apt's configuration directory, `$etc`, which
/// [`LIST_SOURCES`] starts with: the script reads the directory from the
/// variable, quoted.
macro_rules! set_etc {
    () => {
        concat!("etc=", apt_etc!(), "\n")
    };
}

/// [`set_etc!`]'s line, for the tests that run [`LIST_SOURCES`] elsewhere.
#[cfg(test)]
pub(super) const SET_ETC: &str = set_etc!();

/// Lists the apt sources: `sources.list` if it exists, then every entry,
/// hidden or not, of the directory `sources.list.d`. No `sources.list.d`
/// at all holds no source and lists nothing; one that is there but cannot
/// be listed as a directory, such as a link to nowhere or a file, fails
/// the script.
pub(super) const LIST_SOURCES: &str = concat!(
    set_etc!(),
    "set -eu
cd -- \"$etc\"
if [ -e ",
    source_list!(),
    " ] || [ -L ",
    source_list!(),
    " ]; then echo ",
    source_list!(),
    "; fi
if [ -e ",
    source_parts!(),
    " ] || [ -L ",
    source_parts!(),
    " ]; then ls -A ",
    source_parts!(),
    "/; fi
"
);

/// Copies the entries of directory `$1` into a fresh root-private `$2`.
/// Refuses symlinks at either directory or any parent. Each input and
/// each private copy must be a regular file with just one link. Check all
/// inputs before removing the old stage, which could hold another link
/// to a download. Prints the refused paths and nothing on success.
///
/// `_apt` can replace a name after that check. Open without following
/// links or waiting on a FIFO, check the open file, then read at most
/// its observed size from the same handle. The private copy still needs
/// its size and digest checked. A builder root writer can change it later.
pub(super) const STAGE: &str = concat!(
    "set -eu
from=$1
to=$2
",
    guard_dirs!("\"$from\" \"$to\"", "printf '%s\\n' \"$dir\"; exit 0"),
    "if [ ! -d \"$from\" ]; then
    printf '%s\\n' \"$from\"
    exit 0
fi
check_entries() {
    dir=$1
    refused=0
    for path in ",
    every_entry!("dir"),
    "; do
        [ -e \"$path\" ] || [ -L \"$path\" ] || continue
        regular=$(find \"$path\" -prune -type f -links 1 -print)
        if [ -z \"$regular\" ]; then
            printf '%s\\n' \"$path\"
            refused=1
        fi
    done
    [ \"$refused\" -eq 0 ] || exit 0
}
check_entries \"$from\"
rm -rf --one-file-system -- \"$to\"
mkdir -m 0700 -- \"$to\"
for path in ",
    every_entry!("from"),
    r#"; do
    [ -e "$path" ] || [ -L "$path" ] || continue
    perl -Mstrict -MFcntl=:DEFAULT,:mode -e '
        my ($source, $target) = @ARGV;
        sysopen(my $in, $source, O_RDONLY | O_NOFOLLOW | O_NONBLOCK) or die $!;
        my @info = stat($in) or die $!;
        unless (S_ISREG($info[2]) && $info[3] == 1) {
            print "$source\n" or die $!;
            exit;
        }
        sysopen(my $out, $target, O_WRONLY | O_CREAT | O_EXCL, 0600) or die $!;
        my $left = $info[7];
        while ($left) {
            my $n = sysread($in, my $bytes, $left < 65536 ? $left : 65536) or die "short read\n";
            print $out $bytes or die $!;
            $left -= $n;
        }
        close($out) or die $!;
    ' "$path" "$to/${path##*/}"
done
check_entries "$to"
"#
);

/// Copies the download directory `from` into the fresh private directory
/// `to` in `container`, with the step `step` ([`STAGE`]).
///
/// # Errors
///
/// Returns [`Failure::NotRegular`] naming a refused directory or entries
/// that are not singly linked regular files, and the failed step otherwise.
pub(crate) fn stage(
    run: &mut impl Run,
    step: &'static str,
    container: &str,
    from: &str,
    to: &str,
) -> Result<(), Failure> {
    let refused = run_step(
        run,
        &Step::new(step, ["exec", container, "sh", "-c", STAGE, "sh", from, to]),
    )?;
    if refused.is_empty() {
        Ok(())
    } else {
        Err(Failure::NotRegular(
            refused.lines().map(str::to_owned).collect(),
        ))
    }
}

/// Sets the positional arguments to every entry of the directory `$1`,
/// hidden or not, for [`MEASURE`]: what is measured is everything staged.
pub(crate) const LIST_STAGED: &str = concat!(
    "set -eu
dir=$1
set --
for path in ",
    every_entry!("dir"),
    "; do
    [ -e \"$path\" ] || [ -L \"$path\" ] || continue
    set -- \"$@\" \"$path\"
done
"
);

/// Measures every entry of the staged directory `dir` in `container`,
/// hidden or not, with the step `step`.
///
/// # Errors
///
/// Returns the failed step, or [`Failure::UnexpectedOutput`].
pub(crate) fn measure_staged(
    run: &mut impl Run,
    step: &'static str,
    container: &str,
    dir: &str,
) -> Result<Vec<Measured>, Failure> {
    let script = format!("{LIST_STAGED}{MEASURE}");
    parse_measured(
        step,
        &run_step(
            run,
            &Step::new(step, ["exec", container, "sh", "-c", &script, "sh", dir]),
        )?,
    )
}

/// Prints, for each path argument, `<size> <sha256>  <path>`.
pub(crate) const MEASURE: &str = "set -eu
for path in \"$@\"; do
    size=$(stat -c %s -- \"$path\")
    printf '%s ' \"$size\"
    sha256sum -- \"$path\"
done
";

/// Verifies the inline-signed release `$2` with `sqv` against the keyring
/// `$1` and prints the release text it verified; `sqv`'s signers go to the
/// error stream. `sqv` writes the text only to a file it creates itself,
/// so it writes into a directory this step creates, private to root, and
/// this step prints it from there and removes it: nothing else can reach
/// the file between the check and the read. No file `sqv` writes may grow
/// past `$3` bytes.
pub(super) const VERIFY: &str = "set -eu
dir=$(mktemp -d)
trap 'rm -rf -- \"$dir\"' EXIT
prlimit --fsize=\"$3\" sqv --keyring \"$1\" --message --output \"$dir/Release\" \"$2\" >&2
cat -- \"$dir/Release\"
";

/// Prints the one index file apt wrote whose name starts with the
/// argument, decompressed from whatever compression apt kept it in.
pub(super) const READ_INDEX: &str = "set -eu
set -- \"$1\"*
[ \"$#\" -eq 1 ]
exec /usr/lib/apt/apt-helper cat-file \"$1\"
";

/// Prints the SHA-256 of standard input.
const SHA256SUM: &str = "sha256sum";

/// The most bytes the verified release text may have.
const RELEASE_LIMIT: usize = 4 << 20;

/// The largest index the release may list: an index signed as larger is
/// refused before it is read.
const INDEX_LIMIT: usize = 256 << 20;

/// Where apt keeps the lists it fetched.
const LISTS: &str = apt_lists!();

/// apt output that means a source was not verified, or was accepted with a
/// weaker check. Any warning is refused.
const UNVERIFIED: &[&str] = &[
    "NO_PUBKEY",
    "EXPKEYSIG",
    "BADSIG",
    "is not signed",
    "GPG error",
    "W: ",
    "E: ",
    "N: ",
];

/// The name of the archive update step.
const UPDATE: &str = "apt-get update";

/// Whether the engine held the base image's exact reference before the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Presence {
    /// It was there: the run reuses it and never removes it.
    Present,
    /// The engine said it has no such image: the run pulls it and owns it.
    Absent,
}

/// Asks the engine whether it holds `image`, the exact repository and
/// platform digest reference, and checks that a held image is for
/// `platform`. An engine that says it has no such image is the only answer
/// taken as absent; any other failure is reported, and the run takes no
/// ownership of the image.
///
/// This assumes that `image inspect` by this reference finds an image
/// pulled by it and that the `{{.Os}}` and `{{.Architecture}}` fields hold
/// the platform's two parts. A held image must print exactly one
/// `<os>/<arch>` line and exit zero. A missing image must exit with status
/// one, name the inspected reference on stderr and leave stdout empty or
/// print a single LF. Any other answer stops the run.
///
/// # Errors
///
/// Returns [`Failure::Step`] if the engine's answer is neither,
/// [`Failure::WrongPlatform`] for a held image of another platform, and
/// [`Failure::UnexpectedOutput`] for an answer that is not exactly one
/// `<os>/<arch>` line of lowercase letters and digits.
fn base_presence(run: &mut impl Run, image: &str, platform: &str) -> Result<Presence, Failure> {
    let step = Step::new(
        "inspect base image",
        [
            "image",
            "inspect",
            "--format",
            "{{.Os}}/{{.Architecture}}",
            image,
        ],
    );
    let ran = run.run(&step)?;
    if inspect_absence_message(&ran).is_some_and(|message| named_image_absence(message, image)) {
        return Ok(Presence::Absent);
    }
    require_success(&step, &ran)?;
    let Some(found) = platform_line(&ran.stdout) else {
        return Err(Failure::UnexpectedOutput {
            step: step.name,
            line: 1,
        });
    };
    if found == platform {
        Ok(Presence::Present)
    } else {
        Err(Failure::WrongPlatform {
            image: image.to_owned(),
            wanted: platform.to_owned(),
            found: found.to_owned(),
        })
    }
}

/// Exercises the same platform refusal as acquisition, using the other native pin.
#[cfg(test)]
pub(super) fn wrong_platform_refused(
    run: &mut impl Run,
    image: &str,
    arch: Arch,
) -> Result<bool, Failure> {
    match base_presence(run, image, &format!("linux/{}", arch.debian())) {
        Err(Failure::WrongPlatform { .. }) => Ok(true),
        Ok(_) => Ok(false),
        Err(failure) => Err(failure),
    }
}

/// The single deb822 source for the pinned snapshot, checked against the
/// image's archive keyring. It carries no option that weakens the check.
pub(crate) fn sources(def: &Definition) -> String {
    format!(
        "Types: deb\nURIs: {}\nSuites: {}\nComponents: {}\nSigned-By: {KEYRING}\n",
        def.snapshot.url(),
        def.snapshot.suite,
        def.snapshot.component
    )
}

/// Refuses an archive update that failed, or whose output reports an
/// unverified source or any warning, even with a zero exit status.
///
/// # Errors
///
/// As [`check_apt`].
pub(crate) fn check_apt_update(ran: &Ran) -> Result<(), Failure> {
    check_apt(UPDATE, ran)
}

/// Refuses an apt step, called `name`, that failed, or whose output on
/// either stream reports an unverified source, an error, a warning or a
/// notice, even with a zero exit status.
///
/// # Errors
///
/// Returns [`Failure::Step`] for a failed step and
/// [`Failure::AptReported`] naming the step and the first such line.
pub(crate) fn check_apt(name: &'static str, ran: &Ran) -> Result<(), Failure> {
    require_success(&Step::new(name, []), ran)?;
    let stdout = String::from_utf8_lossy(&ran.stdout);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    match stdout
        .lines()
        .chain(stderr.lines())
        .find(|line| UNVERIFIED.iter().any(|marker| line.contains(marker)))
    {
        Some(line) => Err(Failure::AptReported {
            step: name,
            line: line.to_owned(),
        }),
        None => Ok(()),
    }
}

/// The name [`LIST_SOURCES`] lists the cell's one source by.
pub(crate) const CELL_SOURCE: &str = cell_source!();

/// Refuses an apt source set other than `expected`: `listing` is what
/// [`LIST_SOURCES`] printed.
///
/// # Errors
///
/// Returns [`Failure::OtherSources`] naming every listed source, unless
/// the listing is exactly `expected`, in order.
pub(crate) fn check_sources(listing: &str, expected: &[&str]) -> Result<(), Failure> {
    let listed: Vec<&str> = listing.lines().collect();
    if listed == expected {
        Ok(())
    } else {
        Err(Failure::OtherSources(
            listed.into_iter().map(str::to_owned).collect(),
        ))
    }
}

/// Lists the apt sources in `container` with the step `step`
/// ([`LIST_SOURCES`]) and refuses any set other than `expected`.
///
/// # Errors
///
/// As [`check_sources`], and the failed step otherwise.
pub(crate) fn require_sources(
    run: &mut impl Run,
    step: &'static str,
    container: &str,
    expected: &[&str],
) -> Result<(), Failure> {
    check_sources(
        &run_step(
            run,
            &Step::new(step, ["exec", container, "sh", "-c", LIST_SOURCES]),
        )?,
        expected,
    )
}

/// apt configuration keys, in lowercase, that must not be set at all: a
/// proxy, or TLS material other than the bundle the cell gives APT.
const FORBIDDEN_KEYS: &[&str] = &[
    "proxy",
    "cainfo",
    "capath",
    "crlfile",
    "issuercert",
    "sslcert",
    "sslkey",
    "sslforceversion",
];

/// apt configuration keys, in lowercase and by their last part, that must
/// be true, and those that must be false, if set.
const MUST_BE_TRUE: &[&str] = &["verify-peer", "verify-host"];
const MUST_BE_FALSE: &[&str] = &[
    "allowinsecurerepositories",
    "allowdowngradetoinsecurerepositories",
    "allowweakrepositories",
    "allowunauthenticated",
];

/// apt paths that must match the pinned image's settings, so the
/// sources [`LIST_SOURCES`] lists are the ones apt reads and the lists and
/// downloads are where the install removes them from. Both package cache
/// paths must be explicitly empty. Keys ignore case and values match exactly.
const DIRECTORIES: &[(&str, &str)] = &[
    ("Dir", "/"),
    ("Dir::State", "var/lib/apt"),
    ("Dir::State::lists", "lists/"),
    ("Dir::Cache", "var/cache/apt"),
    ("Dir::Cache::archives", "archives/"),
    ("Dir::Cache::pkgcache", ""),
    ("Dir::Cache::srcpkgcache", ""),
    ("Dir::Etc", "etc/apt"),
    ("Dir::Etc::sourcelist", "sources.list"),
    ("Dir::Etc::sourceparts", "sources.list.d"),
];

/// The commands apt runs as hooks that the pinned image sets, exactly: its
/// cache cleaning after an update and after dpkg runs, and debconf's
/// preconfiguration. Any other hook command is refused.
const IMAGE_HOOKS: &[(&str, &str)] = &[
    (
        "apt::update::post-invoke",
        "rm -f /var/cache/apt/archives/*.deb /var/cache/apt/archives/partial/*.deb \
         /var/cache/apt/*.bin || true",
    ),
    (
        "dpkg::post-invoke",
        "rm -f /var/cache/apt/archives/*.deb /var/cache/apt/archives/partial/*.deb \
         /var/cache/apt/*.bin || true",
    ),
    (
        "dpkg::pre-install-pkgs",
        "/usr/sbin/dpkg-preconfigure --apt || true",
    ),
];

/// Whether the key, in lowercase and without the `::` of a list entry,
/// names a hook or anything under one: a command apt runs before or after
/// an update or a dpkg run. apt runs the values of a hook list's named
/// children too, so any part of the key that names a hook makes it one.
fn is_hook(key: &str) -> bool {
    key.split("::")
        .any(|part| part.contains("invoke") || part == "pre-install-pkgs")
}

/// Refuses an image apt configuration, `apt-config dump` output printed by
/// the step `step`, that sets a proxy or TLS material, turns peer or host
/// verification off, accepts an unsigned or weakly signed archive, moves
/// the sources, the lists or the downloads, enables either package cache,
/// sets a root or tool-specific directories, or sets a command outside
/// [`IMAGE_HOOKS`] under a key [`is_hook`] recognizes. A hook under an
/// unrecognized key or a setting outside these checks passes.
///
/// # Errors
///
/// Returns [`Failure::AptConfig`] naming the key of the first such line,
/// never its value, [`Failure::AptUnset`] for a required path the dump
/// does not hold, and
/// [`Failure::UnexpectedOutput`] naming `step` for a line that is not
/// `<key> "<value>";`.
pub(crate) fn check_apt_config(step: &'static str, dump: &str) -> Result<(), Failure> {
    let mut directories = vec![false; DIRECTORIES.len()];
    for (index, line) in dump.lines().enumerate() {
        let (key, value) = line
            .strip_suffix("\";")
            .and_then(|line| line.split_once(" \""))
            .filter(|(key, _)| !key.is_empty() && !key.contains(char::is_whitespace))
            .ok_or(Failure::UnexpectedOutput {
                step,
                line: index + 1,
            })?;
        let lower = key.to_ascii_lowercase();
        let entry = lower.strip_suffix("::").unwrap_or(&lower);
        let last = entry.rsplit("::").next().unwrap_or(entry);
        let flag = value.to_ascii_lowercase();
        let truthy = ["1", "true", "yes", "on"].contains(&flag.as_str());
        let falsy = ["0", "false", "no", "off"].contains(&flag.as_str());
        let mut moved = false;
        for ((name, default), seen) in DIRECTORIES.iter().zip(&mut directories) {
            if lower == name.to_ascii_lowercase() {
                *seen = true;
                moved |= value != *default;
            }
        }
        // A root, or a directory setting one tool reads in place of the
        // base one, moves what the base settings name.
        let scoped = lower
            .strip_prefix("binary::")
            .and_then(|rest| rest.split_once("::"))
            .map(|(_, key)| key);
        let rooted = |key: &str| key == "rootdir" || key == "dir" || key.starts_with("dir::");
        let overridden = lower == "rootdir" || scoped.is_some_and(rooted);
        let hook = is_hook(entry) && !value.is_empty() && !IMAGE_HOOKS.contains(&(entry, value));
        let refused = FORBIDDEN_KEYS.iter().any(|word| lower.contains(word))
            || (MUST_BE_TRUE.contains(&last) && !truthy)
            || (MUST_BE_FALSE.contains(&last) && !falsy)
            || moved
            || overridden
            || hook;
        if refused {
            return Err(Failure::AptConfig(key.to_owned()));
        }
    }
    match DIRECTORIES
        .iter()
        .zip(&directories)
        .find(|(_, seen)| !**seen)
    {
        Some(((name, _), _)) => Err(Failure::AptUnset(name)),
        None => Ok(()),
    }
}

/// Reads the apt configuration in `container` with `apt-config dump`, as
/// the step `step`, and refuses one [`check_apt_config`] refuses. Nothing
/// the cell gives apt is in the dump: the bundle and its host settings
/// are given on apt's command line ([`ca::apt_options`]), so the dump the
/// image starts with and the one after the install are held to the same
/// settings.
///
/// # Errors
///
/// As [`check_apt_config`], and the failed step, or output on its error
/// stream, otherwise.
pub(crate) fn require_apt_config(
    run: &mut impl Run,
    step: &'static str,
    container: &str,
) -> Result<(), Failure> {
    check_apt_config(
        step,
        &checked_output(
            run,
            &Step::new(step, ["exec", container, "apt-config", "dump"]),
        )?,
    )
}

/// One file's size and SHA-256, as [`MEASURE`] printed them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Measured {
    /// The file's name, without its directory.
    pub(crate) file: String,
    pub(crate) size: u64,
    pub(crate) sha256: Digest,
}

/// Reads [`MEASURE`] output, printed by the step `step`.
///
/// # Errors
///
/// Returns [`Failure::UnexpectedOutput`] for a line that is not a size, a
/// digest and a path.
pub(crate) fn parse_measured(step: &'static str, text: &str) -> Result<Vec<Measured>, Failure> {
    text.lines()
        .enumerate()
        .map(|(index, line)| {
            measured(line).ok_or(Failure::UnexpectedOutput {
                step,
                line: index + 1,
            })
        })
        .collect()
}

fn measured(line: &str) -> Option<Measured> {
    let (size, rest) = line.split_once(' ')?;
    let (digest, path) = rest.split_once("  ")?;
    let file = path.rsplit('/').next().filter(|file| !file.is_empty())?;
    Some(Measured {
        file: file.to_owned(),
        size: size.parse().ok()?,
        sha256: Digest::parse_hex(digest)?,
    })
}

/// Measures `paths` in `container` with the step `step`.
///
/// # Errors
///
/// Returns the failed step, or [`Failure::UnexpectedOutput`].
pub(crate) fn measure(
    run: &mut impl Run,
    step: &'static str,
    container: &str,
    paths: &[&str],
) -> Result<Vec<Measured>, Failure> {
    let mut measure = Step::new(step, ["exec", container, "sh", "-c", MEASURE, "sh"]);
    measure.args.extend(paths.iter().map(Into::into));
    parse_measured(step, &run_step(run, &measure)?)
}

/// Measures the one file `path` in `container` with the step `step`.
///
/// # Errors
///
/// Returns the failed step, or [`Failure::UnexpectedOutput`] unless the
/// step printed exactly one measurement.
pub(crate) fn measure_one(
    run: &mut impl Run,
    step: &'static str,
    container: &str,
    path: &str,
) -> Result<Measured, Failure> {
    let mut measured = measure(run, step, container, &[path])?.into_iter();
    match (measured.next(), measured.next()) {
        (Some(one), None) => Ok(one),
        _ => Err(Failure::UnexpectedOutput { step, line: 1 }),
    }
}

/// The name apt gives the list file it fetched from `path` under the
/// snapshot: the URL without its scheme, with `_` and `~` escaped and
/// each `/` turned into `_`.
pub(crate) fn list_file(def: &Definition, path: &str) -> String {
    let url = format!("{}/{path}", def.snapshot.url());
    let bare = url.strip_prefix("https://").unwrap_or(&url);
    let quoted = bare.replace('_', "%5f").replace('~', "%7e");
    format!("{LISTS}/{}", quoted.replace('/', "_"))
}

/// Reads `sha256sum` output for standard input: one `<sha256>  -` line.
///
/// # Errors
///
/// Returns [`Failure::UnexpectedOutput`] for anything else.
fn parse_sha256sum(step: &'static str, text: &str) -> Result<Digest, Failure> {
    text.strip_suffix("  -\n")
        .filter(|digest| !digest.contains('\n'))
        .and_then(Digest::parse_hex)
        .ok_or(Failure::UnexpectedOutput { step, line: 1 })
}

/// The SHA-256 of `bytes`, taken in `container` with the step `step` from
/// the bytes themselves, given on its standard input: what is measured is
/// exactly what the caller holds, not a file read again.
///
/// # Errors
///
/// Returns the failed step, or [`Failure::UnexpectedOutput`].
pub(super) fn measure_bytes(
    run: &mut impl Run,
    step: &'static str,
    container: &str,
    bytes: &[u8],
) -> Result<Digest, Failure> {
    let measure = Step {
        stdin: Some(bytes.to_vec()),
        ..Step::new(step, ["exec", "-i", container, SHA256SUM])
    };
    parse_sha256sum(step, &run_step(run, &measure)?)
}

/// Verifies the release file apt fetched with `sqv` against the image's
/// archive keyring, requires the verified text to be the release the pins
/// name, then reads the `Packages` index for `arch` once, checks those
/// bytes against the size and SHA-256 the release lists for it, and
/// parses the same bytes.
///
/// # Errors
///
/// Returns [`Failure::Index`] if `sqv` names no signer or reports anything
/// else, the release is not the pinned one, is for another suite or lists
/// no single entry for the index, or one larger than [`INDEX_LIMIT`], or
/// the index differs from its entry or does not parse;
/// [`Failure::OutputLimit`] for a release or an index longer than allowed;
/// and the first failed step otherwise.
fn verified_index(
    run: &mut impl Run,
    def: &Definition,
    arch: Arch,
    container: &str,
) -> Result<Index, Failure> {
    let suite = &def.snapshot.suite;
    let list = list_file(def, &format!("dists/{suite}/InRelease"));
    let release_limit = RELEASE_LIMIT.to_string();
    let verify = Step {
        limit: RELEASE_LIMIT,
        ..Step::new(
            "verify release",
            [
                "exec",
                container,
                "sh",
                "-c",
                VERIFY,
                "sh",
                KEYRING,
                &list,
                &release_limit,
            ],
        )
    };
    let verified = run.run(&verify)?;
    require_success(&verify, &verified)?;
    index::signers(&verified.stderr).map_err(Failure::Index)?;
    let release = verified.stdout;
    let found = measure_bytes(run, "measure release", container, &release)?;
    if found != def.snapshot.release {
        return Err(Failure::Index(IndexError::ReleaseNotPinned {
            expected: def.snapshot.release,
            found,
        }));
    }
    let path = format!(
        "{}/binary-{}/Packages",
        def.snapshot.component,
        arch.debian()
    );
    let expected = index::release_entry(&release, suite, &path).map_err(Failure::Index)?;
    let limit = usize::try_from(expected.0)
        .ok()
        .filter(|size| *size <= INDEX_LIMIT)
        .ok_or_else(|| {
            Failure::Index(IndexError::TooLarge {
                path: path.clone(),
                size: expected.0,
                limit: INDEX_LIMIT as u64,
            })
        })?;
    let list = list_file(def, &format!("dists/{suite}/{path}"));
    let read = Step {
        limit,
        ..Step::new(
            "read index",
            ["exec", container, "sh", "-c", READ_INDEX, "sh", &list],
        )
    };
    let bytes = run_bytes(run, &read)?;
    let digest = measure_bytes(run, "measure index", container, &bytes)?;
    let found = (u64::try_from(bytes.len()).unwrap_or(u64::MAX), digest);
    if found != expected {
        return Err(Failure::Index(IndexError::IndexMismatch {
            path,
            expected,
            found,
        }));
    }
    index::parse_packages(&bytes).map_err(Failure::Index)
}

/// Reads `<os>/<arch>`, each part one or more lowercase ASCII letters or
/// digits, from output that holds that one line and nothing else, with or
/// without a final newline.
fn platform_line(stdout: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(stdout).ok()?;
    let line = text.strip_suffix('\n').unwrap_or(text);
    let (os, arch) = line.split_once('/')?;
    let part = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    };
    (part(os) && part(arch)).then_some(line)
}

/// Starts a builder container from the pinned platform image, with the
/// snapshot as its only apt source, and returns the snapshot's signed
/// `Packages` index for `arch`, verified in code.
///
/// The run owns the base image only if the engine said it had no such
/// image: then the image is recorded as pulled before the pull, so
/// teardown removes it even after a pull that failed or was interrupted. A
/// base image the engine already held for the pinned platform is reused,
/// never pulled or recorded, so teardown leaves it. The container, named
/// `container`, is recorded before it is created.
///
/// In the container, every apt source but the cell's is removed and the
/// image's apt configuration is checked; the run-local CA bundle is built
/// ([`ca::build`]); apt updates through it, for the snapshot's host only;
/// the release file is verified and must be the pinned one, the index is
/// checked against it; and the index must list the pinned CA package
/// ([`ca::check_index`]). The bundle stays in the container until the
/// install removes it.
///
/// # Errors
///
/// Returns [`Failure::Definition`] if `arch` has no platform pin, before
/// any step runs; the probe's failure, with nothing recorded or pulled, if
/// the engine cannot say whether it holds the image; and the first failed
/// step or check otherwise.
pub(crate) fn prepare(
    run: &mut impl Run,
    def: &Definition,
    arch: Arch,
    dir: &RunDir,
    state: &mut State<impl Staging>,
    container: &str,
) -> Result<Index, Failure> {
    let digest = def
        .image
        .platforms
        .iter()
        .find(|(pinned, _)| *pinned == arch)
        .map(|(_, digest)| *digest)
        .ok_or_else(|| {
            Failure::Definition(vec![DefinitionError::MissingArch {
                arch: arch.debian(),
            }])
        })?;
    let image = format!("{}@sha256:{digest}", def.image.repository);
    let platform = format!("linux/{}", arch.debian());
    if base_presence(run, &image, &platform)? == Presence::Absent {
        state.record(dir, Object::Pulled(image.clone()))?;
        run_step(
            run,
            &Step::new("pull image", ["pull", "--platform", &platform, &image]),
        )?;
    }
    state.record(dir, Object::Container(container.to_owned()))?;
    run_step(
        run,
        &Step::new(
            "start builder",
            [
                "run",
                "-d",
                "--name",
                container,
                "--platform",
                &platform,
                "-e",
                "DEBIAN_FRONTEND=noninteractive",
                &image,
                "sleep",
                "infinity",
            ],
        ),
    )?;
    run_step(
        run,
        &Step {
            stdin: Some(sources(def).into_bytes()),
            ..Step::new(
                "write sources",
                ["exec", "-i", container, "sh", "-c", WRITE_SOURCES],
            )
        },
    )?;
    require_sources(run, "list sources", container, &[CELL_SOURCE])?;
    require_apt_config(run, "apt-config dump", container)?;
    ca::build(run, def, container)?;
    // No file the update writes may grow past the largest index the cell
    // reads.
    let fsize = format!("--fsize={INDEX_LIMIT}");
    let mut update = Step::new(UPDATE, ["exec", container, "prlimit", &fsize, "apt-get"]);
    update
        .args
        .extend(ca::apt_options(def).into_iter().map(Into::into));
    update.args.push("update".into());
    check_apt_update(&run.run(&update)?)?;
    let index = verified_index(run, def, arch, container)?;
    ca::check_index(&def.ca, &index).map_err(Failure::Ca)?;
    Ok(index)
}
