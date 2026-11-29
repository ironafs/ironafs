<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: GLM as a patch-only implementer

Class P. Branch `workflow-glm-implementer`. The initial review was on
`97f2ef5..e5f67ee`. The last verified head was `96b1e64`. The branch merged
main at `a8e69a0`, with `f410fc4` as the new base.

## What changed

- `docs/workflow.md` §2 adds `glm-5.4` at high effort for separate class I
  and P implementation tasks. GLM returns a complete unified diff, path
  inventory and any departure report. Read, Grep and Glob are confined to
  the approved snapshot. The lane has no shell, edit tools or web access.
  The controller checks the base, paths and contents, applies the patch
  unchanged, and accepts it only if its inventory matches. Missing or
  invalid outputs void the run. The controller runs the self-check and any
  required red and green checks, commits accepted patches, and sends back
  only the redacted evidence needed for a fix. A check whose deciding test
  did not run is void. S or R implementation needs class-specific owner
  approval, a passing IronAFS implementation calibration with a preset
  threshold, and an approved routing pin. The GLM S/R cell is empty.
- `docs/workflow.md` §2 counts retained writing and any implemented
  contract or design when selecting reviewers, even outside the diff.
  GLM can implement only if Zhipu held none of the pre-code seats. The
  first-reviewer order for GLM starts with GPT read-only, then a Claude
  seat, subject to the common authorship filter and fallback. Security
  seats use that same authorship rule. Their eligibility is checked when
  a contract or design is assigned and again if the authors change.
- `AI.md` adds the Zhipu implementer role and explains the patch-only
  scope. It counts contract authors and points the class I and S rows to
  the first eligible reviewer under §2. The class S row and model table
  use §2 for security-seat eligibility.
- `README.md` lists Claude as writing most of the code, GLM 5.4 as an
  I/P patch implementer and reviewer, and agy as the implementation
  fallback when codex is out of quota.
- ADR 0002 adds a dated correction. Its Context describes roles at
  acceptance, §2 gives the current assignments, and `glm` covers both
  roles.
- `.claude/skills/review-lanes/SKILL.md` counts contract authors, applies
  the same authorship rule to security reviews, and limits per-run
  implementer network grants to loopback on ephemeral ports.

## Dispatch gate

The patch sandbox must be built and checked before GLM can be dispatched
to implement. The rule is in `docs/workflow.md` §2 at `a8e69a0`.

> Every controller check that can execute patched code,
> including red, green and pre-commit checks, runs in a disposable sandbox
> that mounts only the task worktree. Exclude credentials and private
> material from the sandbox environment and deny access to host home
> directories, credential files, credential services and Git configuration.
> Network access is limited to task-local loopback on ephemeral ports,
> granted per run when a test named in the brief needs it. A check whose
> deciding test did not run is void. If the controller cannot establish
> these limits, the dispatch waits.

This change is policy text. It dispatches nothing to GLM.

## Seats and verdicts

The GPT logs report the codex CLI, `gpt-6.2-sol`, high. The DeepSeek
run receipts report headless Claude Code, `deepseek-flash`, max. The
DeepSeek response logs confirm the model ID. The DeepSeek lane ran at
`max`, as in earlier records, while §2's routing table gives `default` for
this seat; that mismatch is older than this change and is not settled
here. Both pins are uncalibrated
on IronAFS for this review. The lane files report no quota headroom.

Counts are blockers / majors / minors as labeled by each seat. GPT's
verification counts include the pre-existing security major while it was
open. DeepSeek labeled its status recaps in verifications 1 and 2 minor.
Those recaps are included in the table. Each recap restates findings that
are tracked individually below.

| Round | Seat | Served model and effort | Range | Result (B/M/m) |
|---|---|---|---|---|
| Review | First seat (`codex` CLI) | `gpt-6.2-sol`, high | `97f2ef5..e5f67ee` | FAIL (0/5/1) |
| Review | Second seat (`deepseek`) | `deepseek-flash`, max | `97f2ef5..e5f67ee` | FAIL (1/3/3) |
| Verification 1 | First seat (`codex` CLI) | `gpt-6.2-sol`, high | `e5f67ee..bb27b5d` | FAIL (0/4/1) |
| Verification 1 | Second seat (`deepseek`) | `deepseek-flash`, max | `e5f67ee..bb27b5d` | FAIL (0/4/5) |
| Verification 2 | First seat (`codex` CLI) | `gpt-6.2-sol`, high | `bb27b5d..127dad2` | FAIL (0/3/1) |
| Verification 2 | Second seat (`deepseek`) | `deepseek-flash`, max | `bb27b5d..127dad2` | FAIL (0/5/3) |
| Verification 3 | First seat (`codex` CLI) | `gpt-6.2-sol`, high | `127dad2..c821b0b` | FAIL (0/2/1) |
| Verification 3 | Second seat (`deepseek`) | `deepseek-flash`, max | `127dad2..c821b0b` | FAIL (0/2/3) |
| Verification 4 | First seat (`codex` CLI) | `gpt-6.2-sol`, high | `c821b0b..b84105d` | PASS (0/0/0) |
| Verification 4 | Second seat (`deepseek`) | `deepseek-flash`, max | `c821b0b..b84105d` | FAIL (0/1/1) |
| Verification 5 | First seat (`codex` CLI) | `gpt-6.2-sol`, high | `b84105d..96b1e64` | PASS (0/0/0) |
| Verification 5 | Second seat (`deepseek`) | `deepseek-flash`, max | `b84105d..96b1e64` | PASS (0/0/0) |

