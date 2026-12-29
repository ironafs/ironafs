<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Process byte account

Status: draft (2026-12-29).

Kind: behaviour. Class: S.

## 1. What this implements

| Decision | Status | Invariant |
|---|---|---|
| ADR 0004 C4.1, C4.4, C7.1 and L1 | Working, except Firm L1 | “Pure crates have no I/O and no `unsafe`, and are fuzzed where they decode.” “`ironafs-rx` knows nothing of AFS.” A layer is a translator. |
| ADR 0004 C11.10 | Working | “Each node a layer pins is charged to the pinning context's budget (C27, point 4).” “Pinned nodes are never evicted to make room.” |
| ADR 0004 C27.4 and C39.3 | Working | “Every physical byte is counted once and charged to a local account or to the pool.” “Each is reserved before the resource is allocated.” “Every queue is bounded in bytes.” |
| ADR 0015 point 6 | Firm | “Before all that a break or a reset covers is suspect, it is neither answered as done nor dropped for a limit of ours, whatever address it comes from.” |
| ADR 0004 C16.6 | Firm | “An epoch advance is never dropped: space for it is kept free.” |
| ADR 0004 O10.1 | Working | “Audit has reserved queue capacity apart from diagnostics. When that is exhausted, the daemon emits a gap event with the count lost.” |

[ADR 0004](../adr/0004-architecture.md) and [ADR 0015](../adr/0015-callback-admission.md)
define the boundaries. Coding standards rules 2, 3 and 5 govern arithmetic,
byte caps and safe Rust.

## 2. Scope and home

1. Composition creates one account before admitting work and lends it to
   every participating component in that process. The one-reader mount
   has one context and no pool. The account is its context's budget, and
   the existing caps on tables, depths, calls, queues and byte ranges
   apply independently. The first kept answers still use this account
   under the same conditions. They need their own bounded admission and
   eviction. See C11.10 and C27.4 for the transition to separate quotas.
2. The working constant `PROCESS_BYTES` is 134,217,728 bytes (128 MiB).
   A future setting may change it. `cache.size_max` governs clean cache
   bytes. The account counts allocation capacity usable by its owner,
   including unused slots, padding in layouts and queue bookkeeping.
   Allocator headers, rounding unusable by the owner, kernel memory,
   fixed program image and ordinary fixed call stacks are outside this
   capacity. Fixed workspaces that hold ingress or retained work are
   included in the applicable capacity. This ceiling is a bound on
   accounted capacity and provides no RSS guarantee.
3. `ironafs-budget` is a dependency-free `no_std` pure leaf. It exports
   the types and the working constant. Rx and the cache use it directly,
   and composition uses it to instantiate the account. `ironafs-vfs`
   depends on the leaf and re-exports its account, reservation and error
   types. The FUSE manifest continues to name `ironafs-vfs`. Composition
   supplies its driver the shared account when it starts. VFS operations
   gain no budget argument, and an account conveys no filesystem authority.

| User | Normal dependency path under C4 | L1 |
|---|---|---|
| Rx | `ironafs-rx → ironafs-budget`, plus the existing `ironafs-rx → ironafs-time` | Rx is below the layer; its new leaf carries only bytes |
| Cache | `ironafs-cache → ironafs-budget` | No path from a layer reaches the cache |
| Composition | `ironafs-client → ironafs-budget`; it also reaches the leaf through Rx, VFS and, when used, the cache | The driver receives a reference, with no dependency on composition |
| FUSE | `ironafs-fuse → ironafs-vfs → ironafs-budget`; VFS also reaches `ironafs-time` | The only direct edge in this path is to the named contract crate. Neither leaf reaches the core, cache or protocol clients |

The comparison uses the [crate manifests](../../crates/) and
[`check-deps`](../../crates/xtask/src/deps.rs). Hosting in the existing
`ironafs-time` also fits the graph. Rx, composition and VFS already
depend on it, the cache could add the pure edge, and FUSE would see the
types through VFS. That would place byte ownership in a crate whose
responsibility is clocks, randomness and time. Hosting in the cache or
VFS would put a client-side crate in Rx's closure. A direct FUSE edge to
a new home would leave the L1 list. The pure leaf keeps the separate
responsibilities and uses the existing L1 route.

