<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The client cache

Status: draft. Kind: behaviour. Class: S.

## 1. Scope

[Proposed ADR 0019](../adr/0019-kept-listings-lab-trial.md) allows one
anonymous reader on one direct binding to keep one ordinary directory in
one read/write volume. Each open is fresh. Crossed paths, files, lookups,
attributes and locations used to choose a server follow the
[first mount](first-read-only-mount.md). The trial keeps names and page
evidence in client memory. Kernel cache lifetimes stay zero.

Keep records and decisions in pure `ironafs-cache` (ADR 0004 C4.1).
Before implementation, review the incarnation, directory and callback
specifications (C6.3).
Before enabling retention, qualify the promise scope and expiry on the
trial revision and meet ADR 0019's evidence gates. Follow the
[single-threaded mount](callbacks.md#the-single-threaded-mount),
[direct owner's turn](seams-and-scheduling.md#54-the-rpc-interface) and
[first mount's last check](first-read-only-mount.md#52-one-request-from-the-device-to-the-device)
for all input, time, tickets, submission and settlement.

## 2. Records and room

An **image** is the complete checked directory bytes and bounded position
index, with file id, kind, extent, data version and record count. Its proof
binds reader, generation, binding, incarnation, qualified location pair and
peer, listing grant and data reply. An eligible **open** records the live
handle and its own fresh status and listing grant, if qualified, alongside
the usual rights and incarnation from the open. A **snapshot** records its
kind (kept or fresh), handle, mark, version, record count and furthest
accepted position. A kept snapshot pins an immutable image.

| Allowance, including reservations | Bytes |
|---|---:|
| Two images at 51,200 each, including a staged fill | 102,400 |
| Two indexes at up to 1,600 records of 16 bytes, including dot entries | 51,200 |
| One whole-fetch comparison buffer at 51,200 | 51,200 |
| Eight eligible opens and four kept snapshots at 1 KiB each | 12,288 |
| Image and attempt metadata, staged settlement and storage overhead | 12,288 |
| Total trial allowance | 229,376 (224 KiB) |

Reserve capacity before allocating from the client's single byte account.
Charge storage overhead and both allocations during growth. Count reserved
slots and pins. Reserve room for fresh requests first. A Start that lacks
room for retention goes fresh. A required node, crossing or handle still
without room after eligible eviction gets `Busy` (C11.10). Use the existing
call and reply reservations for fresh work and the driver's one encoding.
Keep accounting, including the measured process bound, in the byte account's
specification.

Choose the directory for the run on the first accepted Start that makes a
kept snapshot. Drop eligible open records for other directories at that
point. Release open records on finish or release. Release pins on accepted
replacement, snapshot end, handle release or teardown. EOF leaves its pin.
An image can outlive its open. Prefer the newest eligible matching image.
Use an empty slot or reclaim the oldest defeated or expired unpinned image;
a Start goes fresh if neither is available. Free expired unpinned images
during idle work. Compare a checked whole fetch before reclaiming any image
still held at that comparison. Start each run empty.

## 3. Evidence and comparisons

1. **Authority.** Before looking up an image, after a wait and at claim,
   require the live handle's open rights intersected with a current listing
   grant (C13, C16, C22–24). Match reader, generation, binding, directory,
   incarnation and version. A local Start needs that open's own status and
   grant, matching the image in file id, kind, extent and version. A local
   continuation can use any matching current grant. Only positive
   `read_directory` grants can be kept. Reuse needs qualified promises
   for the grant and the image. Follow
   [operation grants](vl-fs-read.md#57-operation-grants) for fresh pages.
2. **Age.** Keep each reusable observation's first-send time and its proof
   under the owner's checks. Its limit is 30 boot seconds from that send,
   including for the data reply and the location pair. Earlier expiry of a
   supporting observation, promise, grant, permit or lab limit wins.
   Expiry takes effect at equality. A later observation cannot renew an
   image or lend age to an older observation. A change in the owner's
   count since the validating send defeats that proof and is wide suspicion
   for the image. Keep pinned bytes for comparison.
3. **Location.** Check each reply under its own tickets before comparing.
   For each qualified entry in this reader's context, including before
   the first fill, compare every held image and each open grant whose
   count still matches, in addition to the comparisons in
   [first mount §5.6](first-read-only-mount.md#56-where-the-volume-is).
   Use its known-difference rule and
   [incarnation T1–T4](volume-incarnation.md#56-states-and-ordering).
   A known difference drops the affected volume's images and ends its
   kept snapshots with `Stale`. Missing evidence alone ends nothing.
   Apply the open's own comparison to a server-backed handle operation.
   A local page uses the image's matched proof. A server-backed request
   gets a fresh location pair and validates the peer under first mount §5.6. The
   retained pair needs the owner's request check from the first entry send
   through use, claim and installation. Plain location tickets keep their
   existing meaning.
4. **Status.** Compare each checked status for the directory, including
   a data reply's, with all its images and grants. A change of kind,
   version or extent, or loss of a positive listing grant, defeats
   conflicting proof and grants. A lower version than any image under
   wide suspicion is T8. Otherwise a lower version drops the directory's
   images and ends its kept snapshots with `Stale` (C25.4).
5. **Whole fetch.** Compare every fully checked, authorised whole fetch,
   including one for an ordinary Start, continuation or lookup, with
   **every** held image of the same reader, binding, generation, directory
   file id, version and matched incarnation. Include pinned, staged,
   defeated and expired images. Do this under the fetch's own check,
   before any reclaim and before releasing images because of that reply's
   status. A differing extent or any differing byte is T7. Status alone
   cannot prove T7. This comparison grants nothing.
6. **Retirement.** On T7 or T8, drop the volume's images and end all its
   handles and snapshots in this context, including file handles, before
   giving any answer. An operation whose handle or snapshot ended gives
   `Stale`, including the operation that detected the difference. A
   caller operation, such as LOOKUP or GETATTR, and a fresh open may
   use their own checked evidence if it still qualifies for the answer.
   Preserve release cleanup. The shared
   record transition is [incarnation §5.6](volume-incarnation.md#56-states-and-ordering).

## 4. Pages and settlement

1. **Start.** Reserve a kept snapshot and a matching image, or fetch the
   entry, address, status and whole directory afresh. A kept fill needs
   positive listing grants from the planning status and the agreeing data
   reply. An undecided planning status can lead to a fresh enumeration.
   A lower version that gives file-level ambiguity under §3 starts fresh.
   A Start unable to retain a checked answer follows the fresh rules.
   Reserve and settle against the live handle. An accepted Start fixes the
   kind for that enumeration and replaces its previous snapshot. Use the
   [first mount's marks, cookies, positions and fit](first-read-only-mount.md#59-listing-a-directory)
   for both kinds. An unaccepted Start leaves a still-live snapshot in
   place. Settle the pin only after acceptance. Publish the fill for
   reuse only if its proof is still eligible. With a qualified promise
   of zero seconds, the first page can pin the image under its fresh
   grant and each continuation refetches. An accepted cookie stays with
   its pin when proof is lost.
2. **Continue.** Check the cookie before work. Current proof allows a
   local page. On expiry or defeat, fetch the entry, address, status and
   whole directory afresh as the same reader, including for EOF. Apply
   §3 to each reply. A planning denial stops before fetch with `Access`.
   An undecided planning status stops a kept continuation with `Stale`.
   A fetch denial gives `Access`. An undecided fetch gives `Stale` for
   a kept continuation. Other disagreement between status and fetch gives
   `Stale`.
3. **Compare the pin.** With matching incarnation and the refetch's own
   valid check and grant, equal version, extent and bytes allow this page
   only. Retain the pin and refetch again for its next page. A higher
   version ends this snapshot with `Stale`. Section 3 governs T7, T8 and
   lower versions. An authorised empty page needs the same proof as a
   nonempty one. A local page supplies unknown entry kinds. A server-backed
   page follows the first mount's optional kind rules. Keep no child
   kind, attribute or grant.
4. **Claim.** For a kept page, include the live handle, reservation or
   cookie and pin, authority and deciding evidence in the owner's last
   check. A retained answer needs current proof from the image, grant and
   locations, with §3's age limit. After an equal refetch use its fresh
   tickets and single-use grant, under the original request deadline.
   The pin fixes identity and contents. Its old age and proof play no part
   in that claim. Keep the deciding evidence of a checked refusal even if
   its handle or proof has been retired. Settle the accepted entry count
   and any pin or fill only as the first mount records an accepted write.
5. **Retry and errors.** The trial needs the reviewed direct-owner and
   driver retry contract before use. The cache allows one fresh attempt
   after a kept page's failed fence, under the original deadline and
   before a write. At settlement of an unaccepted attempt release its
   reservations and spend any drawn mark. A retrying Start draws a new
   mark and may fill if eligible. A continuation keeps its live cookie
   and pin. A kept continuation whose revalidation runs out of its
   request deadline gives `Stale`. Use the first mount's clock and cutoff
   rules and its other errors, including `Offline` for missing incarnation
   evidence. An early call failure keeps its own error and leaves the
   snapshot in place.

## 5. Full key for incarnation records

The [incarnation table](volume-incarnation.md#512-the-evidence-record) can
share storage capacity across contexts. Each record and its epoch copy
belong to one key. Match the context id and credential generation
(8 bytes each), cell index and protocol code (4 each), all
[16 G15 generation bytes](state-directory.md#56-states-and-ordering) and
volume id (4). The protocol code identifies the exact provisioned
identifier; keep it distinct from the generation. Use the full key for
lookup, pinning, reclamation and fences. A protocol change and return to
the earlier protocol starts distinct records with no holder reuse.
The direct trial uses only its own open and image evidence.

The key takes 44 raw bytes and the record 242, up from 36 and 234.
One aligned in-memory layout uses offsets 0–31 for four eight-byte
values (context id, credential generation, epoch, last used), 32–51
for five four-byte values (cell index, protocol code, volume id,
partition, holders), and 52–241 for the remaining fixed-width octet
fields, including the 16 generation bytes. With eight-byte alignment
and six final padding bytes it occupies 248 bytes. Use fixed octet
fields for the compact fields. Require a compile-time assertion that
the actual record fits 256 bytes. The 16 MiB shared and 8 MiB floor
bounds therefore still fit. This is an in-memory layout.

## 6. Evidence to show

| Case | Required result and planted fault |
|---|---|
| Fill and repeat | With qualified promises, use the same names, order and EOF as fresh. Plant publication before acceptance. In the 31-call plain listing model, the base calls are 23 cold and 19 on repeat; count optional kinds separately. |
| Expiry or suspicion | Equal refetch serves one page, including EOF, at four base calls. Unqualified promises leave Starts fresh. A higher version ends only that snapshot. Plant refreshing the pin or using status alone. |
| Locations | An independent entry reply shows a difference. End the kept snapshots before answering. Repeat before the first image, with only an earlier open grant. Plant checking only the asking handle. |
| Claim | Cross the proof before fill, at staging and at the last check. Repeat during refetch. Plant overlooking the earlier location observation or reusing the pin's old proof. |
| Age and rights | Reach expiry at claim despite a younger open or location. Deny or leave the grant undecided on planning status and on a checked fetch, including EOF. Plant renewal or borrowing a revoked grant. |
| Retry and limits | A fifth pin and two still-eligible slots force a fresh Start. Exercise one pre-write retry when permitted. Plant recycling a mark or repeating a write. Exercise the byte account with two readers and a second binding in pure tests. |
| Whole fetch | Start A, pin its image, then count a reset and leave A idle. B's Start returns changed bytes with equal version, extent and incarnation. Repeat with expired and unpinned images, and with a fetch status that itself defeats the image. Require T7 and retire all volume handles, including an open file, before B gets `Stale`. Plant skipping defeated images or comparing status alone. |
| Lower version | At unchanged count end kept snapshots of that directory. Under wide suspicion require T8 and retire all volume handles. A crossed reply supplies no comparison. |
| Shared records | Show `generation_halves` and `retire_before_notification` in the [incarnation acceptance cases](volume-incarnation.md#105-acceptance-cases). |

Measure paired cold and repeated listings on the approved revision. Compare
calls, wall time and memory against the fresh mode. Use the existing cookie,
wire and directory tests. The callback and direct-owner cases supply the
receiver, clock and service-stop evidence.
