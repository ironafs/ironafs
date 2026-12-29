<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0017: Fuzz the Linux poll result validator

Status: accepted 2026-12-28 by the owner (#626). Class S. The owner
accepts this ADR by approving its merge.
Partly supersedes [ADR 0005](0005-ironafs-os.md), point 6.5's Firm
validator list as extended by
[ADR 0008](0008-os-validator-fuzz-targets.md) and
[ADR 0010](0010-linux-role-id-and-capability-validators.md).
[ADR 0018](0018-mount-poll-result-fuzz-target.md) (accepted 2026-12-29)
adds the mount wait validator (`linux-poll-mount`) to ADR 0005's list.

## Context

- **INSPECTED.** ADR 0005, point 6.5 (Firm under point 7.3) requires
  every validator of data a foreign call wrote to be a safe function
  over owned input with a top-level fuzz target over an owned fixture.
  ADRs 0008 and 0010 extended that list for the clock, peer-credential,
  `statvfs`, role-ID and capability validators.
- **Why `none` was wrong for row 30 (`linux-poll-read`).** `poll(2)`
  writes `revents` into caller memory (`struct pollfd`). Row 30's
  classifier checks `(status, revents)` and translates invalid or
  inconsistent pairs, including `0` with nonzero `revents` and
  unknown-only masks. That is an owned foreign-result validator under
  point 6.5, matching sheet 23's `revents` validator. A single
  descriptor narrows the fixture width; it does not turn a
  kernel-written output field into an ordinary scalar return code or
  exempt it as `none`.
- **Staged scope.** Row 30 is approved-only in this change (ADR 0011).
  No site code and no `fuzz/decoders.tsv` entry are added before
  implementation.

## Decision

1. **Firm.** Extend only ADR 0005, point 6.5's list of validators that
   require a fuzz target (as extended by ADRs 0008 and 0010) by adding
   row 30's result validator, `poll_read::checked(status: i32, revents: i16)`,
   for `linux-poll-read`. Retain every validator already in ADR 0005
   point 6.5, ADR 0008 and ADR 0010 unchanged.

   **Wrapper and validator boundary.** On `-1`, the wrapper reads
   `io::Error::last_os_error()` immediately on the calling thread and
   classifies `EINTR` as `Interrupted` and any other errno as `Failed`;
   deterministic unit and Miri stand-in tests cover that boundary. For
   every non-`-1` return, the wrapper passes `(status, revents)` by
   value to safe `poll_read::checked(status: i32, revents: i16)`:
   - `0` with `revents == 0` -> `TimedOut`;
   - `1` with `POLLIN` set -> `Readable`, whatever else is set;
   - `1` with `POLLIN` clear and `POLLERR`, `POLLHUP` or `POLLNVAL` set
     -> `Socket(PollFlags)`;
   - every other `(status, revents)` pair -> `Unexpected`.

   **Owned fixture and D9 bound.** One fuzz target,
   `ironafs-os_poll_read`, with bound `fixed_width 6`: little-endian
   `status: i32` (bytes 0..4) followed by `revents: i16` (bytes 4..6).
   No bytes for pointers, padding, descriptor or errno.

## Consequences

- **What this adds:** the fuzz requirement for `linux-poll-read`'s
  owned `(status, revents)` validator (`ironafs-os_poll_read`,
  `fixed_width 6`).
- **What this keeps:** every existing validator in ADR 0005 point 6.5,
  ADR 0008 and ADR 0010; all existing `none` classifications; D9
  bounds; and `fuzz/decoders.tsv` containing implemented sites only.
- **What the implementing change must do:** implement
  `poll_read::checked`, add the `ironafs-os_poll_read` target with
  tracked 6-byte seeds, register the site and target in
  `fuzz/decoders.tsv` when moving row 30 from `approved` to
  `implemented`, and make `check-fuzz-manifest` read this ADR's appendix
  supplement beside ADR 0008's, active only once `linux-poll-read` is
  implemented, as ADR 0010's Consequences say for its own.

## Alternatives considered

- **Classifying `linux-poll-read` as `none`:** rejected because
  `revents` is kernel-written output validated against `status`, which
  falls under Firm point 6.5 like sheet 23's `revents` validator.
- **Including `errno` in the fuzz fixture:** rejected because errno is
  read only on `-1` via `std::io::Error::last_os_error()`, which sits
  at the wrapper boundary and is checked deterministically by unit and
  Miri stand-in tests.

## Review

- **2026-12-28 (#626).** Two independent Class S reviews of row 30
  (Codex `gpt-6.2-sol` and Claude `claude-opus-5-6`) independently
  flagged the proposed `none` fuzz classification as conflicting with
  Firm ADR 0005 point 6.5. This ADR resolves that finding by extending
  point 6.5's Firm list cleanly before implementation, following ADRs
  0008 and 0010. The
  [review record](../reviews/2026-12-28-626-poll-row.md) gives the
  rounds' pins, each finding's disposition and the consistency verdict.
- **Sweep.** Updated ADR 0005's status block, sheet 30 and Review
  entry, ADR 0008's status block and cross-reference, ADR 0010's status
  block, and `docs/adr/README.md`. Confirmed `fuzz/decoders.tsv` stays
  at the 10 implemented sites until row 30 is implemented.

## Appendix: site row for #45

This prospective supplement takes effect when the change that
implements `linux-poll-read` registers the site in `fuzz/decoders.tsv`.

| Site ID | Classification | Fixture bound | Reason for `none` and pinned code |
|---|---|---|---|
| `linux-poll-read` | `ironafs-os_poll_read` | `fixed_width 6` | |
