#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

set -euo pipefail

mkdir -p /tmp/results /mnt/results
: > /tmp/results/results.jsonl

results_mounted=0
HELPER_PID=""
HELPER_CTL=""
FIXTURE_DIR=""

stop_rtcwake_helper() {
  local ctl="$1" pid="$2"
  if [ -n "$ctl" ] && [ -d "$ctl" ]; then
    : > "$ctl/stop" || true
  fi
  if [ -n "$pid" ]; then
    local i=0
    while kill -0 "$pid" 2>/dev/null && [ "$i" -lt 40 ]; do
      sleep 0.05
      i=$((i + 1))
    done
    if kill -0 "$pid" 2>/dev/null; then
      kill -KILL "$pid" 2>/dev/null || true
    fi
    wait "$pid" 2>/dev/null || true
  fi
  HELPER_PID=""
  HELPER_CTL=""
}

finish_guest() {
  local exit_code=$?
  set +e
  stop_rtcwake_helper "$HELPER_CTL" "$HELPER_PID"
  if [ -n "$FIXTURE_DIR" ] && [ -d "$FIXTURE_DIR" ]; then
    rm -rf --one-file-system -- "$FIXTURE_DIR"
    FIXTURE_DIR=""
  fi
  if [ "$results_mounted" -eq 1 ]; then
    cp -r --no-preserve=mode,ownership /tmp/results/. /mnt/results/
    sync
    umount /mnt/results
    results_mounted=0
  fi
  sync
  printf '\n[guest] exit_code=%s\n' "$exit_code"
  printf '[guest] END_OF_RUN\n'
  sleep 1
  # isa-debug-exit at iobase 0xf4 (244): writing 0x15 (21, octal 025) makes QEMU exit with 2*21+1 = 43.
  printf '\025' | dd of=/dev/port bs=1 count=1 seek=244 conv=notrunc status=none
  printf '[guest] FATAL: isa-debug-exit write returned unexpectedly\n'
}
trap finish_guest EXIT

fail_guest() {
  local msg="$1"
  printf 'FATAL: %s\n' "$msg"
  printf '%s\n' "$msg" > /tmp/results/guest_error.txt
  exit 1
}

mount_results_disk() {
  local dev="" i=0
  while [ "$i" -lt 40 ]; do
    if [ -b /dev/disk/by-label/RESULTS ]; then
      dev="/dev/disk/by-label/RESULTS"
      break
    fi
    dev=$(blkid -L RESULTS 2>/dev/null || true)
    if [ -n "$dev" ] && [ -b "$dev" ]; then
      break
    fi
    sleep 0.25
    i=$((i + 1))
  done
  if [ -z "$dev" ] || [ ! -b "$dev" ]; then
    fail_guest "RESULTS disk not found"
  fi
  mount -t vfat "$dev" /mnt/results
  results_mounted=1
}

read_suspend_stat() {
  local name="$1"
  local path="/sys/power/suspend_stats/${name}"
  if [ ! -r "$path" ]; then
    fail_guest "${path} is not readable"
  fi
  tr -d '[:space:]' < "$path"
}

