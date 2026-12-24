<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #397, Gemini seats with repository access

Class P. Branch `issue-397`. The change was reviewed from base
`697fbc12f71dcd31ee1b1806d8ed1d172964a318` on `main`: implementation
commit `2f26ee6f` and fix commits `a0760b22` (fix round 1) and `1fbebf6b`
(fix round 2). The branch then merged `main` at `cc1fd502`; the
whole-change read is pinned to target base `d33665df`.

## What the change does

It records the owner's decision of 2026-12-13 in `docs/workflow.md` §2
and the `review-lanes` skill. Gemini seats in the review lane read the
repository like the codex, GLM and DeepSeek seats. Gemini implementation
seats are unchanged. The controller runs the CLI from a tracked-only
snapshot with its normal sign-in, with no dedicated operating-system user
and no extra sandbox. The brief's scope manifest gives the expected files
and any wider read rule. After the run, the controller checks repository
reads against the manifest, the input size against the manifest and the
turn count against the budget. The CLI's own output from a step in the
same run is in scope; any other read outside the snapshot, such as
sign-in material or another project's files, voids the run. Inlining the
artefact with tools disabled stays an option.

Rules that applied to Gemini by name now apply to any seat without tools:
the judgement seat's primary-source passages and the research seat's
primary excerpts. The judgement seat's anonymity check now covers every
file in the scope manifest. Neon first, both same-effort Carbon fallback
cases, calibration disclosure and security-seat eligibility are
unchanged.

This decision replaces the plan in the
[2026-12-06 Neon record](2026-12-06-workflow-gemini-neon.md) for a
dedicated operating-system account. That record and the
[security-seat record](2026-11-22-gemini-security-seat.md) keep their
descriptions of the runs made under the earlier rule.

## Seats

| Seat | Revision | Agent, served model and effort | Result |
|---|---|---|---|
| Implementation | `2f26ee6f` | `codex`, `gpt-6.2-sol`, high | written |
| Fix round 1 | `a0760b22` | `codex`, `gpt-6.2-sol`, high | written |
| Fix round 2 | `1fbebf6b` | `codex`, `gpt-6.2-sol`, high | written |
| Non-author review, round 1 | `697fbc12..2f26ee6f` | `glm`, `glm-5.3`, high | FAIL, one major (uncalibrated on IronAFS) |
| Fix verification, round 2 | `2f26ee6f..a0760b22` | `glm`, `glm-5.3`, high, same session | PASS, zero findings (uncalibrated on IronAFS) |
| Fix verification, round 3 | `cc1fd502..1fbebf6b` | `glm`, `glm-5.3`, high, same session | PASS, zero findings (uncalibrated on IronAFS) |
| Whole-change read | `d33665df..91ea1f86` | `glm`, `glm-5.3`, high, fresh session | FAIL, record findings only (uncalibrated on IronAFS) |

The implementation family was OpenAI. GLM wrote none of the change. The
`glm-5.3` calibration covers code review, not document review, so each
GLM verdict here carries "uncalibrated on IronAFS". Quota headroom was
unreported.

## Findings

**F1, major.** `origin:` the change. `kind:` contract. The new rule was
filed as a sub-bullet of the dated 2026-12-06 Neon decision, with no
owner attribution or date of its own. The record linked from that
decision plans a dedicated operating-system account, the opposite of the
new text. A reader could not establish who decided the rule, or when.
**Fixed** in `a0760b22`. The rule is its own Model routing bullet, dated
"(owner's decision, 2026-12-13)", and it names the plan it replaces. GLM
verified the fix in the same session and found no new defect.

**F2.** `origin:` the change, found after round 2 by the controller in
the recorded tool calls of a Gemini run (below). `kind:` contract. The
new "Did it run?" check said "A read outside the manifest voids the run."
The run read only repository files and two files of the CLI's own state:
its spooled output of earlier command steps in the same run, which the
CLI writes and reads whenever a command's output is long. Read literally,
the check voided nearly every Gemini run that executes a command, and it
left unclear whether a brief's "any file in the clone" rule counts as the
manifest. **Fixed** in `1fbebf6b`. Repository reads are checked against
the manifest's named files and any wider read rule. The CLI's own output
from a step in the same run is in scope. Any other read outside the
snapshot, including sign-in material or another project's files, voids
the run. GLM verified the fix in the same session, found the rule still
strict and no new defect.

GLM's uncertain items, checked by the controller at `a0760b22`:
`README.md`, `AI.md`, `AGENTS.md`, `CLAUDE.md` and `.github/` have no
passage that limits Gemini to inlined input without tools. `README.md`
names Gemini only in its table of model families.

## Convergence note

Round 3 concluded with the fix-2 verification. GLM's counts: round 1,
one major (contract); round 2, zero; round 3, zero. Neither fix
introduced a finding that a later round raised. F2 came from the
controller's reading of a run's tool calls, not from a review round; it
is a contract finding like F1, so the kind did not drift. No fix round
past the second was needed.

