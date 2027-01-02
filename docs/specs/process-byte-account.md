<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Process byte account

Status: reviewed (2026-12-29).

Kind: behaviour. Class: S.

[Review record](../reviews/2026-12-29-633-byte-account.md).

## 1. What this implements

| Decision | Status | Invariant | Kept in | Acceptance case |
|---|---|---|---|---|
| ADR 0004 C4.1, C4.4 | Working | “**Pure crates** have no I/O and no `unsafe`, and are fuzzed where they decode” and “`ironafs-rx` knows nothing of AFS.” | 2.3 | A1 |
| ADR 0004 C7.1 | Working | “The core's interface and its types live in `ironafs-vfs`: callers, handles, node ids, attributes, ACLs, errors, invalidations and the name codec.” “Composition supplies the same account to the layer and the core when they share a process.” | 2.3, 3.2 | A1, A4 |
| ADR 0004 L1 | Firm | “A layer depends only on the crates C4, point 4, allows (the contract crate, C7; `ironafs-events`; `ironafs-ipc`; its own operating-system bindings under their ADR; and `ironafs-crypto` for cryptography), never on the cache or the protocol clients.” | 2.3 | A1 |
| ADR 0004 C11.10 | Working | “Each node a layer pins is charged to the pinning context's budget (C27, point 4).” “Pinned nodes are never evicted to make room.” | 2.1, 4.1 | A2, A3 |
| ADR 0004 C27.4, C39.3 | Working | “Every physical byte is counted once and charged to a local account or to the pool.” “Each is reserved before the resource is allocated.” “Every queue is bounded in bytes.” | 2.1–2.2, 3, 4.2 | A2, A3, A4 |
| ADR 0015 point 6 | Firm | “Before all that a break or a reset covers is suspect, it is neither answered as done nor dropped for a limit of ours, whatever address it comes from.” | 4.2–4.3 | A3 |
| ADR 0004 C16.6 | Firm | “An epoch advance is never dropped: space for it is kept free.” | 4.2–4.3 | A3 |
| ADR 0004 O10.1 | Working | “Audit has reserved queue capacity apart from diagnostics. When that is exhausted, the daemon emits a gap event with the count lost.” | 4.2–4.3 | A3 |
| [ADR 0021](../adr/0021-kept-volume-routes-lab-trial.md), point 4 | Working | “Charge exactly 240 bytes per kept pair, at most two, to the process byte account.” “Reserve fresh work first.” | 5 | VR9 |
| [ADR 0022](../adr/0022-kept-directory-names.md), point 4 | Working | Fixed image slots and a charged staging index allow an allocation-free swap. | 5 | KN4 |

Coding standards rules 2, 3 and 5 govern arithmetic, byte caps and safe Rust.

## 2. Scope and home

1. **One account** [ADR 0004 C11.10, C27.4: Working]. Composition creates
   an account before admitting work. The one-reader mount has one context
   and no pool. Its process account serves as the context's budget, alongside
   the table, call and queue caps. The first kept answers need their own capped
   admission and eviction. C11.10 and C27.4 govern separate quotas.
2. **Ceiling** [OWN]. The working constant `PROCESS_BYTES` is 134,217,728
   bytes (128 MiB). The ceiling is fixed for the account's lifetime.
   `cache.size_max` governs clean cache bytes. Charge usable allocation capacity,
   including unused slots, padding within records and queue bookkeeping.
   Allocator headers, rounding unusable by the owner, kernel memory, the
   program image and ordinary fixed call stacks are outside this capacity.
   The ceiling covers admitted capacity. See 3.4 for allocator excess during
   a failed admission, and 5 for the scope of the sizing evidence.
3. **Home** [ADR 0004 C4.1, C4.4, C7.1: Working; L1: Firm]. The account
   lives in `ironafs-budget`, a `no_std` pure leaf. `ironafs-vfs`
   re-exports `Account`, `Allocation`, `Reservation`, `ReserveError`,
   `SortedMap` and `PROCESS_BYTES` for in-process setup. Rx, the cache and
   composition will use the leaf
   directly. Composition will supply the same account to core and driver.

| User | Normal dependency path under C4 | L1 consequence |
|---|---|---|
| Rx | `ironafs-rx → ironafs-budget` | The leaf carries only byte accounting. |
| Cache and core | `ironafs-cache → ironafs-budget`; `ironafs-client → ironafs-budget` | No layer path reaches the cache or core. |
| FUSE | `ironafs-fuse → ironafs-vfs → ironafs-budget` | The direct edge is to the named contract crate. The leaf reaches neither the cache nor protocol clients. |
| Lab mount composition | `ironafs-rx-lab → ironafs-budget` | Composition creates the process account before preparing either owner. |

