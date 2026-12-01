// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for combining a command's result with its teardown's, and for
//! the text of the shell scripts the builder runs.

use super::{Failure, archive, ca, finish, install};

fn step_failure(name: &'static str) -> Failure {
    Failure::Step {
        name,
        code: Some(1),
        detail: String::new(),
    }
}

#[test]
fn finish_both_ok_returns_the_value() {
    assert_eq!(finish(Ok(7), Ok(())), Ok(7));
}

#[test]
fn finish_command_failure_is_returned_after_clean_teardown() {
    assert_eq!(
        finish::<()>(Err(step_failure("apt-get update")), Ok(())),
        Err(step_failure("apt-get update"))
    );
}

#[test]
fn finish_teardown_failure_is_reported_after_success() {
    assert_eq!(
        finish(Ok(7), Err(step_failure("remove container"))),
        Err(step_failure("remove container"))
    );
}

#[test]
fn finish_reports_both_failures() {
    assert_eq!(
        finish::<()>(
            Err(step_failure("apt-get update")),
            Err(step_failure("remove container"))
        ),
        Err(Failure::AndTeardown {
            failure: Box::new(step_failure("apt-get update")),
            teardown: Box::new(step_failure("remove container")),
        })
    );
}

#[test]
fn teardown_failure_names_no_command_that_does_not_exist() {
    assert_eq!(
        Failure::Teardown(vec![step_failure("remove container")]).to_string(),
        "teardown left 1 failures; what was not removed stays recorded in the run \
         directory:\n  step remove container failed with exit code 1:\n"
    );
}

#[test]
fn missing_cell_source_is_reported_as_missing() {
    assert_eq!(
        Failure::OtherSources(vec![]).to_string(),
        "the builder lists no apt source, though the cell's own is required at this step"
    );
}

