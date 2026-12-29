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
   image and a current directory grant. A failed proof requires a refetch
   and exact comparison.

## 4. Terms

- An **image** is one immutable checked directory byte string and its proof.
- A **snapshot** is a handle's mark, version, entry count and furthest accepted
  position. A kept snapshot pins one image; a fresh one follows ADR 0016.
- **Wide suspicion** means the run-wide count differs from the image's
  validating send.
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
   each. A snapshot records its furthest accepted position.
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
bytes and their bounded position index, and compare all bytes on refetch.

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
   | Image | Identity, directory fid, kind, extent, version, record count, checked bytes and index. Binding, reader and generation. Checked location evidence and peer, status and data evidence, each with first-send time, expiry and validating count. Start eligibility. |
   | Open | Handle, node, binding, reader and generation, open right and incarnation evidence. Own status and any listing grant from it, with first-send time, expiry and validating count. |
   | Snapshot | Kind, owning handle, mark, version, record count and furthest accepted position. Kept kind adds the image pin and any listing grant it holds, with first-send time, expiry and validating count. |
   | Claim | Request and deadline, reader and binding, live handle, Start reservation or cookie and snapshot/image identity, current grant and incarnation evidence, retained counts and any fresh tickets, staged settlement. |

2. Kept and fresh Starts share the non-repeating mark counter of first mount
   §5.9. A nonzero cookie uses bits 0–15 for the position, bits 16–62 for the
   mark and clear bit 63. Match the live handle and its mark, and a position
   from 1 through furthest accepted. A failed Start leaves any still-live
   snapshot in place. Release the pin when the snapshot ends, on accepted
   replacement, release or teardown. EOF does not end the pin.
3. Free an open record at release or finish. After choosing the directory,
   discard the eligible records of other directories and make no more for
   them. Select the newest eligible matching image. Fill an empty slot or
   reclaim the oldest defeated or expired unpinned slot. With neither,
   Start goes fresh. An image may outlive its filling handle within bounds.

#### 5.6.2 Evidence, age and suspicion

1. A local Start uses the open's own current listing grant and matches its
   kind, fid, extent and version to the image. A continuation can use any
   current grant of the same reader on that directory. Check reader,
   generation, binding, open-rights intersection and live incarnation
   before obtaining kept names, after waits and at claim. Reuse across
   requests needs qualified promises for the image and the status granting
   `l`. Undecided status gives no grant.
2. Use the open's incarnation values in first mount §5.6 points 4 and 5.
   Check the selected peer under the mount's location rules. A local page
   uses the image's own matched evidence and chooses no route. A page that
   calls a server makes a fresh location comparison under those rules.
   Any request's checked location reply in this context whose known
   values differ from an image's drops the volume's images and ends every
   kept snapshot on that volume with `Stale`, before replying. Missing
   evidence alone finishes nothing.
3. A fresh status or data reply for the directory in this context that
   passes its check and shows a changed version, extent or no positive
   `l` defeats reuse on the old proof. Status alone cannot revalidate
   the pin or prove T7. A lower-version status that passed its own fence
   under wide suspicion is T8 (volume-incarnation §5.6 point 8).
