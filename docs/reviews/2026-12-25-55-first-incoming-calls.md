<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #55 First incoming calls for an anonymous read

Class S, documents only. Part of
[#55](https://github.com/ironafs/ironafs/issues/55) and
[#66](https://github.com/ironafs/ironafs/issues/66).
Written by `codex:gpt-6.2-sol` (xhigh) and
`claude-code:claude-opus-5-6` (the controller, which judged every
finding and wrote the last repair). The required seats come from other
families. The Rx and callback specifications use ADR 0015, including its
amended row 2.

## Seats

| Seat | Agent, served model | Verdict |
|---|---|---|
| Design and contract | `gemini:gemini-4-neon-high` | FAIL 2/4/3 at `c0301b01`, FAIL 1/2/1 at `c0a79c79`, FAIL 0/1/0 at `f8d58e82`, PASS 0/0/0 at `4976c914`, FAIL 0/0/1 at `65768020` (security PASS); the minor is fixed |
| Whole change | `glm:glm-5.3`, effort max | FAIL 1/0/1 at `4976c914`. Repaired, then PASS 0/0/0 at `65768020` |
| Security | `glm:glm-5.3`, effort max | FAIL at `4976c914` on the wider service, PASS at `65768020` |

Counts are blockers, majors and minors. Both seats were read-only, had
repository access and are uncalibrated on IronAFS for this kind of read.
No run reported a quota headroom. The repairs after Gemini's third read
and after GLM's read are fix rounds past the second. The approval of the
merge covers them. The findings narrowed from nine to four, one and two,
and the last two were in text that the earlier repairs had not reached.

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
- **OWN.** Use one null-service packet per direction. A valid start
  on a different wire identity can queue a reply when idle or after
  socket acceptance of the live reply, including SC4's restart order.
  The identity and watermark change at the socket attempt. A missing
  ACK holds no call past its sponsor or reply deadline. A33 specifies
  the exact-endpoint check and the rate and state limits.
  [Rx rules](../specs/rx.md#57-calls) · [Limits](../specs/rx.md#510-the-server-role-admission-caps-overload-and-pause)
- **OWN.** Specify all 440 octets using the persistent host UUID
  (disposable in an isolated run), count 0, zero address, mask and
  MTU slots, and one zero capability word. TC3 compares count 0
  with count 1 and only the receiving local IPv4 address, holding
  the rest of the answer and the exchange fixed. Keep count 0 if
  accepted. A need for count 1 returns to the owner.
  [Encoding](../specs/callbacks.md#55-encoding) · [TC3](../specs/callbacks.md#105-acceptance-cases)
- **OWN.** B4 and O2 advance all keys on both families before discard
  or confirmation. R2, B5 and pre-layout X2 follow B4. They charge no
  units and are discarded silently after the advance. A known stop
  latches the cutoff for cached serves and submissions relying on them.
  After a service gap the loop advances all keys before it publishes a
  fresh stamp.
  [Ordering](../specs/callbacks.md#56-states-and-ordering)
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
| C16, points 1 to 6; C17; C31; N22, point 7 | **Firm.** Any reachable real-server read needs C16's in-flight fence and ADR 0015's gates. [Core requirements](../specs/callbacks.md#511-framing-and-registration) |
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
already a prerequisite for every reachable real-server read.

## ADR 0015 prerequisite rows

The proposed rules address parts of the rows. The ADR requires complete
recorded and reviewed evidence to open a gate.

| Row | First-read scope and status |
|---|---|
| 1 | Registers service and known addresses before first hand-off, scopes incoming state to an open period and carries no authority. Ending old sends and withholding core replies during a closing still need the all-orders proof. Point 6's effects on in-flight reads also remain. Closed. |
| 1a | Exact live-call eligibility supplements the outgoing N7 check. The full permit and hand-off ordering for every outgoing connection remains due, including when admission is closed. Closed. |
| 2 | Bounded closing and the independent serve and submission cutoff still need D's proof. Callbacks 5.6, point 2 and 7, point 5 specify the cutoff. Out-of-process bindings wait for VFS Q9. Closed. |
| 3 | The design supplies stated packet and byte ceilings for every incoming source; none is promoted to verified. A33 gives bounded-work cases. Shared-socket ingress and timely other-server traffic under a stranger flood and one hostile known server still need the lab load proof. Closed to reachability. |
| 4 | SR4 supplies one successful opening on one path. CB1 supplies the stock shape. TC1, TC3 and TC5 still owe acceptance of the selected answer at startup, rebind and reopening, across supported source paths, and disposition of delayed packets bearing an old connection's numbers. The owner must decide any needed identity reply to a source address that cannot be matched. Closed to reachability. |
| 5 | The uncapped trust branch is absent, so the A14 continuity proof for that branch is inapplicable. It stays closed for any later trust without a cap. This says nothing about C16's first-read fence. |
| 6a, 6b | No keepalive and no callback trust in this path. Both gates stay closed for the features they protect. |
| 7 | Still applies to release. A server may keep a callback record even when the client keeps none. Measure another client's write while this client is silent, including after an address change, and obtain the owner's acceptance. Closed. |

Admission is governed by [ADR 0015](../adr/0015-callback-admission.md).
The evidence-only scope uses the ADR's simulator and isolated lab limits.

## Whole-change review of `c0301b01`

`gemini:gemini-4-neon-high` (high) read the whole change from `df3de456`
to `c0301b01`, covering the Rx and callback specifications and this record.
Verdict **FAIL** (2 blockers, 4 major, 3 minor). The controller confirmed
all nine. The dispositions below record the revision at `c0a79c79`.

| Finding | Severity | Kind | Origin | Disposition and acceptance case |
|---|---|---|---|---|
| 1. First wire identity pins the slot | Blocker | Correctness | Pre-existing | Fixed. A valid start can replace the identity once idle or after send acceptance. A33 specifies SC4's restart order and checks quota continuity. |
| 2. Unmatched break paths bypass suspicion or answer as done | Blocker | Contract | Pre-existing. O2's failure summary and the B4 list omissions were introduced by fix round 1 (`c0301b01`). | Fixed. B4 covers over-cap M2 and over-rate post-layout X2. O2 advances before confirmation. R2, B5 and pre-layout X2 are silent discards. C3, C5, C6, C9, C15 and C21 specify the checks. |
| 3. A rejected start can claim state or raise the watermark | Major | Correctness | Pre-existing | Fixed. Check procedure, length and spent bit before changing the slot. A33 checks that rejected starts leave state intact and send failures leave their numbers used. |
| 4. Clock doubt and ageing leave gaps | Major | Missing mechanism | Pre-existing | Fixed. Sample failure and boot doubt end calls without spending. A33 covers the one-second recovery and retirement of older rate entries. |
| 5. Service cutoff lacks a progress signal and submission check | Major | Missing mechanism | Introduced by fix round 1 (`c0301b01`) | Fixed. The callback loop publishes progress every 250 ms on the boot clock. C29 exercises the shared fence and idle control. Out-of-process submission remains gated on VFS Q9. |
| 6. Sponsor turnover and accepted packet forms are ambiguous | Major | Contract | Pre-existing | Fixed. Every sponsor outcome ends its incoming call. A33 covers successor selection and ACK length boundaries. Rx 5.7 specifies the DATA flags. |
| 7. The recorded word classes are described as an observed layout | Minor | Contract | Introduced by fix round 1 (`c0301b01`) | Fixed. The tables and summaries label the observations, field reading and proposed values. G4 fixes the candidate bytes and TC3 still owes acceptance. |
| 8. The fence gate is framed as mounted-only and omits VFS Q12 | Minor | Consistency between parts | Pre-existing mounted-only wording. Q12 was omitted from the checklist introduced by fix round 1 (`c0301b01`). | Fixed. Both specs gate reachable real-server reads, including CLI reads. The checklist cites Q9, Q11 and Q12. |
| 9. First-read byte charges vary per packet | Minor | Other | Pre-existing | Fixed. Charge and release 1,540 octets with the slot. A22 and A33 specify the ceiling and load checks. |

## Whole-change review of `c0a79c79`

Gemini read the whole change, including security. Verdict **FAIL**
(1 blocker, 2 major, 1 minor). Security **FAIL**. The controller
confirmed all four against ADR 0004 (C31, C34 and C37) and ADR 0015.

| Finding | Severity | Kind | Origin | Disposition and acceptance case |
|---|---|---|---|---|
| 1. A temporary service gap latches the cutoff for the admission period | Blocker | Correctness | `c0a79c79` | Only a known stop latches. Recovery checks ingress and advances both families before publishing a fresh stamp. Callbacks 7, point 5 and C29 cover the cutoff and recovery for cached serves and submissions that rely on them. |
| 2. A refused call uses its number, and the clock-doubt wait starts late | Major | Correctness | Early state change pre-existing. The explicit wait for the next stamp is from `c0a79c79`. | Rx 5.7, point 14 and 5.10, point 11 check quotas and doubt at start and commit the wire identity and watermark at the socket attempt. The wait starts at the stamp reporting the rise. A33 covers refusal, socket error and matching ABORT. |
| 3. Unmatched resets and breaks with no usable file ids are discarded | Major | Contract | No advance pre-existing. Silent discard from `c0a79c79`. | In the wider service R2, B5 and pre-layout X2 advance both families at the tick before the empty reply, within the existing budgets. Callbacks 5.6, C3, C19 and C21 specify the order. The first-read evidence path uses Rx 5.10, point 11's exact endpoint. |
| 4. The allowlist describes 213 as silent on the first read | Minor | Consistency between parts | `c0301b01` | Callbacks 5.1.2 labels the observed empty first-read result and the wider reset rule separately. |

## Whole-change review of `f8d58e82`

Gemini's third whole read returned **FAIL** (0 blockers, 1 major,
0 minor) and security **FAIL**. The earlier four findings were closed.
The controller confirmed the new major in the repair of finding 3.
Answering R2, B5 and pre-layout X2 could send up to thousands of replies
per second to forged addresses and consume the work units that genuine
unmatched file breaks (B2) need.

The controller's disposition replaces the reply part of finding 3's
previous disposition. R2, B5 and pre-layout X2 follow B4. They charge
no work units, set `advance_pending` on every key of both families and
are discarded silently after the tick advances those keys. This keeps
C31 row 3, C34 point 6 and ADR 0015 point 6. C3, C9, C19 and C21 cover
the updated behavior. TC5 measures whether a real server's unanswered
reset from an unmatched NAT64 address stalls a call. ADR 0015 row 4
stays closed for that path pending TC5.

Gemini checked the repair at `4976c914`, joined with `main` at
`439330aa`: **PASS** (0/0/0), security **PASS**.

## Whole-change review of `4976c914`

`glm:glm-5.3` (effort max) read the whole change with security for the
first time. Verdict **FAIL** (1 blocker, 0 major, 1 minor). Security
**FAIL** on the wider service, on finding 1. It found the first-read
rules bounded as stated. The controller confirmed both.

| Finding | Severity | Kind | Origin | Disposition and acceptance case |
|---|---|---|---|---|
| 1. A malformed break from an address that matches no known server is only counted | Blocker | Contract | Pre-existing. The rounds before gave B5, R2 and pre-layout X2 to B4 and left this row. | M2 follows B4 in every case, with no units charged and no reply. Callbacks 5.4, point 4, 5.6, points 8 and 9, section 8, C9 and C15 agree. |
| 2. One failed send or one forged question ends the identity answer for the whole outgoing connection | Minor | Correctness | Pre-existing | The limit per connection is removed. One identity answer per address in a rolling second already bounds the traffic, and the stated ceilings do not change. A number already used stays unanswered, so a failed send or a lost reply can still fail the read. Rx 5.10, point 11 says so, and A33 has a new row. |

GLM checked both repairs at `65768020` on its resumed session: **PASS**
(0/0/0), security **PASS**. Gemini checked them in a fresh session:
**FAIL** (0/0/1), security **PASS**. Its minor: the summary in callbacks
section 3, point 3 still limited malformed breaks to known servers. It
now states the rule of 5.6, point 9 for both kinds of source, and vector
J6 names M2 as well. Nothing else changed after `65768020`.

## Checks

At `4976c914` and at `65768020`, `cargo xtask check` passed; its test step
passed 2,950 tests with two skipped.

At `c0a79c79`, `git diff --check`, `reuse lint`, local link and anchor
checks, and test and evidence label checks passed.

At `f8d58e82`, `cargo fmt --all --check`, `cargo xtask check-length`,
`reuse lint-file` for the edited documents, local documentation link and
case label checks, and `git diff --check` passed.

The acceptance cases are specifications for later runs. TC1, TC3, TC5
and all runtime evidence are pending.
