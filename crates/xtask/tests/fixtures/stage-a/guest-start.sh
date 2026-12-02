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

base=/opt/ironafs-a6
input=/dev/disk/by-id/virtio-a6-input
evidence=/dev/disk/by-id/virtio-a6-evidence
test "$(ls /sys/class/net)" = lo
test "$(blockdev --getro "$input")" = 1
test "$(blockdev --getro "$evidence")" = 0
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
python3 - "$CARGO_HOME/config.toml" <<'PY'
import sys
from pathlib import Path
path = Path(sys.argv[1])
config = path.read_text()
block = '[target.aarch64-unknown-linux-gnu]\nlinker = "aarch64-linux-gnu-gcc"\n\n'
if config.count(block) != 1:
    raise SystemExit("unexpected qualified guest configuration")
path.write_text(config.replace(block, ""))
PY

python3 "$mountpoint/driver/run.py" "$mountpoint/manifest.json"
