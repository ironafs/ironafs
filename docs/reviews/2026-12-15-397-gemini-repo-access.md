<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #397, Gemini seats with repository access

Class P. Branch `issue-397`. The change and its review are pinned to base
`697fbc12f71dcd31ee1b1806d8ed1d172964a318` on `main`, implementation
commit `2f26ee6f` and fix commit `a0760b22`.

## What the change does

It records the owner's decision of 2026-12-13 in `docs/workflow.md` §2
and the `review-lanes` skill. Gemini seats read the repository like the
codex, GLM and DeepSeek seats. The controller runs the CLI from a
tracked-only snapshot with its normal sign-in, with no dedicated
operating-system user and no extra sandbox. The brief's scope manifest
names the files the seat may read. After the run, the controller checks
the files read and the input size against the manifest, and the turn
count against the budget. Inlining the artefact with tools disabled stays
an option.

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

| Seat at `697fbc12..a0760b22` | Agent, served model and effort | Result |
|---|---|---|
| Implementation and fix | `codex`, `gpt-6.2-sol`, high | `2f26ee6f`, fix `a0760b22` |
| Non-author review, round 1 at `2f26ee6f` | `glm`, `glm-5.3`, high | FAIL, one major |
| Fix verification at `a0760b22` | `glm`, `glm-5.3`, high, same session | PASS, zero findings |

The implementation family was OpenAI. GLM wrote none of the change.
Quota headroom was unreported.

## Findings

**F1, major.** `origin:` the change. `kind:` contract. The new rule was
filed as a sub-bullet of the dated 2026-12-06 Neon decision, with no
owner attribution or date of its own. The record linked from that
decision plans a dedicated operating-system account, the opposite of the
new text. A reader could not establish who decided the rule, or when.
**Fixed** in `a0760b22`. The rule is its own Model routing bullet, dated
"(owner's decision, 2026-12-13)", and it names the plan it replaces. GLM
verified the fix in the same session and found no new defect.

GLM's uncertain items, checked by the controller at `a0760b22`:
`README.md`, `AI.md`, `AGENTS.md`, `CLAUDE.md` and `.github/` have no
passage that limits Gemini to inlined input without tools. `README.md`
names Gemini only in its table of model families.

## Consistency pass

EXECUTED `cargo xtask reuse-report 697fbc12..a0760b22`. It reports no
definitions; the change is prose. For prose that sets a review rule, the
review brief named what the rule governs: the rest of `docs/workflow.md`
§2 and §4, the `review-lanes` skill's brief template, judgement steps,
scope and "Did it run?" checks, `AI.md` and the ADRs. GLM checked the
change against each and found no remaining passage that restricts Gemini
to inlined input and no contradiction between the two files, apart from
F1.

## Checks

EXECUTED by the controller on macOS arm64, 2026-12-15 PST.
`cargo xtask check` exited 0 at `2f26ee6f`. The fix changes only
`docs/workflow.md`, and its link resolves.

## The first Gemini run with repository access

The run is the security seat's fix verification for the #395 design, on
2026-12-15. It used `gemini-4-neon-high` from a tracked-only clone at
`697fbc12`. The scope manifest named three files:
`docs/adr/0005-ironafs-os.md`, `crates/xtask/src/os/inventory.rs` and
`crates/xtask/src/os/inventory/tests.rs`.

| Check | Result |
|---|---|
| Files read | 14 reads, all of the three manifest files |
| Commands | five read-only commands, each reading one of the manifest files |
| Input | 107,595 tokens, with 29,907 thinking tokens |
| Turns | one conversation turn of 19 tool steps, within its time budget |
| Verdict | PASS, zero findings; check code and end marker echoed |

The lane's runner records every tool call for this check. Three earlier
Gemini seats that night also ran from tracked-only clones, before the
runner recorded tool calls; their input size and turn counts were
checked, and their reads were not recorded.

Written by claude-code:claude-opus-5-5.
