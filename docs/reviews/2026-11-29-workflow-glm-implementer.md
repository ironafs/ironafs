<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: GLM as a patch-only implementer

Class P. Branch `workflow-glm-implementer`. The initial review was on
`97f2ef5..e5f67ee`, and scoped verifications ran through `96b1e64`. The
branch merged main at `a8e69a0`, with `f410fc4` as the new base. Fix round
6 is `06cf2df`. GLM's whole-change read (§3, step 8) ran at `06cf2df`, and
fix round 7 (`6bbba35`, `1fcfeb5`) answers it. GLM verified round 7 in
the same session; fix round 8 (`da9620c` and the commit that updates this
record) answers that verification. A fresh GLM whole-change read at the
round 8 pins is pending.

## What changed

- `docs/workflow.md` §2 adds `glm-5.4` at high effort for separate class I
  and P implementation tasks. GLM returns a complete unified diff, path
  inventory and any departure report. Read, Grep and Glob are confined to
  a snapshot of the task's current base, which the controller prepares
  for each patch. The lane has no shell, edit tools or web access. The
  first base is the brief's; each accepted patch is committed and becomes
  the base of the next, so a rule 15 failing test is a patch of its own,
  red at its commit and green at the fix's.
  The controller checks the base, paths and contents, applies the patch
  unchanged, and accepts it only if its inventory matches. Missing or
  invalid outputs void the run. The controller runs the self-check and any
  required red and green checks, commits accepted patches, and sends back
  only the redacted evidence needed for a fix. A check whose deciding test
  did not run is void. Any run of the code of a change GLM wrote code for,
  by the controller or by a seat, is sandboxed (§2). §5 repeats that
  scope and says why CI's runs on GitHub's hosted runners are outside it.
  S or R implementation needs class-specific owner
  approval, a passing IronAFS implementation calibration with a preset
  threshold, and an approved routing pin. The GLM S/R cell is empty.
- `docs/workflow.md` §2 counts retained writing and any implemented
  contract or design when selecting reviewers, even outside the diff.
  GLM can implement only if Zhipu held none of the pre-code seats. The
  first-reviewer order for GLM starts with GPT read-only, then a Claude
  seat, subject to the common authorship filter and fallback. Security
  seats use that same authorship rule. Their eligibility is checked when
  a contract or design is assigned and again if the authors change. The
  codex implementer row and the GLM first-reviewer row send seat choice
  to "Seats by class"; the first-reviewer row names GLM as the default
  for code it did not write.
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
to implement. The rule is in `docs/workflow.md` §2 as of `6bbba35`.

> Any run of code from a change GLM wrote code for, by the controller or
> by any seat, happens in a disposable sandbox that mounts only the task
> worktree: the controller's red, green and pre-commit checks, a seat's
> reproduction, and any other run reported as EXECUTED (§3c). Exclude
> credentials and private material from the sandbox environment and deny
> access to host home directories, credential files, credential services
> and Git configuration. Network access is limited to task-local loopback
> on ephemeral ports, granted per run when a test named in the brief needs
> it. A check whose deciding test did not run is void. If the controller
> cannot confine the lane's reads as above, the dispatch waits; if a run
> cannot be held to these limits, that run waits.

This change is policy text. It dispatches nothing to GLM.

## Seats and verdicts

The GPT logs report the codex CLI, `gpt-6.2-sol`, high. The DeepSeek
run receipts report headless Claude Code, `deepseek-flash`, max. The
DeepSeek response logs confirm the model ID. Both pins are uncalibrated
on IronAFS for this review. The lane files report no quota headroom.

**Pins.** Every seat here reviewed or verified a class P change. In §2,
"Model routing", that seat is the row "Class I and P required reviews, P
contracts, refutations and verifications on I and P work", whose pins are
`gpt-6.2-sol`, high; `glm-5.4`, high; and `deepseek-flash`, default.
DeepSeek's `max` is its pin only in the strongest row, and none of this
change's seats is in that row. The GPT runs and GLM's `glm-5.4` read were
at their pin. The DeepSeek runs were not: they served `max` where the pin
is `default`. The review-lanes skill's did-it-run check asks that the
served effort be the pinned one and treats a run that fails a check as
void. §2's precedence line says a required review starts "at the standard
tier or above"; this record does not read that line as setting aside the
did-it-run check. So the DeepSeek verdicts are not
counted as conclusive runs at the seat's pin. Their findings were checked
at source like any other finding, and the dispositions below stand on that
check, not on DeepSeek's verdicts. Their counts stay in the tables and the
convergence note as information. DeepSeek also has retained text in the
change, so it could not hold a required seat on this tree in any case.
The first GLM whole-change read served `glm-5.3`, not the pin, and is not
counted either.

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
| Whole-change read, not counted | GLM | `glm-5.3` (not the pin) | `f410fc4..f89cfbe` | four minors |
| Fix round 6 | (no scoped verification; covered by the next row) | | `f89cfbe..06cf2df` | |
| Whole-change read (step 8) | GLM | `glm-5.4`, high | `f410fc4..06cf2df` | FAIL (0/4/4) |
| Verification 7 | GLM, same session as the read | `glm-5.4`, high | `06cf2df..1fcfeb5` | FAIL (0/1/3); the eight round 7 findings and round 6's four fixes all held |
| Verification 8, and the fresh whole-change read (step 8) | GLM, fresh session | `glm-5.4`, high | `f410fc4` to the round 8 head | pending |