[OWN] Using `ironafs-time` would fit the current Rx, client and VFS edges
and put byte ownership in the home of clocks, randomness and time.
Hosting in cache or VFS would put a client-side crate in Rx's closure.
A direct layer edge to a new home would leave L1's list.

[OWN] The leaf is registered as pure, with an empty third-party allowance
and `DependencyScope::Production` as for `ironafs-xdr`. The seeded tests
use `ironafs-test-support` as a development dependency. The graph rules
admit the leaf in Rx's transitive allowlist and test the VFS route and a
forbidden route to cache. The leaf inherits the workspace lints and
the bans in the root `clippy.toml`.

[OWN] Net has no direct edge or API through which it can name the account.
Once Rx uses the account, net's graph will reach the leaf through Rx.
Rx will export no account types to net.
Events, IPC, protocol codecs and configuration also use caller-paid bounds
without an account API. Rx or composition will charge the published bound
before calling such a component and keep the charge until the storage is
freed.

## 3. Interface and allocation

1. **Interface** [OWN]. `Account::new(ceiling: usize) -> Account` starts
   an empty counter without allocation. `Account::reserve(&self, bytes:
   usize) -> Result<Reservation<'_>, ReserveError>` either charges or
   leaves the counter unchanged. `Reservation::bytes(&self) -> usize`
   reports its charge. `Account::ceiling(&self) -> usize` and
   `Account::reserved(&self) -> usize` report the ceiling and current charge.
   `Account::faults(&self) -> usize` reports the invalid returns of point 2.
2. **Ownership** [OWN]. A reservation is a `#[must_use]`, non-copying,
   non-clonable value borrowed from its account. Drop storage before dropping
   its receipt. For a shared allocation the final owner returns the single
   charge. A borrower acquires no charge, and an independent copy does.
   A leaked receipt keeps its charge. If a return would go below zero,
   refund zero bytes, leave the counter as it is, and count the fault.
   On every path that returns to the in-process driver, it disposes of the
   `Completion` and its buffers before calling settle or ending the core,
   including after encoding, refusal, cancellation or closing. The core's
   request workspace keeps the receipt until settlement or request teardown,
   including while the encoder borrows a listing to ask for kinds. The driver
   pays for its encoded copy through write or discard. A process abort ends
   the account with everything it holds. VFS operations and result types stay
   as they are. Decide how a receipt follows a cross-thread reply with the IPC binding.
3. **Arithmetic and errors** [ADR 0004 C27.4: Working; OWN]. Check byte
   addition, multiplication, conversions to `usize`, and allocation layout
   before reserving. `reserve(0)` succeeds with a zero receipt.
   An unrepresentable local layout or `ReserveError::Overflow` maps to
   `VfsError::OutOfRange`. Exceeding the ceiling gives `ReserveError::Busy`.
   A refused initial reservation does no allocation. The account never waits.
4. **Vectors and growth** [OWN; E2]. Reserve the checked request before
   an exact fallible allocation (`try_reserve_exact`, never the amortised
   form), then read `capacity()` and immediately reserve any byte
   difference before use, publication or another allocation.
   If the difference is refused, drop the allocation and return Busy.
   Only between the allocator's return and that step may held capacity
   pass the charge, by the allocator's own excess. At every other instant
   held ≤ charged ≤ ceiling, and the bytes requested never pass the charge.
   This is how criterion 4 of #633 reads.
   Retain the old buffer and its charge during the entire attempt. Allocate
   a distinct replacement and move contents only after reconciliation.
   Drop old storage before returning its charge. Keep any actually retained
   capacity charged on failure. Publish a change to several tables only after
   every required reservation succeeds. In the accounted FUSE encoder,
   reserve explicit doubling targets for directory-record scratch before each
   append and charge the final frame separately.
5. **Maps and shrinking** [OWN]. An opaque map needs a safe bound including
   nodes, spare slots, keys, values and temporary allocations. The idle
   service loop (not filed) must convert `Machine::{live,handles,pairs}`
   and `Owner::links` from B-trees to capped tables with visible capacity
   before relying on section 5. It must also replace `Session::pending`'s
   `BTreeSet` with a 4,096-slot table allocated at start. Use the existing
   sorted-vector pattern. Use explicit capped growth for lab chain, node
   and core handle tables, including both copies of any index that grows.
   A shrink by copy is ordinary work. Emptying and freeing a whole
   allocation needs no reservation.
