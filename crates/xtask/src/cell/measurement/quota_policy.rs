// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! APT policy and observation commands for the signed snapshot quota replay.

use super::*;
use crate::cell::archive;

pub(super) fn policy(def: &Definition, arch: Arch) -> (String, String) {
    let source = format!(
        "{}Architectures: {}\nArchitectures-Remove: all\nTargets: Packages\n",
        archive::sources(def),
        arch.debian()
    );
    let config = format!(
        r#"// IronAFS snapshot quota policy, format 1
Dir::Etc "{WORK}/etc";
Dir::Etc::main "/dev/null";
Dir::Etc::parts "{WORK}/etc/conf.d";
Dir::Etc::sourcelist "{WORK}/etc/sources.list";
Dir::Etc::sourceparts "{WORK}/etc/sources.list.d";
Dir::Etc::netrc "{WORK}/etc/auth.conf";
Dir::Etc::netrcparts "{WORK}/etc/empty";
Dir::Etc::preferences "{WORK}/etc/preferences";
Dir::Etc::preferencesparts "{WORK}/etc/empty";
Dir::State "{WORK}";
Dir::State::status "/var/lib/dpkg/status";
Dir::State::lists "{WORK}/lists/";
Dir::State::extended_states "{WORK}/extended_states";
Dir::Cache "{WORK}";
Dir::Cache::archives "{WORK}/archives/";
Dir::Cache::pkgcache "";
Dir::Cache::srcpkgcache "";
Dir::Log "{WORK}/log/";
APT::Sandbox::User "_apt";
APT::Update::Error-Mode "any";
Acquire::Retries "0";
Acquire::Languages "none";
Acquire::IndexTargets::deb::DEP-11::DefaultEnabled "false";
Acquire::PDiffs "false";
Acquire::By-Hash "true";
Acquire::Check-Date "true";
Acquire::Check-Valid-Until "true";
Acquire::https::Timeout "12";
Acquire::CompressionTypes::Order {{ "xz"; "gz"; }};
Debug::pkgAcquire::Worker "true";
APT::Color "false";
Dpkg::Progress-Fancy "false";
"#
    );
    (config, source)
}

pub(super) const SETUP: &str = r#"set -eu
work=$1
umask 022
test "$(stat -c '%u:%g:%a' "$work")" = 0:0:755
test -z "$(ls -A -- "$work")"
mkdir -m 0755 "$work/etc" "$work/lists" "$work/archives" "$work/log"
mkdir -m 0755 "$work/etc/conf.d" "$work/etc/empty" "$work/etc/sources.list.d"
mkdir -m 1777 "$work/tmp"
mkdir -m 0700 "$work/lists/partial" "$work/archives/partial"
chown _apt:root "$work/lists/partial" "$work/archives/partial"
apt_uid=$(id -u _apt)
for child in lists/partial archives/partial; do
    test "$(stat -c '%u:%g:%a' "$work/$child")" = "$apt_uid:0:700"
    printf 'writable %s %s 0 700\n' "$child" "$apt_uid"
done
install -m 0644 /dev/null "$work/etc/auth.conf"
cp /var/lib/apt/extended_states "$work/extended_states" 2>/dev/null || touch "$work/extended_states"
cat > "$work/apt.conf"
"#;

const SAMPLE: &str = r#"
sample() {
    ms=$(awk '{printf "%.0f", $1 * 1000}' /proc/uptime)
    printf 'sample %s %s ' "$1" "$ms"
    stat -f -c '%S %b %f %c %d' "$work"
}
"#;

