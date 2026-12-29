<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The client cache

Status: draft (2026-12-28). Raised in issue #41.

Kind: behaviour. Class: S, because a page can disclose retained names after
a change to the directory, the reader's rights or the serving volume.

## 1. What this implements

| Decision | Status | Invariant |
|---|---|---|
| ADR 0004 C4.1, C6.3 | Working, Firm | “Pure crates have no I/O and no `unsafe`, and are fuzzed where they decode”. Review the evidence for incarnation, directory format and callback procedures before cache code. |
| ADR 0004 C13.1–2 | Firm | Each identifiable open “takes the intersection of the rights at open with the current effective rights.” The open binds the node, reader, generation, binding, mode and volume incarnation. |
| ADR 0004 C16.1–3 | Firm | “Break counters, staleness and credential generations change in the core before any event is queued.” “A reply that fails its fence is never served.” The last check is at submission. |
| ADR 0004 C18.1–3, 7 and C19.1 | Firm | “Every private cache entry carries the id and credential generation of the credential context (C40) that fetched it, and is read only under them.” Anonymous evidence never feeds a request made under a credential. |
| ADR 0004 C20.1 | Working | “Data from an unauthenticated call lives only in that request's buffers: no cache entry, no shared fetch, no reuse.” The trial needs the specific ADR 0016 exception. |
| ADR 0004 C22.1, 4–7 | Firm | “A reader without a valid grant learns nothing, not even whether the data is present.” “A directory snapshot belongs to the handle that opened it.” “Resuming an enumeration needs a current rights grant on the live directory (point 6); the cookie is checked against the handle's own snapshot, not against the directory's live version.” |
| ADR 0004 C23.1–3, C24.2 and C25.2–3 | Working, Firm, Working | “A suspect entry is not delivered until its reader has revalidated it under the reader's own credentials.” Incarnation evidence must match, and on ambiguity “data is fetched again.” |
| ADR 0004 C26.2, C31 and C32.2, 5 | Working | “Callback expiry is counted from when the request was sent, on the boot clock (C37).” “The longest a dropped break can leave data stale is bounded by C32.” Compare the clocks at each serve. |
| ADR 0015 point 6 and Prerequisites | Firm, Working | “Before all that a break or a reset covers is suspect, it is neither answered as done nor dropped for a limit of ours, whatever address it comes from.” |
| ADR 0016 points 1 and 3 | Firm, Working | “A known difference ends the handle, also when other evidence is missing.” “The kept rights never grant anything.” The trial clauses need separate approval. |

## 2. Scope

One ordinary directory in the direct, single-volume, single-context anonymous
lab mount. Each open is fresh. This page specifies keeping complete directory
images and answering pages including EOF. Crossed volumes and all other
operations follow [first-read-only-mount.md](first-read-only-mount.md). The
trial opens no gate until its ADR clauses, the evidence in §13 and the exact
revision pass review. Later slices cover private authenticated state, kept
names and attributes, local opens, file grants and chunks, retained routes,
shared fetches, purges, and bindings in their own process.

## 3. The design in short

1. A fresh page at Start can fill an image. It passes the existing fresh
   check before write. Only acceptance commits the image and the handle's
   kept snapshot.
2. A later Start can use the same image with its own handle and snapshot.
   Each continuation uses the originally pinned image and the live listing
   right. After age, loss or suspicion it can obtain fresh evidence instead
   of discarding that snapshot.
3. Wide suspicion requires another whole directory fetch. Exact contents
   and incarnation agreement can confirm the pin. A changed directory after
   ordinary revalidation does not substitute a different image.

## 4. Terms

- An **image** is one complete, checked directory byte string and its
  validated positions and origin evidence. Its bytes and origin never change.
- A **snapshot** is a handle's enumeration state with one mark and last
  accepted position. A kept snapshot pins one particular image. A fresh
  snapshot uses the first-mount version and count rule.
- A **grant** is positive `l` evidence from the same reader's qualified live
  directory status, bound to its context and generation, directory, live
  version, incarnation, authority generations and expiry.
