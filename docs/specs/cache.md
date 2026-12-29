<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The client cache

Status: draft (2026-12-28). Raised in issue #41.

Kind: behaviour. Class: S, because a kept page can disclose names after a
change to the reader's rights or the serving volume.

## 1. What this implements

| Decision | Status | Invariant |
|---|---|---|
| ADR 0004 C4.1, C6.3 | Working, Firm | Keep pure cache decisions separate from I/O. Review incarnation, directory and callback evidence before implementation. |
| ADR 0004 C13.1–2, C16.1–3 | Firm | Check the open and the intersection of open and current rights. “A reply that fails its fence is never served.” Check again at submission. |
| ADR 0004 C18, C19 and C20 | Firm, Firm, Working | Keep evidence in its own context and generation. The anonymous trial needs the exception in proposed ADR 0018. |
| ADR 0004 C22.4–7 | Firm | “Resuming an enumeration needs a current rights grant on the live directory”. A cookie names its handle's snapshot, subject to the proposed ADR 0018 exceptions. |
| ADR 0004 C23–C26, C31–C32; ADR 0006 decisions 1 and 2.5 | C24 and decision 1 Firm; others Working | Check current grants and incarnation, discard suspect proof and bound reuse without raised trust. |
| ADR 0015 point 6 and Prerequisites; ADR 0016 points 1 and 3; proposed [ADR 0018](../adr/0018-kept-listings-lab-trial.md) | Firm and Working as marked | Record break and reset effects before reply or discard. Keep fresh and kept enumerations separate and retain the open's incarnation check. |

## 2. Scope

