<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Per-source configuration validators

Class S author comparison for #436, based on `2f0db251` and the
[reviewed amendment](2026-12-15-m2a-93-schema-amendment.md).
The contract is the [configuration schema](../specs/config-schema.md)
and [syntax specification](../specs/config-syntax.md).

| Contract | Implementation |
|---|---|
| §5.1 and §5.8, point 1. Ordered inputs and atomic source results | `validate_local` visits main, the directory outcome, and a bounded prefix of supplied drop-ins. Failures carry byte-free outcomes or a typed source error. `validate_policy_source` projects a single read. Both own site identities through shared byte labels. |
| §§5.2–5.5. Catalogue and definition order | `ROWS` supplies value rules, defaults, eligibility, reservations and restart metadata. A single walk merges explicit headers and entries by position. Each source is parsed before any schema observation. The first unknown table prefix is recorded once, including implicit prefixes, and suppresses its descendants. |
| §§5.5–5.6. Canonical cell identity and refusal rules | `CellName::new` is used for home cells and explicit cell headers. The parser admits assignments only under an explicit header or at the root. A per-source canonical map detects alias conflicts, and the local collector retains all configuring sites from disjoint files. Duplicate keys are checked before the second value's type. Rule evidence survives a parsed local or policy refusal. |
| §5.8, point 2. Presence and policy envelope | Successful policy projections carry explicit row membership and raw envelope fields behind a crate-private borrow. The query accepts one projection per file of a complete checked delivery. The sysname marker is available via catalogue metadata and all explicit sysname assignments receive the pending-rules refusal. |
| §§5.9 and 8.6. Diagnostic evidence | Syntax and cell-name categories are projected without value text or raw causes. The source and available token sites survive, with a related site on collisions. Policy reports preserve the first 64 paths and the exact remainder. Local suggestions rank eligible live candidates by distance and catalogue order. |
| §10. Scoped verification | Named acceptance tests cover the validators and the privacy boundary. The two fuzz targets share invariant checks with the property and cap-seed replay tests. Both registrations use the 262,144-byte cap. |

The landed wording in `535cc4d3` names the report cap and makes
directive-conflict diagnostics position-only. The directive decision
belongs to the policy delivery validator. This change implements the
source interface described by §5.8 points 1 and 2.

The implementation uses a fixed presence bitset and bounded,
Unicode-scalar suggestion comparisons. The B6 and B7 examples remain
open. The explicit interface-name range uses the B8 provisional rule.

Independent code, security and consistency verdicts are pending the
controller's pinned review. The allocator-limit registration and probe
follow the #435 dependency.

Written by codex:gpt-6.
