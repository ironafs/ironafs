<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Kept volume route cleanup allocation evidence

## Tree and recipe

Measured on commit `5508e55f4137e9608b15a16c555cc59e9c64e818`, tree
`18006f9be16b71e7bd1143c5b58904d3e4f975d5`, on arm64 macOS with the
workspace's pinned Rust 1.100.0 toolchain. The
[detached patch](alloc-observer.patch) (prepared by `codex:gpt-6.2-sol`
and re-run on the final commit by the maintainer's session) applies
cleanly with `git apply --whitespace=error` on a separate copy of the
tree; never apply it in a checkout to be committed.

The baseline extends the [existing recipe](../66-storage/README.md).
The only baseline patch adjustment was to include the current test-module
import in the watchdog hunk's context; its four observer additions stayed
the same. The final patch adds the route cleanup windows on top of that
baseline.

Use a dedicated target directory inside the patched copy. Replace the
recipe's target directory setup with:

```sh
mkdir -p target
export CARGO_TARGET_DIR="$(mktemp -d "$PWD/target/alloc-observer.XXXXXX")"
```

Keep the existing offline build, AddressSanitizer linker alias,
`IRONAFS_REQUIRE_ALLOC_OBSERVER=1`, and six baseline selectors. In
`observe`, run the binary with `--test-threads=1 --nocapture` to print
the route counts. Append these five selectors:

```sh
observe ironafs-cache routes::tests::expiry_keeps_storage_until_selection --lib
observe ironafs-cache routes::tests::finished_request_cannot_lend_its_borrow_to_the_next_request --lib
observe ironafs-cache routes::tests::cancelling_a_staged_route_keeps_the_borrowed_pairs --lib
observe ironafs-client mount::crossings::routes::no_room_held_on_local_refusal_failed_start_or_stopped_drop --test it
observe ironafs-client mount::crossings::routes::deferred_kind_loss_survives_until_replacement_write --test it
```

## Results

The final recipe passed all 27 tests (22 baseline tests and 5 route
tests). All 20 route cleanup windows reported 0 allocations. Each window
started at the byte-account ceiling. The cache cases used a two-slot
store with 1 or 2 populated slots and borrowed every kept pair. The
mount cases used the matching one- and two-name settings and checked
that each held pair cost 240 B. For the drop window, the pair count
records how many pairs were held before stop; the test checks that stop
returns the slot charges before transport close, then refills the
account before dropping the runner and owner.

| Window | Test function | Allocations with 1 pair | Allocations with 2 pairs |
| --- | --- | ---: | ---: |
| Mark expired at the 30-second route end and defeat the borrow | `expiry_keeps_storage_until_selection` | 0 | 0 |
| Mark ended after an observed network generation change and defeat the borrow | `expiry_keeps_storage_until_selection` | 0 | 0 |
| Free expired slots at selection | `expiry_keeps_storage_until_selection` | 0 | 0 |
| Free network-ended slots at selection | `expiry_keeps_storage_until_selection` | 0 | 0 |
| Retire on settlement after kind reply loss | `deferred_kind_loss_survives_until_replacement_write` | 0 | 0 |
| Retire on settlement of a refused malformed kind reply | `deferred_kind_loss_survives_until_replacement_write` | 0 | 0 |
| Fence and retire slots at stop | `no_room_held_on_local_refusal_failed_start_or_stopped_drop` | 0 | 0 |
| Drop the runner and owner after the stop fence | `no_room_held_on_local_refusal_failed_start_or_stopped_drop` | 0 | 0 |
| Release borrows and return the fresh receipt at request end | `finished_request_cannot_lend_its_borrow_to_the_next_request` | 0 | 0 |
| Cancel a staged candidate after its first hand-off | `cancelling_a_staged_route_keeps_the_borrowed_pairs` | 0 | 0 |

The six baseline selectors passed all 22 tests as part of the final run:

| Window | Test selector | Allocations |
| --- | --- | --- |
| Mount safety paths | `mount::adapter::tests::safety` | 0 in each measured window, 17 tests |
| Watchdog arm and rest | `arm_burst_does_not_wait_for_helper` | 0 across 4,096 pairs |
| Stop-watch creation | `stop_watch_charge_includes_counts_and_padding` | 1, covered by its charge |
| Rx ACK queue fill and drain | `fills_and_drains_ack_queue_at_account_ceiling` | 0 |
| Direct ingress at the last slot | `direct_ingress_admits_local_replies_and_malformed_lookup_in_the_last_slot` | 0 in all four windows |
| Refused repeat and verdict delivery | `lab_refusal_after_an_indeterminate_send_preserves_possible_handoff` | 0 in blocking and idle modes |

On the earlier `c0925a28` build, the same ASan-linked binaries also
passed the wider `routes::tests` (74 tests) and
`mount::crossings::routes` (40 tests) selectors.

## Planted fault

In `Request::select`, add
`drop(core::hint::black_box(alloc::boxed::Box::new(1_u8)));`
inside the `place.ended` branch, immediately before clearing
`place.kept`, and rerun `expiry_keeps_storage_until_selection`. The
route-end check printed `route cleanup route end, pairs=1, allocations=0`,
then `route cleanup free expired slots at selection, pairs=1, allocations=1`
panicked at `crates/ironafs-cache/src/routes/tests.rs:1030:17` on the
zero-allocation assertion (`left: 1`, `right: 0`, exit 101). Removing
the planted box and rerunning the final recipe passed all 27 tests with
0 allocations in every route window.

## Coverage limits

This covers the kept-route allocation portion of VR9 and A3. Expiry and
network change use the cache's sample and generation inputs. The refusal
case measures deferred link and slot retirement at settlement of a
malformed or lost kind reply. Setup, network detection, reply receipt
and decoding, and ordinary request work are outside those windows.
Cancellation measures discard of the staged qualification in the cache.
Tests use scripted transport. The counts cover allocations observed by
the process-wide ASan malloc hook in the selected intervals on arm64
macOS. Live mounts, other platforms, kernel memory, direct mappings,
process RSS, and the rest of VR9 and A3 require separate evidence.

Measured by codex:gpt-6.2-sol; written by gemini:gemini-4-neon-high for the maintainer.
