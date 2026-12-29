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
| ADR 0004 C23–C26, C31–C32, C37; ADR 0006 decisions 1 and 2.5 | C24 and decision 1 Firm; others Working | Check current grants and incarnation, discard suspect proof and bound reuse without raised trust. |
| ADR 0015 point 6 and Prerequisites; ADR 0016 points 1 and 3; proposed [ADR 0018](../adr/0018-kept-listings-lab-trial.md) | Firm and Working as marked | Record break and reset effects before reply or discard. Keep fresh and kept enumerations separate and retain the open's incarnation check. |

## 2. Scope

The direct, single-volume, single-context anonymous lab trial keeps pages of
one ordinary directory under proposed ADR 0018. Each open is fresh. Crossed
volumes and other operations follow [first-read-only-mount.md](first-read-only-mount.md).
The single-threaded service follows [The single-threaded mount](callbacks.md#the-single-threaded-mount).
The trial keeps no kernel cache and earns no raised callback trust. Daemon
admission, shared fetches, file grants and authenticated caching are separate.

## 3. The design in short

1. Start from a current image or stage a complete checked fill. Publish
   only after the binding accepts the first page and the owner settles it.
2. Keep the handle's snapshot. Each continuation needs a current grant.
   Expired or defeated proof requires a refetch and exact comparison.

## 4. Terms

- An **image** is one immutable checked directory byte string and its proof.
- A **snapshot** is a handle's mark, version, entry count and furthest accepted
  position. A kept snapshot pins one image; a fresh one follows ADR 0016.
- An image is **under wide suspicion** if the count has changed since
  its validating send.
- A **claim** starts submission in the same step as the device write.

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
   expiry wins. Bound a grant by its supporting evidence too. A later
   observation cannot renew the image.
4. On the first fence failure of a kept page, with fresh or retained
   proof, allow one fresh retry under the original deadline if #484,
   admission and service permit it.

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

1. Keep the first ordinary directory in the trial volume whose fresh
   Start has an eligible open, reserves a kept snapshot and is accepted.
   Keep that choice for the run. Crossings are ineligible.

   | Record | Fields |
   |---|---|
   | Image | Identity, directory fid, kind, extent, version, record count, checked bytes and index. Binding, reader and generation. Checked locations and peer, status with listing grant, data evidence, each with first-send time, expiry and validating count. Start eligibility. |
   | Open | Handle, node, binding, reader and generation, open right and incarnation evidence. Own status and any listing grant from it, with first-send time, expiry and validating count. |
   | Snapshot | Kind, owning handle, mark, version, record count and furthest accepted position. Kept kind adds the image pin. |
   | Claim | Request and deadline, reader and binding, live handle, Start reservation or cookie and snapshot/image identity, grant, incarnation and deciding evidence, applicable counts and tickets, staged settlement. |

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

1. Check authority before image lookup, after waits and at claim.
   Require a live handle and intersect open rights with a current
   listing grant matching reader, generation, binding, directory,
   incarnation and version (C22–23). For a local Start use the open's
   own grant and match its status to the image in kind, fid, extent
   and version. A local continuation can use any matching grant.
   Reuse needs qualified promises for the image and the status
   granting `l`. Undecided gives no grant. On a miss follow §5.6.3.
2. Check each reply's own fence first. Apply adverse evidence at once,
   even if the request later fails. Compare any checked location reply
   in this context against all images and the open grants whose
   count still matches, even before first fill. One known difference
   (trial T1–T4) advances the count once, drops the volume's images
   and ends all its kept snapshots with `Stale`. Missing evidence
   alone ends nothing. Also check the peer and match the handle's own
   open evidence under first mount §5.6 points 4–6. A known mismatch
   finishes that handle. Local pages use the image's matched locations
   and choose no route. Server calls require fresh location checks.
3. Compare each checked directory status, including a data reply's,
   with all its images and grants. Changed kind, version or extent,
   or loss of positive `l`, defeats conflicting proof and grants.
   A version below any image under wide suspicion gives T8 (volume-incarnation
   §5.6 point 8). Otherwise a fall below an image drops the directory's
   images and ends all its kept snapshots with `Stale` (C25.4).
   Compare each fully checked whole fetch under its own fence and the
   reader's grant with every held image matching context, directory fid,
   version and incarnation evidence. Compare before reclaiming a slot.
   Include pinned, staged, defeated and expired images. Released images
   cannot be compared. The check grants nothing. A different extent or
   byte disproves the match (T7). Status alone cannot prove T7.
   On T7 or T8 drop the volume's images and end all its handles and snapshots
   in this context, files included (volume-incarnation §5.4 point 1).
   A request whose own handle or listing ended answers `Stale`.
   A LOOKUP or an open keeps its own checked answer.
4. Follow [the mount rule](callbacks.md#the-single-threaded-mount).
   First mount §5.6 point 7's count-free location tickets suffice for
   ordinary fresh operations. For kept pages and reusable grants the
   527/533 pair also needs the count from 527's first send through
   claim and install. A fresh open can succeed without keeping a grant.
   Loss of trust alone leaves the bounds intact.

#### 5.6.3 Fill, continuation and submission

1. Reserve the selected image for a local Start. To fill instead,
   fetch 527, 533, FetchStatus and the whole directory afresh. Require
   positive `l` from both status and agreeing data reply. Undecided
   planning status allows only ordinary fresh enumeration. Subject to
   §5.6.2, a lower version at Start begins a new fresh enumeration.
   Only settlement of an accepted first page commits the mark, kind
   and pin and publishes any fill. Proof lost after submission leaves
   the accepted cookie bound to its snapshot, without reuse.
2. A kept continuation, including EOF, uses current proof locally.
   On expiry or defeat, including a changed count, refetch with the
   four calls in point 1 under the same reader. Apply §5.6.2 to each
   reply. Stop if status or refetch refuses `l` (`Access`) or leaves it
   undecided (`Stale`). Other disagreement with FetchStatus gives `Stale`.
3. Subject to §5.6.2, require matching incarnation and the refetch's own fence.
   Equality with the pin in version, extent and every byte authorises this
   page only. The next still refetches. A higher version ends just this
   snapshot with `Stale`. First mount §5.9 point 5 also refuses the page.
4. Encode, drain and apply the mount rule through the final claim sample
   (first mount §5.2 point 7.2). Then check deadline, cancellation, permit,
   readiness, live handle, reservation or cookie and §5.6.2 authority
   before writing. Compare every count supporting this page. For reused
   proof (image, locations and grant), expiry at claim under §5.2 point 3
   fails the fence. After equal refetch use only the four fresh replies'
   fence, count, permit, deadline and [single-use grant](vl-fs-read.md#57-operation-grants) (point 9).
   Neither promise expiry nor the 30 s cap applies. The pin fixes identity
   and contents. Check refusals on their deciding evidence even after retirement.
   For §5.2 point 4's retry, `Again` claims nothing. Discard the encoding,
   settle unaccepted and free reservations. Keep the reply slot, deadline
   and attestation. Spend any drawn mark. Start draws anew and tries a
   fresh fill if room and guards permit, else an unkept fresh enumeration.
   A continuation keeps its live cookie and pin. Never retry a write.
   Record only accepted entries. An uncertain write ends the mount.
5. Preserve `arrive` and `attest`. Settle each attempt once. Run `end` once.
   Before enabling the trial reconcile these first-mount rules for it:
   - §5.2 points 5 and 7 and §5.5 point 2's single check and replacement
     on failure. Allow local pages and `Again`.
   - §5.2 point 2. Clock-sample failure cuts off the run.
   - §5.6 point 5. Apply the trial's retirement rules.
   - §5.7 point 4 and §5.11 point 6. Allow kept records and grants.
   - §5.10 points 3 and 7 and Rx §5.10 point 11. Receive and account
     for idle input and specify which replies may be sent.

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

A Start that cannot use or fill an image goes fresh. Keep invalid-cookie,
cancellation and device errors. A known handle mismatch gives `Stale`.

| Outcome | Result |
|---|---|
| Kept continuation lacks `l` on status or refetch | `Access` for refusal, `Stale` for undecided. No fetch to resolve either. |
| Kept revalidation cannot finish by its deadline | `Stale` for the continuation, in place of first mount §5.2 point 7.2's `TimedOut`. |
| A call ends early | Its first-mount error, such as `Protocol` for an unmapped abort. Call failure alone does not end the snapshot. |
| Incarnation evidence missing without a known difference | `Offline`; leave the handle and pin. |
| Second check fails | Its own error, `Stale` for a failed fence. No third attempt. |

## 8. Security

An unseen break can leave old proof usable at claim for up to 30 boot
seconds from its first sends. A submitted write can finish later. Each
revalidation needs fresh rights, matching location and exact contents.
Unrelated breaks can force refetch and floods can prevent delivery.
Evidence stays private to the reader's context and generation.

## 9. How the invariants are kept

| Invariant | Section | Cases |
|---|---|---|
| Same reader, rights, incarnation and snapshot | 5.6.1–3 | CA1–CA3, CA5, CA7 |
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

CA2–CA7 cover failed checks and wrong evidence, cookies or limits.

### 10.4 Fuzz target

Use the existing wire and directory targets.

### 10.5 Acceptance cases

| Case | Required result and planted fault |
|---|---|
| CA1, fill and local Start | Qualify promises. Expect 23 calls cold, 19 repeat versus 31 fresh, same names and EOF. Plant reuse before acceptance. |
| CA2, expiry or changed count | Equal refetch serves one page. With a 0 s promise the listing finishes at four calls per page through EOF. A higher version ends just that snapshot. Plant status-only reuse or checking the pin's old age or count after refetch. |
| CA3, incarnation | A separate 527 differs. Advance once, drop images and end both kept listings before replying. Repeat with only an older open grant. A stable new fill succeeds. Plant ending only the asking handle or lending the old grant. |
| CA4, fence | Change count between 527 and install, after staging or at the claim sample. Repeat during refetch. Reject earlier proof. Plant starting at 533 or checking only at install. |
| CA5, age and rights | Reach expiry at claim despite a younger open or location. Refuse or leave `l` undecided at status or refetch on EOF. Plant renewal, borrowing a revoked grant or returning `Stale` for refusal. |
| CA6, retry and slots | A fifth pin or a fill with only valid unpinned slots goes fresh. Fence retained and fresh proof separately. Allow one fresh retry. Plant overwriting a valid image, recycling a mark or repeating a write. |
| CA7, versions | Lower status ends both kept listings at equal count, all volume handles under wide suspicion. Equal-version extent change blocks reuse. Confirm T7 on differing refetch and on a whole fetch whose own status defeated the conflicting image. End sibling and file handles. Plant T7 on status alone or a crossed refetch, or ignore changed bytes of equal length. |
| CA7, two Starts | Open A and B on one directory. Keep a file open in its volume. Start on A pins an image. Count a reset. Leave A idle. B's Start fetches different bytes with unchanged version, extent and incarnation evidence. Require T7. Drop the volume's images and end all its handles and snapshots before answering B with `Stale`. Plant skipping images defeated before B's Start. |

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
2. Review location/incarnation evidence, T1–T4, C25.4 and T7/T8 retirement,
   and the direct-mount `Again` companion contract (#78, #67 and #484).
3. Measure paired cold/repeat timings and call counts under #41. File
   OPEN/READ remain separate, gated on [VL/FS Q7](vl-fs-read.md#13-open-questions).

## 14. Review

Independent class S and security review of the joined draft is pending.
