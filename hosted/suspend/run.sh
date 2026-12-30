#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

set -euo pipefail

if [ "$#" -ne 1 ]; then
  printf 'usage: %s <logs-dir>\n' "$0" >&2
  exit 2
fi

logs="$1"
mkdir -p "$logs" "$logs/cases"
logs=$(cd "$logs" && pwd)

if [ ! -c /dev/kvm ]; then
  printf 'FATAL: /dev/kvm is not available on this host\n' >&2
  exit 1
fi

qemu_prefix=()
if [ ! -r /dev/kvm ] || [ ! -w /dev/kvm ]; then
  if sudo -n test -r /dev/kvm -a -w /dev/kvm; then
    qemu_prefix=(sudo -n)
  else
    printf 'FATAL: /dev/kvm is not readable/writable by current user or sudo -n\n' >&2
    exit 1
  fi
fi

for tool in cargo python3 curl sha256sum qemu-system-x86_64 qemu-img genisoimage mkfs.vfat mcopy mdir timeout; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    printf 'FATAL: required host tool missing: %s\n' "$tool" >&2
    exit 1
  fi
done

TARGET="${TARGET:-x86_64-unknown-linux-musl}"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="${CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER:-rust-lld}"
CLOUD_IMAGE_BASE_URL="${CLOUD_IMAGE_BASE_URL:-https://cloud-images.ubuntu.com/releases/noble/release-20261213}"
CLOUD_IMAGE_NAME="${CLOUD_IMAGE_NAME:-ubuntu-24.04-server-cloudimg-amd64.img}"
KERNEL_NAME="ubuntu-24.04-server-cloudimg-amd64-vmlinuz-generic"
INITRD_NAME="ubuntu-24.04-server-cloudimg-amd64-initrd-generic"
# isa-debug-exit at iobase 0xf4 with value 21 (0x15) makes QEMU exit with 2*21+1 = 43.
EXPECTED_QEMU_EXIT=43
GUEST_TIMEOUT_SECS=300
KERNEL_APPEND="root=LABEL=cloudimg-rootfs ro console=ttyS0 systemd.mask=systemd-networkd-wait-online.service systemd.mask=snapd.service systemd.mask=snapd.seeded.service systemd.mask=snapd.socket systemd.mask=serial-getty@ttyS0.service"

plants_json="hosted/suspend/plants.json"
work=$(mktemp -d "${RUNNER_TEMP:-/tmp}/ironafs-suspend-work.XXXXXXXXXX")
touched_files=(
  crates/ironafs-os/src/lib.rs
  crates/ironafs-rx-lab/src/model.rs
  crates/ironafs-rx-lab/src/mount/linux.rs
  crates/ironafs-rx-lab/src/mount/linux/timed.rs
  crates/ironafs-rx-lab/src/mount/limit.rs
  crates/ironafs-rx-lab/src/mount/parent.rs
  crates/ironafs-rx-lab/src/mount/tests.rs
  crates/ironafs-rx-lab/src/mount/tests/kernel.rs
)

restore_repo() {
  set +e
  rm -f crates/ironafs-rx-lab/src/mount/tests/kernel/suspend.rs
  git checkout -- "${touched_files[@]}" 2>/dev/null || true
}

cleanup() {
  set +e
  restore_repo
  if [ -n "${work:-}" ] && [ -d "$work" ]; then
    rm -rf --one-file-system -- "$work"
  fi
}
trap cleanup EXIT

# 1. Validate plants.json before building: every find block must occur exactly once.
python3 -I - "$plants_json" <<'PY'
import json
import pathlib
import sys

