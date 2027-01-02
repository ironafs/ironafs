<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0022: Names from kept directories in one lab build

Status: accepted (2026-12-31), in effect with the owner's approval of this
record's merge. Raised in issue #41. Class S.

## Context

**ESTIMATED.** The 768-name long listing's 10,080-call mix falls to 5,440
with kept routes. It fetches the parent and the listed directory 775 times
each. Keeping both can remove 1,548 whole fetches and their 1,548 planning
statuses on a cold run. In one closed-lab run on 2026-12-29, the
standard client made 31 calls in 48 ms for the long listing. The cache
state was unverified.
[Call model and evidence](../specs/first-read-only-mount.md#calls-for-kept-names)

## Decision

1. **Working.** Add a combined build of the idle-service lab mount for one
   anonymous reader, one binding and one configured read/write volume.
   Include its ordinary root directory. Use the existing isolated venue,
   synthetic data, fixed peers, cutoff and approval per run. Identify the
   build before mounting. The fixed program is `ironafs-rx-mount-combined`.
   Its serving promise supplier returns None. Revisit if the venue changes
   or the paired trial saves too few calls.
2. **Firm.** A kept route can serve an open, fill, page or LOOKUP. OPENDIR
   still gets its own status. The open and image carry their own proof,
   with any borrowed route identified by exact serial. Every dependency
   must hold, from its own first hand-off through claim. The earliest
   end counts. A later route or observation cannot renew earlier proof.
   Use the [combined route checks and retirement rule](../specs/first-read-only-mount.md#56-where-the-volume-is).
3. **Firm.** Under the reader's current Lookup grant, use a whole checked
   image for an exact name match or absence. A hit gets fresh child
   status. The final drain and claim check both the parent proof and
   the fresh child proof, or the parent proof alone for absence. Use
   [cache §5.6.4](../specs/cache.md#564-kept-name-lookup) for admission,
   proof and fallback.
4. **Working.** Keep at most two images. Reserve fresh room first.
   Use the [cache's admission order](../specs/cache.md#561-state-and-room)
   and leave pinned images in place. Pure state, order and comparisons
   live in `ironafs-cache` for every system. `ironafs-client` asks,
   installs and uses them. The trial limits are mount settings.
   Revisit if image pressure forces too many fresh answers or the measured
   charge exceeds the allowance.
5. **Working.** On a kept page, get kinds for the fitting names using the
   existing request-local kind calls, within the page's proof and time
   bounds. A kind in a status is an observation. No specification
   establishes that it is immutable for a full file identity. The existing
   checks include a refusal when “the reply's file type differs from the
   planned kind”. Keep zero kind bytes. Revisit if the measurement below and a
   reviewed specification establish an eligible immutable kind and a
   reply that proves it for the exact child. [VL/FS §7](../specs/vl-fs-read.md#7-errors-and-failure)

### What it supersedes

On approval, apply these exceptions only in the combined build.

| Line and level | Combined trial |
|---|---|
| [ADR 0021](0021-kept-volume-routes-lab-trial.md) points 1 and 5 (Working, Firm), [ADR 0019](0019-kept-listings-lab-trial.md) point 3 (Working) | Permit combined use and two directories. A kept pair can serve throughout. |
| ADR 0021 point 3 (Firm), handle and pair retirement | On a checked incarnation difference, including T7 or T8, finish all trial handles and end the route pair under first mount §5.6 point 10. |
| [ADR 0004](0004-architecture.md) C20.1–2 (Working), C22.7 (Firm) | Permit anonymous retention and name answers. End kept snapshots on checked evidence under ADR 0019 point 2, with cookies bound to their own snapshot. |
| ADR 0004 C23.2 and C33.6–7 (Working) | Use the fixed lab network, direct owner's network observation and fixed peer. Use the route trial's refresh rule. |
| ADR 0004 C27.1–3, C31 and C32.4 (Working) | Use bounded whole images and slot reclamation, run-wide suspicion and bounded proof without keepalives. |
| ADR 0004 O23, “What remains” (Firm), O27.1/3 and O50.1 (Working) | Add the retained-name residual. Extend the isolated synthetic-data and storage exceptions only to this build. |
| [ADR 0015](0015-callback-admission.md#prerequisites) Prerequisites (Working) and [callbacks §5.1.1](../specs/callbacks.md#511-framing-and-registration) direct-owner exception (local) | Apply the existing retention, evidence and fresh-answer exceptions to the state and gates here. |
| [ADR 0016](0016-uncached-mount-listings-and-times.md#decision) points 1 and 3 (Firm, Working) | Apply the kept-snapshot exceptions and let a borrowed pair count as the request's own location evidence. Extend the closed retained-state list and its allowed uses. |
| [First mount](../specs/first-read-only-mount.md#56-where-the-volume-is) §§2–3, 5.2 point 5, 5.6 points 2–3 and 7, and 5.11 point 6 (Working and local as marked) | Allow retained route selection, its hand-off and claim evidence, and bounded directory answers. |
| First mount §5.2 point 7 (Firm, C16.2–3 and C22.6), §5.5 point 2 (local), and §5.9 (Firm, ADR 0016 point 1, and local as marked) | Apply the combined claim, fresh retry and request-local kind rules. |
| First mount §5.6 points 4–5 (Firm, C13.1 and ADR 0016 point 1), including point 5's “Other handles and the node are not touched” (Firm as marked there) | A borrowed pair supplies the open values and comparison. Use the listing trial's mount-wide retirement. The node stays and C24.3 still protects other contexts and the pool. |
| [VL/FS](../specs/vl-fs-read.md#56-states-and-ordering) §5.1.4 point 4 (local) and §5.6 point 3 (Working under C20.1) | Allow the qualified pair under first mount §5.6, including for the root's volume id. |
| [Volume incarnation §5.4 point 1](../specs/volume-incarnation.md#54-decoding-comparing-an-observation) (local) | Carry the borrowed entry evidence and retirement rules of first mount §5.6. |

ADR 0019 point 1 still governs pages and pins.

### Gates

1. Apply C6.3 to every section used and its dependencies. Show ADR 0019
   gates 1, 3 and 4 and ADR 0021 gates 1–3 on the exact combined
   revision, with the [combined acceptance cases](../specs/first-read-only-mount.md#kept-directory-names).
   Cover every borrowed proof at both drains, blocked first sends,
   settlement and stop. Name the actual loss source and network observer.
2. **Promise.** Until the evidence below is reviewed, no wire WT3 decoder
   or public way to mint a qualified promise may merge. A combined run
   may retain no directory grant, open proof, image or pin and serve no
   kept page or name answer. Pure model work and the separate route-only
   trial can proceed.

   CB3’s read/write samples fit spans of 1,802 to 14,524 s. The trial
   uses only spans. From first send, take the shorter of the span and
   30 boot seconds.
   On two server releases record all three promise words from anonymous
   status and whole-directory replies for two directories and a child,
   with server and boot times. Show the client is told of a change made
   more than 30 boot seconds after the last granting call was sent,
   without renewal. Run a no-step control and repeat after the server
   wall clock jumps forward past the promise’s stated end. Change each
   watched object and the parent’s access list separately. Repeat with
   a volume release. Record the break tuples and whether each promise
   covers the object, other objects or the volume.

   Qualify only the evidenced forms and word range. An out-of-range word
   retains nothing. If a forward jump makes the server forget promises,
   the reviewed result records that residual or closes the trial.
   Show checked boot conversion and refusal at equality at local claim.
   Measure backward steps, exact expiry and clock-time words before
   relying on promises for longer.
   The [2026-12-31 promise measurement](../reviews/2026-12-31-41-promise-measurement.md)
   records the two-release observations and what gate 2 still asks of the code.
   [Callbacks Q1](../specs/callbacks.md#13-open-questions) · [Wire-time Q1](../specs/wire-time.md#13-open-questions)

### Trial measurement

Use ADR 0021's paired runs on Debian 13, Ubuntu 24.04 and Ubuntu 26.04.
Trace fills, hits, absence, kind batches, retries and the proof that ends
first. Time the workload and record request mix, logical calls, peak and
settled charges and anonymous RSS. Run cold and repeat before the bound
and across expiry. Record utility versions, including Ubuntu 26.04's
`ls`. For kind qualification, compare checked single statuses and full
identities before and after rename, same-name file/directory replacement,
an execute-bit change on a link, and volume restore or recreation on both
server releases. Include two names for one identity. Record vnode,
uniquifier, incarnation, wire kind and presented kind. A stable sample
alone supplies no immutability rule. Measure `ls` with known and unknown
kinds and record the extra LOOKUP and STATX traffic.

## Consequences

All the prices of the earlier trials apply. An unseen rename, create,
removal or permission change can leave an old name or false absence
visible until the earliest proof end, at most 30 boot seconds from first
send. A forged answer can repeat that window. A live child status can
describe the object the old name used to identify. A late fill may have
only a fraction of a second left on its route. A checked change can end
every handle even if only an uninterpreted location word changed. Pins
can force fresh work for a third directory or for a directory whose
pinned image lacks the grant the request needs. Fresh kinds spend up to one
call per group of 32 fitting names, and omitted kinds can make the utility
ask for each name. [Call prices and remaining steps](../specs/first-read-only-mount.md#calls-for-kept-names)

Kernel cache lifetimes stay zero, including for absence. Kept attributes,
kernel name and
attribute caching, and status batches for operation answers each need
their own decision. The existing optional batches supply page hints.

## Alternatives considered

- Fresh parent proof on every LOOKUP costs two extra calls per kept
  positive or negative hit on a live route.
- Keep only positive answers. Each absent-name hit then costs two parent
  calls with a live route, four when a fresh route is also needed.
- Keep a fresh route for every open and fill. Each such qualification
  costs two location calls and can see moves earlier.

## Review

See the [review record](../reviews/2026-12-31-41-kept-names.md).

### Supersession sweep

| Passages | Supersession sweep |
|---|---|
| ADRs 0004, 0015, 0016, 0019 and 0021 | The affected passages and the ADR index point to the exceptions above. |
| Cache §§2, 5, first mount §§2, 5, 10.5, byte account §5 | Mode, selection, whole comparison, claims, retirement, room and evidence. |
| Callbacks §5.1.1 and Q1, wire-time WT3, incarnation §§5.1.2, 5.4 and 5.6, VL/FS §§5.6–5.7, VFS contract §5 | Review the applicable promise and record key, route exception, operation grants and unchanged layer contract. |

The maintainer approves runs. Contributors implement the trial and its
tests. Automated checks supply evidence.