C4's checker registers the new crate as pure, applies the rule against
dependency declarations, gives it an empty third-party allowance and
adds it to Rx's transitive allowlist. The implementation verifies the
VFS path and plants a transitive path to the cache for the checker to
reject. C4.1's workspace lints apply. The crate's `clippy.toml` may allow
the existing test-only exceptions and carries every applicable boundary
ban.

## 3. Interface and allocation

1. `Account::new(ceiling: usize) -> Account` constructs an empty counter
   without allocation. `Account::reserve(&self, bytes: usize) ->
   Result<Reservation<'_>, ReserveError>` charges the whole size or leaves
   the counter unchanged. `Reservation::bytes(&self) -> usize` reports
   that charge. `Account::ceiling(&self) -> usize` and
   `Account::reserved(&self) -> usize` report the ceiling and current
   charge. The latter is an observation for tests and diagnostics.
2. A reservation is a private, non-copying, non-clonable value tied to
   the account's lifetime. Dropping it returns the charge once. The
   owning component keeps it with the allocation, drops the allocation
   first, and moves the reservation with the allocation when handing it
   off. For shared data, the final owner returns the single charge.
   A borrower acquires no second charge. An independent copy does.
   A container's inline fields are charged as part of the allocation
   containing them. Separately allocated keys, values and buffers have
   their own charge.
3. Compute the full layout or a proven upper bound before calling the
   allocator. Use checked addition for sums, checked multiplication for
   capacities times layout sizes, and checked conversion to `usize`.
   Check the allocation layout, including padding and the allocator
   interface's size limit. Zero bytes succeed with zero charge. Exceeding
   the ceiling gives `ReserveError::Busy`; an unrepresentable calculation
   gives an overflow error (including `ReserveError::Overflow` for an
   overflowing account sum). A refused reservation does no allocation.
   The account allocates nothing and never waits.
4. Use a fallible allocation with a proven upper bound on usable
   capacity. A length, a requested minimum and an after-the-fact
   `capacity()` check each leave that upper bound unproved on their own.
   For a vector, bound the maximum requested capacity, use exact
   reservation under a proved backing allocation contract and prohibit
   operations that can grow outside that path. Reserve the full upper
   bound even when part of it remains unused. Keep the old reservation
   during allocation of the full new capacity and throughout the move.
   Drop old storage before returning its charge. On failure release
   the new reservation and leave the old contents valid. An operation
   that reserves multiple tables publishes only after every reservation
   succeeds. Any capacity it still holds after failure stays charged.
5. A map that exposes no usable capacity needs an upper bound on its
   actual allocation layouts, including index nodes, unused slots,
   metadata and transient allocations. A count of entries times the
   key and value sizes is insufficient. With no portable fallible
   allocation bound, use the existing sorted-vector table pattern
   (`mount_tables/sorted_map.rs`) or fixed slots with an explicit capacity.
   Reserve for the indexes too. Reserve distinct replacement capacity
   for rebuilding or shrinking; capacity retained after removal remains
   charged. The first code change proves a buffer and a map through their
   real allocation paths.
6. The first counter may use `Cell<usize>` and is confined to one
   thread. A later implementation that crosses threads makes the
   check-and-charge and return linearizable against the same counter
   before sharing the account. A checked compare-and-exchange loop or a
   short lock suffices. The account's critical section covers arithmetic
   and the counter update. Allocation, I/O, waiting, and callbacks run
   outside it. No per-thread copy grants independent room.

## 4. Refusals and capacity held back