6. **One thread** [OWN]. Use a thread-confined `Cell<usize>` for one reader.
   Before sharing it across threads, make each charge or return atomic against the same counter.

## 4. Refusals and safety storage

1. **Busy** [OWN]. Ordinary pressure can refuse allocation, growth, a
   pin, open, fetch, queued request or reply copy. At VFS, Busy maps to
   `EAGAIN` in the lab. Keep peer protocol errors and local caps. On
   refusal publish neither an effect nor a partial answer.
2. **Startup** [OWN; ADR 0004 C16.6: Firm, O10.1: Working]. Every owner
   reserves **and allocates** its own fixed safety storage before it can
   admit work. Keep those receipts until teardown. Refuse the whole start
   if any reservation or allocation fails. Once started, no safety path
   allocates. Open layouts must have fixed, funded storage before their
   service starts.

| Owner and storage | Existing bound and source |
|---|---|
| FUSE receive buffer | 1,052,672 B, `RECEIVE_BUFFER_SIZE`, [driver.rs:56](../../crates/ironafs-fuse/src/driver.rs). |
| FUSE pending-token table | The converted startup table in 3.5 has 4,096 ID slots at 8 B each, 32,768 B, `MAX_PENDING` [session.rs:29,47](../../crates/ironafs-fuse/src/session.rs). Keep one slot for serial safety/refusal ingress. Ordinary work cannot occupy it. In a binding with overlapping requests reserve the slot at admission as well. |
| FUSE terminal success and refusal | Replace the per-reply allocation in [reply.rs:514,531,857](../../crates/ironafs-fuse/src/reply.rs) with one 16 B startup workspace (`HEADER_SIZE`) for the serial reader. In a binding with overlapping requests reserve terminal room at admission as well. |
| Rx ACK queue and packet scratch | Preallocate the existing growing ACK queue at its cap of 4,160 slots (identities + read batch), 632,320 B at 152 B per slot on x86-64 Linux, [machine.rs:28,30,99–102,115](../../crates/ironafs-rx/src/machine.rs). Use one 1,444 B send workspace for the serial sends, [packet.rs:13](../../crates/ironafs-rx/src/packet.rs). |
| Rx held datagrams and safety events | 524,288 B inside the 8 MiB acceptor allowance, `rx.in.held_bytes`, [rx.md 5.10](rx.md). Preallocate the lab acceptor's currently growing slot table at its existing identity cap within that allowance [acceptor.rs:168,416–421](../../crates/ironafs-rx/src/acceptor.rs). Reserve slots for 64 overload IDs plus one unknown, one pause per family, one drop marker and two ABORT events per identity, "Reserved slots" in [rx.md](rx.md). **Open, Rx** sizes the event layouts and accounts each once. |
| Core break/reset storage and fence state | Callback request/reply caps 65,536/1,024 B, [callbacks.md](callbacks.md), 5.2 (`cb.request_max`, `cb.reply_max`). Update existing suspect state in place. **Open, core** sizes decoded/suspect records and pending reset/advance state before the callback service can keep them. |
| Core drain, cancel and cleanup | 1,445 B receive/drain buffer, [transport.rs:445](../../crates/ironafs-client/src/owner/transport.rs). Drain uses a borrowed list and counters under the 1,024-datagram cap, [calls.rs:24,643–674](../../crates/ironafs-client/src/owner/calls.rs). Cancel checks the single active call in place, [transport.rs:78–86](../../crates/ironafs-client/src/owner/transport.rs). **Open, core** bounds any future drain/cancel lists before enabling overlapping work. |
| Composition shutdown | One lab serving process/binding, [first-read-only-mount.md:109–113](first-read-only-mount.md). Owner teardown scans existing links, [owner.rs:425–449,475–499](../../crates/ironafs-client/src/owner.rs). **Open, composition** bounds any shutdown coordinator storage when adding the idle service. |
| Audit queue and gap | Separate queue and gap required, [ADR 0004 O10.1:385–386](../adr/0004-architecture-3-operations.md). **Open, audit owner** sizes queue occupancy and the dedicated gap workspace that replaces the per-encode allocation [fit.rs:183](../../crates/ironafs-events/src/fit.rs). |
| Epoch advance | In-process advances use the core's fence state. IPC output owner preallocates generated `M` per connection, [local-ipc-resources.md:332–339](local-ipc-resources.md). **Open, IPC binding** supplies the endpoint's `M` before it starts. |

