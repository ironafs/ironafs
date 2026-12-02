#!/bin/bash
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

set -euo pipefail
test "${GITHUB_ACTIONS:-}" = true
interpreter=$1
case "$interpreter" in
    python3|python3.11) ;;
    *) exit 1 ;;
esac
export IRONAFS_STAGE_A_INTERPRETER="$interpreter"
selected="$STAGE_A_DRIVER/selected/$IRONAFS_STAGE_A_RUNNER/$IRONAFS_STAGE_A_CONTEXT"
shopt -s nullglob
manifests=("$selected"/*.json)
test "${#manifests[@]}" -gt 0

forward=(
    GITHUB_ACTIONS GITHUB_JOB GITHUB_SHA GITHUB_RUN_ID GITHUB_RUN_ATTEMPT GITHUB_TRIGGERING_ACTOR ImageVersion
    IRONAFS_STAGE_A_HEAD IRONAFS_STAGE_A_RUNNER IRONAFS_STAGE_A_CONTEXT IRONAFS_STAGE_A_INTERPRETER
)
transport=()
for variable in "${forward[@]}"; do
    value=${!variable-}
    if [[ -n "$value" ]]; then transport+=("$variable=$value"); fi
done

scope=( )
case "$IRONAFS_STAGE_A_CONTEXT" in
    core-file-gnu|core-pipe-gnu)
        core_dir=$(mktemp -d "$RUNNER_TEMP/stage-a-core.XXXXXXXX")
        ulimit -c unlimited
        export IRONAFS_CORE_DIR="$core_dir"
        core_pattern="$core_dir/core.%p"
        if [[ "$IRONAFS_STAGE_A_CONTEXT" = core-pipe-gnu ]]; then
            collector="$core_dir/collector"
            printf '#!/bin/sh\nexec /usr/bin/cat > "$1"\n' >"$collector"
            chmod 0755 "$collector"
            core_pattern="|$collector $core_dir/core"
        fi
        sudo sysctl -q -w kernel.core_pipe_limit=16 "kernel.core_pattern=$core_pattern"
        ;;
    privileged-gnu)
        sudo sysctl -q -w fs.suid_dumpable=2
        scope=(sudo -n env "PATH=$PATH" "CARGO_HOME=${CARGO_HOME:-$HOME/.cargo}"
               "RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}" "${transport[@]}")
        ;;
    restricted-v6-*)
        scope=(sudo -n systemd-run --quiet --wait --pipe --collect -p "User=$(id -un)"
               -p "WorkingDirectory=$PWD" -p 'RestrictAddressFamilies=~AF_INET6'
               --setenv="HOME=$HOME" --setenv="PATH=$PATH")
        for item in "${transport[@]}"; do scope+=(--setenv="$item"); done
        ;;
    namespace-v6only-*)
        bindv6only=0
        if [[ "$IRONAFS_STAGE_A_CONTEXT" = namespace-v6only-one-* ]]; then bindv6only=1; fi
        scope=(sudo -n env "PATH=$PATH" "CARGO_HOME=${CARGO_HOME:-$HOME/.cargo}"
               "RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}" "${transport[@]}"
               "IRONAFS_OS_TEST_BINDV6ONLY=$bindv6only" unshare --net -- /bin/bash -c
               'sysctl -q -w net.ipv6.bindv6only="$IRONAFS_OS_TEST_BINDV6ONLY" &&
                ip link set lo up && exec "$@"' --)
        ;;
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
    "${scope[@]}" "$interpreter" "$STAGE_A_DRIVER/run.py" "$manifest" \
        --repository "$PWD" --base-repository "$PWD/.stage-a-base"
done