dump_suspend_stats() {
  local out="$1"
  : > "$out"
  if [ -d /sys/power/suspend_stats ]; then
    local f
    for f in /sys/power/suspend_stats/*; do
      if [ -r "$f" ] && [ -f "$f" ]; then
        printf '%s=%s\n' "$(basename "$f")" "$(tr -d '[:space:]' < "$f")" >> "$out"
      fi
    done
  fi
}

start_rtcwake_helper() {
  local ctl="$1"
  HELPER_CTL="$ctl"
  rm -f "$ctl/stop" "$ctl/request" "$ctl/request.tmp" "$ctl/done" "$ctl/done.tmp" "$ctl/rtcwake.log"
  # Keep only the capabilities rtcwake needs, outside the test's unshare/setpriv wrapper.
  setpriv \
    --bounding-set=-all,+sys_admin,+sys_time,+wake_alarm,+dac_override \
    --no-new-privs --inh-caps=-all --ambient-caps=-all -- \
    bash -c '
      set -euo pipefail
      ctl="$1"
      while [ ! -f "$ctl/stop" ]; do
        if [ -f "$ctl/request" ]; then
          secs=$(tr -d "[:space:]" < "$ctl/request")
          rm -f "$ctl/request"
          rc=0
          if [[ "$secs" =~ ^[0-9]+$ ]] && [ "$secs" -ge 1 ] && [ "$secs" -le 300 ]; then
            rtcwake -m mem -s "$secs" >"$ctl/rtcwake.log" 2>&1 || rc=$?
          else
            printf "invalid sleep seconds: %s\n" "$secs" >"$ctl/rtcwake.log"
            rc=2
          fi
          printf "%s\n" "$rc" >"$ctl/done.tmp"
          mv "$ctl/done.tmp" "$ctl/done"
        fi
        sleep 0.05
      done
    ' _ "$ctl" </dev/null &
  HELPER_PID=$!
}

mount_results_disk

if [ ! -r /mnt/seed/case.tsv ]; then
  fail_guest "missing /mnt/seed/case.tsv"
fi
IFS=$'\t' read -r bin_label case_name expect_mode expect_substr < /mnt/seed/case.tsv || true
if [ -z "${bin_label:-}" ] || [ -z "${case_name:-}" ] || [ -z "${expect_mode:-}" ]; then
  fail_guest "malformed /mnt/seed/case.tsv"
fi

printf '[guest] case: binary=%s name=%s expect=%s\n' "$bin_label" "$case_name" "$expect_mode"
printf '[guest] kernel: '
uname -a
printf '[guest] power state: '
cat /sys/power/state
if [ -f /sys/power/mem_sleep ]; then
  if grep -qw deep /sys/power/mem_sleep; then
    printf 'deep\n' > /sys/power/mem_sleep
  fi
  printf '[guest] mem_sleep: '
  cat /sys/power/mem_sleep
fi
ls -l /dev/rtc0
printf '[guest] network links:\n'
ip -br link
ip link set lo up

modprobe fuse || true
if [ ! -c /dev/fuse ]; then
  fail_guest "/dev/fuse is missing in guest"
fi
if ! grep -qw mem /sys/power/state; then
  fail_guest "measured nothing (ACPI mem sleep unavailable)"
fi
if [ -f /sys/power/mem_sleep ] && ! grep -q '\[deep\]' /sys/power/mem_sleep; then
  fail_guest "measured nothing (ACPI deep sleep unavailable)"
fi

for tool in rtcwake setpriv unshare umount timeout stat cat mktemp install readlink dd; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    fail_guest "required guest tool missing: $tool"
  fi
done

suspend_success_before=$(read_suspend_stat "success")
suspend_fail_before=$(read_suspend_stat "fail")
printf '%s\n' "$suspend_success_before" > /tmp/results/suspend_success_before.txt
printf '%s\n' "$suspend_fail_before" > /tmp/results/suspend_fail_before.txt
dump_suspend_stats /tmp/results/suspend_stats_before.txt
printf '[guest] suspend_stats before: success=%s fail=%s\n' \
  "$suspend_success_before" "$suspend_fail_before"
if [ "$suspend_success_before" != "0" ] || [ "$suspend_fail_before" != "0" ]; then
  fail_guest "guest already attempted sleep before case started (success=$suspend_success_before fail=$suspend_fail_before)"
fi

printf '/tmp/ironafs-core.%%p\n' > /proc/sys/kernel/core_pattern
ulimit -c unlimited

rm -rf /tmp/bins
cp -a /mnt/seed/bins /tmp/bins
chmod -R a+rx /tmp/bins
printf '[guest] binary digests:\n'
(cd /tmp/bins && find . -type f | sort | xargs sha256sum) | tee /tmp/results/guest_digests.txt

outside=$(readlink /proc/self/ns/mnt)
printf '[guest] outer mount namespace: %s\n' "$outside"

test_name="mount::tests::kernel::suspend::${case_name}"
FIXTURE_DIR=$(mktemp -d /tmp/ironafs-suspend.XXXXXXXXXX)
chmod 0755 "$FIXTURE_DIR"
ctl="$FIXTURE_DIR/suspend-ctl"
mkdir -p "$ctl"
chmod 0700 "$ctl"

install -m 0755 /tmp/bins/lab-tests "$FIXTURE_DIR/lab-tests"
install -m 0755 /tmp/bins/ironafs-rx-mount "$FIXTURE_DIR/ironafs-rx-mount"
install -m 0755 /tmp/bins/mount-socket-child "$FIXTURE_DIR/mount-socket-child"

start_rtcwake_helper "$ctl"
log_file="/tmp/results/test.log"
printf '\n=== [%s] %s (expect=%s) ===\n' "$bin_label" "$test_name" "$expect_mode"

status=0
timeout --signal=KILL 240s unshare --mount --propagation private --pid --fork --kill-child --mount-proc -- \
  setpriv --bounding-set=-all,+sys_admin,+dac_override,+setuid,+setgid,+setpcap,+kill \
  --no-new-privs --inh-caps=-all --ambient-caps=-all -- \
  env -u IRONAFS_MOUNT_TEST_ACTION -u IRONAFS_MOUNT_TEST_IO -u IRONAFS_MOUNT_PROCESS_CASE \
  "IRONAFS_MOUNT_TEST_OUTSIDE=$outside" \
  "IRONAFS_MOUNT_TEST_DIR=$FIXTURE_DIR" \
  "IRONAFS_SUSPEND_CTL=$ctl" \
  "IRONAFS_SUSPEND_BINARY=$bin_label" \
  "$FIXTURE_DIR/lab-tests" --ignored --exact "$test_name" --nocapture --color never \
  </dev/null >"$log_file" 2>&1 || status=$?

stop_rtcwake_helper "$ctl" "$HELPER_PID"
printf '%s\n' "$status" > /tmp/results/test_exit.txt
cat "$log_file"
grep -E '^\{"case":"' "$log_file" > /tmp/results/results.jsonl || true

suspend_success_after=$(read_suspend_stat "success")
suspend_fail_after=$(read_suspend_stat "fail")
printf '%s\n' "$suspend_success_after" > /tmp/results/suspend_success_after.txt
printf '%s\n' "$suspend_fail_after" > /tmp/results/suspend_fail_after.txt
dump_suspend_stats /tmp/results/suspend_stats_after.txt
printf '[guest] suspend_stats after: success=%s fail=%s\n' \
  "$suspend_success_after" "$suspend_fail_after"

printf '[guest] kernel PM/freezer dmesg lines:\n'
: > /tmp/results/dmesg_pm.txt
dmesg | grep -E 'PM:|Freezing|freezing|refusing to freeze|ACPI|rtc' | grep -vE '\+0x' | tail -n 80 | tee /tmp/results/dmesg_pm.txt || true

rm -rf --one-file-system -- "$FIXTURE_DIR"
FIXTURE_DIR=""
