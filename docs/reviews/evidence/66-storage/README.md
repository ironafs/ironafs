<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #66 / #633 evidence: safety-path allocation measurement

[alloc-observer.patch](alloc-observer.patch) adds `crates/ironafs-test-support/src/allocations.rs`
(`AllocationProbe` and its `extern "C"` AddressSanitizer malloc hook) and
probe windows in the mount, watchdog, stop-watch, Rx, FUSE, and client safety
tests. It stays outside the source tree because `cargo xtask check-os` refuses
foreign-ABI functions outside `ironafs-os` (ADR 0005, point 1, Firm). Ordinary
tests and CI do not run it.

## Tree

The patch applies cleanly (`git apply --whitespace=error alloc-observer.patch`)
to a separate copy of commit `182a58aec0077d126c299a005bfbfbb561821bf2`
(tree `ff44729732c3672d9f5de530eb088166833a2831`). Apply it only in a separate
copy, never in a working checkout to be committed.

## Recipe

Run from the patched copy's workspace root on arm64 macOS with the pinned Rust
1.100.0 toolchain and Python 3. Tests run serially because the hook counter is
process-wide.

```sh
set -eu
export CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=4
export CARGO_TARGET_DIR="$(mktemp -d)"
export RUSTC_BOOTSTRAP=1 RUSTFLAGS=-Zsanitizer=address
cargo rustc -p ironafs-test-support --lib
symbol=$(nm "$CARGO_TARGET_DIR/debug/libironafs_test_support.rlib" 2>/dev/null |
  awk '/ T .*allocation_observed/ {print $3}')
test -n "$symbol"
export IRONAFS_REQUIRE_ALLOC_OBSERVER=1

observe() {
  crate=$1
  filter=$2
  shift 2
  json="$CARGO_TARGET_DIR/$crate.json"
  cargo rustc -p "$crate" "$@" --profile test --message-format=json -- \
    -C "link-arg=-Wl,-alias,${symbol},___sanitizer_malloc_hook,-exported_symbol,___sanitizer_malloc_hook" \
    > "$json"
  binary=$(python3 -c 'import json,sys
print(next(row["executable"] for row in map(json.loads, sys.stdin)
           if row.get("executable") and row["profile"]["test"]))' < "$json")
  "$binary" "$filter" --test-threads=1
}

observe ironafs-rx-lab mount::adapter::tests::safety --lib
observe ironafs-rx-lab mount::helper::tests::arm_burst_does_not_wait_for_helper --lib
observe ironafs-rx-lab mount::stop::tests::stop_watch_charge_includes_counts_and_padding --lib
observe ironafs-rx machine::receive::fills_and_drains_ack_queue_at_account_ceiling --test it
observe ironafs-fuse direct_ingress_admits_local_replies_and_malformed_lookup_in_the_last_slot --lib
observe ironafs-client lab_refusal_after_an_indeterminate_send_preserves_possible_handoff --lib
```

## Results

**EXECUTED** on arm64 macOS on the tree of `7345c51e262dd0fc968bf843676f30d6bd060300`,
with the renamed stop-watch case run again on `182a58aec0077d126c299a005bfbfbb561821bf2`:

| Selector | Target | Result |
| --- | --- | --- |
| `ironafs-rx-lab mount::adapter::tests::safety` | `--lib` | 17 passed (including 8 child exit cases across both wrappers): 0 allocations in every measured safety window. |
| `ironafs-rx-lab mount::helper::tests::arm_burst_does_not_wait_for_helper` | `--lib` | 1 passed: 0 allocations across 4,096 unconsumed arm/rest pairs. |
| `ironafs-rx-lab mount::stop::tests::stop_watch_charge_includes_counts_and_padding` | `--lib` | 1 passed on `182a58ae`: 1 allocation for `Arc::new(StopWatch::new())`, requested bytes covered by the charge (432 B on arm64 macOS). |
| `ironafs-rx machine::receive::fills_and_drains_ack_queue_at_account_ceiling` | `--test it` | 1 passed: 0 allocations while queueing the 4,160th delayed ACK and draining all 4,160 sends. |
| `ironafs-fuse direct_ingress_admits_local_replies_and_malformed_lookup_in_the_last_slot` | `--lib` | 1 passed: 0 allocations across all four last-slot windows (`FLUSH`, `STATFS`, refused valid `LOOKUP`, malformed `LOOKUP`). |
| `ironafs-client lab_refusal_after_an_indeterminate_send_preserves_possible_handoff` | `--lib` | 1 passed: 0 allocations across the refused repeat and verdict delivery in blocking and idle modes. |

**Planted fault:** reducing the Rx ACK queue reservation by one slot
(`READ_BATCH + IDENTITIES - 1`) in the copy caused
`fills_and_drains_ack_queue_at_account_ceiling` to observe 1 allocation and
fail with exit 101. Restoring the file returned 0 allocations and passed.

**Limits.** These counts come from a serial arm64 macOS test process up to the
start of device drop before process exit. They do not measure Linux kernel
mounts, kernel memory, mappings outside the allocator, or whole-client
anonymous memory.