- **Wide suspicion** is suspicion from reset, whole-volume break, pause,
  resume or overload. Its non-repeating covering values distinguish a
  refetch after this event from one before it.
- The **claim** is the final proof check in the same serial submission step
  as starting the direct device write.

## 5. Specification

### 5.1 Layout

No wire or disk format is introduced. The local fields and existing cookie
encoding are specified in §5.6.1.

### 5.2 Caps

1. `[OWN]` Admit one eligible directory. Use two slots for immutable images
   including a candidate being filled. Allow eight eligible open records
   and four kept snapshot records, including any snapshot reserved at Start.
   Existing mount bounds still apply to all opens and fresh enumerations.
2. `[OWN]` Use the mount's 51,200-byte directory cap and 1,600-record cap
   including dot entries. Each slot reserves that many directory bytes and
   at most 1,600 index entries of at most 16 bytes each for checked offsets
   and lengths in that slot. Keep one byte buffer
   of at most 51,200 bytes for a checked refetch. Position 0 is Start; use the
   existing 16-bit position field, 47-bit mark field and clear bit 63. The
   greatest position is 1,600 and each snapshot needs only one furthest
   position, not a table of cookies.
3. `[OWN]` Reserve at most 1 KiB per eligible open and 1 KiB per kept snapshot,
   2 KiB metadata per image, and 8 KiB for the single staged claim and its
   reservations. In the trial's 32 KiB fence allowance allow at most 32 slots
   charged at up to 512 bytes per slot for kept dependencies and a separate
   32 such slots for fresh work. The allowances include indexes, allocator
   and bookkeeping space. These are d1 limits; later working-set tables
   require their own sizing. Limit total trial cache storage to 256 KiB.
   The existing Rx and VFS request and encoded-reply limits still govern
   their buffers; the cache makes no second encoded copy.
