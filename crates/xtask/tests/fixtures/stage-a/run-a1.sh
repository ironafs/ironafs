#!/bin/bash
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

set -euo pipefail
test "${GITHUB_ACTIONS:-}" = true
if [[ -v PYTHONEXECUTABLE || -v __PYVENV_LAUNCHER__ ]]; then
    printf '%s\n' 'STAGE_A_MISSING=python-launcher-override' >&2
    exit 1
fi
case "$1" in
    python3) interpreter=/usr/bin/python3 ;;
    python3.11) interpreter=/usr/bin/python3.11 ;;
    *) exit 1 ;;
esac
test -x "$interpreter"
test -x /usr/bin/git
selected="$STAGE_A_DRIVER/selected/$IRONAFS_STAGE_A_RUNNER/$IRONAFS_STAGE_A_CONTEXT"
shopt -s nullglob
case "$IRONAFS_STAGE_A_CONTEXT" in
    fuse-unprivileged-gnu|fuse-unprivileged-musl)
        case "${IRONAFS_STAGE_A_GIT_VARIANT:-}" in
            global|xdg|explicit) selected+=".$IRONAFS_STAGE_A_GIT_VARIANT" ;;
            *) exit 1 ;;
        esac
        found=("$selected"/*.json)
        test "${#found[@]}" -eq 3
        manifests=()
        for phase in reachable omitted deciding; do
            test -f "$selected/$phase.json"
            manifests+=("$selected/$phase.json")
        done
        ;;
    *)
        manifests=("$selected"/*.json)
        test "${#manifests[@]}" -gt 0
        ;;
esac

case "$IRONAFS_STAGE_A_CONTEXT" in
    core-file-gnu|core-pipe-gnu)
        prior_pattern=$(sysctl -n kernel.core_pattern)
        prior_limit=$(sysctl -n kernel.core_pipe_limit)
        restore_core() {
            sudo sysctl -q -w "kernel.core_pattern=$prior_pattern" "kernel.core_pipe_limit=$prior_limit"
            if [[ -n "${root_core_dir:-}" ]]; then
                sudo rm -f -- "$root_core_dir/collector" "$root_core_dir/core"
                sudo rmdir -- "$root_core_dir"
            fi
        }
        trap restore_core EXIT
        ulimit -c unlimited
        if [[ "$IRONAFS_STAGE_A_CONTEXT" = core-pipe-gnu ]]; then
            root_core_dir=$(sudo mktemp -d /run/ironafs-stage-a-core.XXXXXXXX)
            sudo chmod 0700 "$root_core_dir"
            collector="$root_core_dir/collector"
            sudo tee "$collector" >/dev/null <<'COLLECTOR'
#!/bin/sh
umask 077
exec /usr/bin/cat > "$1"
COLLECTOR
            sudo chmod 0700 "$collector"
            core_pattern="|$collector $root_core_dir/core"
        else
            root_core_dir=''
            core_dir=$(mktemp -d "$RUNNER_TEMP/stage-a-core.XXXXXXXX")
            core_pattern="$core_dir/core.%p"
        fi
        export IRONAFS_STAGE_A_CORE_PATTERN="$core_pattern"
        sudo sysctl -q -w kernel.core_pipe_limit=16 "kernel.core_pattern=$core_pattern"
        ;;
    privileged-gnu)
        prior_dumpable=$(sysctl -n fs.suid_dumpable)
        trap 'sudo sysctl -q -w "fs.suid_dumpable=$prior_dumpable"' EXIT
        sudo sysctl -q -w fs.suid_dumpable=2
        ;;
    restricted-v6-*|namespace-v6only-*) ;;
    statvfs-*)
        filesystem_dir=$(mktemp -d "$RUNNER_TEMP/stage-a-filesystem.XXXXXXXX")
        mkdir "$filesystem_dir"/{tmpfs,reserved}
        trap 'sudo umount "$filesystem_dir/reserved" 2>/dev/null || true
              sudo umount "$filesystem_dir/tmpfs" 2>/dev/null || true' EXIT
        sudo mount -t tmpfs -o size=1m,mode=1777 tmpfs "$filesystem_dir/tmpfs"
        truncate -s 64M "$filesystem_dir/reserved.img"
        mkfs.ext4 -q -m 5 "$filesystem_dir/reserved.img"
        sudo mount -o loop "$filesystem_dir/reserved.img" "$filesystem_dir/reserved"
        sudo chmod 1777 "$filesystem_dir/reserved"
        export IRONAFS_OS_TEST_TMPFS="$filesystem_dir/tmpfs" IRONAFS_OS_TEST_RESERVED="$filesystem_dir/reserved"
        ;;
    workspace|native-gnu|native-musl|glibc-2-28|glibc-2-28-fuse|fuse-*|fuzz-replay) ;;
    *) exit 1 ;;
esac

for manifest in "${manifests[@]}"; do
    "$interpreter" -E -S "$STAGE_A_DRIVER/run.py" "$manifest" \
        --repository "$PWD" --base-repository "$PWD/.stage-a-base"
done
