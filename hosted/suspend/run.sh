#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

set -euo pipefail

if [ "$#" -ne 1 ]; then
  printf 'usage: %s <logs-dir>\n' "$0" >&2
  exit 2
fi

logs="$1"
mkdir -p "$logs"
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
if not isinstance(plants, list) or len(plants) != 2:
    raise SystemExit("plants.json must define exactly two plants")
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
  past_end_busy \
  past_mark_busy \
  past_mark_idle \
  short \
  watch_mark_uses_boot_clock | sort)
diff -u <(printf '%s\n' "$expected") <(printf '%s\n' "$actual")

restore_repo
git diff --quiet

printf '=== Binary SHA-256 digests ===\n'
(cd "$work/bins" && find . -type f | sort | xargs sha256sum) | tee "$logs/digests.txt"

# 5. Fetch and verify the fixed dated Ubuntu 24.04 cloud image against SHA256SUMS.
printf '=== Fetching Ubuntu cloud image ===\n'
img_dir="$work/image"
mkdir -p "$img_dir"
sha_url="${CLOUD_IMAGE_BASE_URL}/SHA256SUMS"
img_url="${CLOUD_IMAGE_BASE_URL}/${CLOUD_IMAGE_NAME}"
curl --proto '=https' --proto-redir '=https' --fail --show-error --silent --location --max-time 60 -o "$img_dir/SHA256SUMS" "$sha_url"
grep -E "^[0-9a-f]{64} [ *]${CLOUD_IMAGE_NAME}\$" "$img_dir/SHA256SUMS" > "$img_dir/expected.sha256" || true
if [ "$(wc -l < "$img_dir/expected.sha256")" -ne 1 ]; then
  printf 'FATAL: could not find unique SHA256SUMS entry for %s at %s\n' "$CLOUD_IMAGE_NAME" "$sha_url" >&2
  exit 1
fi
curl --proto '=https' --proto-redir '=https' --fail --show-error --silent --location --max-time 300 -o "$img_dir/${CLOUD_IMAGE_NAME}" "$img_url"
(cd "$img_dir" && sha256sum -c expected.sha256)
{
  printf 'base_url: %s\n' "$CLOUD_IMAGE_BASE_URL"
  printf 'image_url: %s\n' "$img_url"
  printf 'sha256sums_url: %s\n' "$sha_url"
  printf 'sha256sums_entry: %s\n' "$(cat "$img_dir/expected.sha256")"
  printf 'verified_sha256: %s\n' "$(sha256sum "$img_dir/${CLOUD_IMAGE_NAME}")"
} | tee "$logs/cloud-image.txt"

# 6. Prepare qcow2 overlay, cloud-init seed ISO, and writable RESULTS disk.
qemu-img create -f qcow2 -F qcow2 -b "$img_dir/${CLOUD_IMAGE_NAME}" "$work/guest-overlay.qcow2" 4G

seed_dir="$work/seed"
mkdir -p "$seed_dir"
cp -a "$work/bins" "$seed_dir/bins"
cp "$work/controls.tsv" "$seed_dir/controls.tsv"
install -m 0755 hosted/suspend/guest.sh "$seed_dir/guest.sh"

cat > "$seed_dir/meta-data" <<'EOF'
instance-id: ironafs-suspend-1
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
  - [bash, -c, "mkdir -p /mnt/seed && dev=$(blkid -L cidata || blkid -L CIDATA) && mount -o ro \"$dev\" /mnt/seed && exec bash /mnt/seed/guest.sh > /dev/ttyS0 2>&1 || { echo 'FATAL: failed to launch guest.sh' > /dev/ttyS0; poweroff -f; }"]
EOF

genisoimage -quiet -output "$work/seed.iso" -volid cidata -joliet -rock "$seed_dir"

truncate -s 64M "$work/results.img"
mkfs.vfat -F 32 -n RESULTS "$work/results.img" >/dev/null

# 7. Boot disposable KVM guest (q35 with ACPI S3 enabled, RTC, no network device).
printf '=== Booting disposable KVM guest ===\n'
set +e
timeout --signal=TERM --kill-after=30s 20m \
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
  -drive "file=$work/guest-overlay.qcow2,format=qcow2,if=virtio" \
  -drive "file=$work/seed.iso,format=raw,if=virtio,readonly=on" \
  -drive "file=$work/results.img,format=raw,if=virtio" \
  2>&1 | tee "$logs/serial.log"
qemu_rc=${PIPESTATUS[0]}
set -e

printf '=== QEMU exited with status %s ===\n' "$qemu_rc"

# 8. Extract guest results without mounting on the host.
mkdir -p "$logs/guest-results"
mdir -i "$work/results.img" :: || true
mcopy -s -o -i "$work/results.img" "::*" "$logs/guest-results/" || true

if [ -f "$logs/guest-results/summary.txt" ]; then
  printf '\n=== Guest summary ===\n'
  cat "$logs/guest-results/summary.txt"
fi
if [ -f "$logs/guest-results/results.jsonl" ]; then
  printf '\n=== Guest JSONL ===\n'
  cat "$logs/guest-results/results.jsonl"
fi
if [ -f "$logs/guest-results/verdict.txt" ]; then
  printf '\n=== Guest verdict ===\n'
  cat "$logs/guest-results/verdict.txt"
fi

if [ "$qemu_rc" -ne 0 ]; then
  printf 'FATAL: QEMU exited with status %s\n' "$qemu_rc" >&2
  exit 1
fi
if [ ! -f "$logs/guest-results/verdict.txt" ] || ! grep -qx 'PASS' "$logs/guest-results/verdict.txt"; then
  printf 'FATAL: guest did not report PASS\n' >&2
  exit 1
fi
