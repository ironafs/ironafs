#!/bin/bash
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

set -euo pipefail
poweroff() {
    status=$?
    trap - EXIT
    sync
    systemctl poweroff --no-block
    exit "$status"
}
trap poweroff EXIT
if [[ -v PYTHONEXECUTABLE || -v __PYVENV_LAUNCHER__ ]]; then
    printf '%s\n' 'STAGE_A_MISSING=python-launcher-override' >&2
    exit 1
fi

base=/opt/ironafs-a6
by_id=/dev/disk/by-id/virtio-a6
input=$by_id-input
evidence=$by_id-evidence

check_pci() {
    local device="/sys/bus/pci/devices/0000:00:$1.0"
    local vendor=$2 model=$3 subsystem=$4 class=$5
    test "$(<"$device/vendor")" = "$vendor"
    test "$(<"$device/device")" = "$model"
    test "$(<"$device/subsystem_vendor")" = 0x1af4
    test "$(<"$device/subsystem_device")" = "$subsystem"
    [[ "$(<"$device/class")" == "$class"[0-9a-f][0-9a-f] ]]
}

check_disk() {
    local device path
    device=$(readlink -e "$1")
    test -b "$device"
    path=$(readlink -e "/sys/block/${device##*/}")
    [[ "$path" == */"0000:00:$2.0"/virtio*/block/"${device##*/}" ]]
    test "$(blockdev --getro "$device")" = "$3"
}

udevadm settle --timeout=30
test "$(ls /sys/class/net)" = lo
pci=(/sys/bus/pci/devices/*)
test "${#pci[@]}" = 5
check_pci 00 0x8086 0x29c0 0x1100 0x0600
check_pci 04 0x1af4 0x1001 0x0002 0x0100
check_pci 05 0x1af4 0x1001 0x0002 0x0100
check_pci 06 0x1af4 0x1001 0x0002 0x0100
check_pci 1f 0x8086 0x2918 0x1100 0x0601
disks=(/sys/block/vd*)
test "${#disks[@]}" = 3
check_disk "$by_id-boot" 04 0
check_disk "$input" 05 1
check_disk "$evidence" 06 0
test "$(blockdev --getsize64 "$evidence")" = 1048576
mountpoint=/run/ironafs-stage-a-input
mkdir -m 0700 "$mountpoint"
mount -t iso9660 -o ro,nosuid,nodev,noexec "$input" "$mountpoint"

export PATH="$base/rust/bin:/usr/bin:/bin"
export CARGO_HOME="$base/cargo"
export RUSTUP_HOME="$base/rustup"
export CARGO_NET_OFFLINE=true
export CARGO_BUILD_JOBS=2
test "$(readlink -f "$(rustup which --toolchain 1.100.0 rustc)")" = "$(readlink -f "$(command -v rustc)")"
test "$(readlink -f "$(rustup which --toolchain 1.100.0 cargo)")" = "$(readlink -f "$(command -v cargo)")"
grep -Fxq 'opt-level = 2' "$CARGO_HOME/config.toml"
test -x /usr/bin/python3
test -x /usr/bin/git
/usr/bin/python3 -I -S - "$CARGO_HOME/config.toml" <<'PY'
import sys
from pathlib import Path
path = Path(sys.argv[1])
config = path.read_text()
block = '[target.aarch64-unknown-linux-gnu]\nlinker = "aarch64-linux-gnu-gcc"\n\n'
if config.count(block) != 1:
    raise SystemExit("unexpected qualified guest configuration")
path.write_text(config.replace(block, ""))
PY

/usr/bin/python3 -E -S "$mountpoint/driver/run.py" "$mountpoint/manifest.json"
