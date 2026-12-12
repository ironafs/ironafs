<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for PR #363 — codex as the default implementer

Class P. Branch `docs-workflow-codex-implementer`, base
`66d10a13e7487f7559580f01ffae693a696b763b`, through
`0a27ce2a0c0d4a4c56fa74e28dccf201eeb8b482`.

## What changed and why

Claude Code still controls the work. By default the controller now sends
implementation to codex, with Claude Code subagents available when needed.
OpenAI cannot hold a required review seat on work it wrote. The owner's
decisions are summarised from [workflow §2](../workflow.md#2-roles-and-lanes)
at each revision, where they are dated 2026-12-11.

- `46aa4dfb` made codex the default implementer in the workflow's
  introduction, roles, authorship summary and routing table, in `AI.md`
  and in `README.md`. The initial pin was `gpt-6.2-sol` at medium for
  mechanical class I and P work and high otherwise.
  The owner allowed a start on `gpt-6.2-astra` at xhigh if the brief
  explained why the difficulty warranted it.
- `912b9cdc` moved the owner's preference for Mythos 5.2 from the codex
  row to the rule for choosing a security reviewer. It aligned the
  `review-lanes` skill with that rule and the Astra exception.
- `0aee7095` separated the models' roles in the README, linked the
  preference from both summaries and corrected when family choice must
  take account of model availability.
- `c7212c3f` moved GLM's high and max seats to `glm-5.3` at the same
  efforts to allow more lanes to run in parallel. The owner reserved
  `glm-5.4` for individual seats they select. The helper pin stayed on
  Flash. The skill, `AI.md` and README followed the routing table.
- `3724fb3c` narrowed the calibration warning in the workflow and skill
  because GLM 5.3 high had already passed the code suite. It added the
  dated GLM decision to "Changing a pin".
- `022278f3` brought the current roles in [ADR 0002](../adr/0002-ai-use-and-attribution.md)
  into line with §2, preserving the roles at acceptance and changing no
  ADR decision.
- `8bc93921` applied the owner's later choice of `gpt-6.3-astra` at
  xhigh for the strongest GPT seats and for all codex implementation,
  with fast mode for implementation. This superseded the difficulty
  exception. Sol keeps the other read-only seats. The workflow, skill,
  `AI.md` and README agree on the new assignments.
- `a9dcf7e8` removed the draft status from the ADR correction and added
  the service tier to the checks on dispatch and resume so a run
  without fast mode would no longer pass on model and effort alone.

## Review

The branch commits credit codex (OpenAI) and Claude Code (Anthropic).
The codex trailers name `gpt-6.2-sol` through `c7212c3f`, `gpt-6.2-astra`
for `3724fb3c` and `022278f3`, then `gpt-6.3-astra`. Commit `0a27ce2a`
(this record and the #363 reference in ADR 0002) carries both
`Assisted-by: codex:gpt-6.3-astra` and
`Assisted-by: claude-code:claude-opus-5-5`. Zhipu (GLM, agent `glm`) and
DeepSeek (agent `deepseek`) reviewed the change. Neither family wrote
any of it. Quota headroom was **not reported** for any dispatch.

| Round | Input | Family | Served model | Effort | Verdict |
|---|---|---|---|---|---|
| 1, first review | `66d10a13..46aa4dfb` | Zhipu | `glm-5.4` | high | FAIL, 2 majors, 1 minor, uncalibrated on IronAFS |
| 1v, fresh verification | `46aa4dfb..912b9cdc` | Zhipu | `glm-5.4` | high | PASS, 1 new minor, uncalibrated on IronAFS |
| 2, second family | `66d10a13..912b9cdc` | DeepSeek | `deepseek-flash` | high | FAIL, 1 major, 3 minors reported (D4 marked "reported, not counted"), uncalibrated on IronAFS |
| 2v, fresh verification | `912b9cdc..0aee7095` | DeepSeek | `deepseek-flash` | high | PASS, no findings, uncalibrated on IronAFS |
| GLM pin | `0aee7095..c7212c3f` | DeepSeek | `deepseek-flash` | high | PASS, no findings, uncalibrated on IronAFS |
| ADR 0002 | `3724fb3c..022278f3` | Zhipu | `glm-5.3` | high | FAIL, 1 major, uncalibrated on IronAFS |
| ADR 0002 | `3724fb3c..022278f3` | DeepSeek | `deepseek-flash` | max | PASS, 1 minor, uncalibrated on IronAFS |
| Astra pin | `022278f3..8bc93921` | Zhipu | `glm-5.3` | high | PASS, 1 minor, uncalibrated on IronAFS |
| Astra pin | `022278f3..8bc93921` | DeepSeek | `deepseek-flash` | max | PASS, no findings, uncalibrated on IronAFS |
| ADR and Astra fix verification | `8bc93921..a9dcf7e8` | Zhipu | `glm-5.3` | high | PASS, no findings, uncalibrated on IronAFS |

These are Class P workflow document reviews, as in the
[Neon change](2026-12-06-workflow-gemini-neon.md). The
[GLM 5.4 document calibration](2026-11-27-48-glm54-document-calibration.md)
covered Class S pre-code design review. The
[DeepSeek comparison](2026-12-01-48-deepseek-calibration.md) was
inconclusive. The GLM 5.3 code result is discussed below.

## Findings, dispositions and acceptance evidence

### Implementer and security review

- **G1, GLM major** (`origin: pre-existing in 46aa4dfb`,
  `kind: consistency between parts`). GLM questioned the authority for
  the Mythos preference, its placement in the implementer row and its
  absence from the security rule and skill. The commit message also
  claimed the security rules were unchanged. **Partly upheld.** The
  owner's decision of 2026-12-11 establishes the preference. In
  `912b9cdc` the implementer row points to "Security review". That
  paragraph and the skill prefer Claude only when Anthropic wrote none
  of the change and the seat is available at Mythos 5.2. GLM verified
  the fix in 1v. The preference changed how a reviewer is chosen, so
  the original commit message was wrong on that point.
- **G2, GLM major** (`origin: 46aa4dfb`, `kind: consistency between parts`).
  The skill still allowed only promotion after two recorded failures.
  In `912b9cdc` it also allowed the documented Astra start on difficulty
  grounds, matching §2 at that revision. GLM verified it in 1v.
- **G3, GLM minor** (`origin: pre-existing`, `kind: consistency between parts`).
  ADR 0002's agent table still described codex as extra capacity.
  Deferred with the Context sentence to the ADR correction. In
  `022278f3` both name the default implementer as §2 does.
- **G6, GLM minor in 1v** (`origin: introduced by fix round 1`,
  `kind: consistency between parts`). Judgement was still called the
  only exception to choosing a family before checking its pin. In
  `0aee7095` both §2 and the skill check each judgement candidate's pin
  and Claude's pin for the security preference. DeepSeek verified it in 2v.
- **D1, DeepSeek major** (`origin: 46aa4dfb`, `kind: contract`). The
  README grouped two models under one description of their roles.
  `0aee7095` separated Opus from Mythos and Sol from Astra so that the
  strongest roles attach to the right model in each pair. DeepSeek
  verified it in 2v.
- **D2, DeepSeek minor** (`origin: introduced by fix round 1`,
  `kind: consistency between parts`). The promised pointers were missing.
  `0aee7095` linked the README and both the class S and Mythos rows in
  `AI.md` to §2's security preference. DeepSeek verified them in 2v.
- **D3, DeepSeek minor** (`origin: 46aa4dfb`, `kind: consistency between parts`).
  ADR 0002 lines 513–514 were kept to preserve what #40 said about the
  extra-capacity role. The Review entry dated 2026-12-11 states how
  the current roles match §2.
- **D4, third reported DeepSeek minor** (`origin: pre-existing`,
  `kind: consistency between parts`). Round 2's fourth item was
  "ADR 0002:14 and 151 known stale (reported, not counted)". It
  overlaps G3. In `022278f3` the Context and the `codex` agent-id row
  both name codex as the default implementer.

**Convergence.** The original reviews raised no blockers. GLM's majors
fell from two to zero and DeepSeek's from one to zero. Fix round 1
introduced G6 and D2, both consistency findings. Fix round 2 closed
the only contract finding, D1, and introduced no reported findings.
The remaining consistency points went to the ADR 0002 correction.

### GLM pin

DeepSeek questioned the blanket warning that GLM 5.3 was uncalibrated.
The review counted this as an uncertainty. **Fixed as a minor**
(`origin: c7212c3f`, `kind: correctness`). The
[2026-11-21 result](2026-11-21-lane-calibration.md#what-the-pass-covers)
establishes a pass for `glm-5.3` high on code reviews. In `3724fb3c`
§2 and the skill limit the pass to that scope and retain the label for
document reviews and max effort. This was a recorded minor fix without
another verification round. The other checks found the GLM decision
alongside Gemini in "Changing a pin" after the edit and left earlier
ADR review entries as history.

### ADR 0002 and Astra

- **ADR 0002, GLM major and DeepSeek minor** (`origin: 022278f3`,
  `kind: consistency between parts`). Both found the same defect.
  The correction would still say it awaited approval after merge and
  lacked a PR reference. As in the earlier corrections, `a9dcf7e8`
  gives the date and says that no decision changes. GLM passed that
  version with no findings. Its uncertain list included a note about
  leaving `#PR` in place. The ADR diff from `a9dcf7e8` to
  `0a27ce2a` changes only `(#PR)` to `(#363)` in the 2026-12-11 entry,
  matching this PR. Under
  [ADR 0003](../adr/0003-branch-work-and-ai-disclosure.md#decision)
  the maintainer's branch commits need no prior approval. The owner
  approves the exact base, head and squash message before merge.
- **Astra, GLM minor** (`origin: 8bc93921`, `kind: missing mechanism`).
  Checking only model and effort could miss a resume without fast mode.
  DeepSeek raised the same gap as an uncertainty. In `a9dcf7e8` §2
  requires passing the fast-mode service tier on each codex implementation
  dispatch and resume. §4 requires checking and recording all three
  values from each rollout. The skill repeats the resume check and
  makes its implementation scope explicit. GLM verified both fixes.
  Its one ADR major and one Astra minor were closed, with no new
  findings. Only GLM's verification is recorded for these fixes.

## Limits of the review

- A separate owner decision for the initial switch to Sol remains
  **UNVERIFIED**. For `022278f3`, the codex rollout records
  `gpt-6.2-astra` as the served model (EXECUTED, 2026-12-11).
- The [earlier route check](2026-11-23-gpt-api-route.md#the-evidence)
  exercised GPT-6.2 Astra. The codex CLI served `gpt-6.3-astra` (EXECUTED,
  rollouts of 2026-12-11). The API route remains **UNVERIFIED** for that
  pin and the API credit is exhausted. Workflow §2, `AI.md` and the
  `review-lanes` skill limit its read-only seats to the codex CLI until
  the API route check passes. The wording requires fast mode for
  implementation only. Rollouts on 2026-12-11 showed the priority
  service tier applied on one `codex exec resume` and not on another
  (EXECUTED), which is why the tier is re-passed and re-checked on every
  resume.
- The initial GLM and DeepSeek verifications reached `912b9cdc` and
  `0aee7095` respectively. The last GLM pass covered only the changes
  to three files in `a9dcf7e8`.

## Fix rounds and whole-change read

The controller counted [step 7](../workflow.md#3-how-a-change-runs)
fix rounds separately for four parts, each reviewed on its own. The
owner requested the last three as new work.

- The original change (`46aa4dfb`) had two fix rounds, `912b9cdc` and
  `0aee7095`. The second verification passed with no findings.
- The GLM 5.3 pin (`c7212c3f`, owner decision of 2026-12-11) passed with
  no findings. The minor from the uncertain list was fixed in `3724fb3c`
  and recorded above without a verification round.
- The ADR 0002 correction (`022278f3`) drew a major and a minor on the
  same draft entry. Its one fix in `a9dcf7e8` passed verification.
- The Astra pin (`8bc93921`, owner decision of 2026-12-11) drew one GLM
  minor and a DeepSeek pass with no findings. GLM verified the fix in
  the same `a9dcf7e8` round.

The record and PR number in `0a27ce2a` and this round's record fixes
are review-only bookkeeping. No part exceeded two fix rounds, so none
needed the owner's permission for a third.

The whole-change read at `0a27ce2a` returned **FAIL**. A fresh whole-change
read under step 8 is **pending** against base `66d10a13`, with the PR head
and candidate squash tree to be pinned. No seat has final
`AI-Reviewed-by:` credit yet.
