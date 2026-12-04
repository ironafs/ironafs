#!/bin/bash
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

set -euo pipefail
printf 'uid=%s mount_ns=%s cgroup_ns=%s\n' \
    "$(id -u)" "$(readlink /proc/self/ns/mnt)" "$(readlink /proc/self/ns/cgroup)"
awk '/^(Uid|Cap(Inh|Prm|Eff|Bnd|Amb)|NoNewPrivs):/ { print }' "/proc/$$/status"
findmnt -n -o TARGET,FSTYPE,OPTIONS --target /proc
findmnt -n -o TARGET,FSTYPE,OPTIONS --target /sys/fs/cgroup
findmnt -n -o TARGET,FSTYPE,OPTIONS --mountpoint /afs
test ! -r /afs
test ! -x /afs
printf 'afs_access=denied\n'
printf 'observer_cgroup='
cat /proc/self/cgroup

for pid in "$@"; do
    [[ "$pid" =~ ^[1-9][0-9]*$ ]] || exit 2
    read -r stamp _ < /proc/uptime
    printf 'sample time=%s pid=%s\n' "$stamp" "$pid"
    if ! cat "/proc/$pid/cgroup"; then
        printf 'unreadable pid=%s\n' "$pid"
    fi
done
