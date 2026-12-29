<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0018. Fuzz the Linux mount wait result validator

Status: proposed (2026-12-29), #632. Class S. The owner accepts this
ADR by approving its merge.
Partly supersedes [ADR 0005](0005-ironafs-os.md), point 6.5's Firm
validator list as extended by ADRs 0008, 0010 and 0017.

## Context

**INSPECTED.** Row 31 proposes one `poll` on three or four descriptors.
The kernel writes each active entry's `revents`. The wrapper needs to
validate those masks against the returned count before handing them to
the caller. This is the same owned-result boundary that ADR 0017
identifies for the socket wait.

## Decision

1. **Firm.** Add only row 31's safe validator of the owned poll result
   to point 6.5's list. It checks `status: i32`, `active: u8` and
   `revents: [i16; 4]` in device, UDP, stop and network order, as
   specified in sheet 31. One top-level target,
   `ironafs-os_poll_mount`, uses `fixed_width 13` under D9. The
   fixture is four little-endian status bytes, one active-count byte
   and four little-endian two-byte masks. Include invalid counts and
   contradictory masks in its domain. The wrapper's separate errno
   path is exercised by deterministic unit and Miri stand-in tests.

## Consequences

The implementing change adds the validator, the target with tracked
13-byte seeds and the registry entry. Extend the existing appendix
reconciliation to read this supplement only when row 31 is implemented
on a target. Apply the ordered header transition under ADR 0011 in
that same change.

## Alternatives considered

- A fixture holding kernel structs would depend on padding and ABI
  layout. The packed owned values test the validator on every host.

## Review

- Class S reviews pending. The amendment's sweep covers the point 6.5
  extension chain, sheet 31, the appendix reader and the implemented-site
  registry. At approval the appendix is prospective.

## Appendix: site row for #45

| Site ID | Classification | Fixture bound | Reason for `none` and pinned code |
|---|---|---|---|
| `linux-poll-mount` | `ironafs-os_poll_mount` | `fixed_width 13` | |
