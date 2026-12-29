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
| ADR 0004 C20.1 | Working | “Data from an unauthenticated call lives only in that request's buffers: no cache entry, no shared fetch, no reuse.” The trial needs the specific [ADR 0018](../adr/0018-kept-listings-lab-trial.md) exception. |
| ADR 0004 C22.1, 4–7 | Firm | “A reader without a valid grant learns nothing, not even whether the data is present.” “A directory snapshot belongs to the handle that opened it.” “Resuming an enumeration needs a current rights grant on the live directory (point 6); the cookie is checked against the handle's own snapshot, not against the directory's live version.” |
| ADR 0004 C23.1–3, C24.2 and C25.2–5 | Working, Firm, Working | “A suspect entry is not delivered until its reader has revalidated it under the reader's own credentials.” Incarnation evidence must match, and on ambiguity “data is fetched again.” |
| ADR 0004 C26.2, C31 and C32.2, 5 | Working | “Callback expiry is counted from when the request was sent, on the boot clock (C37).” “The longest a dropped break can leave data stale is bounded by C32.” Compare the clocks at each serve. |
| ADR 0006 decisions 1 and 2.5 | Firm, Working | A lowering alone ends raised trust as specified there. It does not itself establish a different incarnation. |
| ADR 0015 point 6 and Prerequisites | Firm, Working | “Before all that a break or a reset covers is suspect, it is neither answered as done nor dropped for a limit of ours, whatever address it comes from.” |
| ADR 0016 points 1 and 3 | Firm, Working | “A known difference ends the handle, also when other evidence is missing.” “The kept rights never grant anything.” The trial clauses need separate approval. |
| [ADR 0018](../adr/0018-kept-listings-lab-trial.md), points 1–4 | Firm, Working, proposed | Specifies the two enumeration kinds and the two trial exceptions to C22.7, and carries the Working lab and retention amendments. |

## 2. Scope

