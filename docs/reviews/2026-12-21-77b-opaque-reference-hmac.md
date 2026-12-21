<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Opaque reference HMAC

Class S specification for [#77 part (b)](https://github.com/ironafs/ironafs/issues/77),
on base `50859e62f796b062c727c054524a22dacdcfcbc4`.
The design supplied as converged has SHA-256
`3aaa3008796f4b95bb52b05273b798a382bf7eda1cec77374120c1992c53994e`.
The [specification](../specs/opaque-reference-hmac.md) carries D4's
place list and security requirements. [ADR 0004 C5 and O28](../adr/0004-architecture.md)
and [ADR 0005 row and sheet 24](../adr/0005-ironafs-os.md#2-the-closed-list)
govern custody, injection and erasure.

## Decisions

| Date | Decision on #77 |
|---|---|
| 2026-11-22 | Carry RFC 4231's values in IronAFS's own fixture format, citing the RFC. No NIST CAVP files enter the tree. |
| 2026-12-21 | P2. Put both wipe helpers in test support from first use. Approve the first-party `ironafs-os` development edge under rule 21. The controller runs the dependency checklist when adding that edge. |
| 2026-12-21 | P3. Require independent synthetic vectors and both published HMAC conformance sets, with intake material for each. |
| 2026-12-21 | P4. Record assembly evidence per shipping target. The separate assembly gates block shipping on macOS Arm64 and Windows x64 and Arm64 until their evidence exists. |
| 2026-12-21 | P5. Allow the one RFC 4231 test-only data child, with integration integrity and private computation checks on the same revision. |

## Status and evidence

- INSPECTED: design pin, applicable ADR text, specification template and
  neighbouring behaviour specifications. The worktree contains the T1
  documentation and no implementation change.
- MISSING: dated edition checks for §13. The RFC terms check and
  Wycheproof intake also remain open. The RFC transcription ruling
  supplies no new licence text.
- MISSING: verification of the exact repository specification under its
  class and the merge that gives it reviewed status. The design's
  convergence and the dated owner decisions precede that promotion.
- PROPOSED: implementation evidence in specification §§9–10.
  Native runs, release assembly and code review belong to the
  implementation record.
