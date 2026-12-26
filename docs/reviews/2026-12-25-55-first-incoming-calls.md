<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #55 First incoming calls for an anonymous read

Class S. Author draft, 2026-12-25, updated against `df3de456`.
Written by codex:gpt-6.2-sol (xhigh, fast mode, as assigned).
Independent design, consistency and security reviews are pending.
The changes concern the Rx and callback specifications and use the
accepted ADR 0015, including its amended row 2.

## Evidence and decisions

- **OBSERVED.** SC10 records 26 server-initiated calls to the stock
  client. Each had one request, one reply and one reason-8 ACK, first
  packet 2 with no entries. The size pairs are 32/468 and 76/28.
  SB7 reports both pairs on eight prototype connections, with the
  provenance gap stated in rx.md. SR4 identifies 65538 and 213 in
  the completed exchange. It gives the 440-octet and empty result
  lengths and the 4- and 48-octet request payload lengths. The second
  server got no callback answers; it repeated 65538 and then 205,
  and sent an ABORT with a four-octet body of all ones about 112 s
  after the original request. That comparison varies both server and
  reply policy. [Rx evidence](../specs/rx.md#121-observed-behaviour)
- **OBSERVED.** The reduced stock recordings of the 2026-12-26 UTC
  campaign give two 440-octet 65538 results, from one server release
  and one stock client configuration. Their eleven identity words
  have the same width and zero-extension pattern as the stock VL
  request. The three 32-word tables, address count and capability
  vector are a reading of the recorded word runs. No stock recording
  shows 205. The first-read path keeps it silent.
  [Stock observations](../specs/callbacks.md#121-observed-behaviour)
  · [VL identity](../specs/vl-fs-read.md#513-common-values)
- **OWN.** Select one null-service packet per direction with immediate
  silent discard for unsupported and split requests. After send
  acceptance, a higher valid start can replace the live call without
  the previous ACK. Before acceptance it cannot. A missing reply
  costs an outgoing read its deadline if the server needs it; a
  missing ACK holds no call past its sponsor or reply deadline.
  The live exact-endpoint check, one large answer per outgoing
  connection and per address per second, and the other rate and
  memory bounds are design choices. They are exercised by A33.
  [Rx rules](../specs/rx.md#57-calls) · [Limits](../specs/rx.md#510-the-server-role-admission-caps-overload-and-pause)
- **OWN.** Specify all 440 octets using the persistent host UUID
  (disposable in an isolated run), count 0, zero address, mask and
  MTU slots, and one zero capability word. TC3 compares count 0
  with count 1 and only the receiving local IPv4 address, holding
  the rest of the answer and the exchange fixed. Keep count 0 if
  accepted. A need for count 1 returns to the owner.
  [Encoding](../specs/callbacks.md#55-encoding) · [TC3](../specs/callbacks.md#105-acceptance-cases)
- **OWN.** Use the existing advance tick for over-limit unmatched
  breaks. B4 advances all affected keys across both families before
  silent discard without doing per-file work over budget. Propose a
  one-second cutoff after loss of callback progress, with a known stop
  effective at once. The cached serve and submission cutoffs work
  independently of Rx's pause. [Ordering](../specs/callbacks.md#56-states-and-ordering)
  · [Failure](../specs/callbacks.md#7-errors-and-failure)
- **MISSING.** The reduced fixture and peer acceptance of our values,
  a need for 205 and its result if needed, exact callback tuples on
  all paths, and behavior after loss and reopening. TC1, TC3 and TC5
  specify the comparisons. The least certain transport choice is
  the exact live destination port check. The observations do not
  rule out other source ports. [Tests](../specs/callbacks.md#105-acceptance-cases)

## What fresh reads remove, and what they still owe

| Rule | Consequence |
|---|---|
| C20; callbacks 5.6, points 1 and 4 to 5; C26, points 1 to 4 | No reusable anonymous file bytes, status, names, negative entries, listings, shared fetch or promise; neither cache serve branch runs. Do not retain expiry, trust or lowering state. |
| C16, points 1 to 6; C17; C31; N22, point 7 | **Firm conflict.** C16 also fences a read in flight. An identity and reset acknowledgement path alone cannot meet the core requirements for a mounted read in [callbacks 5.1.1, point 2](../specs/callbacks.md#511-framing-and-registration). |
| C22, points 5 to 7; VFS 5.4, point 6, 5.5, points 3 and 9, and 5.6, point 7 | Do not use a node, handle or cookie to recover a past grant or stale listing. Keep cookie position and version for its own enumeration, recheck rights, and fail a changed directory with `Stale`. Resume with fresh data still owes C22's handle snapshot contract. Failure after a page must reach the caller as a failure. |
| L5, points 1 to 3; C15, points 2 to 8 | Zero positive and negative directory-entry and attribute lifetimes; direct file I/O; no keep-cache or directory cache flag. Do not offer a mapping without the per-binding fault/revocation proof. OS caching would defeat this scope even with a request-only core. |
| C32, points 1 to 6; keepalive 5.6, points 1 to 10 | The first path does not schedule, send, raise, renew or report callback trust. Keepalive scheduling on the first promise-capable call (5.6, point 2), even without retaining a promise, is wider than this path. The context-free outgoing keepalive in point 4 also awaits row 6a's N7 correction. C32, point 4 speaks of servers holding the client's callbacks; a server may keep its own record anyway. Verify the server-side consequences under row 7 and settle any keepalive needed for them before release. |
| C39, points 1 to 5; C30, point 2 | Keep existing thread ownership, separate ingress, bound state and one-shot waits, hold no lock over RPC waits, disk writes or kernel notifications, and keep the watchdog. No incoming packet acquires an authority or a cache lock. Shared-socket delivery under load is still an empirical gate. |
| N22, point 7; ADR 0006 D1.8 and D2.3; C34, point 6 | **Firm conflict** with any production use that treats a received unprotected extended break as a no-op for in-flight state. ADR 0006 also keeps an admitted incomplete request through its deadline and preserves a complete request's effects across ABORT. The single-packet filter rejects before admission; it does not settle wider incomplete breaks or NAT-translated breaks. |
| C26, point 5; O42, point 5; N21, point 2 and O15, point 4 | Keep the stable production UUID with the stated restore/clone replacement. The smaller evidence path withholds the unsupported abort while the code remains unverified. For a valid unsupported call, the working refusal rules still need the documented code, or a reviewed change before reachability. |

Sources for the comparison are [ADR 0004, core](../adr/0004-architecture-1-core.md),
[OS layers](../adr/0004-architecture-2-os-layers.md),
[operations](../adr/0004-architecture-3-operations.md),
[negotiation](../adr/0004-architecture-4-negotiation.md),
[ADR 0006](../adr/0006-rx-unprotected-packets.md),
[callbacks](../specs/callbacks.md#56-states-and-ordering),
[keepalive](../specs/keepalive-and-server-time.md#56-states-and-ordering)
and [VFS submission](../specs/vfs-contract.md#59-the-fence-check-at-submission).

The full Q28 becomes a prerequisite before the first retained or
exported answer or authority whose reuse depends on a promise or on
hearing a break. That includes bounded revalidation when the client
keeps entries and relies on invalidation, and any positive OS cache
lifetime for this path. C20 separately bars anonymous reuse. C16 is
already a prerequisite at the first mounted delivery.

## ADR 0015 prerequisite rows

The proposed rules address parts of the rows. The ADR requires complete
recorded and reviewed evidence to open a gate.

| Row | First-read scope and status |
|---|---|
| 1 | Registers service and known addresses before first hand-off, scopes incoming state to an open period and carries no authority. Ending old sends and withholding core replies during a closing still need the all-orders proof. Point 6's effects on in-flight reads also remain. Closed. |
| 1a | Exact live-call eligibility supplements the outgoing N7 check. The full permit and hand-off ordering for every outgoing connection remains due, including when admission is closed. Closed. |
| 2 | Bounded closing and the independent serve and submission cutoff when the callback service stops or cannot go on still need D's proof. Callbacks 5.6, point 4 and 7, point 5 state the cutoff. Closed. |
| 3 | The design supplies stated packet and byte ceilings for every incoming source; none is promoted to verified. A33 gives bounded-work cases. Shared-socket ingress and timely other-server traffic under a stranger flood and one hostile known server still need the lab load proof. Closed to reachability. |
| 4 | SR4 supplies one successful opening on one path. CB1 supplies the stock shape. TC1, TC3 and TC5 still owe acceptance of the selected answer at startup, rebind and reopening, across supported source paths, and disposition of delayed packets bearing an old connection's numbers. The owner must decide any needed identity reply to a source address that cannot be matched. Closed to reachability. |
| 5 | The uncapped trust branch is absent, so the A14 continuity proof for that branch is inapplicable. It stays closed for any later trust without a cap. This says nothing about C16's first-read fence. |
| 6a, 6b | No keepalive and no callback trust in this path. Both gates stay closed for the features they protect. |
| 7 | Still applies to release. A server may keep a callback record even when the client keeps none. Measure another client's write while this client is silent, including after an address change, and obtain the owner's acceptance. Closed. |

Admission is governed by [ADR 0015](../adr/0015-callback-admission.md).
The evidence-only scope uses the ADR's simulator and isolated lab limits.

## Checks

Author inspection of the requirements and test labels. G4 specifies
the candidate result bytes. A33, C5 and C27 to C29 specify transport,
over-limit ordering, cache boundary, in-flight fencing and service
failure cases. TC1, TC3 and TC5 are measurements for later runs.
Runtime evidence and independent review are pending.

`git diff --check`, `reuse lint`, local link and anchor checks, and
the changed test and source label checks passed.
