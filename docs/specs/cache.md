<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The client cache

Status: draft (2026-12-29). Raised in issue #41.

Kind: behaviour. Class: S, because kept names and routes depend on
the reader's context and the volume's incarnation.

## 1. What this implements

| Decision | Level | Invariant |
|---|---|---|
| ADR 0004 C4.1, C6.3 | Working, Firm | Pure cache decisions. Review the directory, incarnation and callback specifications before implementation. |
| ADR 0004 C13.2, C16.2–3 | Firm | Check the live open and current rights. “A reply that fails its fence is never served.” |
| ADR 0004 C18.1, C19.1, C22.5–7, C24 | Firm | Private proof stays with its reader and generation. “Resuming an enumeration needs a current rights grant on the live directory”. A cookie names its own snapshot. Weak evidence only lowers trust. |
| ADR 0004 C25.2–5, C26.1–3, C27.4, C32.2 | Working | Reuse only matching, current evidence. Bound age and storage. |
| [ADR 0021](../adr/0021-kept-volume-routes-lab-trial.md), points 1 and 5 | Working, Firm | “Ordinary use needs its own approval.” “Use separate builds for the two trials.” |
| ADR 0021, points 2 and 3 | Firm | “A hit never renews it. An earlier-sent answer never displaces a later-sent one.” “A differing entry retires and is never installed.” |
| ADR 0021, point 4 | Working | “Charge exactly 1,024 bytes per kept pair, at most two, to the process byte account.” “the pair's record, age, admission order, expiry and comparison are pure state in `ironafs-cache`.” |
| ADR 0016 points 1 and 3, ADR 0019 | Firm and Working as marked | The open's incarnation check and fresh-page rules stand subject to the trial's listed exceptions. |

## 2. Scope

In the [lab trial of ADR 0019](../adr/0019-kept-listings-lab-trial.md),
use the one-volume mode without crossing replay. LOOKUP stays fresh.
The separate [route trial](../adr/0021-kept-volume-routes-lab-trial.md)
uses §5.5a alone. Other modes follow the [first mount](first-read-only-mount.md).

## 3. The design in short

Take a page from retained proof or get it from the server. A kept
enumeration pins an image. Fresh revalidation can clear one page for use.

## 4. Terms

- An **image** is the complete checked directory bytes, index, identity
  and proof. A **snapshot** is the handle's enumeration state, with an
  image pin when kept. A **local kept page** is served entirely from
  the kept image without a new server call.
- **Retained proof** is the checked location pair's tickets, peer, count
  and admission period, the owner, connections, permits and endpoint
  generation, and the listing status and grant with promise expiry.
  It holds each first-send time. An image adds its checked data reply.