GLM's `glm-5.4` read at `06cf2df` pinned the target base `f410fc4` (the
merge base with `main`, and `main`'s head), the head `06cf2df`, and the
candidate squash tree `627bdac2d5ce438a0e1310ea5476561a6f3c33bb`. That is
the tree of `06cf2df`, since the base is `main`'s head. It read the whole
diff `f410fc4..06cf2df`, which covers these files:

- `.claude/skills/review-lanes/SKILL.md`
- `AI.md`
- `README.md`
- `docs/adr/0002-ai-use-and-attribution.md`
- `docs/reviews/2026-11-29-workflow-glm-implementer.md`
- `docs/reviews/README.md`
- `docs/workflow.md`

Those pins are stale for the candidate: fix rounds 7 and 8 changed
substantive text in `docs/workflow.md` and `AI.md` after `06cf2df`. The
fresh read's pins, to be filled in by the controller when it runs:

- target base: pending;
- head: pending;
- candidate squash tree: pending;
- files read: pending;
- verdict: pending.

GLM is the one family with no text in the change.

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

### Whole-change read on `glm-5.3`, and fix round 6

A GLM whole-change read ran at `f89cfbe` on `glm-5.3`, the GLM lane's
default model, instead of the pinned `glm-5.4`. It is not counted as a
seat. The controller fixed its four minor findings in `06cf2df` without
first asking the owner for a sixth fix round. That was the controller's
error; it was disclosed to the owner, who then permitted round 6 (below).
No verification scoped to round 6 ran; the `glm-5.4` read covers its text.
That read raised nothing against fixes 1, 2 and 4, and fix 3 is replaced
under m4 below.

1. **Minor, GLM (`glm-5.3`).** The GLM implementer row asked for "the
   approved pin" in the class S and R implementation row, whose GLM cell
   is empty, without saying the gate stays shut while it is. Origin: fix
   round 2. Kind: contract. `06cf2df` says the cell stays empty until an
   approved pin is written into it, and GLM takes no S or R task until
   then.
2. **Minor, GLM (`glm-5.3`).** `AI.md` and the review-lanes skill still
   defined authorship by "any of its text", while §2 counts retained
   text. Origin: pre-existing wording, out of step with §2 since fix
   round 3. Kind: consistency between parts. `06cf2df` says "retained
   text or code" in both.
3. **Minor, GLM (`glm-5.3`).** The record did not say that DeepSeek ran
   at `max` where its pin is `default`. Origin: the record. Kind: other
   (record). `06cf2df` added a sentence that left the point unsettled;
   fix round 7 replaces it (m4).
4. **Minor, GLM (`glm-5.3`).** The record did not give the owner's
   request that started the change. Origin: the record. Kind: other
   (record). `06cf2df` added the owner's answer "Also implement".

The acceptance evidence for each is the corrected text at `06cf2df`.

### Whole-change read at `06cf2df` (`glm-5.4`), and fix round 7

Fix round 7 is `6bbba35` (workflow and `AI.md`) and the record commit that
follows it. Every fix is written in the author's own words, so GLM keeps
no text in the change and stays the independent seat. The acceptance
evidence for each is the corrected text named below, to be checked by
GLM's verification in the same session.

- **Major, GLM. M1.** A task could need several patches (rule 15's
  failing test, then its fix), but every patch was "against the brief's
  base", so a later patch had no defined base and the red-then-green
  evidence could not be produced as written. Origin: fix round 2, where
  the failing-test-first patch was added. Kind: contract. `6bbba35`, in
  §2's GLM paragraph: the first base is the brief's; each patch is
  complete against the task's current base; each accepted patch is
  committed and becomes the base of the next, and a void or discarded
  patch leaves it unchanged. The failing test is a patch of its own, its
  red run recorded at its commit and the green run at the fix's commit.
  The GLM implementer row now says each accepted patch becomes the next
  base, in place of "the applied patches".