data = json.loads(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
plants = data.get("plants")
if not isinstance(plants, list) or len(plants) != 5:
    raise SystemExit("plants.json must define exactly five plants")
seen = set()
for item in plants:
    pid = item["id"]
    if pid in seen:
        raise SystemExit(f"duplicate plant id: {pid}")
    seen.add(pid)
    path = pathlib.Path(item["file"])
    text = path.read_text(encoding="utf-8")
    count = text.count(item["find"])
    if count != 1:
        raise SystemExit(f"plant {pid}: expected 1 match in {path}, found {count}")
    print(f"validated plant {pid} -> {path} (1 match)")
PY

build_pair() {
  local out_dir="$1"
  mkdir -p "$out_dir"
  local mount_program socket_child
  mount_program=$(cargo build --release --offline -j 3 -p ironafs-rx-lab --bin ironafs-rx-mount --target "$TARGET" --locked --message-format json \
    | python3 -I -c 'import json, sys
for line in sys.stdin:
    item = json.loads(line)
    if item.get("reason") == "compiler-artifact" and item.get("target", {}).get("name") == "ironafs-rx-mount" and item.get("executable"):
        print(item["executable"])')
  test -x "$mount_program"
  socket_child=$(cargo build --release --offline -j 3 -p ironafs-rx-lab --example mount-socket-child --target "$TARGET" --locked --message-format json \
    | python3 -I -c 'import json, sys
for line in sys.stdin:
    item = json.loads(line)
    if item.get("reason") == "compiler-artifact" and item.get("target", {}).get("name") == "mount-socket-child" and item.get("executable"):
        print(item["executable"])')
  test -x "$socket_child"
  install -m 0755 "$mount_program" "$out_dir/ironafs-rx-mount"
  install -m 0755 "$socket_child" "$out_dir/mount-socket-child"
}

# 2. Build ironafs-rx-mount and mount-socket-child from the untouched source first.
mkdir -p "$work/bins"
printf '=== Building untouched musl release binaries ===\n'
build_pair "$work/bins/untouched"

# 3. Build one pair per planted fault and restore each modified file immediately.
python3 -I - "$plants_json" "$work/controls.tsv" <<'PY'
import json
import pathlib
import sys

data = json.loads(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
lines = []
for item in data["plants"]:
    lines.append("\t".join([item["id"], item["case"], item["expect_failure_substring"]]))
pathlib.Path(sys.argv[2]).write_text("\n".join(lines) + "\n", encoding="utf-8")
PY

while IFS=$'\t' read -r -u 3 plant_id plant_case _expect_substr; do
  if [ -z "$plant_id" ]; then
    continue
  fi
  printf '=== Building planted control: %s (%s) ===\n' "$plant_id" "$plant_case"
  plant_file=$(python3 -I - "$plants_json" "$plant_id" <<'PY'
import json
import pathlib
import sys

data = json.loads(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
item = next(p for p in data["plants"] if p["id"] == sys.argv[2])
path = pathlib.Path(item["file"])
text = path.read_text(encoding="utf-8")
count = text.count(item["find"])
if count != 1:
    raise SystemExit(f"plant {item['id']}: expected 1 match in {path}, found {count}")
path.write_text(text.replace(item["find"], item["replace"], 1), encoding="utf-8")
print(item["file"])
PY
  )
  git diff -- "$plant_file" | tee "$logs/plant-${plant_id}.diff"
  build_pair "$work/bins/${plant_id}"
  git checkout -- "$plant_file"
  git diff --quiet -- "$plant_file"
done 3< "$work/controls.tsv"

# 4. Build the test binary with the glibc gate lifted and suspend.rs copied in.
printf '=== Building lab-tests with suspend.rs ===\n'
cp hosted/suspend/suspend.rs crates/ironafs-rx-lab/src/mount/tests/kernel/suspend.rs
python3 -I - <<'PY'
import pathlib

path = pathlib.Path("crates/ironafs-rx-lab/src/mount/tests/kernel.rs")
text = path.read_text(encoding="utf-8")
needle = "mod withdrawal;\n"
if text.count(needle) != 1:
    raise SystemExit("expected exactly one 'mod withdrawal;' line in kernel.rs")
path.write_text(text.replace(needle, "mod suspend;\n" + needle, 1), encoding="utf-8")
PY

sed -i -e 's/target_os = "linux", target_env = "gnu"/target_os = "linux"/g' \
  crates/ironafs-os/src/lib.rs \
  crates/ironafs-rx-lab/src/model.rs \
  crates/ironafs-rx-lab/src/mount/tests.rs
sed -i -e 's/all(test, target_env = "gnu")/test/g' \
  crates/ironafs-rx-lab/src/mount/linux.rs \
  crates/ironafs-rx-lab/src/mount/linux/timed.rs
git diff --stat

test_binary=$(cargo test --release --offline -j 3 -p ironafs-rx-lab --lib --target "$TARGET" --locked --no-run --message-format json \
  | python3 -I -c 'import json, sys
for line in sys.stdin:
    item = json.loads(line)
    if item.get("reason") == "compiler-artifact" and item.get("executable") and item.get("profile", {}).get("test"):
        print(item["executable"])')
test -x "$test_binary"
install -m 0755 "$test_binary" "$work/bins/lab-tests"

listed=$(timeout --signal=KILL 10s "$work/bins/lab-tests" --list --ignored)
actual=$(awk '/^mount::tests::kernel::suspend::.*: test$/' <<< "$listed" | sort)
expected=$(printf 'mount::tests::kernel::suspend::%s: test\n' \
  clock_control \
  freeze_across_mark_busy \
  past_end_idle \
  past_mark_idle \
  short \
  watch_mark_uses_boot_clock | sort)
diff -u <(printf '%s\n' "$expected") <(printf '%s\n' "$actual")

restore_repo
git diff --quiet

printf '=== Binary SHA-256 digests ===\n'
(cd "$work/bins" && find . -type f | sort | xargs sha256sum) | tee "$logs/digests.txt"

# 5. Fetch and verify the cloud image, kernel, and initrd against their SHA256SUMS files.
printf '=== Fetching Ubuntu cloud image, kernel, and initrd ===\n'
img_dir="$work/image"
mkdir -p "$img_dir"
sha_url="${CLOUD_IMAGE_BASE_URL}/SHA256SUMS"
img_url="${CLOUD_IMAGE_BASE_URL}/${CLOUD_IMAGE_NAME}"
unpacked_base="${CLOUD_IMAGE_BASE_URL}/unpacked"
unpacked_sha_url="${unpacked_base}/SHA256SUMS"
kernel_url="${unpacked_base}/${KERNEL_NAME}"
initrd_url="${unpacked_base}/${INITRD_NAME}"

curl --proto '=https' --proto-redir '=https' --fail --show-error --silent --location --max-time 60 -o "$img_dir/SHA256SUMS" "$sha_url"
grep -E "^[0-9a-f]{64} [ *]${CLOUD_IMAGE_NAME}\$" "$img_dir/SHA256SUMS" > "$img_dir/expected.sha256" || true
if [ "$(wc -l < "$img_dir/expected.sha256")" -ne 1 ]; then
  printf 'FATAL: could not find unique SHA256SUMS entry for %s at %s\n' "$CLOUD_IMAGE_NAME" "$sha_url" >&2
  exit 1
fi
curl --proto '=https' --proto-redir '=https' --fail --show-error --silent --location --max-time 300 -o "$img_dir/${CLOUD_IMAGE_NAME}" "$img_url"
(cd "$img_dir" && sha256sum -c expected.sha256)

curl --proto '=https' --proto-redir '=https' --fail --show-error --silent --location --max-time 60 -o "$img_dir/unpacked.SHA256SUMS" "$unpacked_sha_url"
grep -E "^[0-9a-f]{64} [ *]${KERNEL_NAME}\$" "$img_dir/unpacked.SHA256SUMS" > "$img_dir/expected-kernel.sha256" || true
grep -E "^[0-9a-f]{64} [ *]${INITRD_NAME}\$" "$img_dir/unpacked.SHA256SUMS" > "$img_dir/expected-initrd.sha256" || true
if [ "$(wc -l < "$img_dir/expected-kernel.sha256")" -ne 1 ]; then
  printf 'FATAL: could not find unique SHA256SUMS entry for %s at %s\n' "$KERNEL_NAME" "$unpacked_sha_url" >&2
  exit 1
fi
if [ "$(wc -l < "$img_dir/expected-initrd.sha256")" -ne 1 ]; then
  printf 'FATAL: could not find unique SHA256SUMS entry for %s at %s\n' "$INITRD_NAME" "$unpacked_sha_url" >&2
  exit 1
fi
curl --proto '=https' --proto-redir '=https' --fail --show-error --silent --location --max-time 180 -o "$img_dir/${KERNEL_NAME}" "$kernel_url"
curl --proto '=https' --proto-redir '=https' --fail --show-error --silent --location --max-time 180 -o "$img_dir/${INITRD_NAME}" "$initrd_url"
(cd "$img_dir" && sha256sum -c expected-kernel.sha256 && sha256sum -c expected-initrd.sha256)

{
  printf 'base_url: %s\n' "$CLOUD_IMAGE_BASE_URL"
  printf 'image_url: %s\n' "$img_url"
  printf 'sha256sums_url: %s\n' "$sha_url"
  printf 'sha256sums_entry: %s\n' "$(cat "$img_dir/expected.sha256")"
  printf 'verified_image_sha256: %s\n' "$(sha256sum "$img_dir/${CLOUD_IMAGE_NAME}")"
  printf 'unpacked_sha256sums_url: %s\n' "$unpacked_sha_url"
  printf 'kernel_url: %s\n' "$kernel_url"
  printf 'kernel_sha256sums_entry: %s\n' "$(cat "$img_dir/expected-kernel.sha256")"
  printf 'verified_kernel_sha256: %s\n' "$(sha256sum "$img_dir/${KERNEL_NAME}")"
  printf 'initrd_url: %s\n' "$initrd_url"
  printf 'initrd_sha256sums_entry: %s\n' "$(cat "$img_dir/expected-initrd.sha256")"
  printf 'verified_initrd_sha256: %s\n' "$(sha256sum "$img_dir/${INITRD_NAME}")"
} | tee "$logs/cloud-image.txt"

# 6. Build the ordered list of eleven fresh-guest runs.
# Columns: run_id, bin_label, case_name, expect_mode, expect_success, expect_fail, expect_substr
{
  printf '01-untouched-clock_control\tuntouched\tclock_control\tpass\t1\t0\t\n'
  printf '02-untouched-short\tuntouched\tshort\tpass\t1\t0\t\n'
  printf '03-untouched-past_mark_idle\tuntouched\tpast_mark_idle\tpass\t1\t0\t\n'
  printf '04-untouched-freeze_across_mark_busy\tuntouched\tfreeze_across_mark_busy\tpass\t0\t1\t\n'
  printf '05-untouched-past_end_idle\tuntouched\tpast_end_idle\tpass\t1\t0\t\n'
  printf '06-untouched-watch_mark_uses_boot_clock\tuntouched\twatch_mark_uses_boot_clock\tpass\t1\t0\t\n'
  idx=7
  while IFS=$'\t' read -r -u 4 plant_id plant_case expect_substr; do
    if [ -z "$plant_id" ]; then
      continue
    fi
    # The kernel refuses to sleep in the busy case, with a planted fault too.
    counters=$'1\t0'
    if [ "$plant_case" = "freeze_across_mark_busy" ]; then
      counters=$'0\t1'
    fi
    printf '%02d-%s-%s\t%s\t%s\tfail\t%s\t%s\n' \
      "$idx" "$plant_id" "$plant_case" "$plant_id" "$plant_case" "$counters" "$expect_substr"
    idx=$((idx + 1))
  done 4< "$work/controls.tsv"
} > "$work/runs.tsv"

: > "$logs/results.jsonl"
: > "$logs/summary.tsv"
printf 'FAIL: run did not finish\n' > "$logs/verdict.txt"

run_guest_case() {
  local run_id="$1"
  local bin_label="$2"
  local case_name="$3"
  local expect_mode="$4"
  local expect_success="$5"
  local expect_fail="$6"
  local expect_substr="$7"
  local case_work="$work/case-${run_id}"
  local case_logs="$logs/cases/${run_id}"
  local seed_dir="$case_work/seed"

  mkdir -p "$case_work" "$seed_dir/bins" "$case_logs/results"

  qemu-img create -q -f qcow2 -F qcow2 -b "$img_dir/${CLOUD_IMAGE_NAME}" "$case_work/overlay.qcow2" 4G

  install -m 0755 "$work/bins/lab-tests" "$seed_dir/bins/lab-tests"
  install -m 0755 "$work/bins/${bin_label}/ironafs-rx-mount" "$seed_dir/bins/ironafs-rx-mount"
  install -m 0755 "$work/bins/${bin_label}/mount-socket-child" "$seed_dir/bins/mount-socket-child"
  install -m 0755 hosted/suspend/guest.sh "$seed_dir/guest.sh"
  printf '%s\t%s\t%s\t%s\n' "$bin_label" "$case_name" "$expect_mode" "$expect_substr" > "$seed_dir/case.tsv"

  cat > "$seed_dir/meta-data" <<EOF
instance-id: ironafs-suspend-${run_id}
local-hostname: ironafs-suspend
EOF

  cat > "$seed_dir/network-config" <<'EOF'
version: 2
ethernets: {}
EOF

  cat > "$seed_dir/user-data" <<'EOF'
#cloud-config
manage_etc_hosts: false
ssh_pwauth: false
runcmd:
  - [bash, -c, "mkdir -p /mnt/seed && dev=$(blkid -L cidata || blkid -L CIDATA) && mount -o ro \"$dev\" /mnt/seed && exec bash /mnt/seed/guest.sh > /dev/ttyS0 2>&1 || { echo 'FATAL: failed to launch guest.sh' > /dev/ttyS0; printf '\\026' | dd of=/dev/port bs=1 count=1 seek=244 conv=notrunc status=none; }"]
EOF

  genisoimage -quiet -output "$case_work/seed.iso" -volid cidata -joliet -rock "$seed_dir"

  truncate -s 40M "$case_work/results.img"
  mkfs.vfat -F 32 -n RESULTS "$case_work/results.img" >/dev/null

  printf '\n=== [%s] Booting fresh KVM guest (%s / %s, expect=%s) ===\n' \
    "$run_id" "$bin_label" "$case_name" "$expect_mode"

  local qemu_rc=0
  set +e
  timeout --signal=TERM --kill-after=15s "${GUEST_TIMEOUT_SECS}s" \
    "${qemu_prefix[@]}" qemu-system-x86_64 \
    -machine q35,accel=kvm \
    -global ICH9-LPC.disable_s3=0 \
    -cpu host \
    -smp 2 \
    -m 2048 \
    -rtc base=utc,clock=host \
    -nic none \
    -display none \
    -serial stdio \
    -monitor none \
    -no-reboot \
    -device isa-debug-exit,iobase=0xf4,iosize=0x01 \
    -kernel "$img_dir/${KERNEL_NAME}" \
    -initrd "$img_dir/${INITRD_NAME}" \
    -append "$KERNEL_APPEND" \
    -drive "file=$case_work/overlay.qcow2,format=qcow2,if=virtio" \
    -drive "file=$case_work/seed.iso,format=raw,if=virtio,readonly=on" \
    -drive "file=$case_work/results.img,format=raw,if=virtio" \
    </dev/null 2>&1 | tee "$case_logs/serial.log"
  qemu_rc=${PIPESTATUS[0]}
  set -e

  printf '=== [%s] QEMU exited with status %s (expected %s) ===\n' \
    "$run_id" "$qemu_rc" "$EXPECTED_QEMU_EXIT"

  mdir -i "$case_work/results.img" :: > "$case_logs/results-dir.txt" 2>&1 || true
  mcopy -s -o -i "$case_work/results.img" "::*" "$case_logs/results/" || true
  rm -rf --one-file-system -- "$case_work"

  local verdict_rc=0
  python3 -I - \
    "$run_id" \
    "$bin_label" \
    "$case_name" \
    "$expect_mode" \
    "$expect_success" \
    "$expect_fail" \
    "$expect_substr" \
    "$qemu_rc" \
    "$EXPECTED_QEMU_EXIT" \
    "$case_logs/serial.log" \
    "$case_logs/results" \
    "$logs/results.jsonl" \
    "$logs/summary.tsv" <<'PY' || verdict_rc=$?
import json
import pathlib
import sys

(
    run_id,
    bin_label,
    case_name,
    expect_mode,
    expect_success,
    expect_fail,
    expect_substr,
    qemu_rc_str,
    expected_qemu_str,
    serial_path,
    results_dir,
    jsonl_out,
    summary_tsv,
) = sys.argv[1:]

qemu_rc = int(qemu_rc_str)
expected_qemu = int(expected_qemu_str)
res = pathlib.Path(results_dir)
serial = pathlib.Path(serial_path).read_text(encoding="utf-8", errors="replace")

reasons = []
if qemu_rc != expected_qemu:
    reasons.append(f"qemu exit {qemu_rc} != {expected_qemu}")
if "[guest] END_OF_RUN" not in serial:
    reasons.append("missing END_OF_RUN marker on serial console")

guest_err = res / "guest_error.txt"
if guest_err.exists():
    reasons.append("guest error: " + guest_err.read_text(encoding="utf-8", errors="replace").strip())

def read_opt(name):
    p = res / name
    if not p.exists():
        return None
    return p.read_text(encoding="utf-8", errors="replace").strip()

succ_before = read_opt("suspend_success_before.txt")
succ_after = read_opt("suspend_success_after.txt")
fail_before = read_opt("suspend_fail_before.txt")
fail_after = read_opt("suspend_fail_after.txt")
if succ_before != "0":
    reasons.append(f"suspend_success_before={succ_before!r} != '0'")
if fail_before != "0":
    reasons.append(f"suspend_fail_before={fail_before!r} != '0'")
if succ_after != expect_success:
    reasons.append(f"suspend_success_after={succ_after!r} != {expect_success!r}")
if fail_after != expect_fail:
    reasons.append(f"suspend_fail_after={fail_after!r} != {expect_fail!r}")

if not (res / "dmesg_pm.txt").exists():
    reasons.append("missing dmesg_pm.txt")

test_log_path = res / "test.log"
test_log = ""
if not test_log_path.exists():
    reasons.append("missing test.log")
else:
    test_log = test_log_path.read_text(encoding="utf-8", errors="replace")

test_exit = read_opt("test_exit.txt")
if test_exit is None:
    reasons.append("missing test_exit.txt")

jsonl_path = res / "results.jsonl"
sleep_gap_s = "-"
if not jsonl_path.exists():
    reasons.append("missing results.jsonl")
else:
    lines = [line.strip() for line in jsonl_path.read_text(encoding="utf-8", errors="replace").splitlines() if line.strip()]
    if not lines and expect_mode == "fail" and case_name == "short":
        # This fault fails the test before it prints its record; the kernel's
        # counters above still prove the sleep.
        pass
    elif len(lines) != 1:
        reasons.append(f"expected 1 JSON line, found {len(lines)}")
    else:
        try:
            obj = json.loads(lines[0])
        except json.JSONDecodeError as exc:
            reasons.append(f"invalid JSON line: {exc}")
        else:
            if obj.get("case") != case_name:
                reasons.append(f"JSON case={obj.get('case')!r} != {case_name!r}")
            if obj.get("binary") != bin_label:
                reasons.append(f"JSON binary={obj.get('binary')!r} != {bin_label!r}")
            gap_ns = obj.get("sleep_gap_ns")
            if isinstance(gap_ns, int):
                sleep_gap_s = f"{gap_ns / 1e9:.2f}s"
            with pathlib.Path(jsonl_out).open("a", encoding="utf-8") as out:
                out.write(lines[0] + "\n")

test_lines = test_log.splitlines()
if expect_mode == "pass":
    if test_exit != "0":
        reasons.append(f"test_exit={test_exit!r} != '0'")
    if not any(line.startswith("test result: ok. 1 passed; 0 failed; 0 ignored;") for line in test_lines):
        reasons.append("missing exact passing test result line")
    verdict = "PASS" if not reasons else "FAIL"
elif expect_mode == "fail":
    if test_exit in (None, "0"):
        reasons.append(f"planted control test_exit={test_exit!r}")
    if not any(line.startswith("test result: FAILED. 0 passed; 1 failed; 0 ignored;") for line in test_lines):
        reasons.append("missing exact FAILED test result line")
    if expect_substr and expect_substr not in test_log:
        reasons.append(f"missing expected failure text {expect_substr!r}")
    verdict = "CAUGHT" if not reasons else "MISSED"
else:
    reasons.append(f"unknown expect_mode {expect_mode!r}")
    verdict = "FAIL"

detail = "ok" if not reasons else "; ".join(reasons)
susp = f"ok:{succ_before or '?'}->{succ_after or '?'},fail:{fail_before or '?'}->{fail_after or '?'}"
row = "\t".join([
    run_id,
    bin_label,
    case_name,
    expect_mode,
    str(qemu_rc),
    susp,
    str(test_exit or "?"),
    sleep_gap_s,
    verdict,
    detail,
])
with pathlib.Path(summary_tsv).open("a", encoding="utf-8") as out:
    out.write(row + "\n")
print(f"VERDICT [{run_id}] {verdict}: qemu={qemu_rc} suspend={susp} test_exit={test_exit} gap={sleep_gap_s} ({detail})")
if reasons:
    raise SystemExit(1)
PY
  return "$verdict_rc"
}

print_summary() {
  python3 -I - "$logs/summary.tsv" "$logs/summary.txt" <<'PY'
import pathlib
import sys

rows = []
src = pathlib.Path(sys.argv[1])
if src.exists():
    for line in src.read_text(encoding="utf-8").splitlines():
        if line.strip():
            rows.append(line.split("\t"))

headers = ["run", "binary", "case", "expect", "qemu", "sleep", "exit", "gap", "verdict", "detail"]
widths = [len(h) for h in headers]
for r in rows:
    for i, cell in enumerate(r[: len(headers)]):
        widths[i] = max(widths[i], len(cell))

def fmt(cols):
    return "  ".join(cols[i].ljust(widths[i]) for i in range(len(headers)))

lines = [fmt(headers), fmt(["-" * w for w in widths])]
for r in rows:
    lines.append(fmt(r))
text = "\n".join(lines) + "\n"
pathlib.Path(sys.argv[2]).write_text(text, encoding="utf-8")
print("\n=== Summary Table ===")
print(text, end="")
PY
  if [ -s "$logs/results.jsonl" ]; then
    printf '\n=== All JSON Lines ===\n'
    cat "$logs/results.jsonl"
  fi
}

# 7. Run all eleven fresh-guest cases sequentially; stop early on clock_control failure.
failures=0
completed=0
while IFS=$'\t' read -r -u 3 run_id bin_label case_name expect_mode expect_success expect_fail expect_substr; do
  if [ -z "$run_id" ]; then
    continue
  fi
  completed=$((completed + 1))
  if ! run_guest_case "$run_id" "$bin_label" "$case_name" "$expect_mode" "$expect_success" "$expect_fail" "$expect_substr"; then
    failures=$((failures + 1))
    if [ "$case_name" = "clock_control" ]; then
      print_summary
      printf 'FAIL: measured nothing (clock control failed)\n' | tee "$logs/verdict.txt" >&2
      exit 1
    fi
  fi
done 3< "$work/runs.tsv"

print_summary

if [ "$completed" -ne 11 ] || [ "$failures" -ne 0 ]; then
  printf 'FAIL: %s failed out of %s runs (expected 11)\n' "$failures" "$completed" | tee "$logs/verdict.txt" >&2
  exit 1
fi

printf 'PASS\n' | tee "$logs/verdict.txt"