One ordinary directory in the direct, single-volume, single-context anonymous
lab mount. Each open is fresh. This page specifies keeping complete directory
images and answering pages including EOF. Crossed volumes and all other
operations follow [first-read-only-mount.md](first-read-only-mount.md). The
trial opens no gate until ADR 0018 is approved and the evidence in §13
passes review on the exact revision. Later slices cover private authenticated state, kept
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
- **Wide suspicion** follows [volume incarnation, §4](volume-incarnation.md#4-terms):
  any changed fence-tuple value except the object's own break counter.
  A missing value counts as changed. A different local volume epoch is a
  different incarnation and ends the handle; it does not select a refetch.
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
4. `[ADR 0018, point 3: Working, proposed]` T is 30 boot-clock seconds
   from first send for every status, location and grant used without a
   fresh check, including the data reply that supplies the image's promise.
   A grant is aged from its own status send; each location call is aged
   from its own send. An earlier qualified promise expiry, local grant
   deadline or lab cutoff wins. A pin's lifetime and its eligibility for a
   no-call answer are distinct. Use the existing
   callback-service cutoff in [callbacks §7 point 5](callbacks.md#7-errors-and-failure)
   and the incoming limits in [Rx §5.10](rx.md#510-the-server-role-admission-caps-overload-and-pause).
5. `[OWN, proposed for #484 under C16.2: Firm]` If the first attempt of a
   kept page fails its fence, whether its proof was retained or fresh, allow
   one further attempt under the original deadline if #484 and the current
   admission and service gates permit it.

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
   | Image | Non-repeating slot identity, full directory fid and kind, extent, version and record count, complete checked bytes and position index. Owner binding, context and credential/configuration/policy generations. Qualified origin: 527/533 observations and their first-send instants, compared volume ids and selected server UUID, actual permitted file-service peer, local volume epoch and network/endpoint generation. Original status and data proof, status first handoff, callback scope and expiry, send-time fences and share eligibility. |
   | Eligible open | Existing live handle identity, node, context/generation, binding, read-only mode and open's listing right; qualified directory fid, kind, extent and version, open location and incarnation observations; the open status's own current-grant evidence when qualified. Retain only references to live shared trial evidence where identity checks can establish the same fields. |
   | Snapshot | Handle identity, context/generation, binding, directory fid, incarnation and snapshot version, count, mark, furthest accepted position, and kind chosen at Start. Kept kind adds a pin with the image's identity and a current live-directory grant if still eligible. |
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
   the end of that enumeration. A failed Start leaves an older live
   snapshot and its pin. Release the dead snapshot's pin on an accepted replacement, handle finish/release,
   a comparison that ends the snapshot, or teardown. EOF leaves delivered
   cookies valid. A refused grant or failed revalidation alone leaves the
   handle and pin. An unpinned image can outlive its filling handle while
   its own proof and generation last. A held pin never names a replacement.
5. `[OWN]` Apply four storage rules:
   1. Free the eligible open record on handle release or finish.
   2. Once a directory is chosen at acceptance, drop open records for other
      directories and stop making them. Their handles still work afresh.
   3. At Start, use the open's own current status grant or fetch afresh.
      On continuation, use the first current grant from the snapshot or
      the open, in that order. If neither qualifies, fetch afresh.
   4. Select the newest eligible matching image. To fill, take an empty
      slot, then the oldest defeated or expired unpinned slot, then the
      oldest remaining unpinned slot. Order by fill acceptance. If both
      are pinned, skip the fill.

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
3. `[ADR 0004 C16.1–2 and C24.2: Firm, ADR 0018 point 2: proposed]`
   Check a fresh FetchStatus or data-tail status against its own fence
   before acting on it. An ordinary change is a higher version or the same
   version with the same extent. A changed extent or version or no positive
   `l` defeats claims relying on the old image proof, even if the operation
   later refuses.

   - Outside wide suspicion, a status that passed its own fence and shows
     a lower version or the same version with a different extent ends
     every snapshot of this directory in this context with `Stale` and
     drops its images (C25.4).
   - Under wide suspicion, a lower version is T8. An equal version with
     a different extent in status alone only prevents new Starts from
     using the image. Keep the pins and handles until the refetch in
     §5.6.3 point 3 verifies the difference. T7 then ends them. A status
     never replaces that refetch.
4. `[ADR 0004 C16.1, C24.2 and ADR 0015 point 6: Firm, OWN]` Use the
   idle callback specification's pending generation. It rises once when a
   scope goes from clear to pending, enters the fence tuple, and is visible
   before Rx holds or queues the loss. The receiver publishes it without
   taking a cache lock. A recorded older value fails. The tick and
   confirmations stay in callbacks §5.6.7. Q28 must cover incomplete-call
   expiry and channel-blocked drops. The claim fails while the service is
   not ready under callbacks §7 point 5. A fresh ready stamp alone cannot
   renew the fence.
5. `[ADR 0004 C32.2 and ADR 0006 decision 2.5: Working, C24 and ADR 0006
   decision 1: Firm]` A lowering without suspicion does not defeat an
   otherwise valid answer within T. A status alone never lifts wide
   suspicion. Another local volume epoch is a known incarnation change.
6. `[OWN, proposed #476/#541/#78 reconciliation under C16.1–2]` Index live
   fences including temporary fresh-work records with no node. Record the
   object and volume counters, server suspect epoch, pause, resume and
   pending generations, and local volume epoch or explicit absence at
   send. Check the immutable tuple at install and claim. Only an uncached
   fresh reply can compare absence with absence. Qualified VL creates the private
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
2. `[ADR 0004 C22.6–7: Firm, OWN]` A pinned continuation including EOF
   claims locally only with a current grant, image proof and matching open
   incarnation. When revalidation is required, use fresh 527, 533 and
   FetchStatus under the same reader and compare the live incarnation with
   the open and pin. With positive `l`, continue from the pin after an
   ordinary change without checking the cookie against the live version.
   Apply §5.6.2 point 3 to other observations. This costs three calls. A
   fresh grant can restore eligibility after grant-only expiry while the
   image proof lasts.
3. `[ADR 0018, point 2: Firm, proposed]` Wide suspicion requires a whole
   directory refetch as well. The refetch reply passes its own send-time
   fence before any comparison or state change, in the same core step as
   the comparison under volume-incarnation §5.6 point 6. The refetch's
   status must agree with the FetchStatus and carry positive `l`.
   Otherwise return `Stale`. Match the open incarnation and compare with
   the pin:

   - Higher version: end only this snapshot and return `Stale`.
   - Lower version (T8), or equal version with different extent or bytes
     (T7): apply volume-incarnation §5.6 point 3, then return `Stale`. That
     advances this context's volume epoch and the volume break counter and
     ends this context's handles and snapshots for the volume. A
     lower-version status that passed its own fence under wide suspicion
     already triggers T8 under point 8.
   - Equal version, extent and checked bytes: continue from the pin with
     current `l` for this page. The image's proof and age limit stay fixed.

   A successful wide revalidation costs four calls. Later pages refetch
   again. A different local volume epoch ends the handle without refetch.
4. `[ADR 0004 C16.1–3: Firm, OWN]` The driver encodes and calls `check`.
   Check the live reader, handle, pin, grant, incarnation, deadline,
   cancellation, service and applicable fence values and fresh tickets.
   A revalidated pin uses its new proof; its expired tuple is not rewritten.
   A passed check starts writing without a dispatch or wait in between.
   If the first attempt of a kept page fails its fence, whether its proof
   was retained or fresh, allow one further attempt under the original
   deadline if #484 and the current admission and service gates permit it.
   `check` returns `Again` before writing. Discard the encoding and settle
   that attempt as not accepted, releasing its drawn
   mark and reservations. A drawn mark stays spent. Keep the original
   reply slot, deadline and attestation. Make a fully fresh second attempt
   under the same request, drawing new reservations and a new mark for a
   Start. For a continuation, keep its accepted mark and pin and use fresh
   checks and any required refetch. If the second attempt fails, use its
   own error (§7). Never retry a started write.

   Settle the accepted count after the write. A successful Start commits
   kind, mark and any pin. A continuation advances the furthest accepted
   position. An unaccepted write commits neither positions nor a fill.
   An uncertain write ends the direct mount as in first mount §5.2.
5. `[OWN]` Before enabling the trial, change first-read-only-mount.md §5.5
   point 2's `check` signature and its “once for every request” and “A failure
   here replaces what is held” sentences to allow the `Again` outcome of
   point 4. Include §5.2 point 7's “If one fails, its error takes the place
   of the held reply”. Each encoding gets its own check. A terminal failure replaces
   what is held. Its existing “Once after each `answer`” settlement sentence
   includes settlement as not accepted on `Again`. `arrive` and `attest`
   run only for the original request; `end` runs once after the final attempt.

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

A miss or failed kept reservation at Start takes the ordinary fresh path.
For a valid kept continuation, use these errors. A known incarnation
change is handled as in §5.6.3 and returns `Stale`. Keep the existing
invalid-cookie, cancellation and device-write rules.

| Outcome | Result |
|---|---|
| FetchStatus refuses the live listing right or leaves it undecided | `Access` for refusal (first mount §5.8 point 2), `Stale` for undecided. Do not send FetchData to resolve an undecided grant. |
| Kept-continuation revalidation cannot finish by the deadline | `Stale` for this continuation, in place of the `TimedOut` of first mount §5.2 point 7.2. Other operations keep their deadline error. |
| A call ends early | Its own first-mount error, for example `Protocol` for an unmapped abort. A call failure alone cannot end the snapshot. |
| Incarnation evidence is missing without a known difference | `Offline`; leave the handle and pin. |
| The second check fails | Its own error, `Stale` for a failed fence. No third attempt. |

## 8. Security

A sender on the path can forge null replies or hide callbacks. T bounds the
age of evidence for local hits but is not a promise against invisible changes.
Known suspicion stops a local hit. Under C22.7 a pinned image can give older
names after a checked ordinary edit, with current disclosure authority on the
live directory. A following LOOKUP can fail. An expiry or forged break can
force additional fresh calls. A wide refetch can stop an enumeration under
ADR 0018 even when a higher version leaves the incarnation unchanged. The trial keeps one anonymous namespace and does not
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
| CA2, narrow revalidation | With two handles on the directory, expire proof with live `l` and matching incarnation. A higher version or equal version/extent allows three-call continuation. Outside wide suspicion, a lower version or equal version with another extent in status that passed its own fence ends both snapshots with `Stale` and drops the images. Test undecided status at EOF. | Treat every version difference as an edit, leave the second snapshot live, or fetch to resolve undecided status. |
| CA3, wide suspicion | With two handles on the directory, change each shared tuple value or remove its record. Under wide suspicion an equal-version, different-extent status blocks new Starts and keeps both pins and handles until the refetch verifies T7. Equal checked contents resume; higher version ends only the current snapshot. T7 or T8 ends both handles and all others on this volume in the same context. A different local volume epoch ends the handle without refetch. | Drop pins before the T7 refetch, act on a reply that failed its own fence, or keep sibling handles after T7/T8. |
| CA4, pending or stalled | Stage a page then transition to pending before the tick. The recorded generation fails even if pending clears before claim. Repeated input while pending takes no new value. Check absent progress and Q28 loss orders. A lowering alone within T still permits a hit. | Check only the applied epoch, take a receiver-side cache lock, or treat a lowering as suspicion. |
| CA5, independent ages | While an image is held, confirm another VL result and use a new open's qualifying status. Expire only the image's original location age. A new Start fetches, and a valid pinned continuation revalidates. | Extend the old image's deadline from a later location call. |
| CA6, pressure and write order | Hold four pins and try a fifth. Choose the directory with other open candidates present, then release or finish handles. Fail the fence on the first retained Start or first fresh revalidation of a kept page. `Again` keeps the reply slot, deadline and attestation, releases first-attempt reservations and draws a new mark only for Start. A second failure reports its own error. | Keep non-chosen open records, replace a pin, reject retry of a fresh first attempt, reuse a mark, or settle twice. |
| CA7, fresh observation | Fill and observe changed extent/version or lack of `l` via fresh status/data for the same directory, including from LOOKUP, ACCESS or GETATTR. Invalidate old proof immediately. A pinned continuation still follows the live revalidation rules. | Only OPENDIR invalidates, or a late refusal discards evidence of the change. |
| CA8, source and generations | Compare a missing server fence record with unchanged freshly checked incarnation to a known unequal local volume epoch. The first requires a wide refetch and the second ends the handle. An evicted record cannot match an old claim. | Compare only peer UUID, ignore boot episode, or adopt a later epoch. |

## 11. Revisit if

Reopen bounded trial choices if 30 seconds misses usable repeats, or tests
show stale results at a shorter bound than the owner will accept. Follow
C20's anonymous-performance trigger, C25's restore discriminator question,
C31's callback procedure/protection trigger and C32's test-cell and NAT
measurements. Under ADR 0018 point 4, revisit the lab prerequisites if the
mount keeps an answer or grant outside the trial, keeps trust between
requests, or the evidence no longer covers the running revision or its idle
service cannot meet row 2. Revisit ADR 0016 point 3 if a mount needs different
kept state or the paired trial shows the bounds keep old answers too long
or prevent useful repeats.

## 12. Sources

| Id | Kind | Source and locator | Used in |
|---|---|---|---|
| A | DECISION | [ADR 0004](../adr/0004-architecture.md), accepted 2026-11-20, points in §1, and [ADR 0006](../adr/0006-rx-unprotected-packets.md), decisions 1 and 2 | 1–11 |
| B | DECISION | [ADR 0015](../adr/0015-callback-admission.md), point 6 and Prerequisites, [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), points 1 and 3, and proposed [ADR 0018](../adr/0018-kept-listings-lab-trial.md) | 1, 2, 5, 7, 13 |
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
   peer attribution, epoch order, pending-generation publication and shared clock/claim
   handling. #484 settles bounded retry within the original deadline.
4. #41: paired cold and repeat measurements and ADR approvals are pending.
   Later file operations are blocked on [VL/FS Q7](vl-fs-read.md#13-open-questions)
   for positive file `read` from the reader's own status.

## 14. Review

The independent class S and security review record for this text is pending.
