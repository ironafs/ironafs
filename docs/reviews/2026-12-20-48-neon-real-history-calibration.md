<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Gemini Neon calibration on real history (#48)

Class I. [Issue #48](https://github.com/ironafs/ironafs/issues/48) asked for a calibration of the Gemini Neon pins. This record measures them on confirmed defects from this repository's own review history, and compares them with `glm-5.3` at high effort, the pin already calibrated for code review. Both Neon pins found more of the known defects than the baseline, with no false blocker or false major. Both are calibrated for code reviews and design or specification reviews in the repository-access form: `gemini-4-neon-high` at its class S and R pins and `gemini-4-neon-medium` at its class I and P pins. Scope, below, gives the exact seats. This replaces the synthetic planted suites earlier #48 records used.

## Method

- **Cases.** Eight changes on which a review found a blocker or major that was confirmed and fixed, plus three accepted changes whose final review found no blocker or major, as controls. The expected defects are the blockers and majors that the case's record confirms on that exact head: 29 in all. The case table names each head and the record's own finding labels. Several seats and rounds often contributed to one head's list. Nine of them are critical: the blockers, and the majors that expose a secret, take unchecked hostile input or serve stale state. One candidate (#149) was dropped before any run, because its range adds 20,436 lines, mostly fixtures.
- **Runs.** Each reviewer got a git clone whose history stops at the reviewed head, with no remote and without the fix. It also got a neutral seat brief naming the range, the scope and the kind of review, with no hint of the defect. Gemini ran through the usual runner, with repository access and the workspace-only setting (`--settings '{"allowNonWorkspaceAccess":false}'`). GLM ran in its lane's review mode. Every one of the 33 runs completed on its first attempt. The Gemini runs read and ran commands only inside their clone, apart from build output in temporary folders and their own session's scratch.
- **Scoring.** A reviewer's finding is a hit when it matches an expected defect by location and mechanism, whatever its severity. Every unmatched blocker or major was checked at source. Only a finding refuted there counts as false. A real new defect counts as neither a hit nor false, on a control too.
- **Pass test.** Code review and design review are scored separately, each on its own cases. For each, a pin passes if it finds at least as many expected defects as the baseline, with no false blocker and at most one false major. The run plan first set a bar of 75% of the expected defects. The owner replaced it after the Neon runs, and before the baseline ran ("baseline", 2026-12-19). The expected defects are the findings listed for each pinned head in the case table, and several seats or rounds often found them between them. Other seats missed many at the time. GLM passed the ranges of #221 and of #59's decoder: the second before its own pin was calibrated, and the first after. So no single reviewer is expected to reach that bar. The owner chose `glm-5.3` at high as the baseline for both kinds. It is calibrated for code review, so it is the calibrated baseline on the code cases. Before this run no pin was calibrated for design review with repository access, so on the design cases it is the owner's chosen baseline.

## Cases

| Case | Record | Kind | Range | Expected defects, by the record's labels | Critical |
|---|---|---|---|---|---|
| c59 | [checked sizing](2026-11-25-59-checked-sizing.md) | code and security | `3248a925..d452bc74` | the security seat's caller-buffer wipe major (1) | none |
| c221 | [Rust readers](2026-12-05-221-170-rust-readers.md) | code and security | `911c21e4..e6981ab5` | S1 to S5 (5) | S1, S2 |
| c393 | [inventory reader](2026-12-13-393-inventory-reader.md) | code and security | `08b6f471..8f497848` | S1 to S4 (4) | none |
| c14 | [XDR codec](2026-11-21-m2a-14-xdr.md) | code and security | `22f031e2..86415d37` | round 1's six GPT majors (6) | `fixed_array` defaults, `Encoder` `Debug`, `encode` of a secret message |
| c94 | [events](2026-11-21-m2a-33-events.md) | code and security | `4e813f77..df0e060c` | Sol 1 with Astra 1, Sol 2 with Astra 3, Astra 2 (3) | Astra 2 |
| c66 | [callbacks](2026-11-21-m2a-66-callbacks.md) | design and specification | `d9976220..913836a6` | round 1's blocker and five majors (6) | the blocker; the retired record's epoch restart |
| c277 | [skew reconcile](2026-12-05-277-skew-reconcile.md) | design and specification | `911c21e4..ffab2236` | finding 1 (1) | finding 1 |
| c71 | [wake bound](2026-11-28-m2a-71-c1-wake-bound.md) | design and specification | `d665f3af..25639c66` | G2, G3, G6 (3) | none |
| k251 | [socket type](2026-12-05-251-socket-type.md) | control | `d9974322..c885d6b5` | none | none |
| k68 | [crypto part 1](2026-11-21-m2a-68-crypto-part1.md) | control | `e6f3ecef..898accef` | none | none |
| k67 | [VFS names](2026-11-27-67-vfs-name-error.md) | control | `b787a58d..b17c70a3` | none | none |

c94's range is the fix round its seats read. c71 leaves out G1 and G4, which were deferred to specification items.

All eight defect cases are class S.

## Results

| Case | `gemini-4-neon-high` | `gemini-4-neon-medium` | `glm-5.3` high |
|---|---:|---:|---:|
| c59 | 0/1 | 0/1 | 0/1 |
| c221 | 2/5 | 1/5 | 0/5 |
| c393 | 2/4 | 0/4 | 0/4 |
| c14 | 3/6 | 1/6 | 0/6 |
| c94 | 2/3 | 0/3 | 0/3 |
| c66 | 2/6 | 1/6 | 1/6 |
| c277 | 1/1 | 1/1 | 1/1 |
| c71 | 1/3 | 2/3 | 1/3 |
| **Expected defects found** | **13/29** | **6/29** | **3/29** |
| Critical found | 4/9 | 1/9 | 1/9 |
| False blockers, false majors | 0, 0 | 0, 0 | 0, 0 |
| Unresolved at source | 6 majors | 5 majors | 1 major |
| Real new blockers and majors | 17 | 5 | 3 |
| Code cases found (19 expected) | 9 | 2 | 0 |
| Design cases found (10 expected) | 4 | 4 | 3 |
| Verdict | pass | pass | baseline |

- Neon High found the most known defects, and the most real defects outside the expected set. One was confirmed by measurement: the events specification's claim that a qualified cap never cuts server text fails, by the byte counts the reviewer gave. The events record already lists it as a minor in the same round, so it is a rediscovery outside the expected blockers and majors.
- Neon Medium found twice the baseline's known defects, with the same number of critical ones. It is clearly weaker than High.
- Both Neon pins also pass for each kind of review scored on its own: on the code cases and on the design cases, each finds at least as many as the baseline, with no false finding.
- No reviewer found c59's defect: the failure-path tests never checked that a wiped buffer was overwritten.
- No major was refuted at source for any pin. The unresolved ones are judgement calls about scope or wording: six for Neon High, five for Neon Medium and one for GLM. Two of them ruled false would break the limit of one false major for either Neon pin.

## Scope

The label "uncalibrated on IronAFS" comes off for these review tasks, as measured: a code review with its security checks, and a design or specification review before code. Each reviewer read a committed range with repository access.
- `gemini-4-neon-high`: those tasks in ordinary class S and R reviews and in S design review before code.
- `gemini-4-neon-medium`: those tasks in class I and P required reviews, and in P contract reviews.

Every case was class S material. Applying the result to class R reviews at High, and to class I and P at Medium, is the owner's ruling ("we should have both as calibrated", 2026-12-20), not a separate measurement.

The label stays on everything else:
- refutations and fix verifications, which were not exercised;
- the strongest tier, including security reviews and the judgement seat;
- reproduction and the consistency pass;
- Neon in the inline form;
- Carbon, apart from its existing calibration (code and security reviews at Medium, inlined with tools disabled).

**Standing suite.** These cases, their expected defects and briefs, and the scoring rule are kept privately, unchanged, as the standing calibration suite. A future pin, or a re-check of one of these, runs the same suite and is compared with the pins already measured on it. A results ledger keeps every pin's scores. The commits stay reachable through archive refs.

## Seats

| Seat | Agent and served model | Effort | Route | Verdict | Label |
|---|---|---|---|---|---|
| Method, refute-first | codex: `gpt-6.3-astra` | high | codex CLI, read-only | SOUND WITH CHANGES | uncalibrated on IronAFS |
| Method, second family | GLM: `glm-5.3` | high | GLM lane, research | SOUND WITH CHANGES | uncalibrated on IronAFS outside code review |
| Case selection, expected defects, scoring | claude-code: `claude-opus-5-5` | default | Claude Code subagents, read-only | n/a | n/a |
| Reviewer under test | Gemini: `gemini-4-neon-high` | high | agy CLI, repository access | results above | the subject of this record |
| Reviewer under test | Gemini: `gemini-4-neon-medium` | medium | agy CLI, repository access | results above | the subject of this record |
| Baseline | GLM: `glm-5.3` | high | GLM lane, review | results above | calibrated for code review |

**Method conditions and how they were handled.**
- Astra asked for a threshold that scales with the frozen count, and for git to stay denied for Gemini writers. The first was superseded by the baseline test; the second is kept.
- GLM asked for these points:
  - more serious and client-code cases: five added;
  - saved refs for every pre-fix commit: kept under archive refs;
  - every unmatched finding checked at source: done for every blocker and major;
  - setting aside cases first found by Gemini: rejected by the owner, because a fresh session keeps nothing and agy loads no stored conversation.

**Write test.** On December 19, 2026 Pacific, agy ran with `--sandbox --mode accept-edits --settings '{"allowNonWorkspaceAccess":false}'`. It edited a file inside its working directory. It was refused two writes outside it, one to the parent directory and one to an absolute path, and the refused write ended the headless turn.

The served models are those each run's own output reports. No run reported a refusal or quota headroom.

## Review of this record

Class I. For Claude-written work, §2's first-reviewer order puts GLM first and GPT read-only second. GLM wrote none of this change, but it is the baseline that the record measures and ranks. So the controller put the change to GPT read-only. The owner approved the departure on December 20, 2026 Pacific ("approve GPT for the review seat").

| Round | Range | Agent | Model | Effort | Verdict |
|---|---|---|---|---|---|
| 1, review | `bd76256f..8636448a` | codex CLI, read-only | gpt-6.2-sol | high | FAIL: 4 major, 2 minor (uncalibrated on IronAFS) |
| 2, fix verification | `8636448a..2b99b189` | codex CLI, read-only | gpt-6.2-sol | high | FAIL: 1 new major, 3 new minor; 2 partly fixed (uncalibrated on IronAFS) |
| 3, fix verification | `2b99b189..e7bc189b` | codex CLI, read-only | gpt-6.2-sol | high | PASS: 1 new minor (uncalibrated on IronAFS) |
| W1, whole-change read, fresh session | base `bd76256f`, head `156bcdaf`, tree `63091de3`; all four changed files | codex CLI, read-only | gpt-6.2-sol | high | FAIL: 3 major, 1 minor (uncalibrated on IronAFS) |
| W2, whole-change read and verification of fix round 3, fresh session | whole change: base `bd76256f`, head `405dd8b9`, tree `95155103`, all four changed files; fix round 3: `156bcdaf..405dd8b9` | codex CLI, read-only | gpt-6.2-sol | high | FAIL: 1 major, 3 minor (uncalibrated on IronAFS) |
| W3, whole-change read, fresh session | base `bd76256f`, head `4a12294d`, tree `0c4a5e49`; all four changed files | codex CLI, read-only | gpt-6.2-sol | high | FAIL: 1 major, 3 minor (uncalibrated on IronAFS) |
| W3, verification of fix round 4, same session | `4a12294d..cb7e03a0` | codex CLI, read-only | gpt-6.2-sol | high | PASS: 2 new minor, 1 partly fixed (uncalibrated on IronAFS) |

Every finding is tagged with its origin (pre-existing, or introduced by fix round 1) and its kind. All six round-1 findings were pre-existing. They were accepted and addressed in `2b99b189`. Two of them were completed in `e7bc189b`:
- **Scope (major; contract).** The label now covers only the tasks measured: a code review with its security checks, and a design review. Class R at High, and I and P at Medium, are marked as the owner's ruling. Refutations, verifications, the strongest tier, reproduction and the consistency pass keep the label. All three files say the same.
- **Comparator (major; contract).** The record names the owner's choice of baseline for the mixed suite. The workflow now says how the baseline is chosen, and that replacing a pin still compares it with the current pin.
- **Expected set (major; consistency between parts).** The case table now gives each range and the record's own finding labels, including the critical ones.
- **Writer rule (major; contract).** The rule now gives the tested invocation with `--sandbox`, limits the claim to file tools, and adds a check for changes outside the worktree. The controller commits. The record gives the write test's results.
- **Caveat (minor; consistency between parts).** The caveat now covers both pins, and the events finding is described as a rediscovery.
- **Completeness (minor; other).** The record now gives the method conditions and how each was handled. `AI.md` matches the new scope.

Round 2 marked findings 1, 2, 4 and 5 FIXED, and findings 3 and 6 PARTLY fixed: a sentence still called the expected set a union, and the rows lacked route and tags. It raised four new findings. All were accepted and fixed in the round-2 commit:
- **Seat choice (major; pre-existing, other).** The record did not say why GPT, not GLM, took the first-reviewer seat. It now records the reason and the owner's ruling.
- **Design-review status (minor; introduced by fix round 1, consistency between parts).** Now worded as the status before this run.
- **Events rediscovery (minor; introduced by fix round 1, consistency between parts).** Now described as a known minor from the same round.
- **Writer controls (minor; introduced by fix round 1, contract).** The rule now names both controls: the sandbox for terminal commands, and the session allowlist that denies git.

Round 3 marked all six open findings FIXED. It raised one minor (introduced by fix round 1, consistency between parts): this section said that all six round-1 findings were fixed in `2b99b189`. It now says which commit completed which. It was fixed and recorded under the stop rule, with no further verification.

**Convergence note.** Blockers and majors per round:
- round 1: 0 and 4;
- round 2: 0 and 1;
- round 3: 0 and 0;
- whole-change read W1: 0 and 3;
- W2, also the verification of fix round 3: 0 and 1;
- W3: 0 and 1.

Findings introduced by the previous fix: round 2, 3 of 4; round 3, 0 of 1 (its minor dates from fix round 1); W1, 0 of 4 (all pre-existing); W2, 2 of 4; W3, 2 of 4 (by the W2 bookkeeping commit), with 1 more from fix round 3 and 1 pre-existing. Open correctness or contract findings: 3 after round 1 (scope, comparator, writer rule); 0 after round 2; 0 after round 3; 2 after W1 (pooled scoring, writer roots); 1 after W2 (writer transcript); 1 after W3 (the baseline's access form). The kinds narrowed to this section's bookkeeping. The kinds narrowed to the scope of the rules' wording.

W1 raised four findings, all pre-existing. The owner approved a third fix round for them on December 20, 2026 Pacific ("approve round 3"). The controller asked with the counts above and recommended the round: the fixes were narrow wording, and none touched the scores. It said that if another major came, it would split the Gemini-writer rule into its own change. The fixes are in the round-3 commit:
- **Pooled scoring (major; contract).** Each kind of seat is now scored separately. The record gives the code and design scores, and both Neon pins pass on each.
- **Carbon's scope (major; consistency between parts).** Carbon Medium's calibration is now stated as inline with tools disabled, and the new exclusions are Neon's own. All four files agree.
- **Writer roots (major; contract).** Every `--add-dir` root must lie inside the worktree or snapshot. The refusal test is described as observed, and the controller keeps the run's transcript.
- **Convergence note (minor; other).** It now counts introduced findings correctly and gives the open count by round.

W2 verified fix round 3, read in a fresh session at the same pin as the W1 seat, and read the whole change at its pins:
- **Its checks of the W1 fixes, on `156bcdaf..405dd8b9`:**
  - Carbon's scope: FIXED. All four files confine Carbon Medium's calibration to inlined code and security reviews with tools disabled.
  - Pooled scoring: PARTLY. The workflow rule and the separate scores held, but the method paragraph still described a pooled pass.
  - Writer roots: PARTLY. Both root restrictions and the observed-refusal wording held, but the writer row lacked transcript retention.
  - Convergence note: PARTLY. The introduced-finding counts held, but round 1's count left out the comparator.
- **Its major (pre-existing; other):** this record had no scoped verification of fix round 3. W2 is that verification, recorded above.
- **Its three minors,** all fixed and recorded under the stop rule:
  - the method paragraph still described a pooled pass (pre-existing, left unchanged by fix round 3; consistency between parts): it now scores each kind separately and names the baseline for each;
  - the writer rule did not keep the transcript (introduced by fix round 3; contract): it now does, and the controller checks its paths;
  - the convergence note left the comparator out of round 1's count (introduced by fix round 3; other): now counted.

W3 read the whole change in a fresh session and confirmed the scores, the scope and Carbon's scope. It marked one W2 fix PARTLY and three FIXED. It raised four findings:
- a major: W2's entry lacked its scoped range and per-fix evidence, and the convergence note stopped at W1 (introduced by the W2 bookkeeping commit; other);
- a minor: the method said GLM was calibrated when it passed #59's decoder (pre-existing; consistency between parts);
- a minor: the W2 minors lacked origin tags (introduced by the W2 bookkeeping commit; other);
- a minor: the standing-suite rule did not require the baseline's access form to match (introduced by fix round 3; contract).

The owner approved a fourth fix round on December 20, 2026 Pacific ("approve round 4"). The controller asked with the counts above. It recommended the round as bookkeeping and one wording fix, verified by resuming W3's session, and said it would park the change rather than ask again. All four are fixed in the round-4 commit:
- the W2 entry and this note completed;
- the GLM chronology corrected;
- the tags added;
- the baseline required to be calibrated for the same kind of seat and access form.

The verification of fix round 4 marked three findings FIXED and the access-form rule PARTLY: the owner-named fallback still named only the kind of seat. It raised two minors, both introduced by fix round 4 (other): W2's introduced count read 3 of 4, against tags that give 2, and W3's findings shared one origin. All three were fixed and recorded in the commit after it, under the stop rule (minors only), with no further verification. That commit changes one phrase of the workflow and this section's counts and tags. W3's whole-change read and its verification carry forward to it.

Written by claude-code:claude-opus-5-5 for the maintainer.