4. Follow [The single-threaded mount](callbacks.md#the-single-threaded-mount)
   for count, drain and readiness. Record the count at each validating send
   and compare at install, kept use and claim. Kept 527/533 evidence carries
   the count at the first send (527); it must hold through install and
   claim. First mount §5.6 point 7's count-free location tickets are only
   for the requesting operation. A drop in trust alone leaves proof valid
   within its bounds.

#### 5.6.3 Fill, continuation and submission

1. To fill, fetch fresh 527, 533, FetchStatus and the whole directory at
   Start. Require positive `l` in the status and agreeing checked data
   reply. An undecided status may follow the ordinary fresh rules and
   cannot fill. Subject to §5.6.2, a Start that sees a lower version goes
   on as a new fresh enumeration.
   Only an accepted write and settlement publish the candidate and commit
   the mark, kind and pin for page 2. If the proof changes after the write
   starts, the accepted cookie still names its snapshot and the proof
   loses reuse.
2. A kept continuation with current proof can claim locally, including
   EOF. If proof has expired or been defeated, including by a changed
   count, get fresh 527, 533, FetchStatus and the entire directory under
   the same reader (four calls for a successful page). Apply §5.6.2's
   location and status checks.
3. Check the refetch's own fence before comparing or changing state.
   Explicit refusal of `l` gives `Access`. Undecided rights or other
   disagreement with FetchStatus gives `Stale`.
   With matching incarnation compare extent, version and checked bytes:

   - Equal version, extent and bytes: serve the pin for this page only.
   - Lower version under wide suspicion (T8), or equal version with
     different extent or bytes (T7): apply volume-incarnation §5.6 point
     3 in the owner. Drop the volume's images and end all its handles
     and snapshots in this context, including files, before `Stale`.
   - Other unequal version: end this snapshot with `Stale`; leave its open.

   Revalidation never renews the image's proof; later pages still refetch.
   The uncached mount also ends a listing on a higher version: “A page
   from a cookie needs the state's version and count again, both, else
   `Stale`” (first mount §5.9 point 5).
4. The direct driver encodes the reply and checks the proof before writing
   in the same owner step. Check live handle and cookie, current grant,
   incarnation, permit, deadline, cancellation, service readiness, all
   counts and the §5.2 age limits for any reused evidence, including the
   image, locations and grant. Retained proof that expires at claim fails
   its fence. If the first attempt of a kept page fails its fence, whether
   its proof was retained or fresh, allow one further attempt under the
   original deadline if #484 and the current admission and service gates
   permit it. `Again` discards the encoding and settles that attempt as not
   accepted. Release its reservations and leave any drawn mark spent.
   Keep the reply slot, deadline and attestation for the fresh attempt;
   draw a new mark for Start or keep the accepted cookie and pin for a
   continuation. No write is retried. An accepted reply settles only its
   actual number of delivered entries. An uncertain write ends the mount.
5. `Again` leaves `arrive` and `attest` in place. Each attempt settles
   once; `end` runs once. Before enabling the trial, reconcile these
   first-mount rules for the trial only:
   - §5.2 point 7's “If one fails, its error takes the place of the held
     reply” and §5.5 point 2's single check and failure rule: allow `Again`.
   - §5.2 point 2: clock-sample failure cuts off the run.
   - §5.6 point 5: apply the volume-wide effects of T1–T4 and T7/T8 here.
   - §5.7 point 4 and §5.11 point 6: allow kept records and grants.
   - §5.10 points 3 and 7 and Rx §5.10 point 11: receive during idle,
     account for its input and specify which idle replies may be sent.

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

After an unobserved break old proof can serve for up to 30 s from its
first sends. A longer listing needs fresh rights, matching location and
equal version, extent and bytes on each revalidation. The count fences
all sockets, so unrelated breaks can cost a refetch and floods can fail
the request. Evidence is private to its context and generation.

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
| CA2, expired or defeated proof | Expire proof or change the count. Matching checked bytes serve one page; the next refetches again. A higher version ends only this snapshot. Plant status-only reuse. With two handles, a separate checked 527 shows a known location difference: drop the images and end both kept snapshots before the observing reply. Plant ending only the asking handle. |
| CA3, differing incarnation | Equal-version extent difference in status alone blocks Starts and leaves pins for verified T7. T7/T8 end every volume handle in the context, including a second listing and files. Plant T7 before the refetch or after a refetch that failed its fence. |
| CA4, count at claim | Change the count between 527 and install or after staging but before claim. Fail the old proof. Plant taking the count at 533 or checking only at install. |
| CA5, age and rights | Check at the expiry instant after a younger open or location reply. Try EOF with explicitly refused or undecided status, and explicit refusal in a refetch. Plant renewal by a later observation or returning `Stale` for refusal. |
| CA6, retry and slots | Try a fifth pin, and a new fill with only valid unpinned slots; both go fresh. On a first fence failure, for retained or fresh proof, use one fresh attempt. Plant overwriting a valid image, reusing a mark or retrying a write. |

## 11. Revisit if

Use ADR 0018 points 3 and 4: different kept state, paired timing or stale
results beyond the intended bound, scope or trust changes, changed evidence
on the running revision, or an idle service that cannot meet row 2.

## 12. Sources

| Id | Kind | Source |
|---|---|---|
| A | DECISION | [ADR 0004](../adr/0004-architecture.md), points in §1; [ADR 0015](../adr/0015-callback-admission.md), point 6 and prerequisites; [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), points 1 and 3; proposed [ADR 0018](../adr/0018-kept-listings-lab-trial.md). |
| B | OWN | [Callbacks](callbacks.md), the single-threaded mount and §7 point 5; [first mount](first-read-only-mount.md), §§5.2, 5.5–5.11; [incarnation](volume-incarnation.md), §§5.4 and 5.6. |

### 12.1 Observed behaviour

The model stream in first mount §12.1 has two LOOKUP, two GETATTR, one
OPENDIR and three READDIR calls. The 23/19 predictions assume that same
stream with stable evidence. No cache trial has been measured.

## 13. Open questions

1. Qualify promise scope and expiry under callbacks Q1 and the single-threaded
   receive/idle and loss cases on the exact trial revision. ADR 0015 rows 1,
   1a and 2 and each owner-approved lab run remain gates.
2. Review location/incarnation evidence, trial T1–T4 and T7/T8 retirement,
   and the direct-mount `Again` companion contract (#78, #67 and #484).
3. Measure paired cold/repeat timings and call counts under #41. File
   OPEN/READ remain separate, gated on [VL/FS Q7](vl-fs-read.md#13-open-questions).

## 14. Review

Independent class S and security review of the joined draft is pending.