4. `[OWN, under C23, C25.2, C26.2 and C32.2: Working]` T is 30 boot-clock
   seconds for the image's originating status and qualifying location
   observation, and for the status of a grant used without a fresh check.
   Count from first handoff of the respective status and first location
   request in the qualifying pair. Qualified promise expiry, local grant
   deadlines and the lab cutoff can shorten use. A pinned image's lifetime
   and its eligibility for a no-call answer are distinct. Use the existing
   callback-service cutoff in [callbacks §7 point 5](callbacks.md#7-errors-and-failure)
   and the incoming limits in [Rx §5.10](rx.md#510-the-server-role-admission-caps-overload-and-pause).
5. `[OWN, proposed for #484 under C16.2: Firm]` Allow at most one further
   attempt to prepare and check the same page after a fenced attempt,
   under the original request deadline. The accepted #484 contract and the
   current admission and service gates must also permit the attempt.

### 5.3 Versions

Start with empty storage and new process-local identities.

### 5.4 Decoding

Use the existing directory and status decoders. Store the checked directory
byte string at its validated length with a compact position index into those
bytes. Do not add an unbounded decoded copy. A wide refetch compares complete
validated bytes, including portions omitted from page replies.

### 5.5 Encoding

Use the existing page encoder, visible order, entry budget and accepted count.
Do not produce child kinds from directory names. EOF follows the same proof
as a nonempty page.

### 5.6 States and ordering

#### 5.6.1 State and eligibility

1. `[OWN, proposed ADR 0016 trial exception]` One directory qualifies: the
   first ordinary directory in the configured single read/write volume whose
   eligible fresh Start passes claim and is accepted with a kept reservation.
   Require a verified node and fresh open under the current admitted reader,
   qualified `l` and a full open incarnation, with no crossing chain. Before
   that settlement only the staged candidate is eligible for its own fresh
   reply. Other directories and opens without eligible side-record space use
   the existing fresh path. The trial never changes its chosen directory.
2. `[OWN, under C13 and C22.4, 7: Firm]` Keep these fields, within §5.2.

   | Record | Fields |
   |---|---|
   | Image | Non-repeating slot identity, full directory fid and kind, extent, version and record count, complete checked bytes and position index. Owner binding, context and credential/configuration/policy generations. Qualified origin: 527/533 observations and first-send instant, compared volume ids and selected server UUID, actual permitted file-service peer, local volume epoch and network/endpoint generation. Original status and data proof, status first handoff, callback scope and expiry, send-time fences and share eligibility. |
   | Eligible open | Existing live handle identity, node, context/generation, binding, read-only mode and open's listing right; qualified directory fid, kind, extent and version, open location and incarnation observations; the open status's own current-grant evidence when qualified. Retain only references to live shared trial evidence where identity checks can establish the same fields. |
   | Snapshot | Handle identity, context/generation, binding, directory fid, incarnation and snapshot version, count, mark, furthest accepted position, and kind chosen at Start. Kept kind adds a pin with the image's identity, current live-directory grant if still eligible, and any later pin-scoped refetch verification with its covering fence values. |
   | Claim | Original operation, request identity, cancellation and deadline; live binding, handle and reader provenance; Start reservation or snapshot kind/mark/image identity and supplied position; grant source and its live version and epochs; checked open and page incarnation and source peer; required fresh call tickets, retained fence and deadline evidence, outstanding advance/loss and current service state to check; offered page range and staged settlement. |

3. `[ADR 0004 C22.7: Firm, OWN]` Kept and fresh Starts draw from the same
   process-wide non-repeating mark counter of first mount §5.9. A nonzero
   cookie holds the mark and one position. Accept it only on the live handle
   with that mark, clear top bit, and a position from 1 through its furthest
   accepted entry. Check bound context, binding, incarnation and pinned
   identity. Compare the cookie to the snapshot's version, not the live
   directory version. A valid current grant from a newer directory status
   covers disclosure of the pinned names under C22.7. The claim carries the
   live grant's version and the snapshot version as distinct checks.
4. `[OWN]` If Start cannot reserve a kept slot, including a fifth simultaneous
   kept snapshot, stage a fresh enumeration under ADR 0016 point 1. Once a
   Start is accepted its kind stays fixed until an accepted new Start or
   the end of that enumeration. A failed Start leaves an older live snapshot
   and its pin. On accepted replacement, release of the handle, known other
   incarnation, terminal wide-refetch mismatch or teardown, release the dead
   snapshot's pin. EOF alone leaves delivered cookies valid. Grant refusal
   or transient failure of revalidation need not kill the handle or pin.
   An unpinned image can stay eligible after releasing its filling handle
   until its own proof ends or the bounded slot is reclaimed. No held pin
   can refer to a replacement image.

#### 5.6.2 Evidence, age and suspicion

1. `[ADR 0004 C13.2 and C22.1, 4–7: Firm]` A positive FetchStatus listing
   decision can authorize this read of the live directory. The caller's own
   fresh OPENDIR may supply it. Check the open-rights intersection, grant's
   context, generation, exact directory and live incarnation before looking
   at retained names, after waits and at claim. For grants used across
   requests, take the qualified promise scope and expiry from the grant's
   own FetchStatus reply, including on OPENDIR.
   For an image, also use the qualified promise from the whole-directory
   data reply, counted from that reply's request send. Use the earlier
   deadline for reuse requiring both. If either needed scope or expiry
   is unqualified, only the fresh path can use that result. A one-use status
   can authorize only its own fresh revalidation under the qualified rules.
   An undecided result supplies no positive grant. For a Start using an
   existing image, require the eligible open's kind, full fid, extent and
   version to match it, in addition to live listing authority and matching
   incarnation. The actual file-service peer must be the permitted peer
   checked for the same selected UUID, with the matching local endpoint.
   An address alone cannot establish incarnation.
2. `[OWN, under C25.2 and C32.2: Working]` For no-call use check the image's
   qualifying location evidence against the live private incarnation record
   and the handle's open. A later confirmed VL observation does not extend
   the original image's location deadline. Image and grant clocks can start
   on different requests. A fresh open's grant can extend available rights
   only within that grant's own expiry, while the image keeps its original
   status, location and promise deadlines. A new Start cannot select an
   expired image. A pinned continuation can use the fresh path in §5.6.3
   after expiry. It does not renew general image eligibility.
3. `[ADR 0004 C16.1 and C24.2: Firm, OWN]` Any qualified fresh FetchStatus
   or data-tail status for this directory and reader showing a different
   extent, version or no positive `l` defeats the old image proof as soon
   as checked, even if the request later refuses. This includes fresh
   GETATTR, LOOKUP, ACCESS, OPENDIR and READDIR observations. Suspend the
   affected authority and reject prepared claims relying on the old proof.
   A previously pinned image remains the snapshot. A continuation with
   fresh live-directory rights and matching incarnation can use the pin
   under §5.6.3. A fresh positive grant used there does not revive the old
   proof for new Starts.
4. `[ADR 0004 C16.1, C24.2 and ADR 0015 point 6: Firm, OWN]` Once a covering
   advance is pending or a covering overload is unresolved, no kept answer
   may pass the preflight or claim. Apply the veto from event admission,
   including the interval before the advance tick, under the same order as
   the last fence check. Leave the tick and its confirmations in callbacks
   §5.6.7. Advance suspicion before local drop or callback acknowledgement
   and before receiver pause. Q28 must cover losses without a service
   event, including expired incomplete incoming calls and starts dropped
   because a channel is blocked. Keep callback receive and watchdog progress
   independent of VFS activity. Use the ready/cutoff check of callbacks §7
   point 5 with the shared clock episode and resume check. A service gap
   requiring the covering advance stays wide-suspect after a new stamp.
5. `[ADR 0004 C32.2: Working, ADR 0006 and C24: Firm]` The trial relies on
   bounded revalidation and earns no raised trust. A lowering without
   suspicion, including the eligible cases of callbacks §§5.6.5 and 5.6.11,
   does not defeat an otherwise valid answer within T. Known loss that
   suspends promises, a received break or reset, a pending advance or loss
   of service is a veto. After a reset, whole-volume break, pause, resume
   or overload, a status alone never lifts suspicion of retained contents.
6. `[OWN, proposed #476/#541/#78 reconciliation under C16.1–2]` Index live
   fences including temporary fresh-work records with no node. Record the
   object counter, volume counter, server suspect epoch, pause and resume
   generations, and local volume epoch or explicit absence at send. Check
   the immutable tuple at install and claim. Only an uncached fresh reply
   can compare absence with absence. Qualified VL creates the private
   incarnation record and its epoch copy in one step. Remove that copy and
   its fence record when the evidence is removed. Do not adopt a later
   epoch. This replaces the adoption and uncached epoch skip in callbacks
   §5.6.3 and volume-incarnation §5.6. It requires agreement in those specs
   and VFS before implementation. C25.3 still governs observed ambiguity;
   a weak signal by itself does not establish another incarnation.

#### 5.6.3 Fill, continuation and submission

1. `[OWN]` At an eligible Start with a reservation but no valid image, follow
   the fresh 527, 533, FetchStatus and whole-directory path. A fill needs
   positive qualified listing FetchStatus and an agreeing checked data
   reply with its own positive listing decision. An undecided planning
   status may still yield an ordinary fresh success under the first-mount
   rules and cannot keep an image. Take the fresh claim for the filling
   page. Until an accepted write is settled the candidate cannot answer a
   continuation or a different Start. On acceptance commit the selected
   snapshot kind, mark, accepted position and its image pin. A change after
   the write started can make the accepted image suspect before settlement;
   commit the pinned identity for its issued cookies, but do not publish
   it as eligible for new Starts or a no-call continuation under old proof.
2. `[ADR 0004 C22.6–7: Firm, OWN]` A pinned continuation, including EOF,
   can claim locally under the original image proof, current grant and live
   incarnation. If a grant, image age or location proof ended or directory
   proof became suspect, qualify fresh 527, 533 and FetchStatus under the
   same reader within the request deadline. Check positive current `l` and
   compare the call's own qualified incarnation evidence with the open and
   pin. Then serve the original pinned image, even after an ordinary directory
   change. This revalidation costs three calls on a successful attempt.
   Once the image's general proof has ended, each further page uses fresh
   status and locations. A grant-only expiry can instead be followed by a
   new qualified grant for later pages while the original image proof lasts.
3. `[ADR 0004 C25.3: Working, OWN]` On wide suspicion, also perform the whole
   directory fetch with its own checked positive listing decision after the
   covering advance. The successful comparison costs four calls including
   locations and status. Check fresh planning status and data
   tail agreement and compare qualified incarnation first. With matching
   incarnation, continue only if extent, version and every byte of the
   validated directory contents match the pin. Use the reserved refetch
   buffer and a byte-for-byte comparison. Status, equal version alone or a
   refetch from before the wide event cannot clear it. Record the checked
   refetch against the wide fence values for this snapshot on acceptance.
   Its content proof covers only the checked wide events. Another wide
   advance requires another refetch. Do not retag the original image, its
   general share eligibility or its T. With that general proof ended and
   no new wide event, an ensuing page uses the three-call fresh grant and
   incarnation path. The accepted pin-scoped verification still supplies
   the exact-content check for that covered event. A qualified
   mismatch of extent, version or bytes gives `Stale` and retires that
   snapshot. C25.3 and the incarnation rules still apply if a comparison
   leaves ambiguity; equality alone cannot override other evidence.
4. `[ADR 0004 C16.1–3: Firm, OWN]` The client owner stages the page with
   the fresh, kept or combined dependencies. The direct driver encodes it,
   calls the core check and submits immediately in the serial step with no
   dispatch or wait between check and the start of writing. Check live
   binding/reader/handle, cookie or Start reservation, grant, rights and
   incarnation, all applicable proof identities, clocks, deadline,
   cancellation, service cutoff and pending advances/losses. Fresh
   revalidation retains its real route/status/data tickets. For a pinned
   page whose original proof ended, check the immutable pinned identity
   against the new live grant and incarnation evidence and any required
   wide-refetch proof for this snapshot. Do not require the ended tuple to
   pass or rewrite it. A local claim uses retained evidence and does not
   invent tickets. Discard a fenced answer's encoded bytes before starting
   a write. Drive the bounded fresh attempt under §5.2 and #484,
   including waiting for covering work to resolve within the original
   deadline. Rebuild from the same pin for a valid continuation, encode
   and perform a new last check. If revalidation cannot finish within the
   bound, submit the error. Never retry a started device write. A sent
   reply is governed by the write-start boundary in C16. If the driver
   accepts the reply, settle the actual count it wrote. An accepted Start
   commits the mark, enumeration kind and its pin if kept. An accepted
   continuation advances furthest only to the maximum of its old value and
   the accepted end. A failed or replaced write commits no positions, pins
   or reusable fill. A write of uncertain outcome ends the direct mount as
   specified by first mount §5.2.

## 6. Arithmetic

The dedicated allocation below includes each reservation and its storage.
Use fixed bounded allocations or prove charged allocated capacity fits the
same limits. On overflow or an exceeded allowance skip a kept Start. Keep
fresh-work capacity apart from replaceable image storage.

| Allocation | Upper bound in bytes |
|---|---:|
| Two complete images | 2 × 51,200 = 102,400 |
| Their position indexes | 2 × 1,600 × 16 = 51,200 |
| Refetch comparison buffer | 51,200 |
| Eligible open records | 8 × 1,024 = 8,192 |
| Live and reserved snapshot records | 4 × 1,024 = 4,096 |
| Image metadata and ownership bookkeeping | 2 × 2,048 = 4,096 |
| Staged claim and settlement reservation | 8,192 |
| Fences and fresh-work reserve | 2 × 32 × 512 = 32,768 |
| **Total** | **262,144 (256 KiB)** |

The existing page and transport buffers have their own bounds. The cache
charges a retained copy from the image allocation and reuses the refetch
allocation for comparison. Check index offsets, lengths and sums before use.
A mark below 2⁴⁷ and position at most 1,600 fit with a clear bit 63. Check
`position + accepted count` before settlement and require no more than the
offered count. Counter exhaustion at Start gives `Busy` and cannot reuse a
mark. Checked boot-clock addition determines expiry at equality. Failed or
doubtful time cannot validate retained state.

## 7. Errors and failure

A failed kept reservation or miss at Start takes the ordinary fresh path.
For a valid kept continuation, expiry, a live version change or suspicion
sends it for revalidation. Return `Stale` if the live listing right is refused,
a different incarnation is known, revalidation cannot finish by the deadline,
or the checked wide refetch differs. An invalid cookie is refused before
sending, as in the first mount. Preserve the direct binding's cancellation,
protocol and I/O error rules. Known incarnation difference ends the handle;
missing evidence by itself does not. No refusal delivers entries or an empty
success in place of a page.

## 8. Security

A sender on the path can forge null replies or hide callbacks. T bounds the
age of evidence for local hits but is not a promise against invisible changes.
Known suspicion stops a local hit. Under C22.7 a pinned image can give older
names after a checked ordinary edit, with current disclosure authority on the
live directory. A following LOOKUP can fail. An expiry or forged break can
force additional fresh calls. A wide event can stop an enumeration if fresh
contents do not match. The trial keeps one anonymous namespace and does not
publish its answers under another identity.

## 9. How the invariants are kept

| Invariant | Section | Cases |
|---|---|---|
| Same-reader authority, matching incarnation and snapshot (C13, C18–C23, C25 and ADR 0016) | 5.6.1–3 | CA1–CA3, CA5, CA7 |
| Record before reply/drop, known suspicion and claim (C16, C24, C31 and ADR 0015) | 5.6.2 points 3–6, 5.6.3 points 3–4 | CA2, CA4, CA6–CA8 |
| Bounded proof and memory (C4, C6, C26.2 and C32) | 5.2, 5.6.2, 6, 13 | CA4–CA6, CA8 |

## 10. Tests

Add reference and bounded schedule cases under
`crates/ironafs-cache/tests/it/`, mount and direct-driver cases under
`crates/ironafs-client/tests/it/mount/` and `crates/ironafs-fuse`, and the
#79/#96 service and loss cases under `crates/ironafs-sim/tests/it/`.

### 10.1 Golden vectors

No wire or disk format is introduced.

### 10.2 Round-trip properties

Use the existing cookie encoding tests. Fresh and kept Starts share the
counter and cannot accept each other's mark.

### 10.3 Reject corpus

CA2–CA8 cover fenced, expired, mismatched or mis-scoped proofs.

### 10.4 Fuzz target

Use the existing wire and directory targets. Report #91's state-model bound.

### 10.5 Acceptance cases

| Case | Start, events and result | Planted fault |
|---|---|---|
| CA1, accepted fill and immediate repeat | Qualify callbacks Q1 first. On the Ubuntu 24.04 modeled 768-name stream, cold directory Start makes fresh calls and is accepted. Pages 2 and 3 go local. Close, reopen afresh, and keep the image with new cookies. Model counts are 23 cold and 19 repeat against 31 with reuse off. Verify names/EOF, counted calls and positive median repeat gain in at least five matched pairs. | Reuse before settle, carry a mark across opens or call 527 for a hit. |
| CA2, narrow revalidation | Expire grant or image after page 1. Change the live directory, leave a current `l` and matching incarnation, and request the next page. Check three fresh calls and names from the pinned bytes. Test EOF and explicit rights refusal. | Compare the cookie to live version, swap images or grant from open rights alone. |
| CA3, wide suspicion | Raise each wide reason in turn. Give matching fresh location/status but changed bytes at equal extent/version. Require the fourth call and `Stale`. With equal bytes continue the same snapshot. | Skip refetch, compare only version or use a refetch from before the event. |
| CA4, pending or stalled | Stage a page then queue an advance or unresolved overload before tick. Suppress idle progress, expire an incomplete request or block its channel. No old answer passes. A lowering alone within T leaves a qualified hit. | Check only the applied epoch, or treat a lowering as a break. |
| CA5, independent ages | While an image is held, confirm another VL result and use a new open's qualifying status. Expire only the image's original location age. A new Start fetches, and a valid pinned continuation revalidates. | Extend the old image's deadline from a later location call. |
| CA6, pressure and write order | Hold four snapshots, try a fifth, release or rewind; fail a staged Start's write; inject mismatch after tentative preparation. No fifth pin, new committed cookie or leaked reservation. Fresh slot reserve works under kept pressure. | Reassign a pinned slot or count offered entries on failed write. |
| CA7, fresh observation | Fill and observe changed extent/version or lack of `l` via fresh status/data for the same directory, including from LOOKUP, ACCESS or GETATTR. Invalidate old proof immediately. A pinned continuation still follows the live revalidation rules. | Only OPENDIR invalidates, or a late refusal discards evidence of the change. |
| CA8, source and generations | Change endpoint/network, fail the shared clock sample or resume, and recreate an evicted epoch record. Refuse held hits, require the appropriate fresh proof, and keep distinct reader/handle claims. | Compare only peer UUID, ignore boot episode, or adopt a later epoch. |

## 11. Revisit if

Reopen bounded trial choices if 30 seconds misses usable repeats, or tests
show stale results at a shorter bound than the owner will accept. Follow
C20's anonymous-performance trigger, C25's restore discriminator question,
C31's callback procedure/protection trigger and C32's test-cell and NAT
measurements. ADR 0015 reopens when the lab mount retains results or grants;
ADR 0016 point 3 reopens if a mount needs different kept state.

## 12. Sources

| Id | Kind | Source and locator | Used in |
|---|---|---|---|
| A | DECISION | [ADR 0004](../adr/0004-architecture.md), accepted 2026-11-20, points in §1, and [ADR 0006](../adr/0006-rx-unprotected-packets.md), decisions 1 and 2 | 1–11 |
| B | DECISION | [ADR 0015](../adr/0015-callback-admission.md), point 6 and Prerequisites, and [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), points 1 and 3 | 1, 2, 5, 7, 13 |
| C | OWN | [First mount](first-read-only-mount.md) §§5.6, 5.8–5.11, 12.1, [callbacks](callbacks.md) §§5.6, 7, Q1, [Rx](rx.md) §5.10 and Q28, [volume incarnation](volume-incarnation.md) §§5.4, 5.6 | 2, 5–8, 10, 13 |

### 12.1 Observed behaviour

First mount §12.1 records the modeled request stream on Ubuntu 24.04:
2 LOOKUP, 2 GETATTR, 1 OPENDIR and 3 READDIR for 768 names, with 31 RPCs.
Each page accounts for four calls. The 23 cold and 19 repeat predictions
hold that request stream fixed. No cached page or promise observation is
claimed here.

## 13. Open questions

1. #66 callbacks Q1: qualify the promise scope, lifetime/expiry and relevant
   directory status forms. Perform that observation before the first trial.
2. #90 and #66 Rx Q28: close all idle and loss paths, including incomplete
   incoming expiry and starts dropped on a blocked channel. ADR 0015 rows 1,
   1a and 2 need exact-revision evidence. Rows 5–7 are later trust/release
   decisions, including lost breaks and writer wait.
3. #78, #476, #541, #542 and #67: settle private location and actual serving
   peer attribution, epoch order, pending-loss veto and shared clock/claim
   handling. #484 settles bounded retry within the original deadline.
4. #41: paired cold and repeat measurements and ADR approvals are pending.
   Later file operations are blocked on [VL/FS Q7](vl-fs-read.md#13-open-questions)
   for positive file `read` from the reader's own status.

## 14. Review

The independent class S and security review record for this text is pending.
