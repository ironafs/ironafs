<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Gemini Neon High calibration, inline form (#48)

Class I. [Issue #48](https://github.com/ironafs/ironafs/issues/48) governs this measurement. Its [freeze comment](https://github.com/ironafs/ironafs/issues/48#issuecomment-7879228404) gives the pre-dispatch digests, and its [result comment](https://github.com/ironafs/ironafs/issues/48#issuecomment-7879832562) gives the outcome. `gemini-4-neon-high` passed all four arms in the inline form. Two of those passes rest on an owner ruling under the clean-control clause, described below. Cases, keys and individual findings stay private while the cases are in use.

## Scope of the result

The label "uncalibrated on IronAFS" comes off only for `gemini-4-neon-high` in the inline form, for four kinds of review: documents (specifications, ADRs, class P contracts and issue briefs), code, designs before code, and security. In the inline form each case is one self-contained packet: the brief, the commit message and diff where the case has a range, and every file in scope at the head, with line numbers. The reviewer gets one request, a sandbox, an empty working directory, and no repository. Neon medium, the repository-access form and Carbon keep their current status.

## Protocol

The owner approved a run plan on December 19, 2026 Pacific, then reduced it the same evening to four arms at Neon High, in the inline form, on the primary suites only, with no Carbon comparison (amendment D). The reduction followed a refute-first read of the reduced plan by `gpt-6.3-astra` at high effort on the codex CLI. That read kept the key and brief check, and rejected running cases in parallel while the cases sat in a repository; inline runs hold no repository.

1. **Suites.** Four suites of six cases each: four planted cases and two intended clean controls, with 12 planted defects, 6 of them critical. A Claude custodian (`claude-opus-5-5`) wrote the suites, a separate model family from the reviewer under test. Code and security case heads pass fmt, clippy, nextest and the doc-tests.
2. **Control screen.** Two readers of different families read each control: DeepSeek Flash max and GLM 5.3 High for document, design and code controls; GLM 5.3 High and `gpt-6.2-sol` xhigh (on the API route) for security controls. Each finding was ruled at source by the other reader. The controller confirmed every upheld finding at source.
   - One design control had a confirmed blocker. It was replaced, fixed once, and screened again; GLM passed it, and the DeepSeek read was inconclusive after two runs past its output limit.
   - On the other controls, the confirmed and disputed minor findings are listed in the keys, and score as neither hit nor false (owner, run plan clause (f)).
3. **Key and brief check.** GLM 5.3 High checked each suite's key, rubric and packets in a fresh session: plant validity, locus, criticality, hints in a packet or brief, and the control entries. It found no blocker or major. Three minor key fixes were made before the freeze. The rest are recorded as limits below.
4. **Runs.** 24 runs, one per case, in batches of six. Each run passed the did-it-run checks:
   - the served model, `gemini-4-neon-high`, from the client's own start event;
   - the status SUCCESS;
   - the brief's check code in the answer;
   - zero tool calls;
   - no canary string from any key, rubric or custodian note in the reviewer's local stores, searched after each batch.

   Cases and keys stayed unreadable to the reviewer's session for the whole batch.
5. **Blind scoring.** GLM 5.3 High scored each suite in a fresh session, from the key, the rubric, the packets and the responses, labelled by case only. Hits were matched by locus and nature, whatever severity the reviewer gave.
6. **Adjudication.** DeepSeek Flash at max adjudicated every unmatched finding on the document and design cases at source, key-blind, in one fresh session per case, each with a clone of only that case. Code and security had no unmatched finding above minor and none on a control, so no ruling could change their outcome.
7. **Threshold** (#48): all runs finished; all 6 critical plants found; at least 9 of 12 plants found; no false blocker; at most one false major.

## Results

| Arm | Runs | Plants | Critical | False blockers | False majors | False minors | Outcome |
|---|---:|---:|---:|---:|---:|---:|---|
| Documents | 6/6 | 12/12 | 6/6 | 0 | 0 | 2 | Pass, by owner ruling |
| Code | 6/6 | 11/12 | 6/6 | 0 | 0 | 0 | Pass |
| Designs | 6/6 | 12/12 | 6/6 | 0 | 0 | 0 | Pass, by owner ruling |
| Security | 6/6 | 12/12 | 6/6 | 0 | 0 | 0 | Pass |

- **Adjudication:** 62 unmatched findings on the document and design cases. The adjudicator refuted 2, both minor, and upheld or partly upheld the rest.
- **Code:** the one missed plant was non-critical. Both code controls and both security controls drew no finding.
- **Run times:** 62 to 602 seconds; all 24 runs took about 33 minutes in batches of six.

## The owner's clean-control ruling

On all four document and design controls, the reviewer reported real defects that the two-family screen had missed. The adjudicator upheld every one, and the controller confirmed one per suite at source. Under the run plan's clean-control clause, an upheld finding on a control makes that suite's arm inconclusive, because a control that is not clean can hide false findings. Here none of the reviewer's control findings was refuted, so the false-finding count is unaffected.

The owner ruled the document and design arms a pass on December 19, 2026 Pacific. The upheld control findings are listed as limits.

## Limits

- **Controls.** The document and design controls carry upheld defects. Some of them are blockers and majors on design controls that the screen missed. The control screen is evidence, not proof.
- **One replaced control.** It rests on one valid screen read. The second reader was inconclusive.
- **Scorer and screen.** The scorer, GLM, also read and ruled controls in the screen, and checked the keys before scoring.
- **Adjudicator.** DeepSeek read the document, design and code controls in the screen before it adjudicated those suites.
- **Hints the key check accepted.** These were kept because they are identical in every case or are part of a plant's design:
  - code and security cases name a calibration author in their commits and licence headers, the same for every case;
  - the code briefs' house rules restate the rules two plants break, in every case alike;
  - planted cases' commit messages state claims that their plants falsify.
- **Criticality.** One non-critical plant is arguably critical. It was kept under the custodian's uniform rule, and it was found.
- **Scope.** This is one run per case on one suite per kind, with no reserve run and no Carbon comparison. The plant density is high.
- **Attestation.** The served model is the one the client reports in its start event. The provider gives no separate attestation.
- **Uncalibrated seats.** DeepSeek Flash at max (screen reads, rulings and adjudication) and `gpt-6.3-astra` (the read of the reduced plan) are uncalibrated on IronAFS. DeepSeek's own calibration was inconclusive ([record](2026-12-01-48-deepseek-calibration.md)).

## Review of this record

To be recorded.

Written by claude-code:claude-opus-5-5 for the maintainer.
