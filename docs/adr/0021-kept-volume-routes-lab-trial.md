<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0021: Kept volume routes in the anonymous lab trial

Status: proposed. Class S.

## Context

A server-backed mount request normally asks the location server for the
volume entry (527) and the chosen site's address (533). In a long listing
of 768 files those calls account for 4,642 of 10,080 calls. The route can
be reused without a promise from the file server. The status, rights and
data obtained along it still need their own checks.

## Decision

1. **Working.** Allow a separate trial on the idle-service lab mount, for
   one anonymous reader and binding, synthetic data and one or two named
   read/write volumes in the same cell on the one permitted file server.
   Use the existing venue, endpoints, cutoff and approval of each run.
   Identify the mode before mounting. Ordinary use needs its own approval.
   Revisit if the venue or the reader changes, or the paired run saves too
   few calls.
2. **Firm.** Keep one qualified 527 and 533 pair per name. Each pair keeps
   both first-send stamps. Its age limit is 30 boot seconds from the first
   send of 527. Equality expires it. A hit never renews it. An earlier-sent
   answer never displaces a later-sent one. Every call and proof that uses
   a kept route ends by the route's end. Check the route at hand-off, use
   and claim alongside the existing checks on file calls and rights. The
   [mount's route rules](../specs/first-read-only-mount.md#56-where-the-volume-is)
   define the early endings and fresh fallback.
3. **Firm.** Compare fresh location evidence and retire under the single
   rule in first mount §5.6 point 5, including the 197 raw words. A file
   abort or lost call supplies no location or incarnation evidence. A
   failed file call can prompt one fresh location pair in that request,
   within its original deadline and send rules. It gives no new reason to
   repeat a file call. A lost link ends a proof that needs that link.
4. **Working.** Charge exactly 1,024 bytes per kept pair, at most two, to
   the process byte account. Reserve fresh work first. Serve fresh and
   keep nothing from an admission that lacks room. The
   [cache specification](../specs/cache.md#55a-kept-volume-routes) gives
   the layout and the bounds. Revisit if the charged layout or measured
   peak fails the account's limits.
5. **Firm.** The kept-listing trial still uses fresh routes for opens,
   fills and server-backed revalidation. ADR 0019 requires fresh server
   route selection in that trial, including selections outside the
   listing path. Use separate builds for the two trials. A later ADR must
   decide which selections may use a kept route in a combined build and
   how dependent open and image proof would end, including at claim.

### What it supersedes

These exceptions take effect on approval, for this trial alone.

| Line and level | Trial exception |
|---|---|
| [ADR 0004](0004-architecture.md) C20 points 1–2 (Working) | Allow reuse of the anonymous route pair. |
| ADR 0004 C33 point 7 (Working) | Use the fixed lab peer and the bounded refresh in first mount §5.6. No abort code selects a server or permits a file retry. |
| [ADR 0006](0006-rx-unprotected-packets.md), decision 1, “Why” (Firm decision) | One matching abort can still end only its call. The lab request can spend two extra location calls under its own budget. |
| ADR 0004 O23, “What remains” for network attackers and hostile file servers (Firm) | Add the route residual below. Its threat scope and defences apply. |
| ADR 0004 O27 points 1 and 3 and O50 point 1 (Working) | Extend the isolated synthetic-data retention and lab venue to the route pair. |
| [ADR 0015](0015-callback-admission.md#prerequisites), Prerequisites (Working) | Except the route pair from the retention and crossing-freshness lines. Apply the gate to it and add the residual below to the fresh-answer condition. |
| [ADR 0016](0016-uncached-mount-listings-and-times.md#decision) point 3 (Working), closed state and “Kept location evidence chooses no server” | Add the route pair that can choose a server. A handle’s open evidence still only compares. |
| [First mount](../specs/first-read-only-mount.md#56-where-the-volume-is) §§2–3, 5.2 point 5, 5.6 points 2–3 and 6, 5.10 point 2 and 5.11 point 6 (Working and local rules as marked) | Allow retained route selection and a bounded fresh qualification after a failed file call. The Firm missing-evidence and file-repeat rules apply. |
| First mount §5.6 point 5, “Other handles and the node are not touched” (Firm as marked there) | Apply the existing trial retirement in this trial too. C24.3 still protects other readers and the pool. |
| [VL/FS](../specs/vl-fs-read.md#56-states-and-ordering) §5.6 point 3, null replies stay in the requesting operation | Allow the resolved route pair under first mount §5.6. |

### Gates

1. Apply C6 point 3 to the sections used by this trial and the rules they
   depend on. Show the applicable VR cases in first mount §10.5, each
   with its planted fault. Show checked comparisons on whole accepted
   replies even when they cannot start a route.
2. Show ADR 0015 rows 1, 1a and 2 on the exact running revision, including
   the route, any dependent work, final drain, settlement and stop. Name
   the revision's loss source and network observer. Use the direct-owner
   evidence for the fixed lab network under Rx Q28. Obtain the owner's
   approval of each run.
3. Show the byte-account bounds, pressure fallback and teardown with the
   live charges in place. Measure calls by procedure, elapsed time, peak
   and settled charge and anonymous memory for paired cold and repeat
   commands with and without kept routes. Use the call model in first
   mount §10.5 and account for differences before proceeding.

## Consequences

A move or replacement can leave the old server answering for up to 30
boot seconds from the route's first send. A reader can see the old
volume's names, status or bytes if the old server still returns them and
those replies pass the file checks. A refusal or silence can instead
produce an error. A checked location difference gives `Stale` and ends
all this mount's handles. Equal words can hide a replacement even when
asked fresh. A forged location answer that passes the route checks can
affect later requests for up to 30 seconds, and a new forgery can repeat
it. The peer stays inside the allowlist. Synthetic route bytes can reach
paging or a dump. They have no disk cache. If a local network change goes
unseen, the reader can still get answers by the old route until its bound
or see a failure; fresh location or file replies may also be wrong. A
claim made in time can finish later if delivery waits.

LOOKUP from a kept directory image could save the fresh parent status
and whole-directory fetch on each matching name lookup. It would need a
current lookup grant for this reader, an image tied to the current route
and incarnation, a fresh child status for a found entry, and a last check
of every proof, including for an absent name. That needs its own approval.

## Alternatives considered

Keeping just 527 leaves one location call on every request. A shorter
limit reduces the time the old route can serve and increases lookups.
A fresh pair on each request is the comparison run.

## Review

### Supersession sweep

| Passages | Trial treatment |
|---|---|
| ADR 0004 C20, C33, O23, O27 and O50 | Scoped retention, refresh, residual and venue above. |
| ADR 0006 decision 1, ADR 0015 Prerequisites and ADR 0016 point 3 | Scoped addition to the call cost, lab state and evidence above. |
| First mount §§2–3, 5.2, 5.6, 5.10–5.11 and 10.5 | Scope, route and file checks, retirement, refresh and evidence. |
| VL/FS §5.6, callbacks §5.1.1, volume incarnation §§5.4 and 5.6 | Route provenance, count and checked retirement. |
| VFS contract §5.4, point 6 | An open uses the mount’s route rules and still checks lookup, crossing and rights. |
| Cache, byte account, memory inventory and indexes | Layout, reservation, peak and scope. |

At acceptance mark ADRs 0004, 0006, 0015 and 0016 partly superseded and add
pointers at the affected decisions. The maintainer approves each run
with the reviewed evidence. Contributors implement the bounded trial and
its tests. Automated checks supply evidence.
