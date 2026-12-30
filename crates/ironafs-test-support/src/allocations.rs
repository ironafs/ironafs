// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Allocation snapshots for isolated tests linked with the sanitizer malloc hook.
//!
//! Ordinary test runs and CI check behaviour without observing allocations.
//! A green ordinary run gives no allocation evidence. Run the following from
//! the workspace root on arm64 macOS with the pinned Rust toolchain and Python 3.
//! Run the observed tests serially because the counter is process-wide.
//!
//! ```sh
//! set -eu
//! export CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=4
//! export CARGO_TARGET_DIR="$(mktemp -d /tmp/ironafs-allocations.XXXXXX)"
//! export RUSTC_BOOTSTRAP=1 RUSTFLAGS=-Zsanitizer=address
//! cargo rustc -p ironafs-test-support --lib
//! symbol=$(nm "$CARGO_TARGET_DIR/debug/libironafs_test_support.rlib" 2>/dev/null |
//!   awk '/ T .*allocation_observed/ {print $3}')
//! test -n "$symbol"
//! export IRONAFS_REQUIRE_ALLOC_OBSERVER=1
//!
//! observe() {
//!   crate=$1
//!   filter=$2
//!   shift 2
//!   json="$CARGO_TARGET_DIR/$crate.json"
//!   cargo rustc -p "$crate" "$@" --profile test --message-format=json -- \
//!     -C "link-arg=-Wl,-alias,${symbol},___sanitizer_malloc_hook,-exported_symbol,___sanitizer_malloc_hook" \
//!     > "$json"
//!   binary=$(python3 -c 'import json,sys
//! print(next(row["executable"] for row in map(json.loads, sys.stdin)
//!            if row.get("executable") and row["profile"]["test"]))' < "$json")
//!   "$binary" "$filter" --test-threads=1
//! }
//!
//! observe ironafs-rx-lab mount::adapter::tests::safety --lib
//! observe ironafs-rx-lab mount::helper::tests::arm_burst_does_not_wait_for_helper --lib
//! observe ironafs-rx-lab mount::stop::tests::stop_watch_charge_covers_the_shared_allocation --lib
//! observe ironafs-rx machine::receive::creating_and_draining_ack_at_queue_limit_allocates_nothing --test it
//! observe ironafs-fuse direct_ingress_admits_local_replies_and_malformed_lookup_in_the_last_slot --lib
//! observe ironafs-client lab_refusal_after_an_indeterminate_send_preserves_possible_handoff --lib
//! ```

use std::{
    hint::black_box,
    sync::atomic::{AtomicUsize, Ordering},
};

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static REQUESTED_BYTES: AtomicUsize = AtomicUsize::new(0);

/// Counts an allocation reported by the sanitizer. The linker aliases
/// this symbol to its malloc hook in the observed test binary.
pub extern "C" fn allocation_observed(_: *const u8, bytes: usize) {
    REQUESTED_BYTES.fetch_add(bytes, Ordering::Relaxed);
    ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
}

/// The counter for an isolated test process. Setting
/// `IRONAFS_REQUIRE_ALLOC_OBSERVER` makes an inactive hook fail the test.
#[derive(Clone, Copy, Debug)]
pub struct AllocationProbe;

impl AllocationProbe {
    /// Takes a snapshot and keeps the hook symbol linked.
    #[must_use]
    pub fn count() -> usize {
        black_box(allocation_observed as extern "C" fn(*const u8, usize));
        ALLOCATIONS.load(Ordering::Relaxed)
    }

    /// Total bytes requested in allocations observed by the hook.
    #[must_use]
    pub fn requested_bytes() -> usize {
        REQUESTED_BYTES.load(Ordering::Relaxed)
    }

    /// In an observed run, verifies that a known heap allocation reaches the hook.
    ///
    /// # Panics
    ///
    /// Panics if the observer was required and did not see exactly one allocation.
    pub fn verify() {
        if std::env::var_os("IRONAFS_REQUIRE_ALLOC_OBSERVER").is_some() {
            let before = Self::count();
            black_box(Vec::<u8>::with_capacity(1));
            assert_eq!(Self::count() - before, 1, "allocator hook is inactive");
        }
    }

    /// Asserts that nothing allocated after a previously sampled count.
    ///
    /// # Panics
    ///
    /// Panics when the hook counted an allocation within the measured interval.
    #[track_caller]
    pub fn unchanged(before: usize) {
        assert_eq!(Self::count() - before, 0, "allocation on the safety path");
    }
}