1. Exhaustion of ordinary bytes refuses new growth, pins, opens, fetches,
   queued work, or a result that needs a new copy with the existing
   retryable busy outcome. At VFS this is `VfsError::Busy` (the lab's
   FUSE mapping is `EAGAIN`). Peer input keeps its protocol errors and
   caps. Checked size failure is distinct from pressure. A backing
   allocation failure unwinds safely and follows its caller's allocation
   error path. No partial answer or published effect survives a refused
   admission.
2. Charge the independent safety workspaces before the binding or
   callback service admits work. Keep each owner's charge until its last
   use at teardown. These bytes are inside the ceiling and unavailable to
   ordinary callers. At each ceiling in the sizing evidence the same
   reservations apply. A future binding or service buys its own fixed
   workspace before it becomes reachable.

| Name | Bytes | Owner and purpose |
|---|---:|---|
| `RECEIVE_BUFFER_SIZE` | 1,052,672 | FUSE driver, one receive workspace, including cleanup and interrupt ingress |
| `RX_HELD_BYTES` | 524,288 | Rx incoming path, held overload datagrams inside its 8 MiB role allowance, as specified in rx.md §5.10 |
| `SAFETY_BYTES` | 65,536 | Composition, bounded break/reset and service-loss handling, drain, cancellation, shutdown, and terminal/refusal framing. State changes, release and terminal signalling reuse inline or preallocated storage |
| `AUDIT_BYTES` | 65,536 | Audit owner, whole queue occupancy including encoding and bookkeeping of admitted audit events |
| `AUDIT_GAP_BYTES` | 16,384 | Audit owner, fixed loss count and gap frame workspace, separate from ordinary audit entries and diagnostics |
| In-process epoch advances | 0 additional | Core and in-process layer apply the fence in their already charged state before submission |
| Out-of-process epoch advances | endpoint's generated `M` per connection | IPC output owner, mandatory framed occupancy including queue entries, reserved at connection admission per local-ipc-resources.md §5.2.1 |

3. Forget/drop of a node, release of either handle kind, cancellation,
   break and reset recording, fencing, and shutdown never require an
   ordinary reservation. Release or cancel uses the state already
   associated with admitted work and frees only what it owns. Bake
   terminal room into any queue whose admitted requests can overlap.
   Once a break or reset is known, mark its covered state suspect before
   answering or dropping it. If precise work cannot be staged, mark the
   whole affected server suspect in place, or all if the source is
   uncertain. Exhaustion of a transport holding area invokes the
   existing overload/close rules after the required trust reduction.
   Emit or retain the audit gap count using the dedicated workspace when
   the audit queue fills. These rules promise progress through ordinary
   memory pressure. Transport failure and unavailable backing storage
   still follow their own contracts.

## 5. Proof and revisiting

1. Check reservations, allocation and release independently, including
   overlapping reservations, failed growth, both copies, untracked
   allocation, a repeated return and final zero. Exercise a real bounded
   buffer and map with the same seeded run. For each safety operation
   test ordinary exhaustion while other consumers compete. Test that
   recording and fencing precede notification or reply. Measure
   anonymous memory on a named Linux system at rest and at peak before
   drawing a conclusion about process overhead. The sizing arithmetic in
   the review record is capacity evidence.
2. Revisit C4 if a dependency boundary needs changing, a crate loses its
   own purpose, the account needs a dependency, or the log-sink or disk
   circumstances in C4 change. Revisit C7 for a missing operation kind
   or caller, or sharing across processes. Revisit C11 at the second
   binding or context, or if kernel aliases or ids across daemon runs
   require it. Revisit C27 if filesystem measurements miss their goals,
   resident quotas or a pool become necessary, or a deferred resource
   appears. Revisit C39 on starvation or an unavoidable lock/RPC wait,
   and O10 on measured checkpoint cost or a better sink acknowledgement.
3. Before enabling the long-lived loop, confirm the exact safety layouts
   and measure anonymous memory. Before keeping answers, the core must
   show the bound for its kept values, indexes, invalidation work and
   overlap with temporary storage. The working ceiling is revisited if
   those bounds or the measured process overhead require it. See the
   [charge inventory](../memory-charge-inventory.md).
