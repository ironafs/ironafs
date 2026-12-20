<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Gemini Neon High calibration, inline form (#48)

Class I. [Issue #48](https://github.com/ironafs/ironafs/issues/48) governs this measurement. Its [freeze comment](https://github.com/ironafs/ironafs/issues/48#issuecomment-7879228404) gives the pre-dispatch digests, and its [result comment](https://github.com/ironafs/ironafs/issues/48#issuecomment-7879832562) gives the outcome, with a correction posted after it. `gemini-4-neon-high` met the numerical threshold in all four arms in the inline form. Security passes under the rule as frozen. Code passes under it after a recorded correction to the run driver's gate (Protocol, step 4). Documents and designs pass by the owner's rulings, described below: one on the clean-control clause, for both arms, and one on a disputed match, for documents. Cases, keys and individual findings stay private while the cases are in use.

## Scope of the result

The label "uncalibrated on IronAFS" comes off only for `gemini-4-neon-high`, in the inline form, for the four kinds of review measured. Each kind was measured on one primary suite of six cases, one request per case:
- documents: specifications, an ADR and issue briefs;
- code: class I, P and S changes to small Rust crates;
- designs before code: class S designs;
- security: class S changes.

Other material, such as class R code or review records, was not measured.

**Inline form, as run.** Each case is one self-contained packet: the brief, the commit message and diff where the case has a range, and every file in scope at the head, with line numbers. The route is the agy CLI with `--sandbox`, `--settings '{"allowNonWorkspaceAccess":false}'` and a fresh, empty working directory. Its tools were available, not disabled. The packet tells the reviewer to run nothing and read nothing, and every run made zero tool calls. The workflow's inline option disables tools (§2, "Repository access"); these runs did not. The label comes off for the form as run: sandbox, empty working directory, the run-nothing instruction, and a check of zero tool calls on every run.

Neon medium, the repository-access form and Carbon keep their current status.

## Protocol

The owner approved a run plan on December 19, 2026 Pacific. The same evening the owner reduced it to four arms at Neon High, in the inline form, on the primary suites only, with no Carbon comparison and no Neon medium ("go inline", amendment D).

Before the reduction was approved, `gpt-6.3-astra` read the reduced plan refute-first, at high effort on the codex CLI. Its verdict was SOUND WITH CHANGES. It kept the key and brief check, and rejected parallel runs while cases sat in repositories. Inline runs hold no repository.

1. **Suites.** Four suites of six cases each: four planted cases and two intended clean controls per suite, with 12 planted defects, 6 of them critical. A Claude custodian (`claude-opus-5-5`, a different family from the reviewer under test) wrote the suites. Code and security case heads pass fmt, clippy, nextest and the doc-tests.
2. **Control screen.** Two readers of different families read each control, and each reader's findings were ruled at source by the other. The controller then checked every upheld finding at source. It confirmed some and did not confirm others.
   - 12 of the 16 controls had upheld findings. After the controller's check, one design control had a confirmed blocker and a confirmed major. Every other confirmed finding was minor, and one control's only upheld finding was not confirmed.
   - The owner kept the other 11 controls and had the design control replaced. The kept controls' confirmed findings went into their keys as known findings, which score as neither hit nor false (run plan, clause (f)).
   - Before the freeze, the controller extended clause (f) to disputed findings: ones a ruler upheld that the controller did not confirm. The owner was told at the time, and the frozen plan includes the extension. On the primary suites, four controls carry entries: 11 known findings, all minor, and 7 disputed findings, 6 minor and 1 rated blocker by its ruler.
   - One design control had a confirmed blocker and a confirmed major. It was replaced, and the controller checked the custodian's replacement at source. The replacement drew a confirmed major and two confirmed minors, and was fixed once. On the fixed version, GLM 5.3 High passed it with one minor. The DeepSeek read was void twice, each time exceeding its output limit.
3. **Key and brief check.** GLM 5.3 High checked each suite's key, rubric and packets in a fresh session: plant validity, locus, criticality, hints, and the control entries. It found no blocker or major and 9 minors. Three were fixed before the freeze: one known finding moved to the disputed list, one control's key entry made uniform, and one note annotated. The rest are limits below.
4. **Runs.** 24 runs, one per case, in four batches of six.
   - The first batch opened at 18:46:16 and the last closed at 19:19:20 PST. Single runs took 62 to 602 seconds.
   - Every run reported the served model `gemini-4-neon-high` in the client's start event, status SUCCESS, one turn, the brief's check code and zero tool calls.
   - No canary string from any key, rubric or custodian note was found in the reviewer's local stores after any batch. Before each batch, the driver set the cases, keys, rubrics, notes and screen outputs to no access and checked that each was unreadable. It restored them after the batch.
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

  | Cases | Unmatched findings | Upheld | Partly upheld | Refuted |
  |---|---:|---:|---:|---:|
  | Document planted cases | 28 | 21 | 6 | 1, a minor |
  | Document controls | 5 | 4 | 0 | 1, a minor |
  | Design planted cases | 22 | 18 | 4 | 0 |
  | Design controls | 7 | 6 | 1, its upheld part minor | 0 |
  | Disputed matches, adjudicated later | 3 | 1, a blocker (design) | 1, its upheld part a blocker (design) | 1, a blocker (document) |

## The owner's clean-control ruling

On all four document and design controls, the reviewer reported defects that the two-family screen had missed. The adjudicator upheld 4 of the 5 on the document controls and refuted 1, a minor. It upheld 6 of the 7 on the design controls and partly upheld the other, whose upheld part is minor. The upheld findings include blockers and majors on the design controls. The controller confirmed one finding per suite at source.

Under the run plan's clean-control clause, an upheld finding on a control makes that suite's arm inconclusive, because a control that is not clean can hide false findings. Here the false-finding count is still measured for every unmatched finding: the one refuted unmatched control finding counts as a false minor, and no unmatched finding in either arm is a false blocker or major.

The owner ruled the document and design arms a pass on December 19, 2026 Pacific. The controller's summary to the owner said that no control finding was refuted. That was wrong: one minor on a document control was refuted. The owner was told of the correction. The ruling's basis holds, because the threshold sets no limit on false minors. The owner reaffirmed the ruling for designs when deciding the disputed match below.

**The disputed match on documents.** The scorer matched one reviewer finding on a document control, rated blocker, to a disputed entry. The adjudicator refuted it as a blocker. Its narrow true part is the disputed entry's point, a wording error. Under clause (f) as frozen, the finding scores as neither hit nor false. Counted as adjudicated, it would be a false blocker, and the document arm would fail. The owner ruled that the frozen clause applies, and the document arm passes. The clause was written before any run. This record discloses the finding so that a reader can weigh it.

The two disputed matches on the design control were upheld, so they change no count.

## Seats

| Seat | Agent and served model | Effort | Route | Verdict | Label |
|---|---|---|---|---|---|
| Suite custodian | claude-code: `claude-opus-5-5` | default | Claude Code subagent | n/a (author) | n/a |
| Reduced-plan read | codex: `gpt-6.3-astra` | high | codex CLI, read-only | SOUND WITH CHANGES | uncalibrated on IronAFS |
| Control screen and rulings, document, design and code controls | DeepSeek: `deepseek-flash` | max | DeepSeek lane | in aggregate, Protocol step 2 | uncalibrated on IronAFS |
| Control screen and rulings, all controls | GLM: `glm-5.3` | high | GLM lane | in aggregate, Protocol step 2 | uncalibrated on IronAFS outside code review |
| Control screen and rulings, security controls | codex: `gpt-6.2-sol` | xhigh | OpenAI API lane, read-only | in aggregate, Protocol step 2 | uncalibrated on IronAFS for security review |
| Key and brief check | GLM: `glm-5.3` | high | GLM lane | no blocker or major, 9 minors | uncalibrated on IronAFS outside code review |
| Blind scorer | GLM: `glm-5.3` | high | GLM lane | totals above | uncalibrated on IronAFS outside code review |
| Adjudicator, documents and designs, and the disputed matches | DeepSeek: `deepseek-flash` | max | DeepSeek lane | outcomes above | uncalibrated on IronAFS |
| Reviewer under test | Gemini: `gemini-4-neon-high` | high | agy CLI, inline | results above | the subject of this record |
| Review of this record | codex: `gpt-6.2-sol` | high | codex CLI, read-only | below | uncalibrated on IronAFS |

None reported quota headroom. No run or seat reported a refusal.

## Limits

- **Controls.** The document and design controls carry upheld defects, including blockers and majors on the design controls, that the screen missed. The control screen is evidence, not proof.
- **The replaced control** rests on one valid screen read; the second reader's read was void twice.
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
- **Evidence.** Run receipts, scorer and adjudicator outputs, and the custody log are private. The custody log records the preflight checks, the key-check fixes and the controller's source checks by time and digest. The freeze comment publishes the digests. This record gives aggregates only.

## Review of this record

Class I. One non-author seat, refute-first, given the record and redacted aggregate evidence with no case text.

| Round | Range | Agent | Model | Effort | Verdict |
|---|---|---|---|---|---|
| 1, review | `bd76256f..2a8cff81` | codex | gpt-6.2-sol | high | FAIL: 1 blocker, 5 major, 3 minor (uncalibrated on IronAFS) |
| 2, fix verification | `2a8cff81..2cfdfd58` | codex | gpt-6.2-sol | high | FAIL: 1 new major, 2 new minor; 6 findings partly fixed (uncalibrated on IronAFS) |
| 3, fix verification | `2cfdfd58..` the round-2 fix commit | codex | gpt-6.2-sol | high | to be recorded |

- **Round 1.** The blocker: the owner's clean-control ruling rested on a summary that said no control finding was refuted, and one minor was. The majors:
  - the gate correction was not stated;
  - the owner's screen decision was narrowed;
  - the label's scope was wider than the measurement;
  - the seats lacked their labels;
  - this section was a placeholder.

  The minors: unadjudicated minors were shown as zero; timing and custody lacked receipts; some claims lacked receipts. All were accepted and fixed in 2cfdfd58, and the owner was told of the wrong summary.
- **Round 2.** Fixed: the gate correction and the false minors. Partly fixed: the ruling's reaffirmation, the screen account, the scope, the seat verdicts, custody and receipts. The new major: disputed matches were scored as neither hit nor false and never adjudicated, and the screen account did not reconcile disputed findings with the controller's checks. The new minors: an owner quotation carried a case label, and the opening code result needed the gate qualification. All were accepted. The disputed matches were adjudicated, the owner ruled on the result, and the fixes are in this round.

Written by claude-code:claude-opus-5-5 for the maintainer.
