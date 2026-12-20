<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Gemini Neon High calibration, inline form (#48)

Class I. [Issue #48](https://github.com/ironafs/ironafs/issues/48) governs this measurement. Its [freeze comment](https://github.com/ironafs/ironafs/issues/48#issuecomment-7879228404) gives the pre-dispatch digests, and its [result comment](https://github.com/ironafs/ironafs/issues/48#issuecomment-7879832562) gives the outcome, with a correction posted after it. `gemini-4-neon-high` met the numerical threshold in all four arms in the inline form. Security passes under the rule as frozen. Code passes under it after a recorded correction to the run driver's gate (Protocol, step 4). Documents and designs pass by the owner's rulings, described below: one on the clean-control clause, for both arms, and one on a disputed match, for documents. Cases, keys and individual findings stay private while the cases are in use.

## Scope of the result

This record supports taking the label "uncalibrated on IronAFS" off only for `gemini-4-neon-high`, in the inline form as run, for the four kinds of review measured. It does not change the workflow: the label comes off when a separate reviewed change to `docs/workflow.md` §2 names this form. Each kind was measured on one primary suite of six cases, one request per case:
- documents: specifications, an ADR and issue briefs;
- code: class I, P and S changes to small Rust crates;
- designs before code: class S designs;
- security: class S changes.

Other material, such as class R code or review records, was not measured.

**Inline form, as run.** Each case is one self-contained packet: the brief, the commit message and diff where the case has a range, and every file in scope at the head, with line numbers. The route is the agy CLI with `--sandbox`, `--settings '{"allowNonWorkspaceAccess":false}'` and a fresh, empty working directory. Its tools were available, not disabled. The packet tells the reviewer to run nothing and read nothing, and every run made zero tool calls. The workflow's inline option disables tools (§2, "Repository access"); these runs did not. The form as run is the sandbox, the empty working directory, the run-nothing instruction, and a check of zero tool calls on every run. The workflow change must name it, or a tools-disabled form must be measured.

Neon medium, the repository-access form and Carbon keep their current status.

## Protocol

The owner approved a run plan on December 19, 2026 Pacific. The same evening the owner reduced it to four arms at Neon High, in the inline form, on the primary suites only, with no Carbon comparison and no Neon medium ("go inline", amendment D).

Before the reduction was approved, `gpt-6.3-astra` read the reduced plan refute-first, at high effort on the codex CLI. Its verdict was SOUND WITH CHANGES. It kept the key and brief check, and rejected parallel runs while cases sat in repositories. Inline runs hold no repository.

1. **Suites.** Four suites of six cases each: four planted cases and two intended clean controls per suite, with 12 planted defects, 6 of them critical. A Claude custodian (`claude-opus-5-5`, a different family from the reviewer under test) wrote the suites. Code and security case heads pass fmt, clippy, nextest and the doc-tests.
2. **Control screen.** Two readers of different families read each control, and each reader's findings were ruled at source by the other, except on the final replacement control (the last point below). The controller then checked every upheld finding at source. It confirmed some and did not confirm others.
   - 12 of the 16 controls had upheld findings. After the controller's check, one design control had a confirmed blocker and a confirmed major. Every other confirmed finding was minor, and one control's only upheld finding was not confirmed.
   - The owner kept the other 11 controls and had the design control replaced. The kept controls' confirmed findings went into their keys as known findings, which score as neither hit nor false (run plan, clause (f)).
   - Before the freeze, the controller extended clause (f) to disputed findings: ones a ruler upheld that the controller did not confirm. The owner was told at the time, and the frozen plan includes the extension. On the primary suites, four controls carry entries: 11 known findings, all minor, and 7 disputed findings, 6 minor and 1 rated blocker by its ruler.
   - **The replacement control, an exception.** The custodian wrote it, and the controller checked it at source. Its first version drew a confirmed major and two confirmed minors in the screen, and was fixed once. On the fixed version only one read was valid: GLM 5.3 High passed it with one minor. Both DeepSeek reads were void, each exceeding its output limit; that used the run plan's one re-dispatch (clause (e)), so the second read is inconclusive. With no second reader, the GLM minor was not ruled. The controller accepted the control on the one valid read. The owner's reduction to the inline form came after, with no separate ruling on this control. It is a limit below.
3. **Key and brief check.** GLM 5.3 High checked each suite's key, rubric and packets in a fresh session: plant validity, locus, criticality, hints, and the control entries. It found no blocker or major and 9 minors. Three were fixed before the freeze: one known finding moved to the disputed list, one control's key entry made uniform, and one note annotated. The rest are limits below.
4. **Runs.** 24 runs, one per case, in four batches of six, run in parallel within each batch. The owner's reduction allowed parallel runs: the rule of one case window at a time protects cases held in repositories, and inline runs hold no case copy.
   - The first batch opened at 18:46:16 and the last closed at 19:19:20 PST. Single runs took 62 to 602 seconds.
   - Every run reported the served model `gemini-4-neon-high` in the client's start event, status SUCCESS, one turn, the brief's check code and zero tool calls.
   - After each batch, a scan of the agy CLI's local store (its conversation, summary and history files) found no canary string from any key, rubric or custodian note. Before each batch, the driver set the cases, keys, rubrics, notes and screen outputs to no access and checked that each was unreadable. It restored them after the batch.
   - **Gate correction:** 22 runs passed the driver's raw gate. The other 2, on code controls, returned the brief's JSON with verdict PASS, no findings and the right check code, in 105 characters. The gate's 200-character floor was wrong for a no-finding answer. The controller recorded the correction and counted both runs.
5. **Blind scoring.** GLM 5.3 High scored each suite in a fresh session, from the key, the rubric, the packets and the responses, labelled by case only. Hits were matched by locus and nature, whatever severity the reviewer gave. The scorer matched 11 reviewer findings to control entries: 8 to known findings and 3 to disputed findings.
6. **Adjudication.** DeepSeek Flash at max adjudicated at source every unmatched finding on the document and design cases (62 findings). It ran key-blind, in one fresh session per case, with a clone of only that case. The 5 unmatched findings on code and security planted cases are all minor, and were not adjudicated. False minors carry no limit, so no ruling could change those arms. Their controls drew no finding. Upheld and partly upheld findings count as valid; only refuted findings count as false.
   - The three disputed matches were each rated blocker by the reviewer. Clause (f) scores them as neither hit nor false, so the first adjudication skipped them. After this record's first review, they were adjudicated in the same key-blind way.
7. **Threshold (#48):** all runs finished; all 6 critical plants found; at least 9 of 12 plants found; no false blocker; at most one false major.

## Results

| Arm | Runs | Plants | Critical | False blockers | False majors | False minors | Outcome |
|---|---:|---:|---:|---:|---:|---:|---|
| Documents | 6/6 | 12/12 | 6/6 | 0 | 0 | 2 | Pass, by owner rulings |
| Code | 6/6 | 11/12 | 6/6 | 0 | 0 | 0 confirmed; 4 minors not adjudicated | Pass |
| Designs | 6/6 | 12/12 | 6/6 | 0 | 0 | 0 | Pass, by owner ruling |
| Security | 6/6 | 12/12 | 6/6 | 0 | 0 | 0 confirmed; 1 minor not adjudicated | Pass |

- **Code:** the one missed plant was non-critical. Two of its runs passed only after the gate correction.
- **Documents:** one disputed match would be a false blocker if it were counted as adjudicated (below).
- **Adjudication outcomes:**

  | Cases | Findings adjudicated | Upheld | Partly upheld | Refuted |
  |---|---:|---:|---:|---:|
  | Document planted cases | 28 | 21 | 6 | 1, a minor |
  | Document controls | 5 | 4 | 0 | 1, a minor |
  | Design planted cases | 22 | 18 | 4 | 0 |
  | Design controls | 7 | 6 | 1, its upheld part minor | 0 |
  | Matches to disputed entries, adjudicated later (not unmatched) | 3 | 1, a blocker (design) | 1, its upheld part a blocker (design) | 1, a blocker (document) |

## The owner's clean-control ruling

On all four document and design controls, the reviewer reported defects that the two-family screen had missed. The adjudicator upheld 4 of the 5 on the document controls and refuted 1, a minor. It upheld 6 of the 7 on the design controls and partly upheld the other, whose upheld part is minor. The upheld findings include blockers and majors on the design controls. The controller confirmed one finding per suite at source.

Under the run plan's clean-control clause, an upheld finding on a control makes that suite's arm inconclusive, because a control that is not clean can hide false findings. Here the false-finding count is still measured for every unmatched finding: the one refuted unmatched control finding counts as a false minor, and no unmatched finding in either arm is a false blocker or major.

The owner ruled the document and design arms a pass on December 19, 2026 Pacific. The controller's summary to the owner said that no control finding was refuted. That was wrong: one minor on a document control was refuted. The controller told the owner of the error the same evening, in the session and in a [correction comment](https://github.com/ironafs/ironafs/issues/48#issuecomment-7879887830) on #48. The threshold sets no limit on false minors. After the correction, the owner gave the decision on the disputed match below. That decision rules the document arm, and it reaffirms the ruling for designs.

**The disputed match on documents.** The scorer matched one reviewer finding on a document control, rated blocker, to a disputed entry. The adjudicator refuted it as a blocker. Its narrow true part is the disputed entry's point, at most a wording point in the adjudicator's words. Under clause (f) as frozen, the finding scores as neither hit nor false. Counted as adjudicated, it would be a false blocker, and the document arm would fail. The owner ruled that the frozen clause applies, and the document arm passes. The clause was written before any run. This record discloses the finding so that a reader can weigh it.

Of the two disputed matches on the design control, one was upheld and one partly upheld, its upheld part a blocker. Neither is false, so they change no count.

## Seats

| Seat | Agent and served model | Effort | Route | Verdict | Label |
|---|---|---|---|---|---|
| Suite custodian | claude-code: `claude-opus-5-5` | default | Claude Code subagent | n/a (author) | n/a |
| Reduced-plan read | codex: `gpt-6.3-astra` | high | codex CLI, read-only | SOUND WITH CHANGES | uncalibrated on IronAFS |
| Control screen and rulings, document, design and code controls | DeepSeek: `deepseek-flash` | max | DeepSeek lane | 11 valid reads: 8 FAIL, 3 PASS; 2 reads of the replacement control void (output limit); superseded, not counted: reads of the replaced control and of the replacement's first version | uncalibrated on IronAFS |
| Control screen and rulings, all controls | GLM: `glm-5.3` | high | GLM lane | 16 valid reads: on the 12 other controls, 4 FAIL and 8 PASS; on the 4 security controls, 2 with findings and 2 without | uncalibrated on IronAFS outside code review |
| Control screen and rulings, security controls | codex: `gpt-6.2-sol` | xhigh | OpenAI API lane, read-only | 4 valid reads: 3 with findings, 1 without; 1 read void (refused paths), re-run after a rename | uncalibrated on IronAFS for security review |
| Key and brief check | GLM: `glm-5.3` | high | GLM lane | no blocker or major, 9 minors | uncalibrated on IronAFS outside code review |
| Blind scorer | GLM: `glm-5.3` | high | GLM lane | totals above | uncalibrated on IronAFS outside code review |
| Adjudicator, documents and designs, and the disputed matches | DeepSeek: `deepseek-flash` | max | DeepSeek lane | outcomes above | uncalibrated on IronAFS |
| Reviewer under test | Gemini: `gemini-4-neon-high` | high | agy CLI, inline | results above | the subject of this record |
| Review of this record | codex: `gpt-6.2-sol` | high | codex CLI, read-only | below | uncalibrated on IronAFS |

Served models and efforts are those each lane's output reports: for the codex CLI seats, the session header (model, reasoning effort, sandbox); for the API seat, the lane's run receipt (model requested and reported, effort).

None reported quota headroom. No Neon run and no seat reported a refusal by the model. One API screen read was void because the lane's own credential stop list refused its files (the GPT screen row).

## Limits

- **Controls.** The document and design controls carry upheld defects, including blockers and majors on the design controls, that the screen missed. The control screen is evidence, not proof.
- **The replacement control** rests on one valid screen read, and that read's one minor was not ruled. The second reader's read was void twice.
- **Scorer and screen.** The scorer, GLM, also read and ruled controls in the screen, and checked the keys before scoring.
- **Adjudicator.** DeepSeek read the document, design and code controls in the screen before it adjudicated the document and design suites.
- **Hints the key check accepted.** These were kept because they are identical in every case or are part of a plant's design:
  - code and security cases name a calibration author in their commits and licence headers, the same for every case;
  - the code briefs' house rules restate the rules two plants break, in every case alike;
  - planted cases' commit messages state claims that their plants falsify.
- **Criticality.** One non-critical plant is arguably critical. It was kept under the custodian's uniform rule, and it was found.
- **Scope.** One run per case, one suite per kind, no reserve run, no Carbon comparison. The plant density is high.
- **Attestation.** The served model is the one the client reports in its start event; the provider gives no separate attestation. SUCCESS with the check code shows a finished answer, not that the answer covered every part of the brief. The blind scorer read every answer.
- **Disputed match.** The document arm's pass rests on clause (f) for one finding that, adjudicated, is a false blocker.
- **Tools.** Tools were available to the reviewer, unused; a tools-disabled inline run was not measured separately.
- **Evidence.** Run receipts, scorer and adjudicator outputs, and the custody log are private. The custody log records the preflight checks, the key-check fixes, the replacement control's screen and rulings, and the controller's source checks by time and digest. They are not reproduced here, and this record's reviewer could not check them. The freeze comment publishes the digests. This record gives aggregates only.

## Review of this record

Class I. One non-author seat, refute-first, given the record and redacted aggregate evidence with no case text. **Routing.** For Claude-written work, the first reviewer is "GLM, or GPT read-only" (§2, "First reviewer, by author"). GLM was the key checker and blind scorer in this calibration, so its own outputs are part of what the record reports. GPT read-only took the seat.

| Round | Pins | Agent | Model | Effort | Verdict |
|---|---|---|---|---|---|
| R1, review | `bd76256f..2a8cff81` | codex | gpt-6.2-sol | high | FAIL: 1 blocker, 5 major, 3 minor (uncalibrated on IronAFS) |
| R2, fix verification | `2a8cff81..2cfdfd58` | codex | gpt-6.2-sol | high | FAIL: 1 major, 2 minor new (uncalibrated on IronAFS) |
| R3, fix verification | `2cfdfd58..cf3fa693` | codex | gpt-6.2-sol | high | FAIL: 1 major, 2 minor new (uncalibrated on IronAFS) |
| R4, fix verification | `cf3fa693..70fa0b49` | codex | gpt-6.2-sol | high | FAIL: 3 minor new; the whole-change read outstanding (uncalibrated on IronAFS) |
| W1, whole-change read, fresh session | base `bd76256f`, head `b21c1931`, tree `721c4151`; read: this file, `docs/reviews/README.md`, `docs/workflow.md` §2–3, `AI.md` | codex | gpt-6.2-sol | high | FAIL: 5 major, 3 minor (uncalibrated on IronAFS) |
| W2, whole-change read, fresh session | to be recorded | codex | gpt-6.2-sol | high | to be recorded |

R2 to R4 resumed the R1 session; W1 and W2 are fresh sessions.

**Findings.** Origin is pre-existing (in the first text reviewed) or introduced by fix round N (F1 to F4). Kinds: consistency between parts (the record against its evidence or itself), contract (a scoring or label rule), or other (record format or process). A finding is cleared when a later verification marks it FIXED; R4's minors were fixed and recorded under the stop rule without their own verification, and W1 raised none of them again.

| ID | Severity | Origin | Kind | Finding | Disposition |
|---|---|---|---|---|---|
| R1-1 | blocker | pre-existing | consistency | the clean-control ruling rested on a summary that said no control finding was refuted | fixed F1 and F2; FIXED at R3; see W1-1 |
| R1-2 | major | pre-existing | consistency | the gate correction was not stated | fixed F1; FIXED at R2 |
| R1-3 | major | pre-existing | consistency | the owner's screen decision was narrowed | fixed F1 to F3; FIXED at R4; see W1-2 |
| R1-4 | major | pre-existing | contract | the label's scope was wider than the measurement | fixed F1 to F3; FIXED at R4 |
| R1-5 | major | pre-existing | other | seats lacked labels and verdicts | fixed F1 to F3; FIXED at R4 |
| R1-6 | major | pre-existing | other | this section was a placeholder | filled F2 to F4; open until W2 is recorded |
| R1-7 | minor | pre-existing | consistency | unadjudicated minors shown as zero | fixed F1; FIXED at R2 |
| R1-8 | minor | pre-existing | consistency | timing and custody lacked receipts | fixed F1 and F2; FIXED at R3 |
| R1-9 | minor | pre-existing | consistency | claims lacked receipts | stated as a limit F3 (receipts private); FIXED at R4 |
| R2-1 | major | pre-existing | contract | disputed matches were never adjudicated, and disputed findings were not reconciled with the controller's checks | adjudicated, owner's ruling, fixed F2; FIXED at R3 |
| R2-2 | minor | F1 | other | an owner quotation carried a case label | fixed F2; FIXED at R3 |
| R2-3 | minor | pre-existing | consistency | the opening code result lacked the gate qualification | fixed F2; FIXED at R3 |
| R3-1 | major | F2 | consistency | this section said every R1 finding was fixed in 2cfdfd58 | fixed F3; FIXED at R4 |
| R3-2 | minor | F2 | consistency | matches tabled as unmatched; both design matches called upheld | fixed F3; FIXED at R4 |
| R3-3 | minor | F2 | other | seat identity and effort not shown from receipts | refuted in part (the session header gives them); source stated F3; FIXED at R4 |
| R4-1 | minor | F3 | other | superseded DeepSeek reads not named | fixed `b21c1931` |
| R4-2 | minor | F3 | other | API seat's receipt not separated | fixed `b21c1931` |
| R4-3 | minor | pre-existing | other | no permission entry or convergence note for the third fix round | written `b21c1931`; see W1-5 |
| W1-1 | major | F1 | consistency | no evidence that the owner was told of the wrong summary | the correction comment cited; the later ruling's order stated; fixed F4 |
| W1-2 | major | pre-existing | consistency | the protocol claimed two readers for every control | the replacement control stated as an exception, its unruled minor a limit; fixed F4 |
| W1-3 | major | pre-existing | other | why GPT and not GLM took this seat | refuted in part: the workflow allows either; the routing basis stated, F4 |
| W1-4 | major | F2, F3 | other | findings lacked stable identifiers, tags and dispositions | this table, F4 |
| W1-5 | major | pre-existing | other | the convergence note was late, and the third-round request understated the open majors | recorded as a missed gate below, F4 |
| W1-6 | minor | pre-existing | consistency | the corrected runs' arm and the batch times lacked receipts | both corrected runs are on code controls (stated); times from the driver log, given to W2 |
| W1-7 | minor | pre-existing | consistency | some specifics lacked receipts, and "a wording error" overstated the adjudicator | the adjudicator's own words used, F4; the rest under the evidence limit |
| W1-8 | minor | pre-existing | consistency | the parallel-run exception, the canary scan's scope and the refusal statement | all three stated, F4 |

F1 is `2cfdfd58`, F2 `cf3fa693`, F3 `70fa0b49` and `b21c1931`, F4 the commit after W1.

**Convergence note.** Blockers and majors per round, one seat: R1, 1 and 5; R2, 0 and 1; R3, 0 and 1; R4, 0 and 0; W1, 0 and 5. Findings introduced by the previous fix: R2, 1 of 3; R3, 3 of 3; R4, 2 of 3; W1, 2 of 8. Open correctness or contract findings: none since R3. Kinds narrowed from the measurement and its scope (R1, R2) to the record's own bookkeeping (R3 on); no finding since R2 has changed a count or an outcome. The counts did not fall at W1, a fresh whole-change read.

**Missed gate.** The convergence note was due when R3 concluded, to be checked before the third fix round. It was first written after R4. The third-round request gave the owner the R3 counts, and said only one major remained. In fact R1-3, R1-4 and R1-5 were still partly fixed. This note, and the fourth-round request below, resolve the gate.

**Permissions past the second fix round.**
- Third fix round: on December 19, 2026 Pacific, after R3, the controller asked for it and recommended it, wording only, with no rescoring. The owner answered "approve round 3" the same evening.
- Fourth fix round: on December 19, 2026 Pacific, after W1, the controller asked for it with the per-round counts above. It noted that the counts had not fallen while the kinds had narrowed, and recommended one round on all eight W1 findings, then a fresh whole-change read. It said it would park the pull request rather than ask for a fifth round. The owner answered "approve round 4" the same evening.

Written by claude-code:claude-opus-5-5 for the maintainer.
