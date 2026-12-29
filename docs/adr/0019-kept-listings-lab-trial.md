<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0019: Kept listings in the anonymous lab trial

Status: proposed. Class S.

## Context

ADR 0016 requires a fresh whole directory for every page in a mount that
keeps nothing. The [cache specification](../specs/cache.md) gives the
bounds and the call model for a trial that keeps directory pages.
[Volume incarnation](../specs/volume-incarnation.md#56-states-and-ordering)
defines the evidence that a volume has changed, including different
bytes with a repeated version.

## Decision

1. **Firm.** In the approved lab trial, an accepted Start fixes its
   enumeration as fresh or kept. A kept snapshot pins a checked image
   of one ordinary directory. Every page, including EOF, needs the
   handle's open right and a current listing grant. If retained proof
   fails, require a fresh, authorised whole fetch with matching
   incarnation, version, extent and bytes for that page. Compare every
   authorised whole fetch with every comparable image still held,
   including expired and defeated images. The open's incarnation check
   and the cookie's binding to its own snapshot still apply.
2. **Firm.** Apply the [cache evidence rules](../specs/cache.md#3-evidence-and-comparisons)
   in the observing context before answering. A checked location
   difference ends the volume's kept snapshots and drops its images.
   Apply the first mount's own open comparison as well. A lower version
   outside wide suspicion ends the directory's kept snapshots and drops
   its images. T7 or T8 ends all the volume's handles and snapshots and
   drops its images. A higher revalidation version ends that snapshot.
   An ended handle or snapshot gives `Stale`. A caller operation may
   use its own checked evidence if it still qualifies.
3. **Working.** The trial keeps one directory in client memory, with
   no kernel caching, on one direct binding to one read/write volume.
   The reader is anonymous and the data synthetic. Each open is fresh.
   Limit each reused observation to 30 boot seconds from its own first
   send and to its earlier expiry. Kept state reserves capacity from
   the client's single byte account. A local page uses matched location
   proof. Every request to a server still qualifies its location afresh.
   Use the current [single-threaded mount rules](../specs/callbacks.md#the-single-threaded-mount)
   and their observed network changes. Send no keepalives. Revisit if:
   the paired trials show stale answers beyond the bound or too few
   useful repeats, or a different kept state or network scope is needed.
4. **Working.** On approval, ADR 0015's lab mount paragraph may cover
   idle service and the state in point 3. Its evidence for rows 1, 1a
   and 2 covers retained images and grants, the idle interval, the
   direct owner's part of Rx Q28, the last check, settlement and every
   stop on the exact revision. A supplier waiver covers only what that
   revision lacks. Qualify promise scope and expiry under
   [callbacks Q1](../specs/callbacks.md#13-open-questions). The isolated
   venue, cutoff and separate approval of each run still apply. Revisit
   if: the evidence no longer covers the revision or the idle service
   cannot meet row 2.

### What it supersedes

These changes take effect only on approval and only for the trial.
Every other line stands.

| Line and level | Trial exception |
|---|---|
| [ADR 0004](0004-architecture.md) C20, points 1 and 2 (Working) | Permit the bounded anonymous images and page proof under point 3. |
| ADR 0004 C22, point 7 (Firm) | A checked change can end a kept snapshot before handle release under point 2. A cookie still names its own snapshot. |
| ADR 0004 C23, point 2 (Working) | Fence retained proof on changes of local addresses or routes that the lab owner observes. A network watch is a separate gate for wider use. |
| ADR 0004 C27, points 1 to 3 (Working) | The trial keeps whole images and their proof in bounded memory slots, with the cache specification's reclamation rule. The disk chunk layout, index and eviction policy apply to the store they describe. |
| ADR 0004 C32, point 4 (Working) | The trial keeps bounded proof without sending keepalives or earning raised trust. |
| ADR 0004 O27, point 1 (Working) | The site requirement for OS storage encryption has an exception for paging, hibernation and dumps of synthetic trial data. |
| ADR 0004 O27, point 3 (Working) | Allow bounded memory-backed retention without qualifying paging, hibernation and dump protection in this isolated trial. |
| ADR 0004 O50, point 1 (Working), fresh anonymous acceptance line | Permit this isolated lab trial. Ordinary anonymous acceptance stays fresh. |
| [ADR 0016](0016-uncached-mount-listings-and-times.md#decision), point 1 (Firm), fresh-page, fresh-Start comparison and kept-contents lines | Points 1 and 2 above allow kept pages, compare checked whole fetches against held images even at Start, and define when the trial ends a kept snapshot. |
| ADR 0016, point 3 (Working), fresh current rights, node-or-handle lifetime and purpose of retained state | Permit the one directory's retained page proof and images, including beyond their filling handle, under point 3 above. |
| [ADR 0015](0015-callback-admission.md#prerequisites), Prerequisites (Working), lab mount paragraph and its revisit trigger | Permit the approved trial's idle service and bounded retention, with the evidence and scope in point 4. |

### Gates

Review retained-proof checks, the direct-driver retry and the byte
account before the trial runs. Reuse requires the reviewed incarnation,
directory and callback specifications. Combining kept directory pages
with locations that choose a server needs its own ADR.

## Consequences

- Unseen changes to contents, rights, volume or route can leave proof
  usable for up to 30 boot seconds from its first send at claim. A
  submitted write may finish later. A forged answer can be renewed by
  another forgery. Equal evidence can hide a replacement.
- Unrelated breaks and lost receive continuity can force refetch or
  prevent an answer. Revalidation takes four base calls per page.
  Without keepalives, another writer may wait for this client.
- Synthetic data held in memory can reach swap, a hibernation image
  or a dump. The trial writes no cache or journal.
- Kept listings save calls within the measured page stream. The
  account and caps can force a fresh Start.

## Alternatives considered

Fetching every page removes the time window for reused proof and
forgoes those saved calls. Keeping a listing after a differing refetch
would serve bytes after checked evidence of replacement.

## Review

### Supersession sweep

- The ADR index and the affected architecture lines and lab ADRs point to
  this proposal. Their accepted text still governs pending approval.
- The first mount and VFS listing sections point to the trial's page and
  settlement rules. The incarnation specification applies the full
  configuration generation and retires authority before notification.
- The size account, route reuse, the direct owner's service and the
  wider binding delivery rules have their own gates.

The maintainer records approval and verifies the revision and evidence
for each run. Contributors implement within the trial's bounds. Automated
checks supply evidence for review. Review is pending.
