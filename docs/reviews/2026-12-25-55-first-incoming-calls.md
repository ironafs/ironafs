<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #55 First incoming calls for an anonymous read

Class S. Author draft, 2026-12-25, against `bc7f00fd`.
Written by codex:gpt-6.2-sol (xhigh, fast mode, as assigned).
Independent design, consistency and security reviews are pending.
The design changes concern the Rx and callback specifications.
The baseline Rx invariant table also held a conflict marker on its
N7 point 5 row. The ADR 0015 wording there agrees with the accepted
decision for incoming connections and with Rx 5.12, point 4.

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
- **MISSING.** The successful reply's size supplies no UUID, address or
  capability offsets or encodings. The identity result uses a
  persistent host UUID and proposes an empty address list and one
  zero capability word, conditional on the capture and TC3. The
  isolated build uses a disposable test UUID. The response to 205,
  whether it is required, the exact peer tuple on all paths, and
  behavior after loss and reopening are unproved. TC1, TC3 and TC5
  specify a paired replay with raw bytes and socket tuples, both
  servers, one change at a time, plus the loss cases. The least
  certain choice is restricting every answer to the exact live
  destination port; observed traffic could have arrived from
  another port. [Callback framing](../specs/callbacks.md#511-framing-and-registration) · [Tests](../specs/callbacks.md#105-acceptance-cases)

## What fresh reads remove, and what they still owe

| Rule | Consequence |
|---|---|
| C20; callbacks 5.6, points 1 and 4 to 5; C26, points 1 to 4 | No reusable anonymous file bytes, status, names, negative entries, listings, shared fetch or promise; neither cache serve branch runs. Do not retain expiry, trust or lowering state. |
| C16, points 1 to 3; callbacks 5.6, points 2 to 3 | **Firm conflict.** A fetch records the object, volume and server counters when sent even for a never-cached reply. Callbacks 5.6, point 3 omits only the local volume epoch for that reply. An accepted break or reset can cross an in-flight fetch and must fence its result or the following submission. C31's break, reset and overload rows, and its points 1 and 2, still protect that work. An acknowledgement-only service cannot satisfy them for mounted reads. |
| C16, points 3 to 6; C17; VFS 5.8 to 5.10 | Last check of context, generations, rights, grant and node state, gates while purge is pending, bounded retries and one completion, drain and ordered epoch at the relevant binding, including close and revocation. Local changes still fence if offered. Disabling the cache gives no exemption. VFS 5.9's Q9 and Q11 dependencies for submission still stand. |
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
| 2 | No cached fileserver entries, grants on those entries or trust to drain. The bounded closing and the failure behavior of point 5 still need proof. Closed. |
| 3 | The design supplies stated packet and byte ceilings for every incoming source; none is promoted to verified. A33 gives bounded-work cases. Shared-socket ingress and timely other-server traffic under a stranger flood and one hostile known server still need the lab load proof. Closed to reachability. |
| 4 | SR4 supplies one successful opening on one path. TC1, TC3 and TC5 still owe startup, rebind, reopening, supported source paths, and disposition of delayed packets bearing an old connection's numbers. The owner must decide any needed identity reply to a source address that cannot be matched. Closed to reachability. |
| 5 | The uncapped trust branch is absent, so the A14 continuity proof for that branch is inapplicable. It stays closed for any later trust without a cap. This says nothing about C16's first-read fence. |
| 6a, 6b | No keepalive and no callback trust in this path. Both gates stay closed for the features they protect. |
| 7 | Still applies to release. A server may keep a callback record even when the client keeps none. Measure another client's write while this client is silent, including after an address change, and obtain the owner's acceptance. Closed. |

Admission is governed by [ADR 0015](../adr/0015-callback-admission.md).
The evidence-only scope uses the ADR's simulator and isolated lab limits.

## Checks

Author inspection of the requirements and test labels only. A33 and
C27/C28 specify transport, cache boundary and in-flight ordering cases.
TC1, TC3 and TC5 are measurement cases for later runs. No protocol code,
runtime result or independent review is included.

`git diff --check`, `reuse lint`, local link and anchor checks, and
the changed test and source label checks passed.