3. **Progress under pressure** [ADR 0015 point 6 and ADR 0004 C16.6: Firm;
   OWN]. Forget, either release, interrupt/cancel, ACK, refusal, break/reset
   and shutdown use only existing state and the owner's startup storage.
   Forget batches are walked in place. Record suspicion before answering
   or dropping a break or reset. If precise work cannot be staged, mark
   the affected server suspect in place, or all if uncertain. Reuse the
   audit gap workspace when that queue fills. Transport faults and local
   protocol limits keep their own rules.

## 5. Sizing and proof

[OWN] The layout calculation uses x86-64 Linux and the one-reader lab caps.
It models the capped replacements in 3.5 and startup storage in 4.2.
Allocate the currently growing kind-failure queue at its existing cap at
startup and the replay, ticket and proof buffers to their caps at request
admission within `PROOF_BYTES`. The read and listing envelopes count both
copies when Rx payload or listing scratch grows. For eligible
single-packet read request retransmissions `[OWN]` on an accounted
machine, charge the request, reply prefix and gaps by their real
capacity. Return the request receipt after validation and before either
reply buffer grows. One receipt covers all live gap allocations of the
call. A gap stays funded while its bytes join the prefix. Drop its
storage before returning its share of the receipt. A replacement prefix
keeps both allocations charged while copying, and a completed reply
carries its receipt through use or discard. Account or allocator refusal
is a local resource failure and gives `Busy` at the mount. Retire an
abandoned handed call's link without a kind failure or server suspicion.
Calls with resending disabled use their existing allocation path. The
standalone listing binary stays outside the mount account. Use capped
doubling for the core listing and ID vectors and the FUSE borrowed
dirent index. Core vectors finish growing before the index starts. Their
combined allowance covers the index's growth and the optional kind
hints. FUSE grows directory-record scratch by powers of two before
copying it into the frame.

Known safety bytes total 2,245,001 B. The 12,816 B machine includes 48 B
for the resend counter, account reference and live-table receipt. The
live table starts empty and its capacity is charged as it grows on an
accounted machine. Charge both tables during replacement. Refused
growth gives the open's allocation failure. Each slot is 1,472 B
including its key. Charge
6,029,312 B at 4,096 entries and 9,043,968 B while replacing 2,048 slots
with 4,096. This is live-table storage and is counted separately from
fixed safety storage.
The full chain and node tables during chain replacement need 36.750 MiB on
their own. Growth of the two indexes is sequential. The largest full
modeled peak combines chain replacement with retained tables, Rx and one
crossing lookup.

| Ceiling | Modeled peak for sized items | What completes | What is refused |
|---|---:|---|---|
| 32 MiB | 31,949,793 B | A 1 MiB read or listing, including a 768-name listing, with full non-chain tables and 8,192 chain slots under this load | The next chain-table growth under that load |
| 128 MiB | 55,880,537 B | Full modeled lab table caps and one maximal request | Ordinary growth past a local cap or the remaining bytes |
| 1 GiB | 55,880,537 B | The same lab work | The same local caps |

The 32 MiB row starts at 31,359,921 B before the added state. Add
48 B inline and 96 B per slot across 2,048 old and 4,096 replacement
slots: `31,359,921 + 48 + 96 × 6,144 = 31,949,793` B, leaving
1,604,639 B free. At the larger ceilings the peak overlaps chain
replacement with the settled Rx table, giving
`55,487,273 + 48 + 96 × 4,096 = 55,880,537` B.