The direct, single-volume, single-context anonymous lab trial keeps pages of
one ordinary directory under proposed ADR 0018. Each open is fresh. Crossed
volumes and other operations follow [first-read-only-mount.md](first-read-only-mount.md).
The single-threaded service follows [The single-threaded mount](callbacks.md#the-single-threaded-mount).
The trial keeps no kernel cache and earns no raised callback trust. Daemon
admission, shared fetches, file grants and authenticated caching are separate.

## 3. The design in short

1. Stage a checked complete directory image at Start. Make it available only
   after its fresh first page passes claim and the binding accepts the write.
2. A kept Start creates a handle-owned snapshot. Its continuations use that
   image and a current directory grant. Unchanged-count expiry calls for
   fresh locations and status. A changed count also calls for a byte refetch.

## 4. Terms

- An **image** is one immutable checked directory byte string and its proof.
- A **snapshot** is a handle's mark, version, entry count and furthest accepted
  position. A kept snapshot pins one image; a fresh one follows ADR 0016.
- **Wide suspicion** means the run-wide count differs from the image's
  validating send. Nothing else makes suspicion wide in this trial.
  Expiry of the image or grant with an unchanged count takes the narrow path.
- A **claim** is the check in the serial step that starts the device write.

## 5. Specification

### 5.1 Layout

No wire or disk layout is introduced. Reuse the mount's cookie encoding.

### 5.2 Caps

1. Admit one directory, two images including a staged fill, eight eligible
   open records and four kept snapshots including a reservation. A Start
   without room goes fresh. Use the mount's 51,200-byte directory cap and
   1,600-record cap, including dot entries. Keep one refetch buffer of the
   same byte size. Each image can index up to 1,600 records at up to 16 bytes
   each. A snapshot needs only its furthest position, not a cookie table.
2. Include allocation and ownership overhead in the §6 allowances. The
   validator, image and refetch use the existing protocol and page limits.
   The cache makes no extra encoded reply copy. The owner's existing call
   and reply reservations cover fresh work.
3. Every status, location or grant used without a fresh check has at most
   30 boot-clock seconds from its own first send, including a data reply
   supplying the image's promise. Earlier grant, promise, permit or lab
   expiry wins. A later observation does not renew the image's age.
4. If the first attempt of a kept page fails its fence, whether its proof
   was retained or fresh, allow one further attempt under the original
   deadline if #484 and the current admission and service gates permit it.

### 5.3 Versions

Each run starts empty.

### 5.4 Decoding

Use the existing directory and status decoders. Keep the complete checked
bytes and their bounded position index. Compare complete checked bytes on a
wide refetch, including records not emitted in a page.

### 5.5 Encoding

Use the existing page order, entry budget and accepted count. Apply the same
proof to EOF as to a page with entries.

### 5.6 States and ordering

#### 5.6.1 State and eligibility

1. Admit the first ordinary directory whose fresh Start can reserve a kept
   snapshot and whose reply the binding accepts. The directory must be in
   the trial's one volume, without a crossing. The trial keeps that choice.

   | Record | Fields |
   |---|---|
   | Image | Identity, directory fid, kind, extent, version, record count, checked bytes and index. Owner binding, context and generation. Checked open-compatible location evidence and selected peer, original status and location/data evidence with send times and expiry, and the run-wide count at validation. Eligibility for a new Start. |
   | Open | The mount's handle, node, binding, context/generation, open right and incarnation evidence. The directory's own status, extent/version and any current listing grant from that open. |
   | Snapshot | Kind selected at Start, owning handle, mark, version, record count and furthest accepted position. Kept kind adds the image pin and any current grant for the live directory. |
   | Claim | Original request and deadline, reader and binding, live handle, Start reservation or cookie and snapshot/image identity, current grant and incarnation evidence, and the retained count or real fresh tickets used for this page. Staged settlement. |

2. Kept and fresh Starts share the non-repeating mark counter of first mount
   §5.9. A nonzero cookie uses bits 0–15 for the position, bits 16–62 for the
   mark and clear bit 63. Match the live handle and its mark, and a position
   from 1 through furthest accepted. After an ordinary change the cookie
   still refers to the original snapshot. A failed Start leaves an older
   live snapshot in place. Release the pin when the snapshot ends, on an
   accepted replacement, release or teardown. EOF does not end the pin.
3. Free an open record at release or finish. After choosing the directory,
   discard the eligible records of other directories and make no more for
   them. Select the newest eligible matching image. Fill an empty slot or
   reclaim the oldest defeated or expired unpinned slot, then the oldest
   remaining unpinned slot. Never replace a pinned image. An unpinned image
   may outlive its filling handle within the same generation and bounds.

#### 5.6.2 Evidence, age and suspicion

1. Use the open's own current listing grant for a local Start, or fetch
   afresh. For a continuation use a current grant from the snapshot or
   the open, in that order, or obtain fresh status. Check the reader,
   generation, binding, open-rights intersection and live incarnation before
   obtaining kept names, after waits and at claim. Across requests, require
   the qualified promise of the status that grants `l` and the qualified
   promise for the image. An undecided right gives no grant. A local Start
   also matches the open's kind, fid, extent and version to the image.
2. Use the open's incarnation values in first mount §5.6 points 4 and 5.
   Check the selected peer under the mount's location rules. A local page
   uses the image's own matched evidence and chooses no route. A page that
   calls a server makes a fresh location comparison. Known difference ends
   the handle. Missing evidence alone leaves it.
3. A fresh status must pass its own check before it affects kept state.
   A changed version or extent, or no positive `l`, defeats reuse based
   on that old evidence. With an unchanged count, a higher version or the
   same version and extent is ordinary. A lower version or equal version
   with different extent ends all snapshots for this directory in the
   reader's context with `Stale` and drops the images (C25.4, ADR 0018
   point 2). With a changed count, a lower version is T8. An equal-version
   extent difference in status alone blocks new Starts from using the image.
   Pins and handles remain for the required refetch; status cannot prove T7.
