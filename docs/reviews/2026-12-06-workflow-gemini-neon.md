<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: Gemini seats on Neon, with Carbon as the fallback

Class P. Branch `workflow-gemini-neon`, base
`d3244c96c6a282e5662587478af39ec0139c36ed`.

## What the change does

- Every Gemini review, verification, refutation and judgement seat, and
  Gemini implementation, moves from the Carbon pins to Neon at the same
  effort (`docs/workflow.md` §2, "Model routing"): `gemini-4-neon-medium`
  for class I and P seats, `gemini-4-neon-high` for class S and R seats,
  the strongest row and the security seats. The light rows are unchanged.
- Carbon at the same effort takes a seat in two recorded cases only: a
  Neon run was void or INCONCLUSIVE, or the controller recorded, before the
  seat's first Gemini run, why the seat needs Carbon. The record links the
  runs; a Neon run that reached PASS or FAIL is not followed by a Carbon run
  for the first case; fix verification and the tail and split rules follow
  the same fallback; Carbon counts as Gemini's availability when Neon is
  unavailable.
- Every Gemini verdict carries "uncalibrated on IronAFS" unless a
  calibration covers its pin, effort and kind of seat. Today only Carbon
  Medium is calibrated, for code reviews and security reviews. "Changing a
  pin" names the owner's dated exception.
- Gemini still reads the artefact inlined, without tools, as before.
- `AI.md`, the `review-lanes` skill and `README.md` say the same.

## Why

The owner's decision, 2026-12-06, verbatim: "I would like Neon in place of
Carbon going forward, it's cheaper and almost on par with Carbon ... if
carbon needs to finish this ones, it can still do it, though I do prefer
Neon", and, on the draft: "carbon can still be used for hard cases or when
neon can't do it for some reason". The owner also accepted the
recommendation that the change say Neon is not yet calibrated on IronAFS.

## Review

The change was written by the controller (Claude). The required seats were
GPT read-only and GLM, neither of which wrote any of it. Every verdict is a
document review and is recorded "uncalibrated on IronAFS". Quota headroom:
not reported by either lane. Each seat kept one session for all its rounds.

| Round | Input | GPT (`gpt-6.2-sol` high, codex CLI, read-only) | GLM (`glm-5.4` high) |
|---|---|---|---|
| 1 | `d3244c96..b7691434` | FAIL: 1 blocker, 10 majors, 3 minors | FAIL: 3 majors, 7 minors (see below) |
| 2 (fix round 1) | `b7691434..2398f6d9` | FAIL: 2 fixed; the blocker and 9 majors partly; 1 new major, 1 new minor | FAIL: 1 new major, 7 minors |
| 3 (fix round 2) | `2398f6d9..02707610` | FAIL: 5 majors fixed; the blocker and 5 majors partly; 1 new major | PASS, 5 minors |
| 4 (after the owner's split) | `d3244c96..555513e3`, the whole reduced change | PASS, 3 minors | PASS, 2 minors |

GLM's first round-1 run failed the lane's gate: the controller had passed
text ending in its own check code to the lane, and the model echoed it.
The same session was resumed for the verdict, and the gate passed. The
controller's mistake; nothing in the review changed.

**Findings and dispositions.** Every finding was checked at its source.
Fixes were written in the controller's words.

- Round 1, origin: the change. The first draft also moved Gemini seats to
  read a sandboxed snapshot of the repository instead of inlined text.
  Both seats found that rule incomplete as a public rule (contract): what
  the sandbox refuses, git history in a clone, web access, the canary's
  stop condition, the evidence path for diffs and uncommitted drafts, and
  judgement anonymity. Both found the Carbon fallback without a checkable
  trigger or decider (contract), Carbon High presented as calibrated
  (correctness), the benchmark rule contradicted (consistency between
  parts), the light and implementation rows swept in (contract), and
  summaries in `AI.md` and `README.md` out of step (minor).
- Round 2, origin: partly fixed, or introduced by fix round 1. Fix round 1
  exempted judgement seats from the sandbox without disabling their file
  tools (GLM, new major); the canary, input and routing rules were partly
  fixed.
- Round 3, origin: partly fixed, or introduced by fix round 2. GPT's
  blocker stood: the only working sandbox kept agy's own configuration
  readable, and with it agy's login and earlier transcripts, which
  conflicts with `AGENTS.md`'s "No secrets" and private-material rules,
  and wording could not remove it. Two of the five partly fixed majors
  depended on it.
- **Convergence and the owner's decision.** GPT's open majors went 10, 10, 6; the
  sandbox text kept producing findings because of a hole in the mechanism
  beneath it. After fix round 2, the controller recommended a split. The
  owner's answer, 2026-12-06: "split the Neon change as recommended". The
  sandbox text was removed; Gemini keeps reading inline; repository access
  becomes its own change later, under a dedicated operating-system account
  whose own agy login is the only one in reach.
- Round 4, origin: the reduced change. Minors only: Carbon Medium's
  calibrations named exactly (code reviews and security reviews, not
  judgement); the live-trial note no longer called an exception; the record
  links a Neon run only where one exists. Fixed in `9b468b08` and not
  re-verified (the stop rule's minor-only case).
- Not changed, recorded: the accepted experiment plan
  (`docs/research/2026-12-03-per-account-identities-experiment-plan.md`)
  still names the old Carbon pins; it tells its controller to recheck the
  live §2 at pickup. The gap that agy's envelope does not name the served
  model predates this change, which keeps the existing text.

**Credit.** Both seats' last round passed on the final text, with minors
fixed as recorded and nothing else changed: GPT (`codex:gpt-6.2-sol`) and
GLM (`glm:glm-5.4`).
