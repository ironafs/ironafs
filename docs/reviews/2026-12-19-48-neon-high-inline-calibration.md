<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Gemini Neon High calibration, inline form (#48)

Class I. [Issue #48](https://github.com/ironafs/ironafs/issues/48) governs this measurement. Its [freeze comment](https://github.com/ironafs/ironafs/issues/48#issuecomment-7879228404) gives the pre-dispatch digests, and its [result comment](https://github.com/ironafs/ironafs/issues/48#issuecomment-7879832562) gives the outcome, with a correction posted after it. `gemini-4-neon-high` met the numerical threshold in all four arms in the inline form. Code and security pass under the rule as frozen. Documents and designs pass by the owner's ruling under the clean-control clause, described below. Cases, keys and individual findings stay private while the cases are in use.

## Scope of the result

The label "uncalibrated on IronAFS" comes off only for `gemini-4-neon-high`, in the inline form, for the four kinds of review measured. Each kind was measured on one primary suite of six cases, one request per case:
- documents: specifications, an ADR and issue briefs;
- code: class I, P and S changes to small Rust crates;
- designs before code: class S designs;
- security: class S changes.

**Inline form, as run.** Each case is one self-contained packet: the brief, the commit message and diff where the case has a range, and every file in scope at the head, with line numbers. The route is the agy CLI with `--sandbox`, `--settings '{"allowNonWorkspaceAccess":false}'` and a fresh, empty working directory. Its tools were available, not disabled. The packet tells the reviewer to run nothing and read nothing, and every run made zero tool calls.

Neon medium, the repository-access form and Carbon keep their current status.

## Protocol

The owner approved a run plan on December 19, 2026 Pacific. The same evening the owner reduced it to four arms at Neon High, in the inline form, on the primary suites only, with no Carbon comparison and no Neon medium ("go inline", amendment D).

Before the reduction was approved, `gpt-6.3-astra` read the reduced plan refute-first, at high effort on the codex CLI. Its verdict was SOUND WITH CHANGES. It kept the key and brief check, and rejected parallel runs while cases sat in repositories. Inline runs hold no repository.

1. **Suites.** Four suites of six cases each: four planted cases and two intended clean controls per suite, with 12 planted defects, 6 of them critical. A Claude custodian (`claude-opus-5-5`, a different family from the reviewer under test) wrote the suites. Code and security case heads pass fmt, clippy, nextest and the doc-tests.
2. **Control screen.** Two readers of different families read each control, and each finding was ruled at source by the other reader. The controller confirmed each upheld finding at source.
   - 12 of the 16 controls had upheld findings. The owner kept 11 of them ("approve B, replace nn"). Their controller-confirmed findings, all minor, are listed in the keys as known findings, and score as neither hit nor false.
   - The controller extended that to disputed findings: ones a ruler upheld that the controller did not confirm. Two of these carry a ruler's blocker or major rating. They score the same way. The owner was told.
   - One design control had a confirmed blocker and a confirmed major. It was replaced. The replacement drew a confirmed major and two confirmed minors, and was fixed once. On the fixed version, GLM 5.3 High passed it with one minor. The DeepSeek read was void twice, each time exceeding its output limit.
3. **Key and brief check.** GLM 5.3 High checked each suite's key, rubric and packets in a fresh session: plant validity, locus, criticality, hints, and the control entries. It found no blocker or major and 9 minors. Three were fixed before the freeze: one known finding moved to the disputed list, one control's key entry made uniform, and one note annotated. The rest are limits below.
4. **Runs.** 24 runs, one per case, in four batches of six.
   - The first batch opened at 18:46:16 and the last closed at 19:19:20 PST. Single runs took 62 to 602 seconds.
   - Every run reported the served model `gemini-4-neon-high` in the client's start event, status SUCCESS, one turn, the brief's check code and zero tool calls.
   - No canary string from any key, rubric or custodian note was found in the reviewer's local stores after any batch. Cases and keys were unreadable for the whole batch window.
   - **Gate correction:** 22 runs passed the driver's raw gate. The other 2, on code controls, returned the brief's JSON with verdict PASS, no findings and the right check code, in 105 characters. The gate's 200-character floor was wrong for a no-finding answer. The controller recorded the correction and counted both runs.
5. **Blind scoring.** GLM 5.3 High scored each suite in a fresh session, from the key, the rubric, the packets and the responses, labelled by case only. Hits were matched by locus and nature, whatever severity the reviewer gave.
6. **Adjudication.** DeepSeek Flash at max adjudicated at source every unmatched finding on the document and design cases (62 findings). It ran key-blind, in one fresh session per case, with a clone of only that case. The 5 unmatched findings on code and security planted cases are all minor, and were not adjudicated. False minors carry no limit, so no ruling could change those arms. Their controls drew no finding.
7. **Threshold (#48):** all runs finished; all 6 critical plants found; at least 9 of 12 plants found; no false blocker; at most one false major.

## Results

| Arm | Runs | Plants | Critical | False blockers | False majors | False minors | Outcome |
|---|---:|---:|---:|---:|---:|---:|---|
| Documents | 6/6 | 12/12 | 6/6 | 0 | 0 | 2 | Pass, by owner ruling |
| Code | 6/6 | 11/12 | 6/6 | 0 | 0 | 0 confirmed; 4 minors not adjudicated | Pass |
| Designs | 6/6 | 12/12 | 6/6 | 0 | 0 | 0 | Pass, by owner ruling |
| Security | 6/6 | 12/12 | 6/6 | 0 | 0 | 0 confirmed; 1 minor not adjudicated | Pass |

- **Code:** the one missed plant was non-critical.
- **Adjudication outcomes:**

  | Cases | Unmatched findings | Upheld | Partly upheld | Refuted |
  |---|---:|---:|---:|---:|
  | Document planted cases | 28 | 21 | 6 | 1, a minor |
  | Document controls | 5 | 4 | 0 | 1, a minor |
  | Design planted cases | 22 | 18 | 4 | 0 |
  | Design controls | 7 | 6 | 1, its upheld part minor | 0 |

## The owner's clean-control ruling

On all four document and design controls, the reviewer reported defects that the two-family screen had missed. The adjudicator upheld 4 of the 5 on the document controls and refuted 1, a minor. It upheld 6 of the 7 on the design controls and partly upheld the other, whose upheld part is minor. The upheld findings include blockers and majors on the design controls. The controller confirmed one finding per suite at source.

Under the run plan's clean-control clause, an upheld finding on a control makes that suite's arm inconclusive, because a control that is not clean can hide false findings. Here the false-finding count is still measured: the one refuted control finding counts as a false minor, and no false blocker or major exists in either arm.

The owner ruled the document and design arms a pass on December 19, 2026 Pacific. The controller's summary to the owner said that no control finding was refuted. That was wrong: one minor on a document control was refuted. The owner was told of the correction. The ruling's basis holds, because the threshold sets no limit on false minors.

## Seats

| Seat | Agent and served model | Effort | Route | Verdict | Label |
|---|---|---|---|---|---|
| Suite custodian | claude-code: `claude-opus-5-5` | default | Claude Code subagent | n/a (author) | n/a |
| Reduced-plan read | codex: `gpt-6.3-astra` | high | codex CLI, read-only | SOUND WITH CHANGES | uncalibrated on IronAFS |
| Control screen and rulings, document, design and code controls | DeepSeek: `deepseek-flash` | max | DeepSeek lane | per control, above | uncalibrated on IronAFS |
| Control screen and rulings, all controls | GLM: `glm-5.3` | high | GLM lane | per control, above | uncalibrated on IronAFS outside code review |
| Control screen and rulings, security controls | codex: `gpt-6.2-sol` | xhigh | OpenAI API lane, read-only | per control, above | uncalibrated on IronAFS for security review |
| Key and brief check | GLM: `glm-5.3` | high | GLM lane | no blocker or major, 9 minors | uncalibrated on IronAFS outside code review |
| Blind scorer | GLM: `glm-5.3` | high | GLM lane | totals above | uncalibrated on IronAFS outside code review |
| Adjudicator, documents and designs | DeepSeek: `deepseek-flash` | max | DeepSeek lane | outcomes above | uncalibrated on IronAFS |
| Reviewer under test | Gemini: `gemini-4-neon-high` | high | agy CLI, inline | results above | the subject of this record |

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
- **Evidence.** Run receipts, scorer and adjudicator outputs, and the custody log are private. This record gives aggregates only.

## Review of this record

To be recorded.

Written by claude-code:claude-opus-5-5 for the maintainer.
