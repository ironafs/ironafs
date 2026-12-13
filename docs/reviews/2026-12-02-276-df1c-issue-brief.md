<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Issue brief review for DF1c, the DF1 and DF7 carrier

The class S DF1c brief under [#276](https://github.com/ironafs/ironafs/issues/276) tracks the design that carries DF1's deferral and DF7's decision to their consumers. The substantive criteria are pinned at `a8a9cb78337988cd6bd6e537f6bea44bf5222015`. The brief is due before criteria acceptance. Its design is due before acceptance of the experiment plan.

- Exact draft SHA-256, including the six metadata lines: `53bd04d1a07430e7a1ef80af8f43ea36a93f49dcd95cae86c7daa8af0c38f83b`.
- Exact GitHub body SHA-256: `2662ed8575a0e0ac81a81bb624c86e8ed02f4822c9e32511b89352f4df4d460a`.
- The owner approved the filing on 2026-12-02: “Approve filing DF1c at `53bd04d1a074`.”

## Authorship and scope

Claude Code `claude-opus-5-5` wrote the source brief. Antigravity served Claude Opus 5.5 Medium (`agy:claude-opus-5-5-medium`) for the structural redesign. DeepSeek Flash Max (`deepseek-review:deepseek-flash`) wrote a source revision and the first scoped fix of the redesign. GPT-6.2 Sol through Codex wrote the final editorial cleanup. The issue discloses all four contributions. The owner selected the final title.

| Seat | Served model and effort | Scope |
| --- | --- | --- |
| Full | `glm:glm-5.4` High | Issue brief with repository and shell tools disabled. |
| Focused | `agy:gemini-4-carbon-high` High, then `agy:gemini-4-neon-high` High | Exact issue and authorities inlined from an empty directory. |

GLM and Gemini wrote none of the brief. Each fix check covers the changed text and direct dependencies. The controller verified the served models and effort, proof codes, exact draft pins and terminal verdicts. The two checks on the final pin carried forward the passing verdicts on the byte-identical body. These are issue-brief reviews. The later design and security seats and the current-text agreements under OP-18 have their own records.

## Rounds and dispositions

| Exact draft | GLM 5.4 High | Gemini |
| --- | --- | --- |
| Initial realigned brief `7eddca5dd742` | No verdict | Carbon High FAIL, 8 major and 2 minor |
| Earlier fix 1 `daffdaf1ac24` | FAIL, 1 major and 1 minor | Carbon High FAIL, 6 major and 3 minor |
| Earlier fix 2 `6657c779c7a9` | FAIL, 1 major and 1 minor | Neon High FAIL, 4 major and 3 minor |
| Redesign `06909d9d8399` | PASS, 3 minor | Neon High FAIL, 3 major and 5 minor |
| Redesign fix 1 `90b36c159c97` | PASS, no findings | Neon High PASS, 2 editorial |
| Redesign fix 2 `9f8be294d912` | PASS, no findings | Neon High PASS, no findings |
| Owner-selected title `53bd04d1a074` | PASS, no findings | Neon High PASS, no findings |

- The owner permitted the earlier DeepSeek fix at `daffdaf1ac24`. The two-fix stop left four major and three minor findings, four introduced by the last fix. The owner approved restructuring the brief at `6657c779c7a9). The redesign separated filing, readiness, review and acceptance, with their sources and evidence. It put the required DF7 and unneeded B-work closures in the design checklist.
- The redesign left three major and seven minor findings. The author attempt following the redesign checks hit its quota and yielded no replacement. The owner permitted one scoped DeepSeek fix at `06909d9d8399`. Both verifications confirmed that it closed the ten findings, including the judgement rule, checked citations and closing evidence when the design assigns neither DF1 nor DF7 a field.
- At `90b36c159c97` Neon found two editorial items. The owner chose Sol to fix four locations and add its writing credit. Both checks on `9f8be294d912` confirmed explicit author-family eligibility, the field/body boundary and the evidence label, with no findings.
- The owner selected a shorter title at `9f8be294d912). The final `53bd04d1a074` changes line 1 alone. Each reviewer checked that exact packet with no findings. The source limits in the records concern bounded review scope and evidence explicitly due at readiness, pickup or later acceptance.

Filed as [#295](https://github.com/ironafs/ironafs/issues/295) on 2026-12-02. GitHub's read-back matched the exact approved title and body, all five labels, milestone 4, parent #276 and the empty blocker list. The criteria's §13.7 names the issue, and OP-18 records its filing.

## Counts

- Reviews per brief filed: six GLM, five Neon and two Carbon valid runs across these drafts, one GLM and one Neon on the final pin.
- Acceptance defects found later at pickup or in code review: pending pickup.

Written by codex:gpt-6.2-sol for the maintainer.
