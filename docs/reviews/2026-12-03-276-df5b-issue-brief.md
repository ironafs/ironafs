<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Issue brief review for DF5b, scoped-write qualification

The class S DF5b brief holds the M3 evidence for the store and recovery observations of dirty release and volume sync, and for cancellation of mutating requests. The substantive criteria for [#276](https://github.com/ironafs/ironafs/issues/276) are pinned at `a8a9cb78337988cd6bd6e537f6bea44bf5222015`. The filing-state task head `2a9f5e129cb8173c2119f616d15b9c49e7a67dbe` names DF8b #301 without changing DF5b's substantive row.

- The exact draft including its metadata has SHA-256 `7942c4f224301367f5d634a6324cf5d355190dac178c3bf0ab3937cb2d014a26`.
- The exact contiguous GitHub body has SHA-256 `19fcc310ce98e2ff5d8d31063c5add3bf6295f03a8b86caebdfbe6d855062b36`.
- The parent is #276, the milestone is M3: Linux writes and locks (5), the labels are `class:S`, `type:task`, `area:fuse`, `area:auth` and `p3`, and the initial blocker list is empty.

## Authorship and reviews

Claude Code `claude-opus-5-5` wrote the original brief and first fix. The owner authorized GPT-6.2 Sol through Codex to make the scoped second fix and the four-line third fix. The final byline credits both. GLM and DeepSeek authored none of the brief.

| Draft or scope | GLM 5.4 High | Other family |
| --- | --- | --- |
| Original `ea57cad1e434` | No attested GLM run | Sol xhigh INCONCLUSIVE, nine majors and two minors as findings input |
| First fix `635489ad8155` | Focused FAIL, one store-outcome major | Sol xhigh INCONCLUSIVE, eight majors and four minors as findings input |
| Second fix `c59fb2a5f9eb` | Full FAIL, one fixture-supplier major | DeepSeek Flash High focused PASS with one prerequisite minor |
| Same-pin source check | Full result above | DeepSeek confirmed the fixture major and prerequisite minor from their primary sources |
| Four-line fix `7942c4f22430` | Same-session scoped PASS with zero findings | DeepSeek same-session scoped PASS with zero findings |

The controller checked exact inputs, served models, effort, check codes, terminal output, tool traces and session continuity. High is DeepSeek Flash's ordinary research effort, and its pin is uncalibrated on IronAFS. The owner granted each immediate peak-window start separately, and the corresponding queued starts were cancelled. The current-text refutation agreement and D's execution evidence have their own gates.

## Findings and convergence

- **Store outcome and D qualifier.** The pre-existing ambiguity concerned the different failed-store outcomes from dirty release and volume sync. The second fix ties dirty release to its required durable-owner recovery record and side-channel report, and volume sync to each failed commit's error with its applicable journal guarantees. It retains the distinction between observation-producing work and the M3 qualification issue. The at-filing evidence verifies the positive C ordering and supplier links, and read-only enablement stays outside the M3 write gate.
- **Execution and scope.** The second fix names the applicable supplier and venue evidence, preserves the contract for the already-revoked writer and keeps the procedure's review records distinct from execution. The source checks covered the no-FLUSH and mutating-cancellation cases and the standing review requirement for subsequent work.
- **Fixture and filing prerequisite.** Both reviewers confirmed the pre-existing gap in what the three-principal fixture must supply under criteria §6. Each principal has a private file and its Kerberos credentials can be obtained from the same local account. The base fixture #47 and the unfiled extension stay distinct. Both also confirmed that the M3 qualification issue is criterion 9's deliverable. The actual filing prerequisites include the positive decision, filed and named DF5b and the applicable supplier issues with their at-filing blocker fields.
- **Two-fix stop and exact check.** After the second-fix convergence note, the owner replied “Permit GPT‑6.2 Sol to correct only DF5b lines 69, 123, 211 and 253 at `c59fb2a5f9eb`”. The scope resolves the remaining supply and criterion 9 findings. The revised line 211 carries the full §6 definition into criterion 4 and its dependent results. The controller verified byte identity elsewhere, recomputed both hashes, checked the five field values and repeated the live tracker preflight. Both exact scoped checks returned zero findings.

The finding set narrowed from contract and evidence omissions to one fixture requirement and one prerequisite correction. The four-line verification closed both and identified no introduced defect in that scope.

## Counts

- Five attested primary checks across the fix revisions, three GLM and two DeepSeek. The third fix has one of each. A separate same-pin DeepSeek source check confirmed the remaining findings before author permission. Two older inconclusive Sol reports supplied findings.
- Acceptance defects found later at pickup or in code review are pending pickup.

On 2026-12-03 Pacific the owner replied “Approve filing DF5b at `7942c4f22430`” to the exact draft, body and tracker fields recorded above.

Written by codex:gpt-6.2-sol for the maintainer.
