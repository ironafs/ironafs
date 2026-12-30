#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

set -euo pipefail

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
repo_root=$(cd -- "$script_dir/../.." && pwd)
probe554="$repo_root/docs/reviews/evidence/554/probe.py"
abort_probe="$script_dir/abort_probe.py"
out_dir="${1:-$PWD/f98-logs}"

test -f "$probe554"
test -f "$abort_probe"

mkdir -p "$out_dir"
outside=$(readlink /proc/self/ns/mnt)

work=$(mktemp -d /tmp/ironafs-f98.XXXXXXXXXX)
chmod 0755 "$work"
cleanup() {
  if [ -n "${work:-}" ] && [ -d "$work" ]; then
    sudo -n rm -rf --one-file-system -- "$work"
  fi
}
trap cleanup EXIT

{
  printf 'uname: %s\n' "$(uname -a)"
  printf 'pagesize: %s\n' "$(getconf PAGESIZE)"
  printf 'python: %s\n' "$(python3 --version)"
  printf 'umount: %s\n' "$(/usr/bin/umount --version)"
} > "$out_dir/environment.txt"

summary="$out_dir/summary.txt"
: > "$summary"
failed=0

run_one() {
  local label="$1"
  local case_name="$2"
  local expect_fail="$3"
  local round_dir="$work/$label"
  local stdout_log="$out_dir/$label.stdout.jsonl"
  local stderr_log="$out_dir/$label.stderr.log"
  local status=0

  mkdir -m 0755 "$round_dir"
  # Keep log files owned by the runner user for artifact upload.
  # shellcheck disable=SC2024
  sudo -n timeout --signal=KILL 90s \
    unshare --mount --propagation private --pid --fork --kill-child --mount-proc -- \
    env "IRONAFS_F98_OUTSIDE_MNT_NS=$outside" \
    python3 -I "$abort_probe" "$probe554" "$round_dir" "$case_name" \
    > "$stdout_log" 2> "$stderr_log" || status=$?

  sudo -n rm -rf --one-file-system -- "$round_dir"

  local verdict
  if [ "$expect_fail" = "no" ]; then
    if [ "$status" -eq 0 ]; then
      verdict="PASS"
    elif [ "$status" -eq 124 ] || [ "$status" -eq 137 ]; then
      verdict="TIMED_OUT"
      failed=1
    else
      verdict="FAIL"
      failed=1
    fi
  else
    if [ "$status" -eq 0 ]; then
      verdict="CONTROL_UNEXPECTED_PASS"
      failed=1
    elif [ "$status" -eq 124 ] || [ "$status" -eq 137 ]; then
      verdict="CONTROL_TIMED_OUT"
      failed=1
    elif grep -q 'AssertionError' "$stderr_log"; then
      verdict="CONTROL_CAUGHT"
    else
      verdict="CONTROL_WRONG_FAILURE"
      failed=1
    fi
  fi

  printf '%-30s %-28s exit=%-4s %s\n' "$label" "$case_name" "$status" "$verdict" | tee -a "$summary"
}

for case_name in held dead cached; do
  for round in 1 2 3 4 5; do
    run_one "${case_name}-r${round}" "$case_name" "no"
  done
done

run_one "control-no-force" "control-no-force" "yes"
run_one "control-detach-sibling" "control-detach-sibling" "yes"
run_one "control-abort-before-prime" "control-abort-before-prime" "yes"

if [ "$failed" -ne 0 ]; then
  printf 'F98 measurement had failures; see %s\n' "$out_dir" >&2
  exit 1
fi
