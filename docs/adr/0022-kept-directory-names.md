<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0022: Names from kept directories in one lab build

Status: proposed (2026-12-31). Raised in issue #41. Class S.

## Context

**COUNTED.** The 768-name long listing's 10,080-call mix falls to 5,440
with kept routes. It fetches the parent and the listed directory 775 times
each. Keeping both can remove 1,548 whole fetches and their 1,548 planning
statuses on a cold run. The project aims for similar time and call counts
to the standard client. The brief gives about 31 calls for its long listing.
[Call model and evidence](../specs/first-read-only-mount.md#calls-for-kept-names)

## Decision

1. **Working.** Add a combined build of the idle-service lab mount for one
   anonymous reader, one binding and one configured read/write volume.
   Include its ordinary root directory. Use the existing isolated venue,
   synthetic data, fixed peers, cutoff and approval per run. Identify the
   build before mounting. Revisit if the venue changes or the paired trial
   saves too few calls.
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
| [ADR 0021](0021-kept-volume-routes-lab-trial.md) point 5 (Firm) and [ADR 0019](0019-kept-listings-lab-trial.md) points 1 and 3 (Firm, Working) | Permit combined use and two directories. An unusable kept pin needs a fresh whole fetch before serving the page. A live route may choose its server. |
| ADR 0021 point 3 (Firm), handle difference | Use ADR 0019's mount-wide retirement on checked incarnation difference. A pair barred by that comparison cannot route or be admitted in this build. |
| [Callbacks §5.1.1](../specs/callbacks.md#511-framing-and-registration), direct-owner exception | Extend its coverage to the combined build after the same proof and loss checks on that revision. |
| [ADR 0016](0016-uncached-mount-listings-and-times.md) points 1 and 3 (Firm, Working), and [ADR 0015](0015-callback-admission.md#prerequisites) Prerequisites (Working) | Extend the trials' bounded retention and request evidence to combined proofs and kept name answers. |
| [ADR 0004](0004-architecture.md) C20.1–2, C27.1–3, C31, C32.4, C33.6–7, O27.1/3 and O50.1 (Working), and O23 (Firm) | Extend the earlier trial exceptions to this build. Add the name-answer residual below. |

### Gates

1. Apply C6.3 to every section used and its dependencies. Show ADR 0019
   gates 1, 3 and 4 and ADR 0021 gates 1–3 on the exact combined
   revision, with the [combined acceptance cases](../specs/first-read-only-mount.md#kept-directory-names).
   Cover every borrowed proof at both drains, blocked first sends,
   settlement and stop. Name the actual loss source and network observer.
2. **Promise.** Until the promise part of callbacks Q1 and wire-time
   WT3 is reviewed for anonymous directory status and whole directory
   replies, no combined run may retain a directory grant, open proof,
   image or pin, or serve any kept page or name answer. Pure model work
   with qualified inputs and the separate route-only trial can proceed.
   On two server releases, capture the three promise words from matched
   planning, open and whole-fetch replies for two directories and a child.
   Use calls at known intervals with a controlled server wall-clock step
   in each direction and a separate no-step control. Record boot elapsed
   time and server time. Distinguish remaining span from absolute expiry,
   and qualify the forms of w0 and w2. Change each watched object and the
   parent ACL separately, and repeat with a volume release. Record the
   addressed break tuples and whether each promise covers the object,
   other objects or the volume. In separate runs make the change just
   before, at and after the proposed expiry, with no intervening renewal.
   For a timestamp, test known clock values on both sides of the signed
   boundary where the venue permits. Qualify only the evidenced range and
   forms. Show the checked boot conversion, refusal of zero, negative and
   unqualified lifetimes, and expiry at equality at local claim.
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

| Passages | Supersession sweep |
|---|---|
| ADRs 0004, 0015, 0016, 0019 and 0021 | Apply the exceptions above. At acceptance add the pointers and mark the superseded passages in the ADR index. |
| Cache §§2, 5, first mount §§2, 5, 10.5, byte account §5 | Mode, selection, whole comparison, claims, retirement, room and evidence. |
| Callbacks §5.1.1 and Q1, wire-time WT3, incarnation §§5.1.2 and 5.6, VL/FS §§5.6–5.7, VFS contract §5 | Review the applicable promise and record key, route exception, operation grants and unchanged layer contract. |

Independent review pending.