4. Use the owner count exactly as in [The single-threaded mount](callbacks.md#the-single-threaded-mount).
   Record it at each validating send. Compare at install, kept use and
   claim. Keep only evidence whose checks passed under the same value.
   The owner advances the count before acting on covered breaks and losses.
   Finish the bounded drain to `WouldBlock` before claim. While receive is
   stopped, start no validation and claim no answer. Use callbacks §7
   point 5 for heartbeat readiness with the mount's count on recovery.
   A failed clock sample, known stop or count exhaustion cuts off the run.
   A change that only lowers trust does not supply a second fence.

#### 5.6.3 Fill, continuation and submission

1. To fill, fetch fresh 527, 533, FetchStatus and the whole directory at
   Start. Require positive `l` in the status and agreeing checked data
   reply. An undecided status may follow the ordinary fresh rules and
   cannot fill. Stage the candidate under the fresh proof. The accepted
   write and settlement commit the mark, enumeration kind and pin before
   page 2 can use it. If the proof changes after the write starts, retain
   the snapshot named by the accepted cookie and refuse reuse of its old
   proof. Refused or uncertain writes do not publish the candidate.
2. A kept continuation with current proof can claim locally, including
   EOF. In the narrow case, get 527, 533 and FetchStatus anew and apply
   §5.6.2 point 3. With positive `l` and matching incarnation, continue from
   the same pin after an ordinary change. This costs three calls. Do not
   renew the image's proof when obtaining a fresh grant.
3. In the wide case also refetch the whole directory on each page. Check
   the refetch's own count before comparing or changing state. Its status
   must agree with FetchStatus and carry positive `l`; otherwise `Stale`.
   With matching incarnation, compare the extent, version and exact
   checked bytes to the pin (four calls on a successful attempt).

   - Equal version, extent and bytes: serve the pin for this page only.
   - Higher version: end this snapshot with `Stale`; leave its open handle.
   - Lower version (T8), or equal version with different extent or bytes
     (T7): apply the incarnation-change effects in volume-incarnation §5.6
     point 3 in the owning thread. Drop the volume's kept images and end
     its handles and snapshots in this context before returning `Stale`,
     including file handles. A lower-version status that passed its own
     check under wide suspicion already gives T8 under point 8.

   Each later page under wide suspicion needs its own refetch.

   **The uncached mount already requires** that “A page from a cookie needs
   the state's version and count again, both, else `Stale`” (first mount
   §5.9 point 5), so a higher version after an ordinary edit whose break was
   received has the same result.
4. The direct driver encodes the reply and checks the proof before writing
   in the same owner step. Check live handle and cookie, current grant,
   incarnation, permit, deadline, cancellation, service readiness and
   counts. If the first attempt of a kept page fails its fence, whether
   its proof was retained or fresh, allow one further attempt under the
   original deadline if #484 and the current admission and service gates
   permit it. `Again` discards the encoding and settles that attempt as
   not accepted. Release its reservations and leave any drawn mark spent.
   Keep the reply slot, deadline and attestation for the fresh attempt;
   draw a new mark for Start or keep the accepted cookie and pin for a
   continuation. No write is retried. An accepted reply settles only its
   actual number of delivered entries. An uncertain write ends the mount.
5. Before enabling the trial, reconcile first mount §5.2 point 7's
   “If one fails, its error takes the place of the held reply” and §5.5
   point 2's single `check` and failure rule with `Again`. Neither `arrive`
   nor `attest` runs again. Each attempt settles once; `end` runs once.

## 6. Arithmetic

| Allocation, including reservations and overhead | Maximum bytes |
|---|---:|
| Two images | 102,400 |
| Two indexes | 51,200 |
| Refetch comparison buffer | 51,200 |
| Eight opens and four snapshots at 1 KiB each | 12,288 |
| Image metadata and staged claim | 12,288 |
| **Total retained-path budget** | **229,376 (224 KiB)** |

Check lengths, offsets and accepted counts before use. A mark below 2⁴⁷ and
position at most 1,600 fit the cookie with bit 63 clear. Expiry takes effect
at equality. Follow the mount's checked arithmetic for clock and count.

## 7. Errors and failure

A miss at Start takes the ordinary fresh path. Keep existing invalid-cookie,
cancellation and device errors. A known incarnation change returns `Stale`.

| Outcome | Result |
|---|---|
| FetchStatus refuses or leaves the listing right undecided | `Access` for refusal (first mount §5.8 point 2), `Stale` for undecided. Do not fetch to resolve an undecided grant. |
| Kept revalidation cannot finish by its deadline | `Stale` for the continuation, in place of first mount §5.2 point 7.2's `TimedOut`. |
| A call ends early | Its first-mount error, such as `Protocol` for an unmapped abort. Call failure alone does not end the snapshot. |
| Incarnation evidence missing without a known difference | `Offline`; leave the handle and pin. |
| Second check fails | Its own error, `Stale` for a failed fence. No third attempt. |

## 8. Security

An unobserved break can leave old names available within the time limit.
A received break or covered loss changes the count for all sockets. The
trial gives up unaffected hits under unrelated breaks and fails under a
flood rather than serving an old answer. Nothing is shared across
contexts or generations.