#[test]
fn builder_scripts_keep_their_reviewed_text_byte_for_byte() {
    // Every shell script the cell's modules hold, each beside its text
    // written out in full: an independent copy, never built from the
    // constants and fragments the script is built from, so a change to a
    // shared fragment that changes any script's text fails here.
    for (name, script, reviewed) in [
        (
            "ca::FETCH",
            ca::FETCH,
            r#"set -eu
host=$1
url=$2
sha256=$3
size=$4
rm -rf /var/cache/ironafs-cell-ca
mkdir /var/cache/ironafs-cell-ca
chown _apt /var/cache/ironafs-cell-ca
prlimit --fsize="$size" /usr/lib/apt/apt-helper \
    -o "Acquire::https::$host::Verify-Peer=false" \
    -o "Acquire::https::$host::Verify-Host=false" \
    download-file "$url" /var/cache/ironafs-cell-ca/ca.deb "SHA256:$sha256"
"#,
        ),
        (
            "ca::LIST",
            ca::LIST,
            r"set -eu
set -o pipefail
dpkg-deb --fsys-tarfile /run/ironafs-cell-ca/ca.deb | tar -t --quoting-style=escape -f -
",
        ),
        (
            "ca::BUILD",
            ca::BUILD,
            r#"set -eu
set -o pipefail
umask 022
rm -rf /run/ironafs-cell-trust
mkdir -m 0755 /run/ironafs-cell-trust
for member in "$@"; do
    dpkg-deb --fsys-tarfile /run/ironafs-cell-ca/ca.deb |
        tar -x -O -f - -- "./usr/share/ca-certificates/$member"
done > /run/ironafs-cell-trust/ca.pem
chmod 0644 /run/ironafs-cell-trust/ca.pem
"#,
        ),
        (
            "install::DOWNLOAD",
            install::DOWNLOAD,
            r#"set -eu
limit=$1
shift
rm -rf /var/cache/cell
mkdir /var/cache/cell
chown _apt /var/cache/cell
cd /var/cache/cell
prlimit --fsize="$limit" apt-get download "$@"
"#,
        ),
        (
            "install::INSTALL",
            install::INSTALL,
            r#"set -eu
dpkg -i -- "$@"
rm -rf /run/ironafs-cell-packages
"#,
        ),
        (
            "install::REMOVE_SOURCES",
            install::REMOVE_SOURCES,
            r#"lists=/var/lib/apt/lists
set -eu
for path in "$@" "$lists"/* "$lists"/.[!.]* "$lists"/..?*; do
    rm -rf -- "$path"
done
set -eu
for path in "$@" "$lists"/* "$lists"/.[!.]* "$lists"/..?*; do
    if [ -e "$path" ] || [ -L "$path" ]; then
        printf '%s\n' "$path"
    fi
done
"#,
        ),
        (
            "install::LEFT_BEHIND",
            install::LEFT_BEHIND,
            r#"lists=/var/lib/apt/lists
set -eu
for path in "$@" "$lists"/* "$lists"/.[!.]* "$lists"/..?*; do
    if [ -e "$path" ] || [ -L "$path" ]; then
        printf '%s\n' "$path"
    fi
done
"#,
        ),
        (
            "archive::WRITE_SOURCES",
            archive::WRITE_SOURCES,
            r"set -eu
rm -rf /etc/apt/sources.list /etc/apt/sources.list.d
mkdir /etc/apt/sources.list.d
cat > /etc/apt/sources.list.d/cell.sources
printf '#!/bin/sh\nexit 101\n' > /usr/sbin/policy-rc.d
chmod 0755 /usr/sbin/policy-rc.d
",
        ),
        (
            "archive::LIST_SOURCES",
            archive::LIST_SOURCES,
            r#"etc=/etc/apt
set -eu
cd -- "$etc"
if [ -e sources.list ] || [ -L sources.list ]; then echo sources.list; fi
if [ -e sources.list.d ] || [ -L sources.list.d ]; then ls -A sources.list.d/; fi
"#,
        ),
        (
            "archive::STAGE",
            archive::STAGE,
            r#"set -eu
from=$1
to=$2
for dir in "$from" "$(dirname -- "$to")"; do
    while [ "$dir" != / ]; do
        if [ -L "$dir" ]; then
            printf '%s\n' "$dir"
            exit 0
        fi
        dir=$(dirname -- "$dir")
    done
done
if [ ! -d "$from" ]; then
    printf '%s\n' "$from"
    exit 0
fi
rm -rf -- "$to"
mkdir -m 0700 -- "$to"
refused=0
for path in "$from"/* "$from"/.[!.]* "$from"/..?*; do
    [ -e "$path" ] || [ -L "$path" ] || continue
    if [ -L "$path" ] || [ ! -f "$path" ]; then
        printf '%s\n' "$path"
        refused=1
    fi
done
[ "$refused" -eq 0 ] || exit 0
for path in "$from"/* "$from"/.[!.]* "$from"/..?*; do
    [ -e "$path" ] || [ -L "$path" ] || continue
    cp -P -- "$path" "$to"/
done
for path in "$to"/* "$to"/.[!.]* "$to"/..?*; do
    [ -e "$path" ] || [ -L "$path" ] || continue
    if [ -L "$path" ] || [ ! -f "$path" ]; then
        printf '%s\n' "$path"
    fi
done
"#,
        ),
        (
            "archive::LIST_STAGED",
            archive::LIST_STAGED,
            r#"set -eu
dir=$1
set --
for path in "$dir"/* "$dir"/.[!.]* "$dir"/..?*; do
    [ -e "$path" ] || [ -L "$path" ] || continue
    set -- "$@" "$path"
done
"#,
        ),
        (
            "archive::MEASURE",
            archive::MEASURE,
            r#"set -eu
for path in "$@"; do
    size=$(stat -c %s -- "$path")
    printf '%s ' "$size"
    sha256sum -- "$path"
done
"#,
        ),
        (
            "archive::VERIFY",
            archive::VERIFY,
            r#"set -eu
dir=$(mktemp -d)
trap 'rm -rf -- "$dir"' EXIT
prlimit --fsize="$3" sqv --keyring "$1" --message --output "$dir/Release" "$2" >&2
cat -- "$dir/Release"
"#,
        ),
        (
            "archive::READ_INDEX",
            archive::READ_INDEX,
            r#"set -eu
set -- "$1"*
[ "$#" -eq 1 ]
exec /usr/lib/apt/apt-helper cat-file "$1"
"#,
        ),
    ] {
        assert_eq!(script, reviewed, "{name}");
    }
}
