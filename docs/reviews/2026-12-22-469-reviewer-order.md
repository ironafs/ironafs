<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# One reviewer order, GLM as an extra, and Opus 5.6 (#469)

Class P. [Issue #469](https://github.com/ironafs/ironafs/issues/469) aligns the tracked rules with the owner's decision of 2026-12-22: GPT, Gemini and Claude review first, GLM is an extra, and Claude's Opus seats run on `claude-opus-5-6`.

## What changed

Each changed hunk, and the point of the issue it belongs to (1 family order, 2 contract reviewers and implementers, 3 GLM as an extra, 4 Opus pin, A alignment):

- `docs/workflow.md`
  - The roles table: the Opus implementer (4); the first reviewer, the second family and the second view (1).
  - "Seats by class": the author table and the second-family list give way to one family order (1), with the rule on contract reviewers and implementers (2) and the paragraph on GLM (3).
  - "Judgement seat": the order after the filters is the family order (1).
  - "Model routing": the pointer to the family order (A), and the four rows that name Opus (4).
  - "Changing a pin": the dated exception for Opus 5.6 (4).
  - §3, the consistency pass of a class I change: its writer (1).
- `AI.md`
  - "The families and models" and the Opus row of "What each model can do here" (4).
  - The two reviewer rows of "The roles", and the class S row (1).
  - The Gemini, GLM and DeepSeek rows of "What each model can do here": the second view moves to Gemini (1), GLM is an extra (3), and DeepSeek comes last (1).
- `README.md`, "How IronAFS is built": the Anthropic row (4), the Zhipu row (3), the Google and DeepSeek rows (1). DeepSeek's row also gains "Research", which `AI.md` already gave it (A).
- `.claude/skills/review-lanes/SKILL.md`: the pin table (4) and the judgement seat's order (1).

All that the issue promises is there. No other pin, class, calibration label, security-review family, embargo rule or approval changed.

## Restatement search (acceptance criterion 2)

Run on tree `8a61900bcf40e6306c582e24a6ab6c677fc00c7d`. This record is the only later file.

```
git grep -niE 'opus-5-5|opus 5\.5|first reviewer|second family|second-family|second view|GLM second' -- ':!docs/reviews' ':!docs/research'
```

A script then listed every paragraph and table row of the tracked `.md`, `.toml` and `.yml` files, outside the same two folders, that names three or more families by the family, vendor and agent names in the issue. Dispositions:

- **Changed here, and in agreement:** `docs/workflow.md` lines 85-87, 121-133, 187-212, 245 and 259-262; `AI.md` lines 72, 73, 106 and 117-123; `README.md` lines 234-238; the skill's pin table and line 114.
- **Points to the rule without an order:** `docs/workflow.md` lines 26, 108, 174-176 and 506; the skill's lines 14, 33 and 63; `docs/specs/testing.md` lines 289 and 753.
- **Rules of their own, unchanged:** the approvals and routes (`docs/workflow.md` line 56), security review (136), embargoed fixes (153), the light and strongest rows (257, 258, 263), Neon first (301), and the skill's did-it-run checks (258).
- **Lists the families without ranking them:** `AI.md` lines 6 and 14.
- **Examples of a trailer or a disclosure line:** `AI.md` lines 141-143 and 174; ADR 0002 lines 100-101; ADR 0003 lines 36, 83 and 85; the trailer tests and their fixtures under `crates/xtask`. They show a form, not a pin.
- **Dated review entries inside ADRs and specifications:** ADR 0001, 0002, 0004 to 0008, 0010 and 0011, and `docs/specs/local-ipc-resources.md`. They record past seats and are not rewritten.
- **Unrelated:** two rows of ADR 0005 that mention "a second family's check".

No current rule differs.

## Review

The contract is the exact wording. It was drafted and reviewed on a local branch before the issue was filed, and it takes effect when the change lands. The base of every round is `40cc7203a4cd2e272ee785aab847cd1d0535f875`. A Claude session wrote the text, so the first reviewer is GPT under both the old and the new rule.

All rounds ran on 2026-12-22. "Sol" is `codex:gpt-6.2-sol` at high, through the codex CLI, read-only. "Neon" is `gemini:gemini-4-neon-medium`, inline and without tools. Every verdict is uncalibrated on IronAFS. Quota headroom was not collected.

| Round | Head | Verdicts (blocker/major/minor) |
|---|---|---|
| 1 | `f2628cd5` | Sol FAIL 0/4/1; Neon FAIL 0/1/0 |
| Fix 1 verified | `42be802e` | Sol FAIL 0/2/1; Neon PASS 0/0/0 |
| Fix 2 verified, whole read | `001b35ed` | Sol FAIL 0/1/1 |
| Fix 3 verified, whole read in a fresh session | `b4bc972c` | Sol PASS 0/0/3 |

### Findings

All majors were accepted and fixed.

Round 1, each introduced by the first draft:

1. **Major; consistency between parts.** DeepSeek could take the second seat while GLM was available.
2. **Major; consistency between parts.** The summaries of the first reviewer disagreed with the author table. Neon's one finding was the same defect in the table's GLM row. The table is gone.
3. **Major; contract.** The order did not cover the review of a contract or design before code.
4. **Major; contract.** The second view had no fallback after Gemini and Claude.
5. **Minor; consistency between parts.** The README did not say that GLM can fill a required seat.

On fix 1:

1. **Major; introduced by fix round 1; contract.** The search for the second seat started after the first reviewer's place in the order, so a family that had become available again was skipped.
2. **Major; introduced by fix round 1; contract.** The family that is to write the code could review its own contract.
3. **Minor; introduced by fix round 1; consistency between parts.** The README's condition for GLM left out availability.

On fix 2:

1. **Major; introduced by fix round 2; contract.** If the implementer changes after the contract review, the new one may be the family that reviewed it.
2. **Minor; introduced by the first draft; consistency between parts.** Three summary rows left out availability.

On fix 3, closed without an edit:

1. **Minor; introduced by fix round 1; consistency between parts.** Two summary rows say "eligible" but not "available", and the two examples are defaults. The rows point to the rule, which names both conditions.
2. **Minor; introduced by the first draft; consistency between parts.** The README's "required ones" does not set security reviews apart. The row links to the section that does.
3. **Minor; pre-existing; other.** `AI.md` gives "rulings" to OpenAI without naming the judgement seat's filters. `docs/workflow.md` §2 has them, and this change does not touch that row.

### Third fix round

Two fix rounds were complete. The counts of majors were 5, 2 and 1, and the kinds narrowed to one gap in one sentence. That gap came from fix round 2. The controller asked for one more round, for that sentence and three summary rows, and recommended it. The owner answered on 2026-12-22: "workflow: one more round". The round changed those lines only, and its verification found both fixes present.

### Whole-change read

- **Pins:** target base `40cc7203a4cd2e272ee785aab847cd1d0535f875`, head `b4bc972cbb40d10ec8f2fc8c4bab04ad679da3b9`, tree `8a61900bcf40e6306c582e24a6ab6c677fc00c7d`.
- **Read:** the four changed files and the whole difference.
- **Carried forward** to the landing candidate. `main` has since moved to `45c43dacf3586196c8e545b7dc99b459701218b8` (#468), which touches only two specifications, their index and a review record, none of them read or changed here. This record is the only later file of the branch.

### Links

The changed lines hold two link targets, and both resolve:

- `docs/workflow.md#seats-by-class`, three times and new only in the README's Zhipu row: the heading "Seats by class" in §2.
- `docs/reviews/2026-11-22-gemini-security-seat.md`, once and unchanged, in the Gemini row of `AI.md`: a tracked file.

Written by claude-code:claude-opus-5-6 for the maintainer.