pub(super) const UPDATE_SCRIPT: &str = r#"
set -eu
export APT_CONFIG="$work/apt.conf" TMPDIR="$work/tmp"
paths='/etc/apt /var/lib/apt /var/cache/apt /tmp /var/tmp /run /var/log /dev/shm'
ambient() {
    for path in $paths; do
        if [ -d "$path" ]; then find "$path" -xdev -printf '%p %y %s %T@\n'; fi
    done | LC_ALL=C sort | sha256sum
}
mounts() {
    printf 'outside %s' "$1"
    for path in / $paths; do
        if [ -d "$path" ]; then printf ' %s:' "$path"; stat -f -c '%t:%i:%f:%d' "$path" | tr -d '\n'; fi
    done
    printf '\n'
}
rx() {
    awk 'NR>2 && $1 != "lo:" {total += $2} END {printf "%.0f\n", total}' /proc/net/dev
}
printf 'apt_version '
apt-get --version | sed -n '1p'
before=$(ambient)
mounts setup
printf 'net setup %s\n' "$(rx)"
sample setup
trace=missing
if command -v strace >/dev/null; then
    probe="$work/tmp/trace-probe"
    if control=$(timeout -k 1s 3s strace -f -yy -e trace=openat,write,unlink,unlinkat,wait4 \
        sh -c 'sh -c '\''printf probe > "$1"; rm -- "$1"'\'' sh "$1" & wait' sh "$probe" 2>&1) &&
        printf '%s\n' "$control" | grep -q '\[pid .*write(.*<.*/trace-probe>' &&
        printf '%s\n' "$control" | grep -q 'unlink.*trace-probe'; then
        trace=qualified
    else
        trace=unqualified
    fi
    rm -f -- "$probe"
fi
printf 'trace %s\n' "$trace"
if [ "$trace" = qualified ]; then
    set -- strace -f -yy -s 0 -e trace=open,openat,openat2,creat,write,writev,pwrite64,copy_file_range,rename,renameat,renameat2,unlink,unlinkat,mkdir,mkdirat "$@"
fi
timeout -k 3s 45s "$@" >&2 &
apt_pid=$!
n=0
while kill -0 "$apt_pid" 2>/dev/null; do
    sample update
    if [ "$((n % 4))" -eq 0 ]; then
        mounts update
        current=$(ambient)
        if [ "$current" = "$before" ]; then printf 'outside_paths same\n'; else printf 'outside_paths changed\n'; fi
    fi
    n=$((n+1))
    sleep 0.25
done
result=0
wait "$apt_pid" || result=$?
sample terminal
printf 'net terminal %s\n' "$(rx)"
mounts terminal
after=$(ambient)
if [ "$before" = "$after" ]; then printf 'ambient same\n'; else printf 'ambient changed\n'; fi
find "$work/lists" "$work/tmp" -xdev -type f -printf 'file %p %s\n'
printf 'exit %s\n' "$result"
exit "$result"
"#;

pub(super) fn sample_script(body: &str) -> String {
    format!("work=$1\nshift\n{SAMPLE}\n{body}")
}

pub(super) const VERIFY_MONITOR: &str = r#"work=$1
shift
observe() {
    ms=$(awk '{printf "%.0f", $1 * 1000}' /proc/uptime)
    counters=$(stat -f -c '%S %b %f %c %d' "$work") || return
    printf 'quota_verify_sample %s %s %s\n' "$1" "$ms" "$counters" >&2
}
observe baseline
"$@" &
child=$!
while kill -0 "$child" 2>/dev/null; do
    observe update
    sleep 0.025
done
result=0
wait "$child" || result=$?
observe terminal
exit "$result"
"#;

pub(super) const RESIDUE: &str = r#"set -eu
test -d "$1/lists/partial"
test -d "$1/tmp"
total=0
for name in lists/partial lists/auxfiles tmp; do
    dir="$1/$name"
    if [ "$name" = lists/auxfiles ] && [ ! -e "$dir" ] && [ ! -L "$dir" ]; then continue; fi
    test -d "$dir"
    test ! -L "$dir"
    entries=$(find "$dir" -xdev -mindepth 1 -printf x)
    total=$((total + ${#entries}))
done
printf '%s\n' "$total"
"#;
