#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

set -euo pipefail

mkdir -p /tmp/results /mnt/results
printf 'FAIL: guest script did not finish\n' > /tmp/results/verdict.txt
: > /tmp/results/results.jsonl
: > /tmp/results/summary.txt

results_mounted=0
HELPER_PID=""
HELPER_CTL=""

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

cleanup() {
  local exit_code=$?
  set +e
  stop_rtcwake_helper "$HELPER_CTL" "$HELPER_PID"
  if [ "$results_mounted" -eq 1 ]; then
    cp -r --no-preserve=mode,ownership /tmp/results/. /mnt/results/
    sync
    umount /mnt/results
    results_mounted=0
  fi
  sync
  printf '\n[guest] exiting with status %s; powering off\n' "$exit_code"
  sleep 1
  poweroff -f
}
trap cleanup EXIT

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
    printf 'FATAL: RESULTS disk not found\n'
    return 1
  fi
  mount -t vfat "$dev" /mnt/results
  results_mounted=1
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
  printf 'FATAL: /dev/fuse is missing in guest\n'
  printf 'FAIL: /dev/fuse missing\n' > /tmp/results/verdict.txt
  exit 1
fi
if ! grep -qw mem /sys/power/state; then
  printf 'FATAL: ACPI mem sleep is not listed in /sys/power/state\n'
  printf 'FAIL: measured nothing (ACPI mem sleep unavailable)\n' > /tmp/results/verdict.txt
  exit 1
fi
if [ -f /sys/power/mem_sleep ] && ! grep -q '\[deep\]' /sys/power/mem_sleep; then
  printf 'FATAL: ACPI S3 (deep) sleep is not active in /sys/power/mem_sleep\n'
  printf 'FAIL: measured nothing (ACPI deep sleep unavailable)\n' > /tmp/results/verdict.txt
  exit 1
fi

for tool in rtcwake setpriv unshare umount timeout stat cat mktemp install readlink; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    printf 'FATAL: required guest tool missing: %s\n' "$tool"
    printf 'FAIL: missing tool %s\n' "$tool" > /tmp/results/verdict.txt
    exit 1
  fi
done

printf '/tmp/ironafs-core.%%p\n' > /proc/sys/kernel/core_pattern
ulimit -c unlimited

rm -rf /tmp/bins
cp -a /mnt/seed/bins /tmp/bins
chmod -R a+rx /tmp/bins
printf '[guest] binary digests:\n'
(cd /tmp/bins && find . -type f | sort | xargs sha256sum) | tee /tmp/results/guest-digests.txt

outside=$(readlink /proc/self/ns/mnt)
printf '[guest] outer mount namespace: %s\n' "$outside"

run_case() {
  local bin_label="$1"
  local bin_dir="$2"
  local case_name="$3"
  local expect_mode="$4"
  local expect_substr="${5:-}"
  local test_name="mount::tests::kernel::suspend::${case_name}"
  local fixture ctl status=0 log_file

  fixture=$(mktemp -d /tmp/ironafs-suspend.XXXXXXXXXX)
  chmod 0755 "$fixture"
  ctl="$fixture/suspend-ctl"
  mkdir -p "$ctl"
  chmod 0700 "$ctl"

  install -m 0755 /tmp/bins/lab-tests "$fixture/lab-tests"
  install -m 0755 "$bin_dir/ironafs-rx-mount" "$fixture/ironafs-rx-mount"
  install -m 0755 "$bin_dir/mount-socket-child" "$fixture/mount-socket-child"

  start_rtcwake_helper "$ctl"
  log_file="/tmp/results/${bin_label}-${case_name}.log"
  printf '\n=== [%s] %s (expect=%s) ===\n' "$bin_label" "$test_name" "$expect_mode"

  timeout --signal=KILL 300s unshare --mount --propagation private --pid --fork --kill-child --mount-proc -- \
    setpriv --bounding-set=-all,+sys_admin,+dac_override,+setuid,+setgid,+setpcap,+kill \
    --no-new-privs --inh-caps=-all --ambient-caps=-all -- \
    env -u IRONAFS_MOUNT_TEST_ACTION -u IRONAFS_MOUNT_TEST_IO -u IRONAFS_MOUNT_PROCESS_CASE \
    "IRONAFS_MOUNT_TEST_OUTSIDE=$outside" \
    "IRONAFS_MOUNT_TEST_DIR=$fixture" \
    "IRONAFS_SUSPEND_CTL=$ctl" \
    "IRONAFS_SUSPEND_BINARY=$bin_label" \
    "$fixture/lab-tests" --ignored --exact "$test_name" --nocapture --color never \
    </dev/null >"$log_file" 2>&1 || status=$?

  stop_rtcwake_helper "$ctl" "$HELPER_PID"
  cat "$log_file"
  grep -E '^\{"case":"' "$log_file" >> /tmp/results/results.jsonl || true
  rm -rf --one-file-system -- "$fixture"

  if [ "$expect_mode" = "pass" ]; then
    if [ "$status" -eq 0 ] \
      && grep -q '^test result: ok\. 1 passed; 0 failed; 0 ignored;' "$log_file"; then
      printf 'PASS  [%s] %s\n' "$bin_label" "$case_name" | tee -a /tmp/results/summary.txt
      return 0
    fi
    printf 'FAIL  [%s] %s (exit %s)\n' "$bin_label" "$case_name" "$status" | tee -a /tmp/results/summary.txt
    return 1
  fi

  if [ "$status" -ne 0 ] \
    && grep -q '^test result: FAILED\. 0 passed; 1 failed; 0 ignored;' "$log_file" \
    && { [ -z "$expect_substr" ] || grep -Fq "$expect_substr" "$log_file"; }; then
    printf 'CAUGHT [%s] %s (exit %s)\n' "$bin_label" "$case_name" "$status" | tee -a /tmp/results/summary.txt
    return 0
  fi
  printf 'MISSED [%s] %s (exit %s; expected substring: %s)\n' \
    "$bin_label" "$case_name" "$status" "$expect_substr" | tee -a /tmp/results/summary.txt
  return 1
}

# 1. Clock control: must show CLOCK_BOOTTIME - CLOCK_MONOTONIC growing across S3.
if ! run_case "untouched" "/tmp/bins/untouched" "clock_control" "pass"; then
  printf 'FAIL: measured nothing (clock control failed)\n' | tee /tmp/results/verdict.txt
  exit 1
fi

failures=0

# 2. Serving mount and mark-watcher cases on the untouched musl release binary.
for case_name in \
  short \
  past_mark_idle \
  past_mark_busy \
  past_end_busy \
  watch_mark_uses_boot_clock; do
  if ! run_case "untouched" "/tmp/bins/untouched" "$case_name" "pass"; then
    failures=$((failures + 1))
  fi
done

# 3. Planted fault controls: each must fail at its intended assertion.
while IFS=$'\t' read -r -u 3 plant_id plant_case expect_substr; do
  if [ -z "$plant_id" ]; then
    continue
  fi
  if ! run_case "$plant_id" "/tmp/bins/$plant_id" "$plant_case" "fail" "$expect_substr"; then
    failures=$((failures + 1))
  fi
done 3< /mnt/seed/controls.tsv

if [ "$failures" -ne 0 ]; then
  printf 'FAIL: %s check(s) failed\n' "$failures" | tee /tmp/results/verdict.txt
  exit 1
fi

printf 'PASS\n' | tee /tmp/results/verdict.txt