## Findings and dispositions

The corrected text in each commit and the next verdict supply the
acceptance evidence for these wording fixes. Findings repeated by both
seats are grouped. Initial findings concern the proposed change unless
marked pre-existing. Each verification number is also the fix-round number.

### Review at `e5f67ee`

- **Blocker, DeepSeek. Major, GPT.** “First-reviewer routing can select
  an author.” The new GLM row named GPT even if GPT wrote the contract
  or design. The first-reviewer filter also missed authors of other text.
  Kind: contract. `bb27b5d` removed the unconditional GPT assignment.
  `127dad2` applied the common filter to the preference and fallback
  orders. `c821b0b` made external contracts explicit in that filter.
- **Major, GPT.** “Pre-code seats can lose independence.” The GLM
  assignment could disqualify an earlier required contract or design
  review. Kind: contract. Fixed in `bb27b5d` by skipping GLM as implementer
  if Zhipu held any of those seats.
- **Major, GPT.** “The security-seat wording checks a narrower author
  set than §2.” Origin: pre-existing. Kind: contract. GPT recorded it as
  separate through verification 3 because the current GLM lane was I/P.
  DeepSeek found a direct conflict with the new authorship wording in
  verification 3. Fixed in `b84105d` across the workflow, `AI.md` and the
  skill. The common rule names eligible families and requires a recheck
  if authors change.
- **Major, both.** “Until a recorded calibration” had “no decision
  rule.” Kind: contract. `bb27b5d` named the owner, the calibration record
  and a pin. `127dad2` required a passing, lane-specific result and named
  the S/R pin row. `c821b0b` removed a contradictory “only” from that gate.
- **Major, both.** The allowlist “cannot constrain the code that
  allowlisted commands run.” Kind: missing mechanism. `bb27b5d` replaced
  GLM's write-and-run lane with a patch handoff. Later rounds addressed
  confinement and evidence for the controller's checks.
- **Major, DeepSeek.** `AI.md` “does not exclude the family that wrote
  the contract or design” when reviewing GLM's work. Kind: consistency
  between parts. `bb27b5d` added the exclusion. `b84105d` replaced the
  local summary with the authoritative routing and fallback.
- **Minor, DeepSeek.** “GLM for codex's or agy's” could name an author
  if GLM wrote a fix. Kind: consistency between parts. `127dad2` made the
  row conditional. `b84105d` removed its abbreviated routing list.
- **Minor, both.** “The public role summaries are stale.” Kind:
  consistency between parts. DeepSeek reported the README and ADR 0002
  separately. `bb27b5d` added GLM implementation and updated the README
  pin to 5.4. `127dad2` clarified that GLM reviews others' code and supplies
  patches. `c821b0b` added the Google fallback and the ADR correction.

### Verification 1 at `bb27b5d`

- **Major, GPT.** The GLM row “checks only authorship of the contract or
  design,” missing retained tests or docs. Origin: fix round 1. Kind:
  contract. Fixed in `127dad2` by sending every required seat through the
  general rule. The role labels were retained as defaults governed by
  that rule. GPT accepted them in verification 2.
- **Major, both.** A calibration could be recorded without “the result
  to meet the threshold.” Origin: carried from review. Kind: contract.
  Fixed in `127dad2` with a passing result against a preset threshold
  and an approved pin in the S/R implementation row.
- **Major, both.** “The controller applies each patch unchanged in the
  task's worktree, runs the checks there” without a sandbox. GPT also
  found no applied-diff check before execution, unredacted failure
  feedback, and a universal failing-test requirement. Origin: fix round
  1. Kind: contract. `127dad2` added diff checks, redacted feedback,
  rule 15 evidence and initial confinement. `c821b0b` put every check
  that can execute the patch in a disposable sandbox. `b84105d` and
  `96b1e64` completed the credential and network rules.
- **Major, DeepSeek.** “No shell beyond read-only git commands” left
  execution and writes possible. The lane also left web tools in scope.
  Origin: fix round 1. Kind: contract. `127dad2` reduced the tools to
  Read, Grep and Glob and denied shell and web access. `c821b0b` confined
  the remaining reads to the approved snapshot.
