<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The client cache

Status: draft (2026-12-28). Raised in issue #41.

Kind: behaviour. Class: S, because authorization and invalidation determine
which retained answers may be served.

## 1. What this implements

| Decision | Status | Invariant |
|---|---|---|
| ADR 0004 C4.1 | Working | “Pure crates have no I/O and no `unsafe`, and are fuzzed where they decode” |
| ADR 0004 C6.3 | Firm | “before the cache: what evidence identifies a volume's incarnation (C25), the directory format and the callback procedures” |
| ADR 0004 C13.1–2 | Firm | “A handle is bound to its credential context (C40) and that context's credential generation, the node, the open mode, the binding, the rights at open, and the volume's incarnation (C25).” Each identifiable open “takes the intersection of the rights at open with the current effective rights.” |
| ADR 0004 C16.1–3, 6 and S1 | Firm | “Break counters, staleness and credential generations change in the core before any event is queued.” “A reply that fails its fence is never served.” “The front end applies advances and writes replies in one serialised step.” |
| ADR 0004 C18.1–3, 7–8 and C19.1 | Firm | “Every private cache entry carries the id and credential generation of the credential context (C40) that fetched it, and is read only under them.” “Bytes, status, lookups, routing and grants obtained without authentication (Rx's null class) are never used to answer a request made under a credential, and never enter the cache of a context that has one.” |
| ADR 0004 C20.1 | Working | “Data from an unauthenticated call lives only in that request's buffers: no cache entry, no shared fetch, no reuse.” The trial needs an explicit exception. |
| ADR 0004 C22.1–8 | Firm | “Cached data is read only with a **grant**.” “A reader without a valid grant learns nothing, not even whether the data is present.” “A directory snapshot belongs to the handle that opened it.” “A shared fetch shares data, never authority,” |
| ADR 0004 C23.1–3 and C26.2 | Working | “A grant ends at the earliest of: the credential's expiry, the end of the callback's validity, and a local authorisation timeout (C14, point 5).” “Callback expiry is counted from when the request was sent, on the boot clock (C37).” |
| ADR 0004 C24.2–7 and C25.2–3 | Firm, Working | “A suspect entry is not delivered until its reader has revalidated it under the reader's own credentials.” “Cached chunks are reused only when that evidence matches.” |
| ADR 0004 C31 and C32.2–3, 5 | Working | “The longest a dropped break can leave data stale is bounded by C32.” In bounded revalidation “its data is served only if its status was validated within the last **T** seconds”. |
| ADR 0015 point 6 and Prerequisites | Firm, Working | “Before all that a break or a reset covers is suspect, it is neither answered as done nor dropped for a limit of ours, whatever address it comes from.” “Each gate is **closed unless its full evidence is recorded and reviewed.**” |
| ADR 0016 points 1 and 3 | Firm, Working | “A known difference ends the handle, also when other evidence is missing.” “The kept rights never grant anything.” |

## 2. Scope

This draft specifies common private cache and submission rules, plus a trial
that reuses a checked directory image on READDIR, including EOF, across
opens of one ordinary directory in the single-volume anonymous lab mount.
The draft is conditional on owner approval of the applicable ADR exceptions
and reviewed evidence in §13. The current fresh operation rules are in
[first-read-only-mount.md](first-read-only-mount.md) and
[vl-fs-read.md](vl-fs-read.md). The trial opens every directory afresh and
makes fresh location calls for real fetches. Crossed volumes stay fresh.
It sends no keepalives, earns no raised callback trust and changes no kernel
cache settings. Authenticated reuse, status and name answers, local opens,
file ranges, retained send routes and kernel reuse need later qualification.
The draft introduces no wire or persistent format and covers no writes.

## 3. The design in short

1. While callback service progresses, the client can serve a complete kept
   answer without a location call. It compares the answer's qualified
   private origin and incarnation evidence against the request and live
   state. A miss uses the fresh operation.
2. In bounded mode a current grant is a positive status-derived grant that
   passes its age, expiry, scope and revocation checks. An unseen change is
   bounded by those checks. Known suspicion requires revalidation.
3. One eligible directory's complete image can populate a new handle-owned
   snapshot after a fresh open. Continuation and EOF keep their snapshot's
   identity, with a live grant checked every time.

## 4. Terms

- **Fence tuple** means object and volume break counters, server suspect
  epoch, pause and resume generations, and local volume epoch or absence.
- **Incarnation evidence** means the private record of qualified observations
  of the serving volume, including their origin, site, compared values and
  local epoch. The record says what this context observed.
- **Directory image** means one immutable checked set of names in record
  order plus its directory identity, extent and version and source proof.
- **Snapshot** means the handle's reference to an image and its own cookie
  identity and positions. It belongs to one open, even where several opens
  use one immutable image.
- **Claim** means the last check effective at the binding in the serial
  step that starts submission. C16.6 defines the split for a binding in
  another process.

## 5. Specification

### 5.1 Layout

This behaviour defines no wire or disk format.

### 5.2 Caps

1. `[OWN]` The trial admits one eligible directory, at most two immutable
   image slots and four retained snapshots. Cap each image at 64 KiB and
   2,048 names and each snapshot at 2,048 cookie positions. Charge images,
   grants, evidence, cookie positions, pins, reservations and allocated
   capacity to a 256 KiB trial total. Use tighter existing ingress and
   directory size caps on fresh calls. Keep a separate fresh-path reserve.
2. `[OWN, under ADR 0004 C27: Working]` Bound bytes, counts and work per
   context and globally, including held values, indexes and temporary
   records. Count a reserved fill before use. Pressure can evict unheld
   values or skip a fill. A held snapshot cannot be silently replaced.

### 5.3 Versions

The cache starts empty on each process start.

### 5.4 Decoding

The existing protocol specifications govern fresh input. Admit only a
fully checked image and positive status-derived grant.

### 5.5 Encoding

The existing VFS and binding contracts govern encoding and error replies.

### 5.6 States and ordering

#### 5.6.1 Common requirements

1. `[ADR 0004 C4.1: Working]` `ironafs-cache` takes evidence as values and
   owns pure state and decisions. `ironafs-client` samples time, calls
   servers, runs the service and supplies evidence. Bindings use
   `ironafs-vfs` for caller and handle references and submission.
2. `[ADR 0004 C18.1–4, 7 and C19.1, 3: Firm]` Private evidence binds the
   context and credential generation, cell, configuration and policy
   generations, actual protection profile and suite, originating server and
   its network and endpoint generations. The cache distinguishes a file's
   full fid, a directory presentation, an open and a binding. Use the
   admitted caller for path operations and the opener for a deliberately
   delegated handle. A generation retirement fences held work and ends
   eligibility. No unauthenticated evidence supplies an authenticated hit.
3. `[ADR 0004 C16.1–2 and C24.2: Firm, proposed #476/#541/#78 resolution]`
   Reserve a fence record even for a fresh read with no node. Record all six
   values before send, and compare at install and delivery. Compare explicit
   absence with absence for a fresh uncached answer only. A qualified VL
   observation establishes the private volume record and its fence epoch.
   Change them in one step and remove the fence record when its volume
   evidence goes. Never adopt a new epoch into a tuple already taken. Look
   up invalidations in the fence index, not just the node table. Seal and
   account for each overload batch before its covering advance. Advance the
   affected scope before callback ACK or local drop and before a receive
   pause. A weak reset suspends relevant promises and grants and marks
   results suspect. Change the volume epoch only for the observing context's
   own qualified evidence of ambiguity. Known difference ends affected
   handles. Missing evidence alone refuses a server-backed handle operation
   when fresh checks cannot supply it, and leaves the handle.
4. `[ADR 0004 C22.1–8: Firm, C23, C26.2 and C32: Working]` Obtain a positive
   grant from the reader's own status for that object and operation. An
   undecided mask cannot be made a read grant by keeping a prior one-use
   data success. A checked directory grant is not a file Read grant. Check
   the grant before opening retained data or joining a fetch, after a wait
   and again at claim. Sharing a fetch shares no authority. In bounded mode
   the grant's own status must be within the cap in 5.6.2. Revoke or suspend
   on applicable breaks, reset or known loss, rights or mode change seen by
   the client, local identity/group/policy change, credential retirement,
   network change, clock error or resume. Observe the shared clock episode
   and apply a resume advance before comparing a proof. A known suspect
   record needs fresh revalidation even inside the time limit.
5. `[ADR 0004 C16.3, 5–6 and S1: Firm, C17: Working]` A reply records each
   fresh and kept dependency and its proof identity. Check current
   authority, rights generation, live node or handle, binding, grant,
   incarnation, deadline, cancellation, effective invalidations, endpoint,
   time and service progress together before starting submission. Give the
   retained-only claim its own proof shape with no fictitious fresh call
   tickets. Preserve the fresh ticket and incarnation checks on an operation
   making any server call. A separate-process binding uses the ordered epoch
   stream with capacity reserved for advances. It checks in its own serial
   step against the applied epoch. It acknowledges an applied advance
   without making the server's callback wait. Gate replies needing state
   under purge. A stopped or unresponsive service vetoes reuse even if Rx
   has no further thread progress. Demonstrate expiry and invalidation in
   the binding, or disable the affected reuse path.
6. `[ADR 0004 C16.2: Firm, OWN]` Misses take the permitted fresh path under
   the original deadline. Discard a fenced prepared answer. Retry within
   #484's bounded rule if the binding can make a new claim safely. If it
   cannot, return `Stale` before write. The write-start boundary and
   uncertain-write handling follow the applicable binding contract.

#### 5.6.2 Bounded anonymous trial

1. `[OWN, proposed C20 and ADR 0016 point 3 exception]` Admit one ordinary
   directory in a single read/write volume, under one lab binding and
   anonymous context/generation. A valid existing node reference must name
   that directory. Every OPENDIR follows the fresh location and status path,
   with a positive listing decision and known incarnation. Give the handle
   its own open rights and incarnation evidence. The trial excludes
   LOOKUP, GETATTR, file OPEN/READ, negatives, child kinds guessed from
   names, and each crossed operation. An open fetch does not renew the
   time or validity of any stored image.
2. `[OWN, proposed under C23, C25.2, C26.2 and C32.2: Working]` Set T to 30
   boot-clock seconds from the first handoff of the request whose checked
   status minted the image's listing grant. Respect any earlier credential,
   local authority, qualified callback, evidence or lab deadline. Use a
   conservative expiry conversion from the qualified promise semantics.
   If the promise is absent or its expiry cannot be established, fetch
   afresh. The private incarnation evidence from the qualifying location
   observation expires for retained use at most 30 boot-clock seconds from
   that observation's first handoff. Use the earlier of these deadlines for
   the image. A hit never advances them. Before a wholly local READDIR,
   match that live private record to both the image and the handle's open
   evidence, including epoch, serving site and peer. The retained source
   evidence cannot select a destination for a new RPC.
3. `[OWN]` To fill, start from a successful fresh READDIR at Start. The
   existing path checks the planning status, whole directory, file identity
   and reply tail. For this trial mint the bounded listing grant only from
   a qualified positive FetchStatus for that directory in the same context
   and generation. The data reply must also yield its own positive listing
   decision. Compare extent and version with the planning status. An
   undecided planning status with a positive data tail can still serve its
   fresh request under the existing rules and cannot fill the cache.
   Reserve an image slot and keep the original dependency evidence.
   Publish only after successful claim and accepted write, and only while
   the original proof still passes install checking. A refused, replaced,
   cancelled or uncertain reply installs nothing. A matched new observation
   from OPENDIR can confirm current incarnation but cannot extend the old
   image or grant. A known changed version or rights defeats the old image
   proof in the observing context. An inconclusive observation cannot
   confirm it. Fetched contents after expiry establish their own proof.
4. `[ADR 0004 C13.2 and C22.5–7: Firm, OWN]` Before opening an image for
   READDIR at Start, check the current positive listing grant and the fresh
   open's listing rights, and match full fid, kind, extent/version and
   incarnation. Allocate a new snapshot identity owned by this open. A
   continuation requires a delivered cookie for that snapshot and its
   matching identity, position, context, generation and version. EOF uses
   the same checks. Give out positions and commit a new snapshot only for
   entries accepted by the binding. A failed Start leaves a still-eligible
   old snapshot and cookies in place. Release, known change of incarnation,
   or generation retirement ends the affected handles/snapshots. A newer
   image, even with the same directory version, cannot answer an old
   cookie. On a miss at Start, use the existing fresh version/count path for
   that enumeration. If a retained snapshot becomes unusable during a
   continuation, refuse that cookie with `Stale` and permit a fresh Start.
   An enumeration opened on the existing fresh path stays on that path.
5. `[OWN, proposed under C25.2 and C32.2: Working]` At the end of the bound
   use fresh locations, status and the contents the new answer needs.
   Equal identifiers or data version cannot renew an old image. A loss or
   observed ambiguity ends eligibility immediately. In the absence of an
   observation an old answer, including one under a silently revoked grant
   or from a silently replaced volume, can have been delivered within the
   bound. This trial makes no stronger guarantee. Only the reviewed wider
   callback service may support the trial, and it must progress while idle.

## 6. Arithmetic

Check sums for capacity, allocated bytes, positions and deadline addition
before reserving or computing a remaining interval. Equality is expiry. A
regression, failed sample or unrepresentable time cannot validate a proof.
Counter or identity exhaustion refuses new work dependent on it. No counter,
slot identity or cookie identity wraps or is reused to make an old proof
pass. Existing codecs and page budgets govern all fresh input lengths.

## 7. Errors and failure

An ordinary miss at Start uses fresh validation. Time, cancellation and
admission failures use existing refusal paths. An invalid continuation gives
`Stale`. No optional fill is required to serve an otherwise valid fresh
reply. No required fence space means `Busy` before a new send. A denial or
undecided grant never exposes whether there was a retained image. Replace a
fenced prepared answer before submission and release its reservation. An
uncertain binding write uses the existing binding failure rule.

## 8. Security

A null result stays in its own anonymous context and generation. A peer or
sender on the path can forge null replies and hide callbacks. The trial
accepts a finite interval of possible stale data and rights through C32.2
and the proposed C25.2 bounded comparison. The worst interval is T from the
validating observation and can be shorter. It ends as soon as an effective
invalidation is known. This bound requires an independently progressing
callback service and a check at submission. Wholly local hits send nothing
to a server and cannot route or extend a later request. Later uncapped
status reuse requires ADR 0015 rows 5 and 6, live grants and callback
expiry. It would not remove an independent incarnation cap by itself.

## 9. How the invariants are kept

| Invariant | Section | Acceptance cases |
|---|---|---|
| Purity and spec gates (C4, C6, ADR 0015) | 2, 5.6.1 points 1, 3, 13 | CA2, CA4, `check-pure` and `check-seams` on implementation |
| Timely fence and submission (C16, S1, C24, C31, ADR 0015) | 5.6.1 points 3, 5–6 | CA2, CA4, CA6 |
| Private authority and lifetime (C13, C18–C23, C32) | 5.6.1 points 2, 4 and 5.6.2 | CA1, CA3–CA6 |
| Snapshot and incarnation (C22.6–7, C25, ADR 0016) | 5.6.2 points 2–5 | CA1–CA3, CA7 |

## 10. Tests

Place pure model tests in `crates/ironafs-cache/tests/it/` under #91 and
#484. Extend the client's mount tests in `crates/ironafs-client/tests/it/mount/`
and #79/#96 simulator tests in `crates/ironafs-sim/tests/it/`. Observe the
exact reviewed revision before the real-server trial.

### 10.1 Golden vectors

No wire or disk encoding is defined here.

### 10.2 Round-trip properties

No encoder or decoder is defined here.

### 10.3 Reject corpus

CA2–CA7 cover expired, missing, mixed, mismatched and fenced proofs.

### 10.4 Fuzz target

The existing targets cover wire inputs. Extend #91's reference model and
exhaustive schedules and record their tested bound.

### 10.5 Acceptance cases

| Case | Start, events and result | Planted fault |
|---|---|---|
| CA1, immediate repeat | Cold `ls` of 768 names, close, fresh reopen and repeat within T under stable authority. Check each name, cookie and EOF. All three pages in the Ubuntu 24.04 model trace use no server calls and the model repeat goes from 31 to 19 RPCs. On a matched run of at least five pairs require saved page calls and a positive median elapsed gain. | A page sends 527 after a hit, or a prior handle's cookie is accepted by the new open. |
| CA2, fence and records | Break during first fetch on an uncached directory, during a staged page and through another alias. Discard every fenced reply before delivery, including on an unrecorded volume. Recreate an evicted fence and show the old proof fails. | Index only nodes, skip the epoch field, or reuse a slot's identity. |
| CA3, scope and rights | Keep a directory image, change opener or context, then try denied/undecided status and an old grant at EOF. A different context has only its own fresh path. A changed extent/version at fresh open prevents reuse, and a mismatched cookie is stale. | Authorize using open rights alone, accept a prior epoch or use another context's directory grant. |
| CA4, idle and loss | Fill, idle, then deliver a break/reset, drop one locally, lose one before Rx, or stop the receive worker. Observe suspicion before callback ACK or drop and before a new claim. A silent loss with live service can persist only within the bound. No kept answer at expiry. | Demand-only service, ACK before advance, or extending T with the last hit. |
| CA5, time and pressure | A sample fails in another worker, the network or boot/awake relation changes, or the last reservation is used. Refuse old claims and continue with a permitted fresh Start. Do not reassign a pinned image or its cookies. | Clear the shared clock episode on recovery or evict a pinned image. |
| CA6, failed publication | Replace a planned reply, cancel it, or fail the device write. Publish no candidate or cookie. Hold a hit across an effective invalidation and refuse it. Test both orders for a separate-process binding under C16.6. | Install on encode rather than accepted write, or acknowledge a dropped advance. |
| CA7, restore and move | Change the observed site or incarnation and invalidate the handle. Separately restore silently with identical ids and version. At T the old image cannot serve or be renewed from equal status. A fresh start returns the newly checked names or the actual refusal. | Treat equal version as sufficient to renew old contents, or revive an image after reset. |

## 11. Revisit if

- C20's trigger is “measurements of anonymous reads of public cells show the
  refetch cost matters to users, and a design is shown that keeps C19.”
- C23 reopens if “the M2 tests show the network-generation rule discards
  replies on ordinary roaming often enough to matter, or the ACL
  specification shows a revocation source this list lacks.”
- C25 reopens if “the specification gate (C6) shows no reply field tells a
  restored volume from the original, or shows one that makes point 3
  unnecessarily broad.” C26 reopens if “the specification gate of C25
  shows a restore discriminator. Then clean chunks persist under point 4.”
- C31 reopens if “a fileserver offers rxgk-protected callbacks to clients
  (then a protected break is authoritative evidence under C24), or the
  test cell shows a callback procedure this table lacks.”
- C32 reopens if “M2 measurements against the test cell and through NAT show
  the intervals below serve stale data or cost too many revalidations.”
- ADR 0015's relevant trigger is the lab mount coming to keep an answer,
  grant or trust between requests. ADR 0016 point 3 reopens if “the
  specification of such a mount shows that it needs something else, or can
  do with less.” The trial revisits sizes and scope if a fitted repeat
  does not save measured time, or if the first fill's age prevents a hit.

## 12. Sources

| Id | Kind | Source, version or date, locator | Used in |
|---|---|---|---|
| A | DECISION | [ADR 0004](../adr/0004-architecture.md), accepted 2026-11-20, decisions and S1 in section 1 | 1–11 |
| B | DECISION | [ADR 0015](../adr/0015-callback-admission.md), 2026-12-25 with amendments, points 1–6 and Prerequisites. [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), 2026-12-26 with amendments, points 1 and 3 | 1, 2, 5, 7, 10, 13 |
| C | OWN | [First mount](first-read-only-mount.md), [callbacks](callbacks.md), [incarnation](volume-incarnation.md), [Rx](rx.md), [VL and file reads](vl-fs-read.md) and [VFS](vfs-contract.md), drafts at `136127b9` | 2, 5, 7, 10, 13 |
| D | OWN | Issue #41 and this draft's proposed scope, caps and tests | 2–11 |

### 12.1 Observed behaviour

No peer observation here qualifies a retained reply. The first mount's
12.1 records first contact and exact reads and the Ubuntu model-mounted
request counts. For the ordinary 768-name `ls` on Ubuntu 24.04 the model
recorded two LOOKUPs, two GETATTRs, one OPENDIR and three READDIRs, totaling
31 RPCs. Subtracting the three four-call page operations gives a prediction
of 19 on an eligible repeat. Neither result measures cache performance.

## 13. Open questions

1. #66, #81 and #90. Settle Rx Q28, promise scope and lifetime conversion,
   service progress and resets on the exact revision. Prove ADR 0015 rows
   1, 1a and 2 before the trial. Measure retry/dropped-break orders and the
   silent writer wait for future rows 5 and 7. A peer with no qualified
   promise stays fresh.
2. #78 and #476. Agree which private location observations establish
   incarnation. Test offline, same-ID restore/recreate, move and in-entry
   failover with an answering old site. The bounded lab proposal does not
   assume that the peer discloses an unseen replacement. Any later route
   reuse must qualify the actual destination for a real send.
3. #67, #476 and #541–543. Settle ordered advances, claim order, break
   lookup, overload and shared clock faults. #484 settles retry and purge.
4. #41 and the VL/FS status questions. Qualify a positive FetchStatus listing grant
   and agreement with the directory data tail. File Read, metadata and other later
   operation rights need their own decisions. Compare cold and immediate
   repeat with the slot disabled and enabled. All six zero-call workloads
   remain target tests for the later slices.

## 14. Review

The independent class S and security review record is pending.