- **Major, GLM. M2.** The sandbox rule covered only the controller's
  checks, while a seat may run code to settle a runtime claim (§2,
  §3c's EXECUTED) and §5 has builds on the development machine. Origin:
  fix round 3, which scoped the sandbox to controller checks. Kind:
  contract. `6bbba35`: the rule covers any run of the code of a change GLM
  wrote code for, by the controller or by any seat, naming reproductions
  and EXECUTED runs; a run that cannot be held to the limits waits. §5
  points to that sandbox.
- **Major, GLM. M3.** The Credit section gave `AI-Reviewed-by` lines for
  GPT and DeepSeek, whose last passes covered `96b1e64`, while `06cf2df`
  changed substantive text afterwards in `AI.md`, the review-lanes skill
  and `docs/workflow.md`. Origin: the record, made stale by fix round 6.
  Kind: other (credit). Fixed in the Credit section below: no review
  credit on this tree yet.
- **Major, GLM. M4.** The record did not cover fix round 6: its findings
  had no origin, kind, disposition or evidence, and only rounds 3–5 had
  a recorded permission. Origin: fix round 6. Kind: other (record).
  Fixed by the round 6 section above, the rounds table and the
  permissions below.
- **Minor, GLM. m1.** §2's role row "First reviewer of implemented code |
  GLM" was unqualified, while `AI.md`'s model table and the README say
  "others' code", and the record said the role labels were defaults under
  the authorship rule without the text saying so. Origin: pre-existing
  row, left unqualified once GLM could write code. Kind: consistency
  between parts. `6bbba35` names GLM there for code it did not write and
  says the row is a default that follows "First reviewer, by author";
  `AI.md`'s role table says the same.
- **Minor, GLM. m2.** The codex implementer row still excluded only
  OpenAI and the contract's or design's family. Origin: pre-existing row,
  carried by fix round 4. Kind: consistency between parts. `6bbba35`
  sends its seats to "Seats by class", which excludes every family that
  wrote any of the change.
- **Minor, GLM. m3.** "The approved task snapshot" was defined nowhere,
  no step approved it, and nothing said what happens if it cannot be
  enforced. Origin: fix round 3. Kind: contract. `6bbba35` replaces it
  with a snapshot of the task's current base that the controller prepares
  for each patch, and says the dispatch waits if the lane's reads cannot
  be confined to it.
- **Minor, GLM. m4.** The record counted DeepSeek verdicts whose served
  effort was not the pin. Origin: the record, and fix round 6's sentence.
  Kind: other (record). Checked at source: the seat is in the class I and
  P review row, where DeepSeek's pin is `default`; `max` is the strongest
  row's. The "Pins" paragraph above says so and gives the consequence:
  the DeepSeek verdicts are not counted as conclusive runs at the pin.

### Verification 7 (`glm-5.4`, same session), and fix round 8

GLM found all eight round 7 findings fixed and round 6's four fixes still
correct, and raised the findings below. Fix round 8 is `da9620c` (§5) and
the record commit that follows it, written in the author's own words. The
acceptance evidence for each is the corrected text named below; the fresh
whole-change read checks it.

- **Major, GLM. N1.** The record planned the credit on a verification in
  the read's own session, but step 8 asks for a fresh whole-change read
  when the substantive diff changes and for new pins when the head moves.
  Round 7 changed `docs/workflow.md` and `AI.md`, so the read's pins at
  `06cf2df` no longer describe the candidate, and the Unverified section
  still listed the fresh read as missing. Origin: fix round 7, in the
  record. Kind: other (record and merge gate). Fixed in the rounds table,
  the pins list above and the Credit and Unverified sections: verification
  7 is recorded as holding for its twelve checks but not covering the
  final tree, and credit and step 8 both wait on a fresh GLM session's
  read at new pins, left as placeholders.
- **Minor, GLM. N2.** §5's new sentence said all code from a change GLM
  wrote code for runs only in the sandbox, which CI does not do and which
  is wider than §2's rule. Origin: fix round 7. Kind: consistency between
  parts. `da9620c` limits the sentence to runs by the controller or a
  seat, as §2 does, and states CI's facts from `.github/workflows/ci.yml`:
  `pull_request` runs on GitHub's hosted runners, top-level permissions
  empty and each job `contents: read`, and no secrets referenced. The
  author judged that this meets the rule's purpose, which is keeping the
  code from the maintainer's host, credentials and private material, and
  says that the runners' network is not loopback-only. Code that has
  landed is treated as reviewed code.
- **Minor, GLM. N3.** The step 8 read's entry gave pins and a verdict but
  not the files read. Origin: fix round 7, in the record. Kind: other
  (record). The seven files of `git diff --name-only f410fc4 06cf2df` are
  now listed under the rounds table.
- **Minor, GLM. N4.** The rounds 6 and 7 permission entry gave the request
  and the answer, but not the recommendation or the convergence check made
  before asking. Origin: fix round 7, in the record. Kind: other (record).
  The entry now has both, and round 8 has its own entry below.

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
the owner's answers.

For rounds 6 and 7 the controller asked the owner to permit round 6
retroactively, disclosing that `06cf2df` had been made without asking,
and to permit round 7 for the `glm-5.4` read's findings, with each fix
written in the author's own words so that GLM stays the independent seat,
and GLM verifying in the same session. The controller recommended both:
round 6 retroactively, and round 7 for the read's eight findings. Its
check before asking: the `glm-5.4` read found 4 majors on a change whose
earlier seats had converged, and GLM was the only family without text in
the change. The owner's answer, 2026-11-29:

- “permit fix rounds 6 and 7 on the GLM-implementer workflow change”

For round 8 the controller asked the owner to permit a fix round for
GLM's four findings on round 7, written in the author's own words, and
recommended it, followed by a fresh `glm-5.4` session doing step 8's
whole-change read at the new pins, which also verifies the round. Its
check before asking: GLM's read at `06cf2df` found 4 majors and 4 minors;
its same-session verification found all eight fixed and round 6's four
fixes still correct, with one new major, a process point about the
record, and three minors. The owner's answer, 2026-11-29:

- “permit fix round 8 on the GLM-implementer workflow change”

Convergence after the `glm-5.4` read: GLM, the one counted seat on this
tree, reported 0 blockers, 4 majors and 4 minors. Two majors (M3, M4) and
one minor (m4) concern the record, and arose from it or from fix round 6.
The other two majors are contract gaps from fix rounds 2 and 3 that the
earlier seats did not raise. The kinds moved from authorship and routing
to the patch sequence, the sandbox's scope and the record's accounting.
Earlier rounds' counts are in the convergence note above; DeepSeek's are
information only (see "Pins").

Convergence after verification 7: GLM's majors went from 4 to 1, and its
minors from 4 to 3. All four findings came from fix round 7; the major
and two minors concern the record, and one minor (N2) is a §5 sentence.
No finding concerned the patch sequence or the sandbox rule themselves.

The change itself follows the owner's earlier answer to a question about
GLM's spare capacity, 2026-11-29: "Also implement" (GLM may implement on
its own task branches; GLM never reviews its own work).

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

