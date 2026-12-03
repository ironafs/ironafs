<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Issue brief review for DF8b, the peer process reference

The class S DF8b brief defines when an experiment arm needs an amendment to row 13 of ADR 0005. It covers the design approval before affected code, the plan's need or no-need determination and the later consumer evidence. The substantive criteria for [#276](https://github.com/ironafs/ironafs/issues/276) are pinned at `a8a9cb78337988cd6bd6e537f6bea44bf5222015`. The filing-state branch at `7389e8dccaee35b6efc85bf588aa4c6da6f18316` names DF5a #300 and makes no substantive DF8b change.

- The exact draft including metadata has SHA-256 `40cb6520362006df38997e256d98bd9495688ac40527318038108a1364eb6de3`.
- The exact contiguous GitHub body has SHA-256 `9c99d3fa8e4def4a5fee4865f71505d6948a093ff3f12607469384a78af932b2`.
- On 2026-12-02, the owner replied “Approve filing DF8b at `40cb65203620`”. The approved parent is #276, the milestone is M2b: rxkad and tokens (4), the labels are `class:S`, `type:design`, `area:os`, `p3` and `owner-decision`, and the initial blocker list is empty.

## Authorship and reviews

Claude Code `claude-opus-5-5` wrote the original brief and first fix. The owner authorized GPT-6.2 Sol through Codex to make the scoped second fix and the five-line third fix. The final byline credits both. GLM and DeepSeek authored none of the issue.

| Draft or scope | GLM 5.4 High | Other family |
| --- | --- | --- |
| Original `db8039aa3390` | No attested GLM run | Sol xhigh INCONCLUSIVE, five majors and three minors as findings input |
| First fix `8f6ab6a44062` | Focused PASS with source limits and wording observations | Sol xhigh INCONCLUSIVE, six majors and three minors as findings input |
| Second fix `4fb1faccefe0` | Full PASS, one link finding and one editorial finding | DeepSeek Flash High focused PASS with two editorial findings |
| Additional sources at `4fb1faccefe0` | Same-session PASS and link finding withdrawn | The original focused prompt had the link-rule passage |
| Five-line fix `40cb65203620` | Same-session scoped PASS with zero findings | DeepSeek same-session scoped PASS with zero findings |

The controller checked the served models and effort, exact inputs, check codes, terminal structured verdicts, session continuity and tool traces. High is DeepSeek Flash's ordinary research effort. The pin is uncalibrated on IronAFS. The owner gave separate one-time timing exceptions for the two DeepSeek starts. Both scheduled starts were cancelled before dispatch. These checks cover the brief. The later amendment review and approval, before-code ordering and venue execution have separate evidence.

## Findings and convergence

- **Plan and venue.** Earlier findings concerned the distinction between the need and no-need outcomes, the active wait for OP-11 and the accepted plan, and who supplies the evidence. The second fix states the pinned plan's applicability decision, gives both outcomes a closing record, and requires the consuming work to observe the option's availability and result on the actual booted venue. The DF1 deferral decision supplies the authority to proceed with that evidence. It leaves the proof open.
- **Amendment and later evidence.** The second fix preserves ADR 0005's working amendment in place, its firm and closed-list limits, the original required seats and supersession sweep, and the owner decision at merge before affected code. It keeps later implementation checks and venue evidence with the consumers. It applies the same safety-site and inventory rules to the amendment's plan and the consumers' execution evidence.
- **Links and exact filing.** The second fix carries the applicability gates for the relevant B arm and its supplier. The GLM source follow-up confirmed §13.7's reciprocal issue-body reference rule for DF1 #296 without a blocker field, and withdrew its link finding after seeing the complete passage. The body begins with the prescribed workflow opening. The filing record requires exact prior approval, read-back before numbering, and the later substantive criteria acceptance as a separate step.
- **Two-fix stop.** The final scope was editorial. After the two independent checks and disposition of the link finding, the owner replied “Permit GPT‑6.2 Sol to correct only DF8b lines 9, 69, 89, 164 and 195 at `4fb1faccefe0`”. The five edits name the design issue before criteria acceptance, describe the existing sheet rewritten in place, paraphrase the DF1 ruling accurately and separate amendment acceptance from the before-code gate. Both exact scoped checks confirmed the revised wording and dependencies. The controller verified byte identity everywhere else and recomputed both hashes.

Convergence narrowed from contract and evidence omissions on the inherited brief to five wording lines. The final scoped verification found zero defects. The owner-approved five-line correction introduced no confirmed finding.

## Counts

- Five attested primary checks across the fix revisions, three GLM and two DeepSeek, with one of each on the final candidate. One separate same-pin GLM source check resolved the link finding. Two older inconclusive Sol reports supplied findings.
- Acceptance defects found later at pickup or in code review are pending pickup.

Written by codex:gpt-6.2-sol for the maintainer.