- The **trial location record** is the mount's record in
  [first mount §5.6 point 5](first-read-only-mount.md#56-where-the-volume-is).
- An **eligible image** has retained proof current and matching under §5.6.2.
- An **eligible open** is a live handle for an ordinary directory whose
  own fresh listing status provides a current grant with a qualified
  promise and whose retained proof fits §5.2 and passes the mount's checks.
- A **qualified promise** is one whose form, object scope and expiry
  conversion are established for the trial under
  [callbacks Q1](callbacks.md#13-open-questions), and whose converted
  lifetime is positive. Without a qualified promise, keep no new proof
  or pin.
- A **base call** is a location entry, address, status or data call
  needed by the command. Optional kind calls are counted separately.
- **Wide suspicion** has the meaning in
  [incarnation §4](volume-incarnation.md#4-terms). The mount's run-wide
  count represents the shared part of the fence for this trial.

## 5. Specification

### 5.1 Layout

No wire or disk layout is introduced.

### 5.2 Caps

1. `[OWN]` Bound the trial's effect on memory and fresh work.

   | Allowance, including reservations | Bytes |
   |---|---:|
   | Two images at 51,200 bytes each, including any staged image | 102,400 |
   | Two indexes of at most 1,600 records, including dots, at up to 16 bytes each | 51,200 |
   | One whole-fetch comparison buffer | 51,200 |
   | Eight eligible open records and four kept snapshots at 1 KiB each | 12,288 |
   | Trial location record (788 octets of raw words), image and attempt metadata, settlement and storage overhead | 12,288 |
   | Total | 229,376 (224 KiB) |

   Use the [process byte account](process-byte-account.md), §§2–4,
   for capacity, overlapping allocations and startup safety storage.
   Charge the driver's encoding scratch and reply copy under §3 of
   that specification. Reserve fresh room first. Retention pressure
   takes the fresh path. Required nodes and handles still without room
   after eligible eviction give `Busy` (C11.10).
2. `[ADR 0019 point 3: Working]` Apply the first-send bound to each
   supporting observation, including location pairs, grants and image data.
   Each proof expires at its earliest such deadline or earlier promise,
   grant, permit or lab expiry. Expiry takes effect at equality. Later
   observations do not renew it.

### 5.3 Versions

There is no stored format. Each run starts empty.

### 5.4 Decoding

`[ADR 0004 C16.2, C22.6: Firm]` Use the existing status and directory
checks. Before comparing whole bytes, check authority and the fetch's
own fence.

### 5.5 Encoding

`[ADR 0004 C22.7: Firm]` Use
[first mount §5.9](first-read-only-mount.md#59-listing-a-directory) for
fit, position and cookie encoding, including EOF.

### 5.5a Kept volume routes

Under ADR 0004 C3 point 2 and C4 points 1, 2 and 4, the pair's record,
age, admission order, expiry and comparison are pure state in
`ironafs-cache`. `ironafs-client` asks, installs and uses it.
The one or two names, anonymous reader and one peer
are mount settings. No layer crate depends on either crate. Use the trial
location comparison in first mount §5.6 point 5. Its 197 words live in
the pair's record in this trial.

1. `[ADR 0021, points 1–2: Working, Firm]` The direct owner has one slot per configured name.
   The owner and slot together fix the reader, credential generation,
   binding, cell, full configuration generation, exact name, read/write
   version, protocol and null protection profile. Match the full key, with
   no aliases or cross-request sharing of in-flight calls.
2. `[ADR 0021, point 4: Working]` One occupied slot holds exactly 1,024 bytes.

   | Contents | Bytes |
   |---|---:|
   | 197 raw entry words | 788 |
   | Two first-send stamps, 56 bytes each, including both doubt counts | 112 |
   | 527 and 533 call ids, location and file link connection ids, location and file link permit ids, endpoint generation, network generation, route serial and boot end, eight bytes each | 80 |
   | Selected server UUID | 16 |
   | Peer address of either family (16 bytes), family tag (1 byte) and port (2 bytes) | 19 |
   | Read/write volume id and selected site row index | 5 |
   | Padding and spare bytes | 4 |
   | Total | 1,024 |

   The site row and raw words give the remaining checked entry values.
   Save only the qualified peer from 533. Check layout and capacity on the
   running target. Reserve fresh work and safety space first. After both
   replies pass and a live file connection to the qualified peer exists,
   the owner reserves the exact slot from
   the [process byte account](process-byte-account.md) before allocation
   and publication. Cap reserved and usable slot capacity at 1,024 bytes
   for one name and 2,048 for two. Apply the account’s allocator excess
   rule and discard excess capacity before use. On refusal serve the fresh
   result and keep nothing from that attempt. Never take fresh or safety
   room to hold a slot.
3. `[ADR 0021, points 2–3: Firm]` Use the checked `first_sent` stamps of 527 and 533.
   A blocked first hand-off has no stamp. A retransmission holds the
   original stamp. Set the end to the earlier of the sending mark and
   527's boot stamp plus 30 seconds. An invalid stamp or checked addition
   overflow refuses retention. Equality is expired. A hit changes neither
   stamp nor end. Assign the route serial in 527 first-send order. On admission
   compare 527 boot stamps, using the serial to order equal stamps. Only
   a later send can replace the same route, and only when it is unborrowed.
   A differing fresh entry retires under first mount §5.6 point 5 and is
   never installed. Only a later request's fresh entry can fill the slot.
4. `[OWN]` Request proof borrows a named slot by its unique route serial,
   with no copy of the saved pair. A fresh candidate lives in the charged
   request workspace. Keep at most one qualification in flight. Never
   hold two allocated slots for the same name. Keep an ended borrowed slot
   only until the request settles, then free it without allocating.
   Include the earliest live end in the idle owner’s next wait bound. Free
   unborrowed ended slots on waking and before new route selection.
   Do not reuse a serial after invalidation or allocate on cleanup. Stop
   frees all slots after dependent work has been fenced off.

### 5.6 States and ordering

#### 5.6.1 State and room

1. `[OWN]` Bind each open's and image's retained proof under
   [first mount §5.6](first-read-only-mount.md#56-where-the-volume-is).
   Keep the image's file id, kind, extent, version and record count.
2. `[OWN]` The first accepted kept Start fixes the directory for the run.
   For all other directories, discard eligible open records, keep no
   new ones and always Start fresh.
   Release open records at finish or release and pins at snapshot end, accepted
   replacement, release or teardown. EOF leaves its pin. An image can
   outlive its filling handle.
3. `[OWN]` Prefer the newest eligible matching image. A fill uses a free
   slot or reserves the oldest defeated or expired unpinned slot.
   Reservation leaves its image available for the whole-fetch comparison.
   Free expired unpinned images in idle work subject to §5.6.2 point 3.

#### 5.6.2 Evidence and comparison

1. `[ADR 0004 C13.2, C22.5–6: Firm]` Before inspecting kept data and after
   a wait, require the handle's open right and both its own current
   listing grant and the image's current grant. The open status and
   image agree on file id, kind, extent and version. The
   [mount's last check](first-read-only-mount.md#52-one-request-from-the-device-to-the-device)
   checks both proofs at claim. Each grant must be positive and supported
   by a qualified promise. Use [operation grants](vl-fs-read.md#57-operation-grants)
   for fresh pages.
2. `[OWN]` Compare checked directory status, including the status of a
   data reply, with every held image and grant. Changed kind, version
   or extent defeats conflicting proof. Denied or undecided listing
   defeats kept listing grants for that directory. Apply T8 first to a
   lower version than any image under wide suspicion. Otherwise a listing
   refusal under [first mount §5.8 point 2](first-read-only-mount.md#58-operations)
   gives `Access` before a version-based `Stale`. Apply C25.4 and
   [ADR 0019 point 2](../adr/0019-kept-listings-lab-trial.md#decision)
   even on `Access`.
3. `[ADR 0019 point 2: Firm]` Compare each authorised whole fetch,
   including a LOOKUP's, with every image still held that matches reader,
   generation, binding, file id, incarnation and version. Compare extent
   and all bytes. Include defeated, expired, pinned and staged images,
   even if the reply's status defeats one. Compare before reclaiming
   any of them. If an image must be reclaimed while the fetch is in
   flight before they can be compared, the fetch can serve a fresh
   answer and cannot install an image. A checked difference is T7.
   Status alone cannot prove T7. A reply that failed its ticket supplies
   no comparison.
4. `[ADR 0019 point 2: Firm]` Use
   [first mount §5.6](first-read-only-mount.md#56-where-the-volume-is)
   for location comparisons and all checked incarnation changes.

#### 5.6.3 Pages

1. `[OWN]` Start from an eligible image or try a fresh fill. A fill needs
   an eligible open, positive listing grants on the planning status and
   the agreeing data reply, and qualified promises. Start fresh if
   retention is unavailable or a lower version found file-level ambiguity.
   Only an accepted first page sets the snapshot's kind and pin.
   Install a fill only while its proof still passes. A failed Start
   leaves any still-live snapshot.
2. `[ADR 0019 points 1–2: Firm]` A kept continuation with unusable proof
   fetches a fresh entry and address, then follows
   [first mount §5.8 point 2](first-read-only-mount.md#58-operations)
   for listing, including EOF. Apply §5.6.2 to each reply. If fresh proof
   passes, equal incarnation, version, extent and bytes permit this server-backed page
   alone under its single-use grant. The pin remains and gains no new proof.
3. `[OWN]` Use [first mount §5.5](first-read-only-mount.md#55-what-the-driver-must-offer)
   for retry, claim and settlement. Spend any drawn mark even if the
   attempt is unaccepted.

## 6. Arithmetic

`[OWN]` Check capacity, offsets and counts before use. Use the mount's
bounded cookie and clock arithmetic.

## 7. Errors and failure

`[OWN]` A kept continuation that runs out of its deadline in
revalidation gives `TimedOut`. The mount's terminal clock and cutoff rules
apply. Use its other errors, including a generic early call failure and
`Offline` for missing incarnation evidence. Call failure alone leaves
the snapshot.

## 8. Security

`[OWN]` The first mount and §5.6.2 check outgoing evidence and fail
closed on recorded changes. ADR 0019 lists what an unobserved change
or a forged answer can leave visible.

## 9. How the invariants are kept

| Invariant | Sections | Cases |
|---|---|---|
| Pure decisions, qualified evidence | 1, 4–5 | CA1–CA2 |
| Live open, reader, rights and claim | 5.6.1–3 | CA3–CA5 |
| Matching incarnation and immutable pin | 5.6.2–3 | CA3, CA7 |
| Bounded age, space and work | 5.2, 5.6, 6–7 | CA2, CA4–CA6 |
| ADR 0021 points 1 and 5, trial scope and separate builds | 2, 5.5a | [VR1](first-read-only-mount.md#kept-volume-routes) |
| ADR 0021 points 2–3, age, admission order and comparison | 5.5a | VR2–VR8 |
| ADR 0021 point 4, pure state and bounded capacity | 5.5a | Byte account A1, VR9 |

## 10. Tests

Use the mount's [acceptance fixtures](first-read-only-mount.md#105-acceptance-cases)
and its direct-driver and simulator cases. Add the cache cases before the
trial runs.

### 10.1 Golden vectors

No encoding is introduced.

### 10.2 Round-trip properties

Reuse the mount's cookie tests across fresh and kept Starts.

### 10.3 Reject corpus

CA2–CA7 cover proof, cookie, rights and cap failures.

### 10.4 Fuzz target

Use the existing status, wire and directory decoders. This specification
adds none.

### 10.5 Acceptance cases

| Case | Required result and planted fault |
|---|---|
| CA1, fill and repeat | Compare names, order and EOF. The plain 31-base-call model gives 23 cold and 19 on repeat. Open a second directory while the first is kept and again after its last image and eligible open are gone. Require fresh Starts and no eligible record for the second directory. Plant reuse before acceptance, keeping the second directory or resetting the choice. |
| CA2, revalidation | After expiry or a count change, equal refetch allows one page in four base calls, EOF included. Zero and negative lifetimes keep nothing. Plant status-only reuse, renewal of the pin, and keeping a zero-second promise. |
| CA3, incarnation | In accepted entries vary one word at a time: each id or candidate id word, the site count, a used row's identity and flags, and a word of unknown meaning. Repeat after a count advance and separately with a file open. Include a caller id mismatch, T7 and T8 from handles and callers, and a release flag and an unqualified layout, each before and after record creation. Change the volume while only a file handle is open and no record exists. Drop and recreate the record after the last image and eligible open go. Try two entries in one request, a failed ticket and a difference with an unusable site. Check first mount §5.6 point 5. Plant a count filter or partial retirement. |
| CA4, claim | Change count and period independently at each open or image 527, at settlement and at claim. Block the first send and then retry. Apply the packet cases of F92 during both drains. Exercise expiry, loss, socket gap and the stops of F96 and F97 on a local kept page. Plant starting at 533, checking just one proof or skipping either drain. |
| CA5, rights | At EOF a denied planning status gives `Access` without a fetch. An undecided one permits a fetch. A denied or undecided fetch gives `Access`; a granting, matching fetch can serve the page. Combine denial with higher and lower versions: T8 gives `Stale`, otherwise `Access` with the version rules applied. Require later revalidation when the pin survives. Plant a still-usable grant or reversed error order. |
| CA6, retry and caps | A fifth pin or two ineligible-for-reclaim slots cause fresh Start. Exercise the retry in first mount §5.5 and the process byte account. Plant reuse of a mark, retry after `check` or a second write. |
| CA7, all images | Start A and pin an image. Count a reset. B's Start returns different bytes of equal version, extent and incarnation. Repeat with expired and unpinned images, and with status that defeats the image. Require T7 before reuse or reclaim. If pressure frees a comparison image early, require fresh only. Also test lower version with and without wide suspicion and the higher-version continuation. |

## 11. Revisit if

Use [ADR 0019 points 3–4](../adr/0019-kept-listings-lab-trial.md#decision).
Also revisit if a fitted reply exceeds its bounds or if:

- C4.1: a pure crate shows a measured need for a standard-library type
  that the seams cannot supply.
- C25: the specification gate shows no reply field tells a restored
  volume from the original, or shows one that makes C25.3 unnecessarily broad.
- C26: the specification gate of C25 shows a restore discriminator.
- C27: M2a measurements show the filesystem-as-index layout or the
  eviction policy misses its targets on a supported filesystem.
- C32: M2 measurements against the test cell and through NAT show the
  intervals serve stale data or cost too many revalidations.
- ADR 0016 point 3: the specification of such a mount shows that it
  needs something else, or can do with less.
- ADR 0021 point 1: the venue or the reader changes, or the paired run
  saves too few calls.
- ADR 0021 point 4: the charged layout or measured peak fails the
  account's limits.
- Before any use outside the trial, decide how the client learns of a move
  sooner.

## 12. Sources

| Id | Kind | Source, date or locator | Used in |
|---|---|---|---|
| A | DECISION | [ADR 0004](../adr/0004-architecture.md), points in §1; [ADR 0016](../adr/0016-uncached-mount-listings-and-times.md), points 1 and 3; [ADR 0019](../adr/0019-kept-listings-lab-trial.md) | 1–9 |
| B | DECISION | [Callbacks](callbacks.md#the-single-threaded-mount), §§5.1.1, 5.1.4 and Q1; [first mount](first-read-only-mount.md), §§5.2, 5.5–5.11 and 12.1; [incarnation](volume-incarnation.md), §§4, 5.4 and 5.6 | 4–10 |
| C | DECISION | [VL/FS reads](vl-fs-read.md#57-operation-grants), §5.7 | 5.4, 5.6, 7 |
| D | DECISION | [ADR 0021, proposed](../adr/0021-kept-volume-routes-lab-trial.md#decision), points 1–5 | 2, 5.5a, 9, 11 |

What was not used. No source of another implementation was used. This
specification introduces no wire facts.

### 12.1 Observed behaviour

The fresh model listing is recorded in [first mount §12.1](first-read-only-mount.md#121-observed-behaviour).
The trial call counts are predictions for that request stream.

## 13. Open questions

The [ADR's named gates](../adr/0019-kept-listings-lab-trial.md#gates) hold
the trial until the specified evidence exists. TODO(#41) Track promise
qualification and the paired runs with their call counts and memory.

## 14. Review

See [the trial review record](../reviews/2026-12-29-kept-listings-trial.md).