The [lab route trial](cache.md#55a-kept-volume-routes) adds 480 B for two
slots and 240 B for one candidate (first mount §6, A10a), up to 720 B more
for a sized peak of 55,881,257 B (`55,880,537 + 480 + 240`).
The fresh workspace depends on the operation:

| Workspace | Total | Available for Rx | Held through settlement |
|---|---:|---:|---:|
| Crossing range read with nonzero requested length | 2,271,248 B | 528,384 B (two 264,192 B chunk replies) | 1,742,864 B, including up to 1,048,576 B for assembly |
| Listing and other crossing operations | 2,440,344 B | 2,101,248 B (two 1,050,624 B replies) | 339,096 B |

The old prefix and all gaps fit within one reply cap. A replacement fits
in the other. The request occupies that room before receipt and is
released before reply allocation. Check the full amount before holding
the non-Rx receipt, and check that the corresponding Rx share still fits
when staging or keeping an optional route. The range read needs its
workspace before assembly. Measure decoder, transport and reply storage
too.

[ADR 0022](../adr/0022-kept-directory-names.md) uses the
[249 KiB allowance](cache.md#52-caps), plus one 240-byte route slot
and one 240-byte candidate, for a sized peak of 56,135,993 B
(`55,880,537 + 249 × 1,024 + 240 + 240`).
The allowance covers two image slots, the whole-fetch buffer and
staging index, and fixed proof and metadata. The swap follows
[cache §5.6.1](cache.md#561-state-and-room). Kind calls share the
existing one-batch workspace. Measure steady charge, overlapping peak
and anonymous RSS with the exact revision, and observe receipts at
refusal and teardown as in A2–A4 and KN4.

[OWN] 128 MiB is the smallest evaluated ceiling that fits the sized full
lab workload. Open safety layouts in 4.2, allocator excess, simultaneous
requests, startup and reload, long-lived queues, first kept answers and
RSS need separate evidence. A service start depends on the actual fixed
allocations fitting together.

| Case | Evidence to add |
|---|---|
| A1 | Dependency and pure checks, including a planted path from FUSE through the leaf to cache. |
| A2 | Seeded buffer and map run with overlapping reservations, both copies, allocation failure, injected capacity excess and refusal, leaked and repeated return cases, and zero after normal teardown. Observe allocations independently: requested bytes ≤ charge ≤ ceiling at every allocation, and usable capacity ≤ charge everywhere but in the one step of 3.4, where the injected excess is recorded and undone. Read the fault count. Verify rejected growth leaves the old buffer and charge. |
| A3 | With ordinary room exhausted, exercise each operation in 4.3, startup refusal, no eviction of pins, and audit and epoch control. Plant a fault for each. Check suspicion precedes acknowledgement. Ordinary tests check replies, receipts and fixed storage. Checking that cleanup takes no allocation requires a separate measurement. |
| A4 | Encode, refuse, cancel and close an in-process completion. Check disposal before settlement or core end, with the workspace charged until settlement or teardown. Exercise settlement before disposal only for a transfer whose receipt stays with the buffer. Measure anonymous memory on a named Linux system at rest and peak. |
| [VR9](first-read-only-mount.md#kept-volume-routes) | Route staging, slot pressure and return of charges. |

## 6. Sources and revisiting

| Source | Label | Use |
|---|---|---|
| [ADR 0004](../adr/0004-architecture.md), points in section 1 | Working or Firm as marked | Dependencies, scope, quota and safety invariants |
| [ADR 0015](../adr/0015-callback-admission.md), point 6 | Firm | Break and reset ordering |
| [ADR 0021](../adr/0021-kept-volume-routes-lab-trial.md#decision), point 4 | DECISION | Route slots, fresh priority and pressure fallback, 1, 5, 6 |
| [ADR 0022](../adr/0022-kept-directory-names.md#decision), point 4 | DECISION | Fixed slots, staging and settlement, 1, 5 |
| [E2](README.md), Rust 1.100.0 library documentation for `Vec` | DOCUMENTATION | Fallible exact reservation and the reported usable capacity, 3.4 |
| [Coding standards](../coding-standards.md), rules 2, 3 and 5 | DECISION | Checked arithmetic, byte limits and safe Rust |
| Code and specifications in 4.2, plus the [charge inventory](../memory-charge-inventory.md) | SOURCE / OWN | Existing caps and proposed workspaces and charge ownership |

Revisit C4 if a boundary needs changing, a crate loses its purpose, the
account needs a dependency or the log-sink or disk triggers in C4 fire.
Revisit C7 for a missing kind/caller or sharing across processes. Revisit
C11 before a second binding/context or if alias behaviour or durable ids
require it. Revisit C27 if filesystem measurements miss their goals or
quotas, pooling or another resource becomes necessary. Revisit C39 on
starvation or an unavoidable lock/RPC wait and O10 on measured checkpoint
cost or a better acknowledgement. Resolve the open layouts before use.

Revisit ADR 0021 point 4 if the charged layout or measured peak fails
the account's limits.
Revisit ADR 0022 point 4 if image pressure forces too many fresh answers
or the measured charge exceeds the allowance.