## 9. How the invariants are kept

| Invariant | Section | Cases |
|---|---|---|
| Same reader, rights, incarnation and snapshot | 5.6.1–3 | CA1–CA3, CA5 |
| Count advances before drop or reply, recheck at submission | 5.6.2 point 4, 5.6.3 point 4 | CA3, CA4, CA6 |
| Bounded age, storage and retry | 5.2, 6–7 | CA4–CA6 |

## 10. Tests

Use the existing client mount, direct-driver and simulator tests under #41,
#67 and #484. The [single-threaded service cases](callbacks.md#the-single-threaded-mount)
cover receiver and clock faults.

### 10.1 Golden vectors

No wire or disk encoding is introduced.

### 10.2 Round-trip properties

Use the existing cookie tests with the shared mark sequence.

### 10.3 Reject corpus

CA2–CA6 cover failed checks and wrong evidence, cookies or limits.

### 10.4 Fuzz target

Use the existing wire and directory targets.

### 10.5 Acceptance cases

| Case | Required result and planted fault |
|---|---|
| CA1, accepted fill and repeat | Qualify promise evidence. Verify the stable model stream: 23 calls cold and 19 repeat against 31 fresh, names and EOF unchanged. Plant reuse before page 1 settles. |
| CA2, unchanged-count revalidation | With two handles, expire proof. Higher version or equal version/extent can continue with three calls and live `l`. Lower version or equal version/different extent ends both snapshots and drops the images. Plant leaving the second snapshot live. |
| CA3, count changed | With two handles, a received break forces refetch. Equal-version/different-extent status blocks new Starts, leaves pins and waits for verified T7; T7/T8 end both handles and the rest of the context's volume handles. A higher refetch version ends only its snapshot. Matching contents serve just that page and the next refetches again. Plant T7 before refetch or after a refetch that failed its fence. |
| CA4, count at claim | Stage a page, inject a covered loss on either socket before the write and refuse the old answer. An idle heartbeat gap advances on recovery as the mount rule requires. Plant checking only at install or fencing one socket. |
| CA5, age and rights | Later fresh location does not extend the image's send-based age. Try EOF with explicit refusal or undecided status and check the error without fetching data to get a grant. Plant renewal of the image from a later open. |
| CA6, retry and slots | Hold four pins, try a fifth and check a fresh Start. On a failed first check, for retained and fresh proof, keep one slot/deadline/attestation, abandon first reservations, and use one fresh attempt. Plant reusing a tentative mark or retrying the write. |

## 11. Revisit if

Use ADR 0018 points 3 and 4: different kept state, paired timing or stale
results beyond the intended bound, scope or trust changes, changed evidence
on the running revision, or an idle service that cannot meet row 2.

## 12. Sources

| Id | Kind | Source |
|---|---|---|
| A | DECISION | [ADR 0004](../adr/0004-architecture.md), points in §1; [ADR 0015](../adr/0015-callback-admission.md), point 6 and prerequisites; [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), points 1 and 3; proposed [ADR 0018](../adr/0018-kept-listings-lab-trial.md). |
| B | OWN | [Callbacks](callbacks.md), the single-threaded mount and §7 point 5; [first mount](first-read-only-mount.md), §§5.2, 5.5–5.11; [incarnation](volume-incarnation.md), §5.6 T7/T8. |

### 12.1 Observed behaviour

The model stream in first mount §12.1 has two LOOKUP, two GETATTR, one
OPENDIR and three READDIR calls. The 23/19 predictions assume that same
stream with stable evidence. No cache trial has been measured.

## 13. Open questions

1. Qualify promise scope and expiry under callbacks Q1 and the single-threaded
   receive/idle and loss cases on the exact trial revision. ADR 0015 rows 1,
   1a and 2 and each owner-approved lab run remain gates.
2. Review the trial's location/incarnation evidence, trial T7/T8 retirement
   and direct-mount `Again` companion contract (#78, #67 and #484).
3. Measure paired cold/repeat timings and call counts under #41. File
   OPEN/READ remain separate, gated on [VL/FS Q7](vl-fs-read.md#13-open-questions).

## 14. Review

Independent class S and security review of the joined draft is pending.
