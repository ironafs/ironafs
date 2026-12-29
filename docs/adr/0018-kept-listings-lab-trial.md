<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0018: Kept listings in the anonymous lab trial

Status: proposed (2026-12-28). Raised in issue #41. Class S.

## Context

- **INSPECTED.** [ADR 0016](0016-uncached-mount-listings-and-times.md),
  point 1 requires fresh pages in the uncached mode. [ADR 0004 C22.7](0004-architecture-1-core.md#c22-grants-per-file-from-the-readers-own-status-reply)
  says that a resumed cookie is checked “against the handle's own snapshot,
  not against the directory's live version.” Both decisions are Firm.
- **INSPECTED.** [Volume incarnation §5.6](../specs/volume-incarnation.md#56-states-and-ordering)
  requires refetching contents on wide suspicion. A repeated version does
  not identify contents across a restore. A refetch can show a changed
  directory even when the open's location values still match.
- **MODEL.** The [cache draft](../specs/cache.md) predicts that keeping the
  first checked directory image can save later page calls in the filling
  listing and on its immediate repeat. The trial measures that prediction
  on one isolated anonymous mount.

## Decision

1. **Firm.** In the approved trial, each enumeration is one kind from its
   Start. A kept enumeration includes the listing whose accepted first page
   filled the image. It follows C22, point 7, and compares incarnation under
   C25, point 2, subject to point 2 below. Every other enumeration follows
   ADR 0016 point 1 unchanged. The bullet on the volume's incarnation in
   ADR 0016 point 1 binds both kinds. This point partly supersedes ADR 0016
   point 1 for the approved trial only.
2. **Firm.** After wide suspicion, a kept continuation must refetch the
   contents. In one step, check the refetch's own fence before comparing.
   With matching incarnation, equal version, extent and bytes permit the
   pinned snapshot to continue with current listing rights. A higher version
   ends only that snapshot with `Stale`. A lower version or an equal version
   with different extent or bytes gives `Stale` after the observing
   context's incarnation change under volume-incarnation §5.6 point 3.
   This is the trial's limited exception to C22, point 7. In both kinds of
   enumeration a cookie still names only the handle's own snapshot.
3. **Working.** On approval, append to ADR 0016 point 3:

   > As an exception to this point's fresh-rights, node-or-handle lifetime
   > and purpose rules, the approved single-volume anonymous lab trial
   > may keep one directory's checked images and the evidence for its
   > pages, including EOF. An image may outlive the handle that filled it,
   > within the specification's bounds. C18.1 and C18.7 still apply. Each
   > open is fresh. A page needs a current listing grant under C22, C23
   > and C32, which may come from the open's own status. Every status,
   > location and grant observation used without a fresh check, including
   > the data reply supplying an image promise, is at most 30 boot-clock
   > seconds old from its own first send. Age a grant from the status that
   > supplied it. A promise's own earlier end still wins. Later location
   > observations do not extend the image's age. A kept continuation may
   > use its pin with fresh revalidation
   > under ADR 0018. This exception permits only directory pages.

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
     callbacks, Q28 loss handling, expiry, final checks, settlement and
     service stop on the exact revision. The waiver covers only facilities
     absent from that revision.”

   In **Revisit if**, replace “the lab mount comes to keep an answer, a
   grant or trust between requests” with “the lab mount comes to keep an
   answer or grant outside the scope of ADR 0018, or to keep trust between
   requests”. Before the trigger's final period, append “, or the trial's
   evidence no longer covers the revision that runs or its idle service
   cannot meet row 2”. Keep the isolated venue and separate approval of
   each run.

## Consequences

- A current listing can show its older names after an ordinary change.
  A later lookup may fail for one of those names. With no effective
  invalidation, a locally served page can reflect an unobserved change
  within the bounded window. A differing wide refetch can make a user
  restart a listing even if the incarnation is still the same.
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
- #41 tracks the cache draft and the direct-mount contract change. Close
  callbacks Q1, Rx Q28 and the applicable evidence gates before enabling
  retention. Measure cold and repeated listings on the approved revision.

## Alternatives considered

- Keep fetching every page under ADR 0016 point 1. This preserves the
  existing behavior and leaves the repeated directory calls in place.
- Continue from a pin after any refetch result. A checked lower version or
  repeated version with different contents is evidence of replacement
  under the incarnation rules. A wide comparison must justify the pin.

## Review

The proposal and its amendment wording await independent class S and
security review and owner approval.