No review credit applies to this tree yet. GPT's and DeepSeek's last
passes covered `96b1e64`. Fix rounds 6 and 7 changed substantive text in
`docs/workflow.md`, `AI.md` and the review-lanes skill after it, and
those changes were not verified by either seat, so neither verdict covers
the candidate tree under ADR 0002. Both families also have retained text
in the change, so neither can hold the required independent seat, and the
DeepSeek runs were off-pin (see "Pins").

GLM's same-session verification of fix round 7 found its eight fixes and
round 6's four fixes correct, but it was made at `1fcfeb5`, before round 8
changed `docs/workflow.md`, and in the session of the earlier read, so it
does not cover the final tree. The credit, and step 8, wait on a fresh
GLM session's whole-change read at `glm-5.4`, high, at the pins of the
final candidate. If that read passes on the final tree, the line is:

```text
AI-Reviewed-by: glm:glm-5.4
```

## Unverified

- The briefs corroborate permission for fix rounds 3–5. The dated
  owner messages themselves, the controller's requests and recommendations,
  the pre-round convergence checks, and a judgement on the single-seat
  tail before fix round 5 are absent from the supplied lane files.
- The supplied lanes establish scoped verification through `96b1e64`.
  They do not establish a separate class P contract review. The merge
  comparison checks file identity.
- GLM's `glm-5.4` read at `06cf2df` and its verification of round 7 were
  made before round 8. The fresh whole-change read at the final pins,
  which step 8 needs and which is also the final independent required
  review, has not run yet.
- No lane ran the GLM implementation launcher, patch handoff or sandbox.
  Read boundaries, credential isolation, task-local network enforcement,
  tool-mode support, patch output limits, the patch sequence that fix
  round 7 defines, and execution of checks that need Git metadata remain
  unverified. Dispatches outside this change are outside the evidence.
- The author of fix round 7 did not see the `glm-5.3` read's output. Its
  head (`f89cfbe`, the parent of `06cf2df`) and its four findings are
  taken from the controller's brief and from `06cf2df` itself.
- The DeepSeek seat left policy questions about the inactive S/R pin,
  shorthand role and authorship summaries, and pre-existing embargo and
  second-family wording as uncertain. It also left hypothetical future
  tests needing more than loopback as uncertain. None was a final finding.

Written by codex:gpt-6.2-sol for the maintainer, and updated for fix
rounds 6 to 8 by claude-code:claude-opus-5-5.
