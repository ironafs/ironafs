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
  neighbouring behaviour specifications.
- MISSING: remaining edition checks in specification §13.
- MISSING: verification of the exact repository specification under its
  class and the merge that gives it reviewed status. The design's
  convergence and the dated owner decisions precede that promotion.
- PROPOSED: implementation evidence in specification §§9–10.
  Native runs, release assembly and code review belong to the
  implementation record.

## Conformance intake

The controller read RFC 4231 §§4.2–4.8 and transcribed the seven cases.
The controller checked the tags using OpenSSL 4.1.1 and Perl
Digest::SHA 6.02. Codex independently extracted and checked the
values from those sections on 2026-12-21. After writing the sole data
module, Codex compared case number, key, message, output width and
expected tag. All 35 fields agreed. Editorial erratum 3853 affects
the key label only.
[RFC 4231 intake](../../crates/ironafs-crypto/tests/conformance/ietf-rfc4231/SOURCE.md)

The controller pinned the unmodified Wycheproof file and checked its
Apache-2.0 terms. The full inventory admits 54 generation cases, with
108 verification-only cases and 12 other key widths skipped.
[Wycheproof intake](../../crates/ironafs-crypto/tests/conformance/wycheproof-hmac-sha256/SOURCE.md)

On 2026-12-21, the working change on `c55a9c21` passed all eight
integration integrity and parser checks in debug and release on
macOS 27.2.1 Arm64 before the computation runs. In both profiles,
RFC cases 1–7 and Wycheproof generation cases 1–27 and 82–108
failed their one-shot and streaming tag comparisons against the
all-zero stub. The three seeded computation tests failed as expected.
