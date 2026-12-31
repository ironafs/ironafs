<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0019: Kept listings in the anonymous lab trial

Status: accepted (2026-12-29), in effect with the owner's approval of this
record's merge. Raised in issue #41. Class S. ADR 0018 is accepted.
Number 0020 is reserved for #634.
Partly superseded by [ADR 0022](0022-kept-directory-names.md),
2026-12-31 (#41), for the combined trial alone, as its “What it supersedes”
states.

## Context

- **DECISION.** ADR 0016 point 1 requires a fresh whole directory for every
  page in the mount that keeps nothing. ADR 0004 C32 point 2 bounds reuse
  without raised callback trust.
- **OBSERVED.** The [first mount's model fixture](../specs/first-read-only-mount.md#121-observed-behaviour)
  made 31 calls for one plain listing of 768 names. The trial tests how
  many calls can be saved by keeping the first accepted page's image.

## Decision

1. **Firm.** In the isolated lab trial, an accepted Start chooses a fresh
   or kept enumeration. A kept snapshot pins one checked directory image.
   Each page, including EOF, needs current listing authority and the
   [mount's last check](../specs/first-read-only-mount.md#52-one-request-from-the-device-to-the-device).
   After loss of retained proof a fresh, authorised whole fetch may serve
   that page on matching incarnation, version, extent and bytes. The
   release and cookie rules still apply.
2. **Firm.** Compare every authorised whole fetch with every comparable
   image still held, including defeated and expired images, as
   [cache §5.6.2](../specs/cache.md#562-evidence-and-comparison) specifies.
   For a checked incarnation change apply the single retirement rule in
   [first mount §5.6 point 5](../specs/first-read-only-mount.md#56-where-the-volume-is).
   A lower version outside wide suspicion drops that directory's images
   and ends its kept snapshots. A higher revalidation version ends that
   snapshot. Ended snapshots give `Stale`.
3. **Working.** The trial never runs on the silent owner. It uses the
   idle-service owner already authorised by ADR 0015, with one in-process
   binding, one anonymous context and one read/write volume in the
   isolated lab. Keep the [trial location record](../specs/first-read-only-mount.md#56-where-the-volume-is)
   and one ordinary directory with the retained proof in the
   [cache specification](../specs/cache.md). Charge this state to the
   client's single byte account. Bound reuse to 30 boot seconds
   from first send. Each open and server route selection is fresh. Kernel
   cache lifetimes are zero. Revisit if: paired trials show
   stale answers beyond this bound or too few useful repeats, or a
   different kept state or network scope is needed.
4. **Working.** The trial adds retained state to the lab mount's
   [Prerequisites](0015-callback-admission.md#prerequisites). For Q28
   apply the [trial's direct-owner gate](../specs/callbacks.md#511-framing-and-registration).
   Use the existing venue, cutoff and approval of each run. Revisit if:
   a retained answer crosses proof that the owner recorded as defeated,
   the evidence no longer covers the running revision, or the idle
   service cannot meet row 2.

[ADR 0022](0022-kept-directory-names.md#what-it-supersedes)
sets the combined trial’s exceptions to point 3.

### What it supersedes

These exceptions take effect on approval, for the lab trial alone.
Every other line stands. ADR 0016 point 1 still requires each handle's
own incarnation check. It sets no limit on which handles may end.

| Line and level | Trial exception |
|---|---|
| [ADR 0004](0004-architecture.md) C20, points 1 and 2 (Working) | Allow bounded anonymous images and proof and a page from them. |
| ADR 0004 C22, point 7 (Firm) | A kept snapshot can end on checked evidence under point 2. Its cookie still names that snapshot. |
| ADR 0004 C23, point 2 (Working) | The network observer is the lab owner's existing observation of local address or route changes. |
| ADR 0004 C27, points 1–3 (Working) | Use whole images, an in-memory index and the trial's slot reclamation in place of the disk chunk store's rules. |
| ADR 0004 C31, table rows on breaks, resets and overload (Working) | For the trial's retained proof use the run-wide effects already specified for the idle owner. |
| ADR 0004 C32, point 4 (Working) | Use bounded proof without keepalives. |
| ADR 0004 O23, “What remains” for network attackers and hostile fileservers (Firm) | State the extra residual for unauthenticated trial proof in Consequences. The threat scope and defences stand. |
| ADR 0004 O27, points 1 and 3 (Working), OS storage protection | Allow retention of synthetic data without qualifying paging, hibernation and dump protection on the lab machine. |
| ADR 0004 O50, point 1 (Working), fresh anonymous acceptance line | Add this isolated kept-listing trial. |
| [ADR 0016](0016-uncached-mount-listings-and-times.md#decision), point 1 (Firm), snapshot contents, fresh pages, Start comparison, failed-Start snapshot preservation and kept-contents lines | Permit the pinned image, compare checked whole fetches even at Start, and apply the trial endings. |
| ADR 0016, point 3 (Working), closed handle-contents list, current-rights freshness, lifetime and purpose | Add the trial location record, the open's retained proof and the bounded images and grants, including beyond the filling handle. |
| [First mount §5.6 point 5](../specs/first-read-only-mount.md#56-where-the-volume-is), “Other handles and the node are not touched” (Firm as marked there) | Finish all handles of this mount on a checked difference. The node stays. |
| ADR 0015, Prerequisites (Working), lab retention limit, evidence waiver, fresh-answer residual and revisit trigger | Add only the trial's retained state and the evidence and residual below. Idle service follows the existing permission. |

### Gates

1. **Direct owner.** On the running revision show that both the open and
   image proofs hold from their separate 527 hand-offs through installation
   and claim, including a blocked first send and every row of the mount's
   last check. Show that a recorded change before claim defeats retained
   proof. Show the direct part of Q28 under callbacks §5.1.1, plus ADR 0015
   rows 1, 1a and 2 with retained entries, reusable grants, last drain,
   settlement and stop included. Repeat the applicable first mount
   cases F92 to F97 with retained state. Waive only suppliers absent
   from that revision.
2. **Promise.** Qualify the anonymous directory promise forms, object
   scope and expiry conversion under [callbacks Q1](../specs/callbacks.md#13-open-questions).
   Show expiry at claim and that zero, negative and unqualified lifetimes
   retain nothing. The combined trial uses
   [ADR 0022 gate 2](0022-kept-directory-names.md#gates).
3. **Retry.** Show the [first mount §5.5 retry and claim rule](../specs/first-read-only-mount.md#55-what-the-driver-must-offer),
   including refusal before claim, a stop during fresh work and a
   fence refusal first found at the last check.
4. **Byte account.** Before retention, show the trial fits the
   [process byte account](../specs/process-byte-account.md), including
   both copies during growth, room for fresh work and startup safety
   storage. Show refusal and cleanup under pressure, and measure peak
   charged capacity and anonymous memory as in its §5.

C6.3's directory, incarnation and callback specification gate still
applies. Measure paired cold and repeated listings, calls and memory.
Reusing locations to choose a server needs its own ADR.

## Consequences

- An unseen change can leave retained names or rights usable until their
  first-send bound at claim. A forged anonymous reply can affect later
  pages within that bound, in this context, and another forgery can
  repeat it. Equal evidence can hide replacement. Identify the retained
  anonymous mode before mounting.
- A write claimed in time can finish later. Unrelated breaks and observed
  loss can force fresh work or stop a listing. Revalidation costs four
  base calls per page.
- After a fileserver call ends without an answer or by an abort, a local
  kept page can still be served within its bound if its proof passes
  the last check.
- One checked incarnation difference in an unauthenticated reply ends
  every trial handle, including open files, and gives the finder `Stale`.
- A changed location word can end all trial handles and kept listings
  even when the change has no meaning for the volume.
- Synthetic bytes can reach swap, a hibernation image or a dump. The
  trial keeps no disk cache or journal. Capacity can force a fresh Start.
- Without keepalives another writer may wait, as ADR 0015 row 7 records.

[ADR 0022](0022-kept-directory-names.md#decision) covers LOOKUP from a kept image in
the combined trial.

## Alternatives considered

A fresh fetch on every page avoids reliance on retained proof and forgoes
the saved calls. Serving after a differing refetch would use old contents
after checked evidence of change.

## Review

### Supersession sweep

| Passages | Trial treatment |
|---|---|
| ADR 0004 overview, C20, C22, C23, C27, C31, C32, O23, O27 and O50 | Retention, snapshot life, route observation, slots, callback effects, keepalives, threat residual, storage protection and venue point here. |
| ADR 0015 Prerequisites and ADR 0016 points 1 and 3 | Bound the additional state, fresh-answer residual, evidence and snapshot exceptions. |
| Callbacks §5.1.1 and the single-threaded mount, Rx Q28, seams §5.4 | The narrower reuse gate and publication check are scoped to the direct lab owner. |
| First mount §§2–3, 5.1–5.2, 5.5–5.11 and VL/FS §5.7 | The kept answer, the last check, checked changes, grant decisions and venue follow the trial rules. |
| First mount §5.6 point 5, “Other handles and the node are not touched” (Firm as marked there) | The trial replaces this limit within its one context. C24.3 still protects other contexts and the pool. |
| Volume incarnation §§5.4, 5.6 and 7 | Point to the trial record and the finder's `Stale` result. |
| ADR and specification indexes, cache specification | Index the proposed decision and scope. |

At acceptance mark ADRs 0004 and 0016 partly superseded by 0019.
Mark ADR 0015 amended and partly superseded, record the amendment
review, and update the index entries. The maintainer
checks gates and approves each run. Contributors implement and test
those rules. Automated checks supply evidence.