## Whole-change read

The branch merged `main` after review began and completed two fix
rounds, so step 8's read applies. Before it, the step 3 re-check on the
merged tree found no changed contract: `main` had added only #381's
event-encoder tests and review record.

| Item | Value |
|---|---|
| Seat | `glm`, `glm-5.3`, high, fresh session (uncalibrated on IronAFS) |
| Target base | `d33665df22c2b2b66f1555e7fd4cb1b290e18833` |
| PR head | `91ea1f861bbd1da88c3eda3cbf471d8b4f51fb4f` |
| Candidate squash tree | `da0fbefefcd535a70abd0a16a3e6681c23038908` |
| Files read | the full diff from the base (`docs/workflow.md`, the `review-lanes` skill, this record, the review index); the merge commit against both parents; each branch commit; and the governing records it cites |
| Verdict | FAIL: no defect in the rule text, the merge lost nothing and nothing private landed; eight record findings |

The record findings, each fixed in this revision of the record:

- W1. The GLM verdicts lacked "uncalibrated on IronAFS"; added.
- W2. The section on the first run claimed it was the first Gemini run
  with repository access. The
  [#393 record](2026-12-13-393-inventory-reader.md) records an earlier
  one, its security verification 4 on 2026-12-13, with verification 5,
  under the owner's approval in chat; the
  [#402 record](2026-12-14-402-header-mirror-check.md) records another.
  The section now describes the first run whose tool calls were recorded
  and counts the earlier runs.
- W3. The review index said one fix round; it now says two.
- W4. The convergence note was missing; added above.
- W5. The turn check cited a time budget, not §4's turn budget; the
  section now gives the count against §4.
- W6. The seat table's range left out `1fbebf6b`, and the checks named no
  revision; both now carry their pins.
- W7. The summary dropped "in the review lane"; restored.
- W8. This read's own entry was missing; this section adds it.

Every change after `91ea1f86` is to this record and the review index, so
the read carries forward to the landing candidate.

The corrections are review-only bookkeeping under ADR 0002: they change
only this record and the review index, not the change itself, so the
controller did not count them as a third fix round. GLM verified them in
the read's session: W1 to W7 fixed, and W8 fixed in form. Its one new
item said the read had been made by another family. That is refuted: the
lane's run log and every message of its transcript name the served model
`glm-5.3`.

The branch merged `main` again after #389 landed (`0830eeaf`), keeping both review index rows. `main` had added only #389's state-test change and record, which touch no contract this change relies on. The reuse rows for `d554e5c5..0830eeaf` are identical in status, identity and kind to those the read covered, the substantive diff is unchanged, and the read carries forward on that basis.

## Consistency pass

EXECUTED `cargo xtask reuse-report d33665df..1fbebf6b`, from the merge
base after the merge of `main`. It reports no definitions; the change is
prose. For prose that sets a review rule, the review brief named what the
rule governs: the rest of `docs/workflow.md` §2 and §4, the
`review-lanes` skill's brief template, judgement steps, scope and "Did it
run?" checks, `AI.md` and the ADRs. GLM checked the change against each
and found no remaining passage that restricts Gemini to inlined input and
no contradiction between the two files, apart from F1.

## Checks

EXECUTED by the controller on macOS arm64, 2026-12-15 PST.
`cargo xtask check` exited 0 at `2f26ee6f` and at `91ea1f86`. The fixes
change only `docs/workflow.md` and the `review-lanes` skill, and the new
link resolves.

## Gemini runs with repository access

Gemini seats first read a tracked-only clone on 2026-12-13, for the
#393 security verifications 4 and 5, and then for later seats such as
the #402 design security seat; each was a named departure until this
change, and their reads were not recorded. On 2026-12-15 three more seats ran the same way before the
lane's runner recorded tool calls; their input size and turn counts were
checked, and their reads were not recorded.

The first run whose tool calls were recorded is the security seat's fix
verification for the #395 design, on 2026-12-15. It used
`gemini-4-neon-high` from a tracked-only clone at `697fbc12`. The scope
manifest named three files: `docs/adr/0005-ironafs-os.md`,
`crates/xtask/src/os/inventory.rs` and
`crates/xtask/src/os/inventory/tests.rs`.

| Check | Result |
|---|---|
| Files read | 14 reads, all of the three manifest files |
| Commands | five read-only commands, each reading one of the manifest files |
| Input | 107,595 tokens, with 29,907 thinking tokens |
| Turns | the CLI reports one turn; the run took 19 tool steps, above §4's 8–12 for a fix verification. Recorded as over budget; the run completed and its reads stayed in scope |
| Verdict | PASS, zero findings; check code and end marker echoed |

A later run, the security seat of the #415 code review, read repository
files and two files of the CLI's own spooled output of earlier steps in
that run, which led to F2.

Written by claude-code:claude-opus-5-5.
