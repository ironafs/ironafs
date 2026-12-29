<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0018: Kept listings in the anonymous lab trial

Status: proposed (2026-12-28). Raised in issue #41. Class S. Proposes to
partly supersede ADR 0016 point 1 and ADR 0004 C22, point 7, only for the
approved trial.

## Context

- **INSPECTED.** ADR 0016 point 1 requires fresh pages. ADR 0004 C22.7
  compares a cookie against its own snapshot. The [mount callback rule](../specs/callbacks.md#the-single-threaded-mount)
  uses one count. [Volume incarnation §5.6](../specs/volume-incarnation.md#56-states-and-ordering)
  explains why unchanged version alone cannot prove unchanged contents.
- **MODEL.** The [cache draft](../specs/cache.md) predicts fewer page calls
  when the first accepted page supplies later pages and immediate repeats.

## Decision

The [ADR 0015 lab mount](0015-callback-admission.md#prerequisites) trial uses
one read/write volume, synthetic data and the owner's approval for each run.

1. **Firm.** In the approved trial, each enumeration is one kind from its
   Start. A kept enumeration includes the listing whose accepted first page
   filled the image. It follows C22, point 7, and compares incarnation under
   C25, point 2, subject to point 2 below. Every other enumeration follows
   ADR 0016 point 1, subject to the snapshot endings in point 2. The bullet
   on the volume's incarnation in ADR 0016 point 1 binds both kinds. This
   point partly supersedes ADR 0016 point 1 for the approved trial only.
2. **Firm.** On expiry or defeat, including a count change, refetch on
   each continuation. Require the refetch's own fence, matching incarnation,
   current listing rights and equal version, extent and bytes for that page.
   Before replying, apply [cache §5.6.2](../specs/cache.md#562-evidence-age-and-suspicion)
   in the observing context. Compare each checked location reply with
   all images and with open grants still at the current count. Any known
   difference advances the count once and drops the volume's images
   and kept snapshots. A checked lower version at unchanged count
   drops the directory's images and kept snapshots.
   T7 or T8 drops the volume's images and ends all its handles and
   snapshots. Status alone cannot prove T7. Otherwise a higher refetch
   version ends only that snapshot. Ended listings give `Stale`. These
   are the only C22.7 exceptions. Cookies still name their own snapshots.
3. **Working.** On approval, append to ADR 0016 point 3:

   > As an exception to this point's fresh-rights, node-or-handle lifetime
   > and no-answer purpose rules, the approved trial may keep one
   > directory's checked images and the evidence for its pages, including
   > EOF. An image may outlive the handle that filled it, within the
   > specification's bounds. C18, C19 and C33.7 still apply. Each
   > open is fresh. A page needs a current listing grant under C22, C23
   > and C32. C23 point 1 applies only to grants kept for later pages.
   > Apply the single-threaded mount's count. Every status,
   > location and grant observation used without a fresh check, including
   > the data reply supplying an image promise, expires 30 boot-clock
   > seconds after its own first send, or at the promise's earlier end.
   > A later observation does not extend the image's age. A kept
   > continuation may use its pin with fresh revalidation under ADR 0018.

   Replace its **Revisit if** with: “The mount specification shows that
   different kept state is needed, or the paired trial measurements show
   that the bounds serve stale answers too long or prevent useful repeats.”
4. **Working.** On approval, amend the lab mount paragraph of
   [ADR 0015 Prerequisites](0015-callback-admission.md#prerequisites):

   - Replace “the time between two requests, when nothing answers the
     fileserver” with “the time between two requests, including idle
     callback service in the kept-listing trial”.
   - Replace the sentence ending “and no answer, grant or trust” with:
     “Between requests the lab mount keeps its connections, nodes, handles
     and crossing chains. The approved single-volume trial may also keep
     only the directory images and grant evidence allowed by ADR 0016
     point 3. It sends no keepalives and earns no raised trust.”
   - After the supplier waiver, add: “For this trial the evidence for rows
     1, 1a and 2 covers cached directory images, reusable grants, idle
     callbacks, the single-threaded mount's part of Q28, expiry, final
     checks, settlement and service stop on the exact revision. The waiver
     covers only facilities absent from that revision.”

   In **Revisit if**, replace “the lab mount comes to keep an answer, a
   grant or trust between requests” with “the lab mount comes to keep an
   answer or grant outside the scope of ADR 0018, or to keep trust between
   requests”. Before the trigger's final period, append “, or the trial's
   evidence no longer covers the revision that runs or its idle service
   cannot meet row 2”. Keep the isolated venue and separate approval of
   each run.

## Consequences

- The trial has no network watch. Count observed changes to the client's
  own addresses or routes. A personal mount must first specify the watch.
- An unseen change of network, contents, rights or volume can leave old
  proof usable at claim for up to 30 boot seconds from the original sends.
  A submitted write can finish later. A listing may continue until it ends
  or the lab sending mark (at most 90 seconds from lab start). Each
  revalidated page costs four calls, one more than locations and status
  alone. Replacement can escape detection if rights, location, version,
  extent and all bytes still match.
- C13, C16, C18, C19, C22.1–6 and C24 keep their authority and fencing
  rules. ADR 0016's incarnation checks and ADR 0015's admission and
  reviewed-evidence gates still apply. C20 and O50.1 otherwise still
  require fresh anonymous operation outside the trial.
- With approval, mark ADR 0016 point 1 and ADR 0004 C22.7 partly superseded
  for this trial in their status notes and the index. Update ADR 0016's
  status and supersession table to describe its point 3 trial exception
  alongside the existing uncached and open-handle rules. Add to the C20.1
  note a distinct pointer to the bounded directory trial in ADR 0018.
  Record the Working amendments to ADRs 0015 and 0016 in their status and
  review entries. These notes trace the approval and grant no wider scope.
- #41 tracks the cache draft and the direct-mount contract change. Before
  enabling retention, qualify callbacks Q1, the single-threaded mount's part
  of Rx Q28 including TC2, and the applicable evidence gates. Measure cold
  and repeated listings on the approved revision.

## Alternatives considered

Fetching every page preserves today's behavior and forgoes the saved calls.
Continuing after a differing refetch would serve old contents after a checked
change, including T7 or T8 evidence of replacement.

## Review

### Supersession sweep

Searched tracked source and documentation for ADRs 0015 and 0016, C20,
C22.7, O50.1, cookie/snapshot comparisons, fresh pages and grants, the lab
retention and idle-service rules, and incarnation evidence. These notes
identify the affected passages while this ADR is proposed.

| Passages inspected | Application of this proposal |
|---|---|
| ADR 0004 overview, core C20/C22.6–7 and operations O50.1 | Record the trial-only exception in the status and C20/C22 notes on approval. Ordinary anonymous acceptance stays fresh under O50.1. |
| ADR 0004 C23 point 2 | Without a watch the trial fences only observed changes to the client's own addresses or routes. |
| ADR 0016 status, points 1 and 3 and supersession table; ADR 0015 lab Prerequisites and revisit trigger; ADR and spec indexes | Apply points 1–4 and the status notes at approval. ADR 0016 point 2 and ADR 0015 points 1–6 keep their scope. |
| [First mount](../specs/first-read-only-mount.md) §§1, 5.2, 5.5–5.11; [user instructions](../first-mount.md) | §§1 and 5.9 point to the trial. Reconcile §5.2 points 2, 5 and 7 (clock failure, local pages, claim), §5.5 point 2 (`Again`), §5.6 point 5 (retirement), §5.7 point 4 (open state), §5.10 points 3 and 7 (idle), and §5.11 point 6 (retention). The instructions still describe the fresh modes. |
| [VFS](../specs/vfs-contract.md) §5.5 point 3 and §5.6 point 7; [directory format](../specs/directory-format.md) §§2 and 5.6 | VFS points to the trial's snapshot endings and preserves the checked names and existing error values. The directory format and the uncached entry count still apply in their existing scope. |
| [VL/FS](../specs/vl-fs-read.md) §§5.6–5.7; [volume incarnation](../specs/volume-incarnation.md) §§4, 5.4 and 5.6 | Keep current grants and open incarnation checks. Compare each checked location reply with images and open grants. Apply T1–T4, C25.4 and T7/T8 in the trial. |
| [Callbacks](../specs/callbacks.md), The single-threaded mount and §7.5; [Rx](../specs/rx.md) §5.10 point 11 and Q28; [scheduling](../specs/seams-and-scheduling.md) | Use the mount's one count and qualify its idle service. Reconcile Rx's sponsor-only replies before enabling the trial. Daemon delivery stays under its own part of Q28. |
| [Cache](../specs/cache.md), and references to ADR 0015 admission or ADR 0016 file times elsewhere | The cache draft specifies the trial. The architecture's incoming connection rules, file-time fields, codec and existing source comments, tests and dated evidence cover other behavior or their recorded revisions. |

The maintainer records approval and status changes, checks the reviewed
revision and obtains approval for each run. Contributors keep fresh behavior
outside the trial and reconcile these specs before implementation.
Automated checks provide evidence only.

The proposal awaits independent class S and security review and owner
approval.