- **Major, DeepSeek.** The patch answer had “no did-it-run or validity
  rule.” Origin: fix round 1. Kind: contract. `127dad2` voided invalid
  diffs and added controller checks. `c821b0b` added missing and mismatched
  inventories and voided a check whose deciding test did not run.
- **Minor, DeepSeek.** “The implementer runs the rust-review checklist”
  even though the patch lane cannot run commands. Origin: fix round 1.
  Kind: consistency between parts. Fixed in `127dad2`. The controller
  runs and records the commands. GLM supplies the inventory and departures.
- **Minor, DeepSeek.** The review-lanes skill omitted “the contract.”
  Origin: fix round 1. Kind: consistency between parts. `127dad2` added
  it to the skill. `c821b0b` added it to the authoritative rule.
- **Minor, DeepSeek.** “GLM for codex's or agy's” was still unconditional.
  **Minor, both.** ADR 0002's “role pointer” was still stale. GPT also
  repeated that the README omitted the agy fallback and asked for an
  eligible-reviewer description of GLM. The README's “first reviewer of
  others' code” first appeared in `127dad2`. The other dispositions are
  under the initial review. The ADR correction was initially deferred,
  then made in `c821b0b`.

### Verification 2 at `127dad2`

- **Major, DeepSeek.** “Class I and P implementation only” contradicted
  “Before dispatching GLM for S or R” in the same cell. Origin: fix round
  2. Kind: contract. Fixed in `c821b0b` by removing “only” and keeping
  the higher-class gate.
- **Major, both.** “The authoritative authorship rule omits contracts
  written outside the diff.” Origin: fix round 2. Kind: consistency
  between parts. Fixed in `c821b0b` by counting an implemented contract
  regardless of where it was written. GPT also found the class I summary
  omitted the fallback. `c821b0b` named it and `b84105d` removed the
  misleading abbreviated list.
- **Major, both.** “Isolated task worktree” still shared host access.
  GPT also found “Those checks” covered only author self-check commands.
  Origin: residual from fix round 1, with incomplete confinement in fix
  round 2. Kind: contract. `c821b0b` required disposable isolation for
  every check that can execute patched code. The explicit environment
  restriction was restored in `b84105d`.
- **Major, DeepSeek.** “Read, Grep, Glob” had no path boundary. GPT
  included the same point in its patch-handoff major. Origin: fix round
  2. Kind: contract. Fixed in `c821b0b` by limiting reads to the approved
  task snapshot and excluding credentials and private material.
- **Major, DeepSeek.** The check policy lacked an explicit per-run grant
  and could pass with “the deciding socket test never run.” Origin: fix
  round 2. Kind: contract. `c821b0b` voided a check whose deciding test
  did not run. `b84105d` removed the exception for external network use.
  `96b1e64` made the loopback-only boundary explicit. The proposed grant
  beyond localhost was dropped because coding standards rule 15 forbids it.
- **Minor, DeepSeek.** The void rule missed “a missing path inventory”
  and an applied diff that disagreed with it. Origin: fix round 2. Kind:
  contract. `c821b0b` named both cases. `b84105d` required the match before
  acceptance and discard on mismatch.
- **Minor, both.** The “public role summaries” still needed the ADR
  correction. GPT also repeated the missing Google fallback. Fixed in
  `c821b0b` as recorded under the initial review.

### Verification 3 at `c821b0b`

- **Major, DeepSeek.** Security reviewers still had to have written
  “neither the design nor the code.” GPT continued to report its
  pre-existing major. Origin: pre-existing wording, now in direct
  conflict after fix round 3. Kind: contract. Fixed in `b84105d` as
  recorded under the initial review.
- **Major, DeepSeek.** The class S row still named “GLM, or GPT for
  Claude's work” as first reviewer, omitting the GLM-author route if the
  S/R gate is used. Origin: stale summary exposed by fix round 3. Kind:
  consistency between parts. Fixed in `b84105d` by directing readers to §2.
- **Major, GPT.** The “new network exception conflicts with coding
  standards rule 15,” and the sandbox wording “drops the explicit
  requirement to remove credentials from the environment.” Origin: fix
  round 3. Kind: contract. `b84105d` removed the exception and restored
  exclusion of credentials and private material from the environment.
  `96b1e64` made the network limit explicit again.
- **Minor, DeepSeek.** The codex row excluded “the design's family” but
  omitted the contract's family. Origin: stale row exposed by fix round
  3. Kind: consistency between parts. `b84105d` named both.
- **Minor, both.** The class I parenthetical after “fallback order” listed
  only preferred reviewers. Origin: fix round 3. Kind: consistency between
  parts. `b84105d` dropped the parenthetical and kept the reference to §2.
