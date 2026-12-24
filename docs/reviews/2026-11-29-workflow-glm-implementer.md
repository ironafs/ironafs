<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: seat and role rules for GLM-written code

Class P. Branch `workflow-glm-implementer`. The initial review was on
`97f2ef5..e5f67ee`, and scoped verifications ran through `96b1e64`. The
branch merged main at `a8e69a0`, with `f410fc4` as the new base. Fix round
6 is `06cf2df`. GLM's whole-change read (§3, step 8) ran at `06cf2df`, and
fix round 7 (`6bbba35`, `1fcfeb5`) answers it. GLM verified round 7 in
the same session; fix round 8 (`da9620c` and the commit that updates this
record) answers that verification. The branch then merged main again at
`0112369`, with `e4cb3d5` as the new base. A fresh GLM whole-change read at
`0112369` found one major and nine minors; fix round 9 (`508ecb7` and the
commit that updates this record) answers it. A further fresh read, at
`7f2dd6c`, found one major and seven minors. The owner then split the
change (2026-11-29, "workflow change: split as recommended"): fix round 10
(`da808ce` and the commit that updates this record) keeps the seat and
role rules and removes the patch-and-sandbox protocol, which moves to the
patch protocol issue (#282). A fresh read at `fd9953c` passed with eight
minors; fix round 11 (`6431711` and the commit that updates this record)
fixes seven of them and leaves the eighth, the unfilled issue number,
open until that issue is filed. Under the stop rule no further review
round followed. The branch then merged main a third time, at `8c0cbad`
(`06bfc0b`); GLM's scoped check of that merge and of this record's new
sections passed with seven record minors; the patch protocol issue was
filed as #282 and its number filled in (`f2e4a2a`); and a record-only fix
round, with the owner's permission, fixed the seven (`5ebda4c`), verified
by the same seat, whose four new minors were then fixed (`da229f0`).

## What changed

This section describes the change as it now stands, after fix round 11.

- `docs/workflow.md` §2 says GLM may implement code (owner, 2026-11-29),
  but implements nothing until a separate change sets out how its code is
  received, checked and run. That change is tracked in the patch protocol
  issue (#282). Until it lands, no implementation task goes to GLM, its
  implementation role row is marked "not yet in use", and "Model routing"
  gives GLM no implementation pin.
- `docs/workflow.md` §2 counts retained writing and any implemented
  contract or design when selecting reviewers, even outside the diff. A
  task may go to GLM, once that is allowed, only if Zhipu held none of its
  pre-code seats. "First reviewer, by author" has a GLM row (GPT
  read-only, then a Claude seat), subject to the common authorship filter
  and fallback. Security seats use the same authorship rule, checked when
  a contract or design is assigned and again if the authors change. The
  codex implementer row and the GLM first-reviewer row send seat choice to
  "Seats by class"; the first-reviewer row names GLM as the default for
  code it did not write, and the design and rulings row offers GLM as a
  second view only on work Zhipu did not write.
- `AI.md` adds the Zhipu implementer role as not yet in use, qualifies
  GLM's first-reviewer role, counts retained text and contract authors,
  and points the class I and S rows to the first eligible reviewer under
  §2. The class S row and model table use §2 for security-seat
  eligibility.
- `README.md` lists Claude as writing most of the code, GLM 5.4 as first
  reviewer of others' code that may write code once a later change
  settles how its code is received, checked and run, and agy as the implementation fallback
  when codex is out of quota.
- ADR 0002 adds a dated correction: GLM may write code once the patch
  protocol change lands; its Context describes roles at acceptance, §2
  gives the current assignments, and `glm` covers both roles.
- `.claude/skills/review-lanes/SKILL.md` counts retained text and
  contract authors, and applies the same authorship rule to security
  reviews.
- `docs/reviews/README.md` indexes this record.

## The split

Fix rounds 1 to 9 also built a patch-only lane for GLM: patch bases and
acceptance, a sandbox for every run of GLM-written code, the managed Git
hooks' handling, the rule 15 red-then-green sequence for patches, and a
§5 sentence on where such code runs. Each round's read left at least one
major in that protocol, and the sandbox it describes does not exist yet.
Fix round 10 removes all of it, and the review-lanes skill's loopback
grant that came with it. The protocol's findings stay below as history
and are inputs to the patch protocol issue (#282), filed on 2026-11-30.
The protocol's last text, at `7f2dd6c`, was in `docs/workflow.md`
§2 and §5 and in the review-lanes skill.

## Seats and verdicts

The GPT logs report the codex CLI, `gpt-6.2-sol`, high. The DeepSeek
run receipts report headless Claude Code, `deepseek-flash`, max. The
DeepSeek response logs confirm the model ID. The lane files report no
quota headroom. The table's last column says, for each verdict, whether
its pin has passed a calibration on IronAFS material (§2, "Model
routing"). `glm-5.4` at high passed one
([record](2026-11-24-glm54-pin.md)). `gpt-6.2-sol` at high and
`deepseek-flash` at max have not, and their verdicts are marked
"uncalibrated on IronAFS".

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

| Round | Seat | Served model and effort | Range | Result (B/M/m) | Calibration |
|---|---|---|---|---|---|
| Review | First seat (`codex` CLI) | `gpt-6.2-sol`, high | `97f2ef5..e5f67ee` | FAIL (0/5/1) | uncalibrated on IronAFS |
| Review | Second seat (`deepseek`) | `deepseek-flash`, max | `97f2ef5..e5f67ee` | FAIL (1/3/3) | uncalibrated on IronAFS |
| Verification 1 | First seat (`codex` CLI) | `gpt-6.2-sol`, high | `e5f67ee..bb27b5d` | FAIL (0/4/1) | uncalibrated on IronAFS |
| Verification 1 | Second seat (`deepseek`) | `deepseek-flash`, max | `e5f67ee..bb27b5d` | FAIL (0/4/5) | uncalibrated on IronAFS |
| Verification 2 | First seat (`codex` CLI) | `gpt-6.2-sol`, high | `bb27b5d..127dad2` | FAIL (0/3/1) | uncalibrated on IronAFS |
| Verification 2 | Second seat (`deepseek`) | `deepseek-flash`, max | `bb27b5d..127dad2` | FAIL (0/5/3) | uncalibrated on IronAFS |
| Verification 3 | First seat (`codex` CLI) | `gpt-6.2-sol`, high | `127dad2..c821b0b` | FAIL (0/2/1) | uncalibrated on IronAFS |
| Verification 3 | Second seat (`deepseek`) | `deepseek-flash`, max | `127dad2..c821b0b` | FAIL (0/2/3) | uncalibrated on IronAFS |
| Verification 4 | First seat (`codex` CLI) | `gpt-6.2-sol`, high | `c821b0b..b84105d` | PASS (0/0/0) | uncalibrated on IronAFS |
| Verification 4 | Second seat (`deepseek`) | `deepseek-flash`, max | `c821b0b..b84105d` | FAIL (0/1/1) | uncalibrated on IronAFS |
| Verification 5 | First seat (`codex` CLI) | `gpt-6.2-sol`, high | `b84105d..96b1e64` | PASS (0/0/0) | uncalibrated on IronAFS |
| Verification 5 | Second seat (`deepseek`) | `deepseek-flash`, max | `b84105d..96b1e64` | PASS (0/0/0) | uncalibrated on IronAFS |
| Whole-change read, not counted | GLM | `glm-5.3` (not the pin) | `f410fc4..f89cfbe` | four minors | not counted (off pin) |
| Fix round 6 | (no scoped verification; covered by the next row) | | `f89cfbe..06cf2df` | | |
| Whole-change read (step 8) | GLM | `glm-5.4`, high | `f410fc4..06cf2df` | FAIL (0/4/4) | calibrated |
| Verification 7 | GLM, same session as the read | `glm-5.4`, high | `06cf2df..1fcfeb5` | FAIL (0/1/3); the eight round 7 fixes and round 6's four fixes were confirmed | calibrated |
| Verification 8, and a fresh whole-change read (step 8) | GLM, fresh session | `glm-5.4`, high | `e4cb3d5..0112369` | FAIL (0/1/9) | calibrated |
| Verification 9, and a fresh whole-change read (step 8) | GLM, fresh session | `glm-5.4`, high | `e4cb3d5..7f2dd6c` | FAIL (0/1/7) | calibrated |
| Verification 10, and a fresh whole-change read (step 8) | GLM, fresh session | `glm-5.4`, high | `e4cb3d5..fd9953c` | PASS (0/0/8) | calibrated |
| Fix round 11 | (no review round: the stop rule; the fixes are recorded fixes of that read's own minors) | | `fd9953c` to the round 11 head | | |
| Scoped check of the third merge and the record's new sections | GLM, fresh session | `glm-5.4`, high | `8c0cbad..472d3ed`, with the merge `06bfc0b` | PASS (0/0/7) | calibrated |
| Verification of the record-only fix round | GLM, same session | `glm-5.4`, high | `472d3ed..5ebda4c` | PASS (0/0/4) | calibrated |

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

Those pins went stale when fix rounds 7 and 8 changed substantive text
in `docs/workflow.md` and `AI.md` after `06cf2df`.

The fresh read after fix round 8 pinned the target base `e4cb3d5`, the
head `0112369` and the candidate squash tree
`57e88f948ff0329a810bce72ca502eda5411b5a3`. It read the same seven files
of the change's diff, and also `AGENTS.md`, `CONTRIBUTING.md`, the
`land-change` and `rust-review` skills, ADR 0003, coding standards rule
15, `.github/workflows/ci.yml`, `crates/xtask/src/hooks.rs`,
`crates/xtask/src/check.rs` and two calibration records. Verdict: FAIL,
0 blockers, 1 major, 9 minors.

Fix round 9 changed `docs/workflow.md` after `0112369`, so those pins are
stale too.

The fresh read after fix round 9 pinned the target base `e4cb3d5` and the
head `7f2dd6c`, whose tree is `2e36c5abf86e78632bbaa2d3f32e5e19e54c8d10`.
Its files read, from the lane's answer: `docs/workflow.md`, this record,
`AI.md`, `README.md` (lines 140-170), `AGENTS.md`, `CONTRIBUTING.md`, the
review-lanes, land-change and rust-review skills, ADR 0002 (lines 100-140
and 500-525), ADR 0003 (lines 1-80 and 105-149), `docs/coding-standards.md`
(rule 15), `crates/xtask/src/hooks.rs`, `crates/xtask/src/check.rs`,
`crates/xtask/src/trailers.rs` (lines 60-99), `crates/xtask/Cargo.toml`,
`.github/workflows/ci.yml` (lines 1-60 and 240-285, with permission,
runner and secret sweeps), four calibration records, and the diffs
`e4cb3d5..7f2dd6c`, `508ecb7`, `6bbba35`, `da9620c` and the merge spans.
Verdict: FAIL, 0 blockers, 1 major, 7 minors. Fix round 10 changed every
substantive file after it, so these pins are stale as well.

The fresh read after fix round 10 pinned the target base `e4cb3d5`, the
head `fd9953c` and the candidate squash tree
`b42ea9712f10037444606e743f157fc747ad159d`. Its answer names what it read
and checked: `docs/workflow.md`, `AI.md`, `README.md`, ADR 0002, the
review-lanes skill and this record, compared with base `e4cb3d5`; the
branch's fix commits and their permission wording; the trees of
`06cf2df`, `0112369`, `7f2dd6c` and `fd9953c` and the merge base; both
merges of main; `.github/workflows/ci.yml`; and the calibration records
in `docs/reviews/`. Verdict: PASS, 0 blockers, 0 majors, 8 minors.

Fix round 11 changed `docs/workflow.md` and `README.md` after it, as
recorded fixes of that read's own minor findings. The third merge of
`main` then changed `README.md`'s model table; GLM's scoped check of
that merge and of this record's new sections at `472d3ed` passed with
seven minors, all in this record, and the record-only fix round that
fixed them was verified by the same seat (PASS, four minors, fixed and
recorded below). So every change after `fd9953c` is either a recorded
fix of GLM's own minor findings or verified by GLM, and its verdicts
still cover the candidate (§3, step 8, and ADR 0002 as amended by ADR
0003), without another whole-change read.

Of the families that hold seats on this change, GLM is the only one with
no text in it. Google has no text in it either, but it has held no seat.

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

### Fresh whole-change read at `0112369`, and fix round 9

The read and its pins are under "Seats and verdicts". Fix round 9 is
`508ecb7` (`docs/workflow.md`) and the record commit that follows it, in
the author's own words. The acceptance evidence for each fix is the
corrected text named below; the next fresh read checks it.

1. **Major, GLM.** The sandbox rule did not cover the repository's own
   Git hooks. Once installed (`AGENTS.md`, "automation"), `pre-push` runs
   `cargo xtask check` (`crates/xtask/src/hooks.rs`), which runs format,
   the whole nextest suite, the doc-tests and the self-tests
   (`crates/xtask/src/check.rs`) on the host, so pushing a branch with a
   GLM patch would run GLM's code outside the sandbox. The same hook would
   refuse to push the failing-test commit. Origin: fix round 3, which
   scoped the sandbox to the controller's checks, and fix round 7's patch
   sequence. Kind: contract. `508ecb7`: the managed hooks count as runs
   the rule binds. The author also counted `commit-msg`, which runs
   `cargo xtask trailers commit` and so builds and runs the task's
   workspace code too, though the finding named only `pre-push`. On a
   branch holding GLM-written code the controller commits and pushes with
   `--no-verify` and runs both commands in the sandbox, the trailer check
   before each commit and `cargo xtask check` before each push. At the
   failing-test commit that check stops at the failing test, which is the
   red run; the full check passes at the fix's commit before its push. §5
   says the same.
2. **Minor, GLM.** The Dispatch gate section said the sandbox must exist
   before GLM is dispatched, while §2 makes only the read confinement a
   dispatch condition and makes each run wait for the sandbox. Origin: fix
   round 7, in the record. Kind: consistency between parts. The section
   now names the two conditions and the step each gates.
3. **Minor, GLM.** The record did not cover the second merge of main at
   `0112369`, though it moved the target base to `e4cb3d5` and changed
   `.github/workflows/ci.yml`, which §5 cites. Origin: the merge. Kind:
   other (record). "Merge of main" now covers it, including a re-check of
   §5's CI facts, and the pending row starts at `e4cb3d5`.
4. **Minor, GLM.** Fix rounds 3–5 lack the controller's request and
   recommendation, which step 7 asks the record to hold. Origin: the
   record. Kind: other (record). The text was given in chat and not saved
   with the lane files, and this round's author has no copy, so it cannot
   be added without inventing it. It is now recorded under "Convergence
   and owner permissions" as a departure from step 7, with what does
   exist: the owner's answers and the briefs naming the rounds as
   permitted.
5. **Minor, GLM.** "Uncalibrated on IronAFS" was not beside each verdict.
   Origin: the record. Kind: other (record). The rounds table now has a
   calibration column, and the paragraph above it says which pins passed.
6. **Minor, GLM.** The base moved on accepting a failing-test patch even
   if its red run was void, leaving the fix no valid red half. Origin: fix
   round 7. Kind: contract. `508ecb7`: the controller runs the red check
   in the sandbox before accepting the patch, and accepts it only if the
   named test fails on its intended assertion; otherwise the patch is
   discarded, goes back as a finding, and the base stays.
7. **Minor, GLM.** A patch was committed before the format and Clippy
   checks the `land-change` skill asks of every branch commit, and since
   the controller may not edit a patch, a failure would leave a
   non-compliant commit as the next base. Origin: fix round 7. Kind:
   contract. `508ecb7`: those checks and the self-check commands run in
   the sandbox before acceptance, and a patch that fails one is
   discarded and goes back as a finding.
8. **Minor, GLM.** The design and rulings row still offered "GLM second"
   with no authorship condition. Origin: pre-existing row, left
   unqualified once GLM could write code. Kind: consistency between
   parts. `508ecb7` adds "and Zhipu wrote none of the work".
9. **Minor, GLM.** "GLM is the one family with no text in the change" was
   wrong, since Google has none either. Origin: fix round 8, in the
   record. Kind: other (record). The sentence now says GLM is the only
   family holding a seat here with no text in the change.
10. **Minor, GLM.** The GLM row said its S and R cell "is empty", while
    the table shows "—". Origin: fix round 6. Kind: consistency between
    parts. `508ecb7` says the cell shows "—".

Fix round 10 removed the text that fixes 1, 2, 6, 7 and 10 changed (the
split), along with the §5 CI sentence that fix 3 re-checked. Fixes 3, 4,
5, 8 and 9 stay. The protocol findings are inputs to the patch
protocol issue.

### Fresh whole-change read at `7f2dd6c`, and fix round 10 (the split)

The owner's decision and the controller's request are under "Convergence
and owner permissions". Fix round 10 is `da808ce` (workflow and
summaries) and the record commit that follows it, in the author's own
words. For the protocol findings the disposition is the split: their text
left the change, and they are inputs to the patch protocol issue. The
acceptance evidence for the rest is the corrected text named below.

- **Major, GLM.** A failing-test patch could not pass step 4's author
  self-check, which expects the tests to pass, so the red-then-green
  sequence could not be produced as written. Origin: fix rounds 7 and 9.
  Kind: contract. Disposition: removed with the protocol; input to the
  issue.
- **Minor, GLM.** The first patch's commit runs the `commit-msg` hook
  before the branch "holds GLM code", so the hook rule missed it. Origin:
  fix round 9. Kind: contract. Removed with the protocol; input to the
  issue.
- **Minor, GLM.** It was unclear whether resubmissions before any review
  count as fix rounds. Origin: fix round 1's patch handoff. Kind:
  contract. Removed with the protocol; input to the issue.
- **Minor, GLM.** The red-run sequence gave no compiling-stub baseline for
  a new API, which rule 15 allows. Origin: fix round 7. Kind: contract.
  Removed with the protocol; input to the issue.
- **Minor, GLM.** A check that cannot run in the sandbox was not told
  apart from a failing patch. Origin: fix round 9. Kind: contract.
  Removed with the protocol; input to the issue.
- **Minor, GLM.** "What changed" still called the GLM S and R cell
  "empty". Origin: fix round 7, in the record. Kind: other (record).
  "What changed" is rewritten for the split and no longer describes that
  cell, whose GLM implementation pins are both "—".
- **Minor, GLM.** The verification 7 row said the round 7 findings
  "held", where it meant the fixes were confirmed. Origin: fix round 8,
  in the record. Kind: other (record). The row now says the fixes were
  confirmed.
- **Minor, GLM.** `AI.md`, `README.md` and ADR 0002's correction did not
  mention the class S and R path. Origin: fix rounds 3 and 7. Kind:
  consistency between parts. With the split, the S and R gate leaves the
  change too (it is to go to the patch protocol issue), and the summaries now say
  GLM implements nothing until the patch protocol change lands, which
  agrees with §2.

### Fresh whole-change read at `fd9953c`, and fix round 11

The read passed with no blocker or major. It found the split clean: no
text left implies GLM can implement today, the removed protocol text is
gone and the files outside §2 match the base, and the seat rules hold
without the protocol. Fix round 11 is `6431711` (workflow and README) and
the record commit that follows it, in the author's own words. The
acceptance evidence for each fix is the corrected text named below.

1. **Minor, GLM.** The record's "Pins" paragraph and the note after the
   read pins said DeepSeek has retained text, while the Credit section
   said it has none. Origin: fix round 10, in the record. Kind: other
   (record). The Credit section was the wrong one (minor 7): DeepSeek
   does have retained text, so the earlier lines stand and the Credit
   section is corrected.
2. **Minor, GLM.** The convergence note after the read at `7f2dd6c`
   counted five protocol minors where the findings list has four. Origin:
   fix round 10, in the record. Kind: other (record). The note now says
   four.
3. **Minor, GLM.** "Merge of main" said §5 cites `ci.yml` and that §5's
   facts still hold, though fix round 10 removed that §5 sentence.
   Origin: fix round 10, in the record. Kind: other (record). The
   paragraph now says the re-check was for the §5 sentence as it stood at
   `0112369`, which fix round 10 removed.
4. **Minor, GLM.** The patch protocol issue is "#TBD" in `docs/workflow.md`
   §2, `AI.md`, ADR 0002's correction and this record, so the gate and the
   home of the split-out findings point at an unnamed issue. Origin: fix
   round 10. Kind: consistency between parts. Closed: the issue was filed
   as #282 on 2026-11-30, and the controller filled its number in
   everywhere the placeholder stood.
5. **Minor, GLM.** §2 said "Model routing" gives GLM no implementation
   pin, while the strongest row, which names promoted implementation,
   has a GLM pin. Origin: fix round 10. Kind: consistency between parts.
   `6431711` says GLM's implementation-row cells show "—" and its
   strongest-row pin does not cover promoted implementation.
6. **Minor, GLM.** The README said a later change settles how GLM's code
   is "checked", narrowing §2's "received, checked and run". Origin: fix
   round 10. Kind: consistency between parts. `6431711` names all three.
7. **Minor, GLM.** The Credit section said DeepSeek's only retained text
   was its two network sentences, but `c821b0b` and `b84105d` also carry
   DeepSeek's trailer, and text from `b84105d` survives in §2's security
   review paragraph. Origin: fix round 10, in the record. Kind: other
   (credit). The Credit section now keeps DeepSeek's `Assisted-by` line
   and names that text.
8. **Minor, GLM.** The record stated facts about the unfiled patch
   protocol issue (what blocks it, which property holds the S and R
   gate). Origin: fix round 10, in the record. Kind: other (record). "The
   split", the round 10 findings and "Unverified" now say only that the
   findings are to go to that issue, and that it is not filed yet.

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
the owner's answers. That is a departure from §3, step 7, which asks for
the request and recommendation too; they cannot be recovered from the
supplied files, and this record does not reconstruct them.

For rounds 6 and 7 the controller asked the owner to permit round 6
retroactively, disclosing that `06cf2df` had been made without asking,
and to permit round 7 for the `glm-5.4` read's findings, with each fix
written in the author's own words so that GLM stays the independent seat,
and GLM verifying in the same session. The controller recommended both:
round 6 retroactively, and round 7 for the read's eight findings. Its
check before asking: the `glm-5.4` read found 4 majors on a change whose
earlier seats had converged, and GLM was the only family holding a seat
here without text in the change. The owner's answer, 2026-11-29:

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

For round 9 the controller asked the owner to permit a fix round for the
fresh read's one major and nine minors, in the author's own words, and
recommended it, followed by another fresh GLM session reading the whole
change. If that read still finds a major, the controller will propose a
split: the seats and roles land, and the sandbox protocol becomes a
change of its own. Its check before asking: the read at `06cf2df` found 4
majors and 4 minors; the verification of round 7 found all eight fixed,
with 1 major and 3 minors new; the fresh read after round 8 found 1 major
and 9 minors new. The substance held: GLM confirmed that a GLM patch
cannot land without the gate and the controller's checks, that GLM
cannot review its own patch, and that the rule 15 red-then-green
sequence works. The owner's answer, 2026-11-29:

- “permit fix round 9 on the GLM-implementer workflow change”

For round 10 the controller asked the owner to decide on a split, and
recommended one. Its check: after the fresh read at `7f2dd6c` (1 major
and 7 minors), the seat and role rules had converged, while the
patch-and-sandbox protocol had left at least one major after every round
and describes a sandbox that does not exist yet. It recommended that the
seat and role rules land, and that the protocol become a change of its
own. The owner's answer, 2026-11-29:

- “workflow change: split as recommended”

The owner's decision covers this round. It is the split the controller
named in its round 9 request, made as a fix round of this change, so the
change keeps its count.

For round 11 the controller asked the owner to permit a fix round for the
eight minors of the fresh read at `fd9953c`, which passed with no blocker
or major, in the author's own words, and recommended it, with no review
round after it under the stop rule, and the issue number filled when the
patch protocol issue is filed. The owner's answer, 2026-11-29:

- “permit fix round 11 on the GLM-implementer workflow change”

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

Convergence after the fresh read at `0112369`: majors stayed at 1 and
minors rose from 3 to 9. The major, the hooks, is a gap in the sandbox
rule's scope that earlier rounds left open, and three of the minors (6,
7, 10) came from fix rounds 6 and 7's own text. Five minors concern the
record. The kind has narrowed to the edges of the patch protocol: what
counts as a run, and when a patch is accepted.

Convergence after the fresh read at `7f2dd6c`: majors stayed at 1 and
minors fell from 9 to 7. The major and four minors concern the protocol;
two minors concern the record and one the summaries. No finding since
round 6 has concerned the seat and role rules. Fix round 10 splits the
protocol out; the next fresh read checks what remains.

Convergence after the fresh read at `fd9953c`: no blocker or major, and
eight minors, all from fix round 10: five about the record, two about
consistency between parts, and the open issue number. Under the stop
rule (only minors: fix, record, stop), fix round 11 fixes seven, records
the eighth as open, and ends the rounds.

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

The controller merged main again at `0112369`, with parents `77effc9` and
`e4cb3d5`, so the target base is now `e4cb3d5`. Only
`docs/reviews/README.md` conflicted: two new index rows, both kept, in
order. Main changed none of the change's other files. Outside that index,
`git diff f410fc4 77effc9` and `git diff e4cb3d5 0112369` are byte for
byte the same, as the author checked again for this record. The merge
changed `.github/workflows/ci.yml` by 74 lines. §5 cited that file at the
time, so the author re-read it at `0112369`, and the facts that §5
sentence stated still held; fix round 10 then removed the sentence:
CI runs on `pull_request` and on pushes to `main`, on GitHub-hosted
`ubuntu-24.04`, `ubuntu-24.04-arm`, `ubuntu-26.04` and `ubuntu-26.04-arm`
runners, with top-level `permissions: {}`, `contents: read` on each of
its eight jobs, and no secret referenced.

## Credit

Claude Code wrote the change and led the fixes. GPT's replacement
authorship definition from verification 2 remains in `docs/workflow.md`,
so GPT keeps its `Assisted-by` line. DeepSeek's two network sentences from
verification 4 left with the protocol in fix round 10, but its wording
from `b84105d` remains: the eligibility wording in §2's security review
paragraph, which takes the family that wrote none of the change under
"Seats by class", chooses it when the contract or design is assigned, and
rechecks it if the authors change. So DeepSeek keeps its `Assisted-by` line
(ADR 0002). Fix round 10's record said otherwise, and fix round 11 corrects
it.

```text
Assisted-by: claude-code:claude-opus-5-5
Assisted-by: codex:gpt-6.2-sol
Assisted-by: deepseek:deepseek-flash
```

GPT's and DeepSeek's last
passes covered `96b1e64`. Fix rounds 6 to 10 changed substantive text in
`docs/workflow.md`, `AI.md` and the review-lanes skill after it, and
those changes were not verified by either seat, so neither verdict covers
the candidate tree under ADR 0002. Both families also have retained text
in the change at those passes, so neither could hold the required
independent seat, and the DeepSeek runs were off-pin (see "Pins").

GLM's same-session verification of fix round 7 found its eight fixes and
round 6's four fixes correct, but it was made at `1fcfeb5`, before round 8
changed `docs/workflow.md`, and in the session of the earlier read, so it
does not cover the final tree. The fresh reads at `0112369` and
`7f2dd6c` failed, and rounds 9 and 10 changed the change after them.

GLM's fresh read at `fd9953c` passed at `glm-5.4`, high, a calibrated pin,
and GLM has no text in the change. Every change after it is a recorded
fix of that seat's own minor findings (fix round 11, and the fixes after
the record-only round's verification) or a change the same seat verified
(the third merge's `README.md` table and this record's new sections, at
`472d3ed`, and the record-only round, at `5ebda4c`), so under ADR 0002,
as amended by ADR 0003, its verdict covers the candidate tree, and it is
also step 8's whole-change read. If the target base or head moves again,
step 8's pin refresh applies. The review credit is:

```text
AI-Reviewed-by: glm:glm-5.4
```

### Third merge of main, `8c0cbad`

`06bfc0b` merges `main` at `8c0cbad` (#232, #273, #265, and the two
documentation fixes `eaab3eb` and `662019d`). Two files conflicted and
kept both sides: `docs/reviews/README.md` (three rows, in file-name
order) and `README.md`'s model table, where #265 rewrote the "How
IronAFS is built" section and added Astra to the OpenAI row, and this
change keeps its wording of the Anthropic, Zhipu and Google rows (Claude
writes most of the code; GLM may write code once a later change settles
how it is received, checked and run; Gemini implements through agy when
codex is out of quota). `cargo xtask check` on `06bfc0b` passed 1,275 tests, exit 0.
Contract re-check (step 8): `main`'s changes touch none of
`docs/workflow.md`, `AI.md`, ADR 0002 or the review-lanes skill; #265's
`README.md` text keeps the rule that no required review is done by the
family that wrote the change. Since the read at `fd9953c`, two changes reached this change's own
text: fix round 11 (`6431711`), which changed `README.md` and
`docs/workflow.md` to fix that read's own minors and is covered only as
that seat's recorded fixes (above), and the resolved `README.md` table of
this merge. A scoped GLM check of the merge and the new sections of this
record comes before the pull request is marked ready.

### Record-only fix round after the merge's check

GLM (`glm-5.4`, high) checked the third merge and this record's new
sections at `472d3ed`: PASS, nothing of the change lost and `README.md`
consistent with `docs/workflow.md`, `AI.md` and ADR 0002, with seven
minors, all in this record: v1 to v3 of the protocol brief had no sha256
prefix; "One brief is filed" contradicted "not filed"; the convergence
note's claim that each round's majors came from the previous fix was
unsupported for v3, and DeepSeek's v1 and v2 counts were missing; the
permissions had no dates, requests or recommendations; "the one
substantive change since `fd9953c`" left out fix round 11; the first
review and the focused pass read different revisions without saying so;
and the brief's facts had no source and no "Unverified" entry. The change
was past its fix rounds, so this round needed the owner's permission. The
controller asked for it with the seven minors and recommended one batch
for all of them, verified by the same seat on the round's diff; the
owner answered "permit a record-only fix round on #280" (2026-11-30).
Commit `f2e4a2a`, which filled in #282, already removed the "not filed"
contradiction; this round fixes the rest. It changes only this record.
The same seat verified the round (`472d3ed..5ebda4c`): PASS, all seven
fixed, with four new minors in this record (the filed body's hash
matched no listed revision; the filing facts were missing from
"Unverified"; the paragraph on the read at `fd9953c` under "Seats and
verdicts" still said every change after
`fd9953c` was a fix of that read's own minors; the seat table lacked the
two checks). They are fixed after it; by the stop rule, no verification
follows a round of minors only.

## The patch protocol issue's brief

This change points to "the patch protocol issue (#282)". Its brief went
past two fix rounds, so under `docs/workflow.md` §3 step 3 it is filed
only once this record holds its reviews, two counts, its convergence notes
and permissions. This section records them. All reviews ran on
2026-11-29 and 2026-11-30. Each revision is pinned by its sha256 prefix.

### Authors

Claude Code (Opus 5.5) wrote every revision. GLM and DeepSeek wrote none
of it, and were the two non-author families.

### Revisions and reviews

- **v1 (`11a3ee0b99bd`) and v2 (`aad20b7b59a3`).** Written in the
  controller's earlier session. DeepSeek (`deepseek-flash`) reviewed v1:
  FAIL, one blocker, three majors and six minors. Its verification of v2
  failed: one new blocker (criterion 3 asked for the exposure property 5
  forbids) and eight new minors, with two of its earlier majors only
  partly fixed.
- **v3 (`59d9096de9fe`).** DeepSeek's verification failed, with one major and minors. The
  major: criterion 7's trailer search could not prove that no GLM task
  ran. GLM (`glm-5.4`) made the focused pass on v3. Step 3 asks for the
  focused pass on the same revision as the first review; here the first
  review read v1 and the focused pass read v3, so the two seats read the
  same revision only from v3 on (a named departure: the second seat was
  added after two DeepSeek rounds, not at the first review). It failed, with two
  majors and nine minors. M1: stage A wrote and ran class S probes before
  any design review. M2: criterion 1's set of approaches was open.
- **Fix round 3, v4 (`584a373eea38`).** A `glm-5.3` fact-check passed; it
  is a helper, not a seat. GLM's `glm-5.4` verification failed, with one
  new major and four minors. N1: approach A1's other host was unnamed.
  DeepSeek's verification failed, with one new major and six minors: property
  9 named a calibration issue that no criterion evidenced.
- **Fix round 4, v5 (`5009a60b50fd`).** A `glm-5.3` fact-check passed.
  GLM's `glm-5.4` verification passed, with four minors:
  - X1: A1 named one of four CI runner images;
  - X2: the pickup promised a pull request number that no pull request had
    yet;
  - X3: "none holds yet" was false for properties 5 and 10;
  - X4: A5's macOS claim was not labelled.

  DeepSeek's verification passed, with three minors: criterion 8's
  "marked" pin; the pickup's evidence and timing; A5's claim, not
  verified.
- **Fix round 5, v6 (`0206d5656a1d`).** Minors only. It fixes all seven.
  Under the stop rule (only minors: fix, record, stop), the rounds
  stopped, and no seat verified v6.

### Owner permissions

Each fix round past the second had the owner's permission for this brief
alone, given in the maintainer's chat:

- 2026-11-29: “permit fix round 3 on the patch protocol issue draft”
- 2026-11-29: “permit fix round 4 on the patch protocol issue draft”
- 2026-11-30: “permit fix round 5 on the patch protocol issue draft (minors only)”

The controller's requests and recommendations for these rounds were not
kept, so this record gives only the answers and their dates (a named gap
against §3 step 7, which asks for all four).

### Convergence

DeepSeek's blockers and majors went from 1 and 3 (v1) to 1 new blocker
and 2 partly fixed majors (v2), 1 major (v3), 1 new major (v4) and 0 (v5).
GLM's majors went from 2 (v3, its first pass) to 1 new (v4) to 0 (v5).
The majors at v4 were new findings after fix round 3; DeepSeek's major at
v3 is the remainder of its v1 major on the same criterion, and GLM's at
v3 are first-pass findings, not introduced by a fix. Their kind narrowed
to scoping: what stage A measures, and how the calibration is carried.
Then they closed.

### Two counts

- **Review runs per brief filed: 8.** Counted are the runs of the two
  non-author seats. DeepSeek made 5: its first review of v1, and its
  verifications of v2, v3, v4 and v5. GLM made 3: its focused pass on v3,
  and its verifications of v4 and v5. The two `glm-5.3` fact-checks are
  helpers, not seats, and are not counted; with them there were 10 runs.
  One brief, filed as #282, so the count is 8 per brief.
- **Acceptance defects found later, at pickup or in code review: none
  yet.** The brief was filed as #282 on 2026-11-30 and is not yet
  picked up.

### Filing order

This change is opened as a draft pull request. The issue is filed citing
that pull request's number. The issue's number then replaces "#TBD" in
this change before it merges. Done: this change is #280, and the issue
was filed as #282 on 2026-11-30, with the owner's approval of its exact
text (SHA-256 prefix `ed86cc039df8937b`); its body read back from GitHub
is identical. The filed body is v7 (`a614dc2d5a3b`) without its title and
labels lines; v7 differs from v6, the last reviewed revision, only by
naming this pull request, #280, in its Pickup paragraph, which no seat
read again.

## Unverified

- The revisions, verdicts, counts and permissions in "The patch protocol
  issue's brief", and its filing (the owner's approval of the exact text,
  the hash and the read-back), come from the controller's lane records,
  draft files and chat, which are not in the repository, so they cannot
  be checked from it; the issue itself, #282, can be read on GitHub.
- The briefs corroborate permission for fix rounds 3–5. The dated
  owner messages themselves, the controller's requests and recommendations,
  the pre-round convergence checks, and a judgement on the single-seat
  tail before fix round 5 are absent from the supplied lane files.
- The supplied lanes establish scoped verification through `96b1e64`.
  They do not establish a separate class P contract review. The merge
  comparison checks file identity.
- GLM's read at `fd9953c` covers the candidate through fix round 11 only
  because round 11 fixes that seat's own minors; no seat read round 11's
  text itself.
- No GLM implementation launcher, patch handoff or sandbox exists, and
  none was run. That is why the protocol was split out.
- The author of fix round 7 did not see the `glm-5.3` read's output. Its
  head (`f89cfbe`, the parent of `06cf2df`) and its four findings are
  taken from the controller's brief and from `06cf2df` itself.
- The DeepSeek seat left policy questions about the inactive S/R pin,
  shorthand role and authorship summaries, and pre-existing embargo and
  second-family wording as uncertain. It also left hypothetical future
  tests needing more than loopback as uncertain. None was a final finding.

Written by codex:gpt-6.2-sol for the maintainer, and updated for fix
rounds 6 to 11 by claude-code:claude-opus-5-5.
