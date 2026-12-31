<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Architecture decisions

An architecture decision record (ADR) is a short document that records one
significant decision: its context, the decision itself, its consequences,
the alternatives considered, and how it was reviewed. ADRs are how IronAFS
decides anything that is hard to change later.

| ADR | Title | Status |
|---|---|---|
| [0001](0001-licence-and-dont-copy.md) | Licence and the don't-copy rule: GPL-3.0-or-later, no code from other AFS implementations | accepted; partly superseded by 0007 (2026-11-30) |
| [0002](0002-ai-use-and-attribution.md) | AI use, commit attribution and working in the open | accepted; partly superseded by 0003 |
| [0003](0003-branch-work-and-ai-disclosure.md) | Branch work and AI disclosure | accepted 2026-11-19 (#10) |
| [0004](0004-architecture.md) | The architecture: core, OS layers, operations, negotiation and formats | accepted 2026-11-20; amended 2026-11-20 (#32), 2026-11-21 (#101, #53) and 2026-11-27 (#213); partly superseded by 0006 (2026-11-21) and by 0007 (N31, point 2) (2026-11-30); amended 2026-12-15 (#394); partly superseded by 0015 (2026-12-25) and by 0016 (2026-12-26, and as amended 2026-12-27, #606); amended 2026-12-28 (#626); amended 2026-12-29 (#632); amended 2026-12-29 (#633); amended 2026-12-29 (#498); amended 2026-12-29 (#240); amended 2026-12-29 (#555); partly superseded by [0019](0019-kept-listings-lab-trial.md) (2026-12-29, #41), for the lab trial alone; amended and partly superseded by [0020](0020-personal-read-only-mount.md) (2026-12-29, #634), for the personal mount alone; partly superseded by [0021](0021-kept-volume-routes-lab-trial.md) (2026-12-30, #41), for the kept-route trial alone; partly superseded by [0022](0022-kept-directory-names.md) (2026-12-31, #41), for the combined trial alone |
| [0005](0005-ironafs-os.md) | `ironafs-os`, the crate for the operating-system calls that need `unsafe` | accepted 2026-11-21 (#101); amended 2026-11-22 (#152; #153); amended 2026-11-24 (#146) and 2026-11-25 (#187); amended 2026-12-05 (#246); partly superseded by 0008 (2026-12-05); partly superseded by [0010](0010-linux-role-id-and-capability-validators.md) (2026-12-14, point 6.5's validator list only); partly superseded by [0011](0011-linux-abi-headers-before-implementation.md) (2026-12-14, #401); amended 2026-12-15 (#394); amended 2026-12-15 (#343); partly superseded by [0017](0017-poll-result-fuzz-target.md) (2026-12-28, point 6.5's validator list only); amended 2026-12-28 (#626); partly superseded by [0018](0018-mount-poll-result-fuzz-target.md) (2026-12-29, point 6.5's validator list only); amended 2026-12-29 (#632); sheets 14–15 amended by [0020](0020-personal-read-only-mount.md) (2026-12-29, #634) |
| [0006](0006-rx-unprotected-packets.md) | Rx: what an unprotected packet may change | accepted 2026-11-21 (#102) |
| [0007](0007-fuse-sources-not-read.md) | The don't-copy rule for FUSE: the kernel's implementation is not read | accepted 2026-11-30 (#279) |
| [0008](0008-os-validator-fuzz-targets.md) | Fuzz targets for the Linux clock, peer credential and filesystem figure validators | accepted 2026-12-05 (#246), with appendix supplements in [0010](0010-linux-role-id-and-capability-validators.md) (accepted 2026-12-14), [0017](0017-poll-result-fuzz-target.md) (accepted 2026-12-28) and [0018](0018-mount-poll-result-fuzz-target.md) (accepted 2026-12-29) |
| [0009](0009-bind-macos-cell-host-guard-to-directory-descriptors.md) | Bind the macOS cell host guard to directory descriptors | accepted 2026-12-08 by the owner (#356) |
| [0010](0010-linux-role-id-and-capability-validators.md) | Fuzz the Linux role ID and capability read-back validators | accepted 2026-12-14 by the owner (#403) |
| [0011](0011-linux-abi-headers-before-implementation.md) | Mirror approved Linux ABI headers before implementation | accepted 2026-12-14 by the owner (#401); partly supersedes [0005](0005-ironafs-os.md), points 2 and 6.7 |
| [0015](0015-callback-admission.md) | When the client answers a fileserver's callbacks | accepted 2026-12-25 by the owner (#492); amended 2026-12-26 (#568) and 2026-12-27 (#590); amended 2026-12-27 (#606), 2026-12-29 (#625) and 2026-12-29 (#66); partly supersedes [0004](0004-architecture.md) (C40, points 1 and 7; N1, point 3; N7, points 1, 3 and 5; O23, what remains), for incoming connections only; amended 2026-12-29 (#41); partly superseded by [0019](0019-kept-listings-lab-trial.md) (2026-12-29, #41), for the lab trial alone; partly superseded by [0021](0021-kept-volume-routes-lab-trial.md) (2026-12-30, #41), for the kept-route trial alone; amended 2026-12-31 (#41); partly superseded by [0022](0022-kept-directory-names.md) (2026-12-31, #41), for the combined trial alone |
| [0016](0016-uncached-mount-listings-and-times.md) | Listings and file times of a mount that keeps nothing | accepted 2026-12-26 (#90): the rules of points 1 and 2 decided by the owner, the rest, point 3 included, in effect with the owner's approval of its merge; partly supersedes [0004](0004-architecture.md) (C20, point 1, and C22, point 7, where nothing may be kept between requests); reads L1, point 2, and C46, point 4, for access and change times; amended 2026-12-27 (#606), with point 3 also partly superseding C11, point 1, for the lab mount's crossing under ADR 0015 only; amended 2026-12-29 (#625), point 3; partly superseded by [0019](0019-kept-listings-lab-trial.md) (2026-12-29, #41), for the lab trial alone; partly superseded by [0021](0021-kept-volume-routes-lab-trial.md) (2026-12-30, #41), for the kept-route trial alone; partly superseded by [0022](0022-kept-directory-names.md) (2026-12-31, #41), for the combined trial alone |
| [0017](0017-poll-result-fuzz-target.md) | Fuzz the Linux poll result validator | accepted 2026-12-28 by the owner (#626); partly supersedes [0005](0005-ironafs-os.md), point 6.5's validator list as extended by 0008 and 0010 |
| [0018](0018-mount-poll-result-fuzz-target.md) | Fuzz the Linux mount wait result validator | accepted 2026-12-29 by the owner (#632); partly supersedes [0005](0005-ironafs-os.md), point 6.5's validator list as extended by 0008, 0010 and 0017 |
| [0019](0019-kept-listings-lab-trial.md) | Kept listings in the anonymous lab trial | accepted 2026-12-29 (#41), in effect with the owner's approval of its merge; partly superseded by [0022](0022-kept-directory-names.md) (2026-12-31, #41), for the combined trial alone |
| [0020](0020-personal-read-only-mount.md) | A personal, read-only Linux mount | accepted 2026-12-29 (#634) |
| [0021](0021-kept-volume-routes-lab-trial.md) | Kept volume routes in the anonymous lab trial | accepted 2026-12-30 (#41), in effect with the owner's approval of its merge; partly superseded by [0022](0022-kept-directory-names.md) (2026-12-31, #41), for the combined trial alone |
| [0022](0022-kept-directory-names.md) | Names from kept directories in one lab build | accepted 2026-12-31 (#41), in effect with the owner's approval of its merge |

## How an ADR is made

1. **A design question** is raised as an issue (the design-question template).
2. **A draft ADR** is written in a pull request, numbered after the last one,
   with status `proposed`.
3. **It is reviewed** by at least one model family that did not write it
   ([docs/workflow.md](../workflow.md) §1 and §2). Each round's findings, and
   how each was handled, are recorded in the ADR's own Review section.
4. **The owner decides.** The status becomes `accepted`, with the date.

## What every ADR contains

Start from [template.md](template.md).

- **Status:** `proposed`, `accepted`, `amended` (with the pull request),
  `partly superseded by NNNN` or `superseded by NNNN`, with dates.
- **Context:** the facts the decision rests on, with sources.
- **Decision:** what is decided, stated so it can be checked. Each numbered
  decision is marked firm or working (below).
- **Consequences:** what changes because of it, and what it costs.
- **Alternatives considered:** each, and why it was not taken.
- **Review:** every review round, with each finding and its disposition.

## Firm and working decisions

Platforms, interfaces and evidence change while IronAFS is built, so most
decisions are expected to move. From ADR 0004 on, each numbered decision is
marked one of two ways:

- **Firm:** a wire or on-disk format, a security invariant, or the
  don't-copy rule (ADRs 0001 and 0007). A firm decision changes only by a
  superseding ADR.
- **Working:** everything else. A working decision names a **"Revisit if"**
  trigger: the evidence that would reopen it, such as a version floor that
  moves, an interface that ships, or a named assumption that fails. It can
  be amended in place (below).

The decisions of ADRs 0001 to 0003 carry no mark and count as firm.

## Changing a decision

An accepted ADR is not rewritten, except by an amendment to a working
decision. Anything else needs a later ADR that supersedes it, and the old
one's status says `superseded by NNNN` (or `partly superseded by NNNN`).

### Amending a working decision

When a working decision's trigger fires, or new evidence contradicts it,
it is amended by a pull request:

- **An issue first.** The evidence is raised as a design issue (the
  design-question template), with each fact labelled
  ([docs/workflow.md](../workflow.md) §3c). A task that finds the
  contradiction stops and points to that issue; it does not work around
  the decision.
- **Same class, same review.** The amendment keeps the ADR's class, its required
  seats and its review tier under [docs/workflow.md](../workflow.md) §2.
  Count as authors those of the amendment and those of the decision. A
  required second reviewer is chosen under "The second seat" there. An amendment to an architecture ADR, or one touching security, is
  reviewed on the strongest row, as the ADR was.
- **The text changes in place.** The decision is rewritten to say what now
  holds, with a new "Revisit if" trigger. The ADR's status line gains
  `amended YYYY-MM-DD (#N)`, and its Review section gains an entry: the
  decision's id, what changed, the evidence, and the review rounds.
- **Limits.** An amendment never changes or weakens a firm decision,
  directly or through a decision a firm one depends on, and never turns a
  working decision into a firm one. Those need a superseding ADR. An
  amendment that would change most of an ADR's decisions is a new ADR.
- **The sweep applies.** The amendment pull request runs the supersession
  sweep below for the changed decision, and lists it in the Review entry.
- **The owner decides,** as for any ADR, when the pull request is merged.

A superseding ADR, or an amendment, comes with a **supersession sweep**:

- search the whole repository for each superseded rule, its key wording and
  the old ADR's number, and update or annotate every hit; then read every
  file that states an old rule in full, since a phrase search misses
  paraphrases;
- check each changed rule separately for each actor it applies to: the
  maintainer's session, contributors and their agents, and bots;
- list the sweep in the new ADR's (or the amended ADR's) Review section, so a
  reviewer can check it.

Small corrections that change no decision, such as fixing a link, are made in
place and noted in that ADR's Review section.