- **Minor, DeepSeek.** The procedure called the diff “an accepted patch”
  before checking the inventory. Origin: wording carried from fix round
  2, inconsistent with fix round 3's void rule. Kind: contract.
  `b84105d` required the match before acceptance and discard on mismatch.

### Verifications 4 and 5

- **Major, DeepSeek, verification 4.** The sandbox network limit became
  “a positive grant only.” Origin: fix round 4. Kind: contract. `96b1e64`
  restored the explicit limit to task-local loopback on ephemeral ports.
- **Minor, DeepSeek, verification 4.** The skill's “per-run network grant
  is still unqualified.” Origin: pre-existing wording left stale by fix
  round 4. Kind: consistency between parts. `96b1e64` limited the grant
  to loopback on ephemeral ports in the skill as well.

GPT passed verification 4. Both seats passed verification 5 on `96b1e64`
with zero findings. The two sentences in `96b1e64` use DeepSeek's proposed
wording. The findings were fixed. The logs record no formal withdrawal or
refutation.

## Convergence and owner permissions

In review order from the initial review through verification 5, GPT's
major counts were **5, 4, 3, 2, 0, 0**. Its verification 1–3 FAILs included
the pre-existing security major it considered separate at the time. With
that finding set aside, GPT had **3, 2, 1** active majors in those rounds.
DeepSeek's major counts were **3, 4, 5, 2, 1, 0**. Its initial blocker
closed in fix round 1 and neither seat raised another blocker. DeepSeek's
majors rose when the patch handoff added confinement and validity problems.
After verification 2 its majors narrowed to authorship and routing, then
to the missing network limit. Both seats converged in verification 5.

The verification briefs identify fix rounds 3–5 as owner-permitted. The
owner's answers were supplied for this record and dated 2026-11-29.

- “permit fix round 3 on the GLM-implementer workflow change”
- “permit fix round 4 on the GLM-implementer workflow change”
- “permit fix round 5 on the GLM-implementer workflow change”

The controller's requests and recommendations for those rounds were made
in chat and were not saved with the lane files, so this record gives only
the owner's answers. The change itself follows the owner's earlier answer
to a question about GLM's spare capacity, 2026-11-29: "Also implement"
(GLM may implement on its own task branches; GLM never reviews its own
work).

## Merge of main

`git diff --no-ext-diff --no-textconv --name-only 96b1e64 a8e69a0` listed
no file from the five-file change. A diff over those five paths with
`--exit-code` returned 0 and no output. The full `git diff` of
`96b1e64 a8e69a0` matched `97f2ef5 f410fc4` byte for byte, using
`--no-ext-diff --no-textconv` for both. The merge brought in only main's
changes. The five-file diff from `f410fc4` to `a8e69a0` matches the
pre-merge diff from `97f2ef5` to `96b1e64` byte for byte as well.

## Credit

Claude Code wrote the change and led the fixes. The branch trailers also
credit GPT and DeepSeek for fix text. That credit is supported by the
diff and the lane output. For example, GPT's replacement authorship
definition from verification 2 remains in `docs/workflow.md`. DeepSeek's
two replacement network sentences from verification 4 remain in the
workflow and review-lanes skill.

```text
Assisted-by: claude-code:claude-opus-5-5
Assisted-by: codex:gpt-6.2-sol
Assisted-by: deepseek:deepseek-flash
```

The review credit below records the two seats that passed the final
substantive text. Both families also supplied retained wording. Under
§2 and ADR 0002, these verdicts are extra reviews and cannot fill the
required independent seat.

```text
AI-Reviewed-by: codex:gpt-6.2-sol
AI-Reviewed-by: deepseek:deepseek-flash
```

## Unverified

- The briefs corroborate permission for fix rounds 3–5. The dated
  owner messages themselves, the controller's requests and recommendations,
  the pre-round convergence checks, and a judgement on the single-seat
  tail before fix round 5 are absent from the supplied lane files.
- The supplied lanes establish scoped verification through `96b1e64`.
  They do not establish a separate class P contract review, a final
  independent required review, or the fresh whole-change read required by
  step 8. The merge comparison checks file identity.
- No lane ran the GLM implementation launcher, patch handoff or sandbox.
  Read boundaries, credential isolation, task-local network enforcement,
  tool-mode support, patch output limits, handling of repeated patches,
  and execution of checks that need Git metadata remain unverified.
  Dispatches outside this change are outside the evidence.
- The DeepSeek seat left policy questions about the inactive S/R pin,
  shorthand role and authorship summaries, and pre-existing embargo and
  second-family wording as uncertain. It also left hypothetical future
  tests needing more than loopback as uncertain. None was a final finding.

Written by codex:gpt-6.2-sol for the maintainer.
