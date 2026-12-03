<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# DF1 carrier review history for DF1c

Recorded on 2026-12-03 for [#276](https://github.com/ironafs/ironafs/issues/276)
and criterion 2 of [#295](https://github.com/ironafs/ironafs/issues/295).
The owner accepted the criteria at `fe4eb49ae0db` on 2026-12-03.
The [acceptance receipt](https://github.com/ironafs/ironafs/issues/276#issuecomment-7380774803)
points to signed commit `645d78591bc7`. The seven properties in the accepted
criteria, §13.7, govern DF1c. The historical findings supply failure cases
for the new design's own reviews.

## Verifications

INSPECTED on 2026-12-03: repository revisions, archived review inputs and
verdicts, and the dated owner decisions. The counts are the reported findings
across each recorded scope, including any findings outside the carrier.

| Reviewed revision or range | Reviewer, model and effort | Verdict and carrier findings |
| --- | --- | --- |
| `5d3bb3b` | Codex, GPT-6.2 Sol xhigh | FAIL, 2 major and 3 minor. C acceptance consumes B measurements without a field enforcing the wait. A D consumer chosen by filing order can be unrelated or wait for another candidate's evidence. The disposition rules leave valid C outcomes without a closure. Both majors went to judgement. |
| `5d3bb3b` | GLM, GLM 5.4 High | PASS with 4 minor findings. The carrier finding concerns the D field: positive C has already settled the evidence D uses. The judgement agreed that D should refer to the settled record when it has no outstanding proof to consume. |
| `5d3bb3b..8afeb2f`, including redesign `10d6df2` and the deferral-row fixes | Codex, GPT-6.2 Sol xhigh | FAIL, 4 major and 2 minor. The majors concern DF7 holding work outside its reliance, inconsistent grouping of the measured steps, missing dispositions for independently excluded or unchosen scopes, and incomplete review requirements for proof. |
| Same combined range | Gemini 4 Carbon High, two inline parts | FAIL, 3 major and 2 minor total. The major findings concern the scope of DF7's field, closure when the point is never reached, and preservation of an executed result that excludes a candidate. |
| `8afeb2f..b27727d`, redesign fix 1 | Codex, GPT-6.2 Sol xhigh | FAIL, 3 major. DF7 can hold an already excluded candidate's record. Partial exclusions need bounded dispositions for the remaining scope. Closing DF7 before affected served work can expose that work to pickup. |
| Same fix 1 range | Gemini 4 Carbon High, two inline parts | PASS with 1 minor in part A and zero findings in part B. A reviewed measurement awaiting C's own work, or a measurement skipped under IC18.4, needs its actual disposition without inventing a missing result. |
| `b27727d..8fa41e1`, redesign fix 2 | Codex, GPT-6.2 Sol xhigh | FAIL, 4 major and 2 minor. The scope within a selected candidate can remain unchosen and unexcluded. A proved argument can also sit within a later independently excluded scope. The field can be restored too late after reliance changes, and late filings can briefly become ready after DF7 closes. |
| Same fix 2 range | Gemini 4 Carbon High | FAIL, 3 major and 3 minor. Findings concern unchosen portions of a selected candidate, unrelated proof holding C, bounded no-go with B skipped, a group's executed and unrun portions, changed reliance after closure, and a stale change note. |
| `8fa41e1..e7189b8`, redesign fix 3 | Codex, GPT-6.2 Sol xhigh | FAIL, 6 major and 1 minor. An undecided C can still require an invented missing result. Grouped work can erase an executed result or leave a required supplier ungated. A disposition can outrun its required reviews. The DF7 field and positive-C closure rules can depend on work the candidate does not consume. |
| Same fix 3 range | Gemini 4 Carbon High | FAIL, 2 major and 3 minor. Findings concern different proofs within one chosen scope, an undecided outcome with a reviewed result awaiting C, a split measurement, unrun portions of a shared group, and a late-filing rule that disagrees with its summary. |

MISSING: a standalone verdict at `10d6df2`. The archived first redesign
reviews end at `8afeb2f`, whose deferral-row fixes also touched the carrier.
The Gemini receipts contain structured verdicts and turn counts. Served
model attestations are MISSING in those receipts. The model and tier in the
table are the pins recorded in the historical briefs and criteria.

## Judgement on `5d3bb3b`

DeepSeek Flash Max, 2026-11-30 Pacific. The first call hit its turn cap. A
continuation in the same session returned a terminal structured result and
upheld both majors. The archived model receipt identifies `deepseek-flash`
and the run was requested at max effort.

- **M1, the measurement consumer and the D field.** The case for the finding
  was that positive C relies on a B measurement while the old text gives C
  only a body reference. The old text treats C's role in judging dispositions
  as sufficient and puts the field on the first D issue. INSPECTED at
  `5d3bb3b`: §9.3 ties a positive C to executed, reviewed results. §13.7
  describes lookup step 1 and K2 step 2 as measurements owed by B and puts
  the field on the first D issue. Workflow §3 step 3 makes the outstanding
  measurement a blocker, and §6 uses blocker fields for readiness. DF1's
  closure spans candidates, so its open work for one candidate can hold
  unrelated work for another. **Ruling: holds.** Tie the proof-dependent
  acceptance to the supplying measurements and identify consumers by what
  they consume.
- **M2, closure without a measurement.** The case for the finding was that
  the old list gave the measured steps only C's judgement of B's result.
  Its general undecided entry and prohibition on a no-go based on a missing
  guarantee did not dispose of those steps. INSPECTED at `5d3bb3b`: §9.4
  and IC18.2–IC18.4 allow an independently justified bounded no-go with B
  skipped. §9.5 and UD1–UD3 allow an undecided outcome with a required result
  missing and preserve executed work. §13.7 still requires a disposition
  for each candidate and argument before DF1 closes. **Ruling: holds.**
  Distinguish reviewed proof, an independently justified exclusion, and
  administrative closure with its reason.

The judgement recommended redesign. On 2026-11-30 the owner authorised it
with a new count. On 2026-12-01 the owner allowed further rounds if needed.
After the three fixes the major counts had risen to six for Sol and two for
Carbon. Findings still concerned candidate scope, evidence, readiness and
closure order. On 2026-12-01 the owner split the carrier into DF1c. The split
starts at `480b14a`, with its later criteria-only reviews recorded in §13.7.
The former mechanisms and review findings are design inputs. The owner
decision on how to count DF1c fixes is due if DF1c enters a fix round.

Written by codex:gpt-6 for the maintainer.
