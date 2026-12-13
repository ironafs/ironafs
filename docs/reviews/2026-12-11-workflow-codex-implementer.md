<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for PR #363 — codex as the default implementer

Class P. Branch `docs-workflow-codex-implementer`, base
`66d10a13e7487f7559580f01ffae693a696b763b`, through
`1b388335cb2766e4c07137c591b5849b9f464476`.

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
- `0a27ce2a` added and indexed this record and replaced the placeholder
  in ADR 0002's correction with #363.
- `2ae394b6` fixed the API route claim that DeepSeek challenged in the
  first whole-change read. Workflow §2, `AI.md` and the `review-lanes`
  skill now restrict `gpt-6.3-astra` to the codex CLI until a route check
  confirms the API serves it at `xhigh`. The same commit corrected this
  record's round counts, findings and authorship.
- `3e566ba9` recorded both whole-change reads, counted the API route
  fix as Astra's second fix round and clarified how two minors closed.
  It changed only this record.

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
| First whole-change read | `66d10a13..0a27ce2a` | DeepSeek | `deepseek-flash` | max | FAIL, 1 blocker, 2 majors, 2 minors, uncalibrated on IronAFS |
| Second whole-change read | `66d10a13..2ae394b6` | Zhipu | `glm-5.3` | high | FAIL, 1 major, 1 minor, uncalibrated on IronAFS |
| Verification of the record at `3e566ba9` | `2ae394b6..3e566ba9` | Zhipu | `glm-5.3` | high | FAIL, 2 majors (no fix verification at DeepSeek's pin; no refutation seat for the blocker ruling), uncalibrated on IronAFS |
| Refutation of the first read's blocker | Controller's ruling at `3e566ba9` | Zhipu | `glm-5.3` | high | B holds with one correction, blocker refuted and closed, uncalibrated on IronAFS |
| Verification of the record at `1b388335` | `3e566ba9..1b388335` | Zhipu | `glm-5.3` | high | FAIL, 1 major, 1 minor (row attribution and pins; both fixed in the next commit), uncalibrated on IronAFS |
| First whole-change read, fix verification | `0a27ce2a..3e566ba9` | DeepSeek | `deepseek-flash` | max | PASS, 2 new minors, uncalibrated on IronAFS |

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
  and Claude's pin for the security preference. G6 closed under the
  minor stop rule (fix, record, stop). DeepSeek's PASS in 2v supplies
  additional evidence. GLM ran no verification of G6.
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
  gives the date and says that no decision changes. DeepSeek's minor
  closed under the minor stop rule (fix, record, stop). GLM's PASS
  verified its own major and supplies additional evidence for the
  DeepSeek minor. GLM's uncertain list included a note about leaving
  `#PR` in place. The ADR diff from `a9dcf7e8` to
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
  makes its implementation scope explicit. GLM verified its ADR major
  and Astra minor together and reported no new findings.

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
  `0aee7095` respectively. GLM's ADR and Astra verification covered the
  three files changed in `a9dcf7e8`. GLM later read the whole change at
  `2ae394b6` and returned FAIL with one major and one minor.

## Fix rounds

The controller counted [step 7](../workflow.md#3-how-a-change-runs)
fix rounds separately for four parts, each reviewed on its own. The
owner requested the last three as new work.

- The original change (`46aa4dfb`) had two fix rounds, `912b9cdc` and
  `0aee7095`. The second verification passed with no findings.
- The GLM 5.3 pin (`c7212c3f`, owner decision of 2026-12-11) passed with
  no findings. The minor from the uncertain list was fixed in `3724fb3c`
  and recorded above without a verification round.
- The ADR 0002 correction (`022278f3`) drew a major and a minor on the
  same draft entry. GLM verified its major in the one fix round,
  `a9dcf7e8`. DeepSeek's minor closed on the recorded fix.
- The Astra pin (`8bc93921`, owner decision of 2026-12-11) had two fix
  rounds. GLM verified the fast-mode fix in `a9dcf7e8`. DeepSeek
  verified the API route restriction in `2ae394b6`. That substantive
  change also required a fresh whole-change read, which GLM performed.

The record and PR number in `0a27ce2a` were bookkeeping. Neither
whole-change read counts as a fix round. No part exceeded two fix
rounds, so none needed the owner's permission for a third.

## Whole-change reads under step 8

Both reads used target base `66d10a13`. Each candidate squash tree
equalled the tree of the PR head shown below. The served models and
efforts come from the lanes' own logs.

| Read | PR head | Candidate squash tree | Verdict |
|---|---|---|---|
| DeepSeek | `0a27ce2a` | `a8f0279c1a1841cfb861d26276fa2a9d85c45968` | FAIL |
| GLM | `2ae394b6` | `96f99697d2a100b17dcbda9bc52c119848d4b8d4` | FAIL |

**Files read.** DeepSeek's and GLM's reports both cite
`docs/workflow.md`, `AI.md`,
`.claude/skills/review-lanes/SKILL.md` and
`docs/reviews/2026-12-11-workflow-codex-implementer.md`. Both diffs
also included `README.md`, `docs/adr/0002-ai-use-and-attribution.md`
and `docs/reviews/README.md`.

The findings from both whole-change reads are quoted verbatim. Line
numbers refer to the head each lane read.

### First whole-change read, DeepSeek at `0a27ce2a`

> blocker at docs/reviews/2026-12-11-workflow-codex-implementer.md:179-182 (also :124, :14-16): The record itself says the owner's permission for a further fix round after the first two and the fresh whole-change read under workflow §3 steps 7-8 remain UNVERIFIED, and that it assigns no final review credit. It lists four rounds after the second (c7212c3f, 022278f3, 8bc93921, a9dcf7e8) but contains none of step 7's request, recommendation, owner's answer or date, and no step 8 pins (target base, PR head, squash tree), files read or verdict. Step 8 makes those merge gates and requires at least one required seat's final verdict to cover the landed tree under ADR 0002's AI-Reviewed-by rule; CI on main requires one for class P. Fix: record the owner's permission for each round past the second with the latest convergence note, run and record the step 8 whole-change read on base 66d10a13..head 0a27ce2a and the squash tree, and assign credit only from a seat whose final verdict covers the landed tree.

**Fix rounds** (`origin: first whole-change read`, `kind: correctness`).
**Refuted and closed.** GLM (`glm-5.3` high) reviewed the controller's
ruling as the refutation seat. Zhipu wrote none of the change, did not
raise the blocker and was independent of the Anthropic controller.
GLM upheld the controller's count by part (**B holds**). The owner
requested `c7212c3f`, `022278f3` and `8bc93921` as new work. GLM made
one correction to the ruling's wording. Astra took two fix rounds,
`a9dcf7e8` then `2ae394b6`. No part needed the owner's permission for
a third. The separate step 8 requirement for a final verdict covering
the landed tree still applies.

> major at docs/reviews/2026-12-11-workflow-codex-implementer.md:61,119-122 (also :124-128): Round 2 reports 1 major and 3 minors, but the findings section identifies only D1 (major), D2 and D3 (minors) for DeepSeek; G6 belongs to GLM, and the third DeepSeek minor is left origin/kind UNVERIFIED. Step 7 requires every finding tagged by origin and kind; step 8 blocks any open confirmed correctness or contract finding of any severity, and the convergence note says 'No blockers' and DeepSeek's majors fell to zero without resolving the third minor's kind. Fix: recover the third finding from the DeepSeek lane output and record its origin, kind and disposition, or correct the round-2 count with evidence.

**Third minor** (`origin: first whole-change read`,
`kind: consistency between parts`). **Fixed in `2ae394b6`.** The round 2
row and D4 identify the stale ADR wording as "reported, not counted".
D4 records the overlap with G3 and the correction in `022278f3`.

> major at docs/workflow.md:59-65; AI.md:47; .claude/skills/review-lanes/SKILL.md:22-26; docs/reviews/2026-12-11-workflow-codex-implementer.md:170-172: The rule files say the codex CLI and the OpenAI API route serve the same models, pins and effort, and list the new gpt-6.3-astra pin in that equivalence ('the pin ... is the same either way'; 'the same models, pins and effort by another route'; 'the same models by another route'), while the review record says support for gpt-6.3-astra on the read-only API route remains UNVERIFIED. The change promotes gpt-6.3-astra to the strongest GPT pin and all codex implementation without adding it to the API lane's tables or qualifying the route rule. Fix: verify gpt-6.3-astra through openai_lane.py and record the passing gate, or qualify the rule so the API route serves only pins its tables list and a gpt-6.3-astra read-only seat uses the codex CLI until verified.

**API route** (`origin: first whole-change read`, `kind: contract`).
**Upheld and fixed in `2ae394b6`.** The earlier route check covered
GPT-6.2 Astra. Workflow §2's route paragraph and design row, the GPT
family and Astra rows in `AI.md` and the skill's approvals paragraph
now keep `gpt-6.3-astra` on the codex CLI until the API check passes.
Workflow §2 permits API use only for pins listed in the lane's tables.

> minor at docs/reviews/2026-12-11-workflow-codex-implementer.md:51-53: The authorship summary says the branch commits credit codex (OpenAI) with the writing and lists only the codex trailers, but PR head 0a27ce2a also carries `Assisted-by: claude-code:claude-opus-5-5`; the record's own commit therefore contains Anthropic writing the summary omits. ADR 0003 requires one Assisted-by line per model whose writing remains, and ADR 0002's review record is public evidence of authorship and independence. Fix: name both trailers and the commit that carries the Claude line.

**Authorship** (`origin: first whole-change read`, `kind: correctness`).
**Fixed in `2ae394b6`.** The authorship summary now gives both
`Assisted-by:` trailers from `0a27ce2a`.

> minor at docs/reviews/2026-12-11-workflow-codex-implementer.md:68,149-151: The final verification round's table says 'PASS, no findings', but the text says GLM 'flagged the risk' of leaving the #PR placeholder and the placeholder is replaced by #363 in 0a27ce2a after the verified head a9dcf7e8. The record does not say whether the risk was a counted finding with a severity and disposition or a note; the table and text disagree, and the #363 edit has no recorded verification or acceptance evidence beyond that sentence. Fix: record the placeholder risk as a finding with severity/disposition or say it was a note, and record the #363 edit's acceptance evidence under the fix-verification rule or the step 8 read.

**PR number** (`origin: first whole-change read`,
`kind: consistency between parts`). **Fixed in `2ae394b6`.** GLM listed
the placeholder under uncertainties and counted no finding. The ADR
entry above records the only change to that file in `0a27ce2a`,
replacing `(#PR)` with `(#363)` for this pull request.

### Second whole-change read, GLM at `2ae394b6`

> major at docs/reviews/2026-12-11-workflow-codex-implementer.md:193-206 ("Fix rounds and whole-change read"; also "What changed and why" commit list ending at a9dcf7e8, and the header pin "through 0a27ce2a"): The record never accounts for the substantive rule changes shipped in the head commit 2ae394b6 itself: the codex-CLI-only-until-route-check restriction rewritten into workflow.md §2's route paragraph and "Design, rulings…" row, AI.md's GPT family and Astra rows, and the review-lanes approvals paragraph. These are the fix for the whole-change read's FAIL at 0a27ce2a (the API-route overclaim), yet they appear in no commit bullet, no tagged finding (origin/kind) with a disposition, no review or verification round (the last round covers 8bc93921..a9dcf7e8), and no part's fix-round count; the accounting section characterises the commit only as "this round's record fixes … review-only bookkeeping" while the header still pins coverage "through 0a27ce2a".

**Coverage of the route fix** (`origin: second whole-change read`,
`kind: consistency between parts`). **Upheld and fixed in `3e566ba9`.**
That commit extended the header and commit list through `2ae394b6`,
recorded both reads and counted the route change as the second Astra fix.

> minor at docs/reviews/2026-12-11-workflow-codex-implementer.md:64-71 (rounds 2v and "ADR and Astra fix verification") and the G6 / "ADR 0002, GLM major and DeepSeek minor" entries: Two fixes were verified by a different family than the seat that raised the finding: G6 (raised by GLM at glm-5.4 high, found in 1v) was fixed in 0aee7095 and verified only by DeepSeek at deepseek-flash high in 2v, and the DeepSeek minor on 022278f3 was fixed in a9dcf7e8 and verified only by GLM at glm-5.3 high. Workflow §2 "Model routing" requires that "Fix verification runs at the pin of the seat whose finding it verifies", which for a GLM finding means GLM's pin and for a DeepSeek finding DeepSeek's pin.

**Verification of minors** (`origin: second whole-change read`,
`kind: correctness`). **Clarified in `3e566ba9`.** G6 and the DeepSeek
minor on `022278f3` both closed under the minor stop rule (fix, record,
stop). Neither required verification by the seat that raised it. The
entries above identify the other family's later PASS in each case as
additional evidence.

### DeepSeek fix verification at `3e566ba9`

**PASS.** DeepSeek verified `0a27ce2a..3e566ba9` at the first read's
pin (`deepseek-flash` max). It marked both majors (the API route and
the missing D4 entry) and both minors (authorship and PR number)
**FIXED**. It raised two new minors in this record. Both are fixed here
under the minor stop rule (fix, record, stop), without re-verification.

- **First read's effort** (`origin: 3e566ba9`, `kind: correctness`,
  line 79). The table omitted the effort. The `review-lanes` skill
  requires the lane's own log to establish the model and effort for a
  conclusive verdict. The log confirms `deepseek-flash` at max, now
  recorded alongside the original FAIL.
- **GLM coverage** (`origin: 3e566ba9`, `kind: consistency between parts`,
  lines 197–199). The limits stopped at the scoped verification in
  `a9dcf7e8`. They now also give the scope and verdict of GLM's later
  whole-change read at `2ae394b6`.

### Coverage after the second read

**Both process findings of GLM's record verification at `3e566ba9` (table row "Verification of the record at `3e566ba9`") are closed.**

- **API route verification** (`origin: second read follow-up`,
  `kind: correctness`). DeepSeek verified the fix at the same pin it
  used when it raised the major, `deepseek-flash` max.
- **Review of the blocker ruling** (`origin: second read follow-up`,
  `kind: correctness`). The independent GLM refutation seat upheld
  the ruling with the Astra correction above.

**Convergence.** DeepSeek's blocker and two majors are closed, as is
GLM's major. The two new minors concerned this record alone. No
confirmed correctness or contract finding remains open.

Against base `66d10a13`, the candidate squash tree for head `3e566ba9`
is `e30f505d6a241a2eec8610f763fc400d3e22de14`, and for head `1b388335`
it is `26528001abb6aa6bea95bef11d327e49a6dc8e4c` (main has not moved, so
each equals its head tree). `3e566ba9`, `1b388335` and the commit after
it change only this record. GLM's whole-change read at `2ae394b6`
still covers the substantive diff under
[ADR 0002](../adr/0002-ai-use-and-attribution.md)'s review-only
bookkeeping rule. Final `AI-Reviewed-by:` credit requires a verdict
covering the landed tree.

**Target base moved.** `main` moved from `66d10a13` to `34dfe0e8` (#355: `check-workflows` and the CI split). #355 changed none of this change's files, and no contract this change relies on; the merge is clean, with squash tree `531c4c5dd4de824bfc6f9f7280c9c87fcc6b91e4` before this line. The whole-change read therefore still covers the candidate, and this line is review-only bookkeeping under ADR 0002.
