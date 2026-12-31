<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0021: Kept volume routes in the anonymous lab trial

Status: accepted (2026-12-30), in effect with the owner's approval of this
record's merge. Raised in issue #41. Class S.
Partly superseded by [ADR 0022](0022-kept-directory-names.md),
2026-12-31 (#41), for the combined trial alone, as its “What it supersedes”
states.

## Context

With fresh routes, a server-backed request asks for the volume entry (527)
and the site's address (533). These are 4,642 of 10,080 calls in a [long listing of 768 files](../specs/first-read-only-mount.md#kept-volume-routes).
Routing needs no file server promise. File replies still need their checks.

## Decision

1. **Working.** Allow a separate trial on the idle-service lab mount, for
   one anonymous reader and binding, synthetic data and one or two named
   read/write volumes in the same cell on the one permitted file server.
   Use the existing venue, endpoints, cutoff and approval of each run.
   Identify the mode before mounting. Ordinary use needs its own approval.
   Revisit if: the venue or the reader changes, or the paired run saves
   too few calls.
2. **Firm.** Keep one qualified 527 and 533 pair per name. Each pair keeps
   both first-send stamps. Its age limit is 30 boot seconds from the first
   send of 527. Equality expires it. A hit never renews it. An earlier-sent
   answer never displaces a later-sent one. Once a request borrows a pair,
   all later calls and proofs end by the earliest borrowed route end. The
   [mount's route rules](../specs/first-read-only-mount.md#56-where-the-volume-is)
   give the checks at selection, hand-off, use and claim.
3. **Firm.** An identity refusal under first mount §5.6 point 2 or 5 bars
   admission. Stop before 533, and before site refusal when the entry
   alone decides. A handle whose open values differ gets `Stale` and ends
   with its cookies. A valid borrowed pair stays. File failures give no
   location evidence or refresh. A matched abort keeps its link and pair.
   A lost call or malformed reply retires the file link under §5.10 point 2
   and ends both pairs.
4. **Working.** Charge exactly 240 bytes per kept pair, at most two, to
   the process byte account. Reserve fresh work first. Serve fresh and
   keep nothing from an admission that lacks room. Under ADR 0004 C3 point 2
   and C4 points 1, 2 and 4, keep the pair's pure state in
   [`ironafs-cache`](../specs/cache.md#55a-kept-volume-routes).
   `ironafs-client` asks, installs and uses it. The one or two names,
   anonymous reader and one peer are mount settings. No layer crate
   depends on either. Revisit if: the charged layout or measured peak fails
   the account's limits.
5. **Firm.** ADR 0019 requires fresh opens and server route selection
   throughout its trial. Use separate builds for the two trials. A later
   ADR must decide route selection and how open and image proof end in a
   combined build, including at claim.

[ADR 0022](0022-kept-directory-names.md#what-it-supersedes)
sets the combined trial’s exceptions to points 1, 3 and 5.

### What it supersedes

These exceptions take effect on approval, for this trial alone.

| Line and level | Trial exception |
|---|---|
| [ADR 0004](0004-architecture.md) C20 points 1–2 (Working) | Allow reuse of the anonymous route pair. |
| ADR 0004 C33 point 6 (Working) | Use the fixed lab network and the owner's observation of local address or route changes. See Consequences for unseen changes. |
| ADR 0004 C33 point 7 (Working) | Use the fixed peer. The trial omits immediate refresh on “moved” or “offline” and keeps the mount's file repeat rules. |
| ADR 0004 O23, “What remains” for network attackers and hostile file servers (Firm) | Add the route residual below. Its threat scope and defences apply. |
| ADR 0004 O27 points 1 and 3 and O50 point 1 (Working) | Extend the isolated synthetic-data retention and lab venue to the route pair. |
| [ADR 0015](0015-callback-admission.md#prerequisites), Prerequisites (Working) | Except the route pair from the retention and crossing-freshness lines. Apply the gate to it and add the residual below to the fresh-answer condition. |
| [ADR 0016](0016-uncached-mount-listings-and-times.md#decision) point 1 (Firm), “its own evidence” | A borrowed pair counts as the request's evidence. While one pair serves open and use, the comparison shows nothing new. |
| ADR 0016 point 3 (Working), closed state and “Kept location evidence chooses no server” | A kept pair can choose a server. A handle's open evidence only compares. |
| [First mount](../specs/first-read-only-mount.md#56-where-the-volume-is) §§2–3, 5.2 point 5, 5.6 points 2–3 and 5.11 point 6 (Working and local rules as marked) | Allow retained route selection. |
| First mount §5.6 points 4–5 (Firm, C13.1 and ADR 0016 point 1) and 7 (OWN) | A borrowed pair supplies the open values, the later comparison and the address for the last check. |
| [VL/FS](../specs/vl-fs-read.md#56-states-and-ordering) §5.1.4 point 4 (OWN, local) and §5.6 point 3, null replies stay in the requesting operation (Working, C20.1) | Allow the resolved route pair under first mount §5.6, including for the root's volume id. |

### Gates

1. Apply C6 point 3 to the sections used and their dependencies. Show the
   first mount §10.5 VR cases. Every plant must fail its named assertion
   with the older checks still in place.
   Only the [detached allocation probe](../reviews/2026-12-30-66-mount-fixed-storage.md#known-limits)
   outside the tree catches “allocate in cleanup”.
2. Show ADR 0015 rows 1, 1a and 2 on the exact running revision, including
   the route, any dependent work, final drain, settlement and stop. Name
   the revision's loss source and network observer. Use the direct-owner
   evidence for the fixed lab network under Rx Q28. Obtain the owner's
   approval of each run.
3. Before any lab run, show live byte bounds, pressure fallback and
   teardown under [byte account §5](../specs/process-byte-account.md#5-sizing-and-proof)
   and VR9.

### Trial measurement

With gates passed and runs approved, use first mount §10.5 to measure cold
and repeat calls by procedure, time, peak and settled charge and anonymous
memory with and without kept routes. Count `Stale` due only to route expiry.
On the same isolated lab machine and synthetic volume on Debian 13,
Ubuntu 24.04 and Ubuntu 26.04, compare cold and repeat calls and time with
the stock OpenAFS client in anonymous mode. Record its version, cache state
and the utility versions, including the different `ls` on Ubuntu 26.04.
Account for differences from the call model and for extra calls or time,
including fresh directory, status and repeated file reads. Apply point 1
if the paired run saves too few calls. This trial reports the remaining
gap, and after the later steps the project judges whether its client runs
without much extra time or many extra calls.

## Consequences

A move or replacement can leave the old server answering for up to 30 boot
seconds from first send, with old names, status, access or open decisions,
or bytes. After a move, requests can fail for up to 30 seconds even if a
fresh ask would find the new place. A request still running when its
borrowed route ends gives `Stale` even if nothing changed.
A forged route can last 30 seconds and a new forgery can repeat it within
the allowlist. An unseen network change can leave answers on the old
route or cause a failure. Fresh replies can also be wrong. Synthetic bytes
can reach paging or a dump. The trial has no disk cache. A claim made in
time can finish later.

Before any use outside the trial, decide how the client learns of a move
sooner. [ADR 0022](0022-kept-directory-names.md#decision) covers kept LOOKUP in
the combined trial.

## Alternatives considered

Keeping just 527 leaves one location call per request. A shorter bound
cuts staleness and saves fewer calls. Ask fresh in the comparison run.

## Review

### Supersession sweep

| Passages | Trial treatment |
|---|---|
| ADR 0004 C20, C33, O23, O27 and O50 | Retention, network observation, move handling, residual and venue. |
| ADR 0015 Prerequisites, ADR 0016 points 1 and 3 | Lab state, evidence and what a handle compares against. |
| First mount §§1–3, 5.1–5.2, 5.6, 5.8–5.11, 6, 8–9, 10.5 and 11 | Scope, route and file checks, time for kinds, staging, retirement, the forged-route residual and evidence. |
| VL/FS §§5.1.4 and 5.6, callbacks §5.1.1, volume incarnation §§5.4, 5.6 and 13 | Root id, route proof, count and ordinary handle retirement. |
| VFS contract §5.4, point 6 | An open uses the mount’s route rules and still checks lookup, crossing and rights. |
| Cache, byte account, memory inventory and indexes | Layout, reservation, peak and scope. |

ADRs 0004, 0015 and 0016 point to the trial exceptions. The maintainer
approves runs. Contributors implement the trial and its tests. Automated
checks supply evidence.
