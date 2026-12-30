<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Kept listings in the anonymous lab trial (#41): reviews

Class S, text only: [ADR 0019](../adr/0019-kept-listings-lab-trial.md), [the client cache](../specs/cache.md), and the pointers in ADRs 0004, 0015 and 0016 and the neighbouring specifications. ADR 0019 lists the supersession sweep and the evidence that a run still needs. No Rust definition changes, so the consistency pass needs no verdict.

## Seats

- **Authors.** `codex:gpt-6.2-sol` (xhigh, codex CLI) wrote the trial text, fix rounds 1 to 4, and the post-join changes `5d36f874` and `7dc85db5` on the maintainer's session's decisions. `86bf4e3f` also holds words of `codex:gpt-6.3-astra`. The maintainer's session, `claude-code:claude-opus-5-6`, wrote parts of `b8710623` and `a04fba07`, fix round 5 and this record with Codex. `claude-code:claude-mythos-5-2` supplied wording retained from fix round 4. Anthropic models also wrote parts of ADRs 0015 and 0016 and the first mount spec that this change amends.
- **First seat.** `gemini:gemini-4-neon-high`, high effort. It reviewed the whole change and its security. Gemini supplied wording for this record alone.
- **Independent second seat.** `glm:glm-5.3`, max effort. It reviewed the whole change and its security. Z.ai's models wrote none of it.
- **Extra reads.** `claude-code:claude-mythos-5-2` in a separate session, effort unreported. These fill no required seat.
- `*` marks a use uncalibrated on IronAFS for this kind of seat.

| Round | Revision | Seat | Verdict | Security |
|---|---|---|---|---|
| 1, whole change | `86bf4e3f` | Gemini* | FAIL 2/6/1 | FAIL* |
| 1, whole change | `86bf4e3f` | Mythos* | FAIL 0/3/10 | PASS* |
| 2, whole change, after fix round 1 | `40bc0a71` | Gemini* | FAIL 1/1/1 | FAIL* |
| 2, whole change, after fix round 1 | `40bc0a71` | Mythos* | PASS 0/0/8 | PASS* |
| 3, fix round 2 | `708f3085` | Gemini* | FAIL 0/2/1 | FAIL* |
| 3, fix round 2 | `708f3085` | Mythos* | PASS 0/0/4 | PASS* |
| 4, fix round 3 | `b8710623` | Gemini* | PASS 0/0/0 | PASS* |
| 4, fix round 3 | `b8710623` | Mythos* | PASS 0/0/3 | PASS* |
| whole-change read, fresh session, after fix round 4 | `e4e3e3ee` | Gemini* | FAIL 0/4/2 | PASS* |
| fix round 5 | `129cd23e` | Gemini* | PASS 0/0/5 | PASS* |
| whole-change read after the join, fresh session | `5d36f874` | Gemini* | FAIL 0/3/2 | PASS* |
| whole-change read after the join, fresh session | `5d36f874` | GLM* | FAIL 0/1/2 | PASS* |
| fix round 6, fresh session | `7dc85db5` | Gemini* | PASS 0/0/0 | PASS* |
| fix round 6, resumed session | `7dc85db5` | GLM* | PASS 0/0/0 | PASS* |

Counts are blockers, majors and minors.

## Departure

Fix rounds 3 to 6 used the owner's standing permission of 2026-12-24.
The workflow asks for permission for this change alone. The owner accepts
the departure with the merge.

## Findings and what became of them

All were accepted; none was refuted or deferred.

| Finding | Origin | Kind | Disposition |
|---|---|---|---|
| 1, both · a page from a kept listing had no last check, and one of the two drains was skipped | pre-existing | correctness | `ab3ed55c`: a table of the last check in first-read-only-mount.md 5.2, point 7, and both drains |
| 1, both · the proof of an open and of an image did not carry the count from their own first question | pre-existing | correctness | `ab3ed55c`: 5.6, point 7 takes both pairs at the first hand-off and compares them to the end |
| 1, Mythos · the trial decided about idle service, which ADR 0015 owns | pre-existing | contract | `ab3ed55c`: it uses that permission and adds none |
| 1, both · the full key of shared records was in the change | pre-existing | correctness | `ab3ed55c`: taken out, a change of its own under #532 |
| 1, Gemini · a changed volume ended too little, and a detecting request could still answer | pre-existing | correctness | `ab3ed55c`: every handle and image of the mount ends, and the detecting request gives `Stale` |
| 1, Gemini · a promise of zero seconds could keep an image | pre-existing | contract | `ab3ed55c`: it keeps nothing |
| 1, both · supersession rows, gates, pointers and the page's form were incomplete | pre-existing | contract | `ab3ed55c`: rows and gates completed, the page in the specifications' form |
| 2, Gemini, blocker · too few values were compared, and older handles were left out | pre-existing (too few values) and introduced by fix round 1 (count filter) | correctness | `708f3085`: one location record for each mounted volume. Replaced in fix round 3 |
| 2, both · neighbouring pages still contradicted the trial; terms defined in a circle; prices not named | pre-existing, some by fix round 1 | consistency between parts | `708f3085`: pointers, terms and prices added |
| 3, Gemini, two majors · a shared record that could start with gaps and be filled later hid a change, and a known difference in an unusable answer was passed over | introduced by fix round 2 | correctness | `372d4534`, `b8710623`: the record is the raw words of one answer or does not exist, each handle keeps its own copy, and every accepted answer is compared before any refusal |
| 3, both, minors · terms, a reworded base rule, the record's life in the test cases | introduced by fix round 2 | consistency between parts | `372d4534`, `b8710623`: repaired |
| 4, Mythos, minors · two sentences of 5.6, point 5 against each other; the end of the record and a route it did not need; two missing test cases | introduced by fix round 3 | consistency between parts | `a04fba07` (fix round 4), partly in the reviewer's words. The whole-change read covered it and found nothing against it |
| whole, Gemini, major · `cache.md`, section 7 gave `Stale` where the mount's last check gives `TimedOut` | pre-existing | consistency between parts | Fix round 5: `TimedOut` in both |
| whole, Gemini, three majors · this record lacked the permission's true scope, the authors, the fallback's reason, the calibration marks, origins and trends | introduced by fix round 4 (first draft of this record) | contract | Fix round 5: this text |
| whole, Gemini, minor · ADR 0019's table did not name the line of ADR 0016 on a failed Start | pre-existing | contract | Fix round 5: named |
| whole, Gemini, minor · ADR 0015 counted four paragraphs where five stand | pre-existing | other | Fix round 5: corrected |
| N1 · a kept-page policy refusal could bypass stop | Fix round 1 left a plain `Stale` in the policy row. The conflict arose when the stop rule landed. | correctness | First mount §5.2 point 7 takes the stop path on owner refusal. §5.4 point 5 cites the whole check. |
| N2 · undecided listing status during revalidation had two rules | pre-existing | contract | Cache §5.6.3 uses first mount §5.8 point 2. Cache §7 and VL/FS §5.7 lose the exception. CA5 covers both replies. |
| N3 · the chosen directory's lifetime and later opens were unclear | Fix round 1 lost the run limit. Later opens were already unspecified. | contract | Cache §5.6.1 fixes the choice for the run. CA1 tries a second directory before and after release of the first directory's last kept state. |
| N4 · the driver lacked a way to skip kinds for a kept page | introduced by fix round 1 | contract | First mount §5.5 keeps the driver call for every nonempty fit. The core returns unknown kinds for a local kept page without an RPC. |
| N5 · denial and version mismatch could give different errors | pre-existing | contract | Cache §5.6.2 orders T8, listing refusal, then version error. CA5 covers the overlap. |
| G2 · the supersession table missed the single-handle limit | Fix round 1 widened retirement without naming the mount line. | contract | ADR 0019 names first mount §5.6 point 5 as marked Firm there. C24.3 and ADR 0016 point 1 stand. |
| G3 · a second directory could still keep an eligible open | pre-existing | contract | Cache §5.6.1 rules out eligible opens and kept Starts for other directories. CA1 plants that fault. |

Fix round 6 (`7dc85db5`) addresses N1 to N5, G2 and G3. This record addresses
G1, the missing review coverage after the join.

**A rule considered and withdrawn** (`40bc0a71`). An abort, or a call without an answer, would have ended the kept proof. The abort part needs an exception to ADR 0006, decision 1, and the age limit already bounds the gain. ADR 0019 names the price.

**The compared words were checked against recordings** of the lab's servers, by hashes only: the 8,227 location answers for one volume in one run were identical, and in the other recordings that were examined each volume had one version.

## Convergence

| Seat, in the order of its reads | Blockers and majors | Findings of any severity | Of these, correctness or contract, consistency between parts included |
|---|---|---|---|
| Gemini | 8, 2, 2, 0, 4, 0, 3, 0 | 9, 3, 3, 0, 6, 5, 5, 0 | 9, 3, 3, 0, 5, 5, 5, 0 |
| Mythos | 3, 0, 0, 0 | 13, 8, 4, 3 | 12, 7, 4, 3 |
| GLM | 1, 0 | 3, 0 | 3, 0 |

Fix rounds 1 to 3 uncovered or introduced faults in location comparisons.
The first whole-change read raised four majors, three about this record.
After the join, the two seats found the stop-path conflict, other contract
gaps and the missing review coverage. Both seats passed fix round 6 with no
finding.

## Whole-change read

**Before the join.** Gemini read the whole diff and history, the review
rules, ADRs 0004, 0006, 0015, 0016 and 0019, the records of #66 and #41
and the affected specs. Base `cc98045504b26e3142fc6a92bee832e40f6d8a26`
had the tree of main at `28c2866e0dfd85b7c6c60e14f3c63475d9bcb6e0`.
Head `e4e3e3eef2d6a9ab7ffff9f1046262eca1e458cb`, tree
`3cc5dee6c1654644e1e1eba936d4dbd658d84184`. **FAIL 0/4/2, SECURITY PASS.**
A fresh Gemini session verified the six repairs at `129cd23e`, tree
`8e8da65717b8a886c644deabcc2e1546be41288e`. **PASS 0/0/5, SECURITY PASS.**
The five minors were about this record.

**After the join.** Base `6ab56a7de858233eda692cab1bf5aef3b005e540`.
The join of #642 to #646, #648 and #650 kept every trial line at
`2a4ca4fbf4f1cb116778fa0ffd56f9ccf6702744`, tree
`1ff94b3fc88745c52f18ee04212fbe790e7482e7`. Codex then aligned the trial
with the landed packet, byte-account, clock and stop rules.
Both fresh sessions read the full change through head
`5d36f8747536a5707ba9b2343af766036dd376d2`, tree
`9ce367a19a6718dfa84c9273bc49a36a31debcc0`. Gemini gave **FAIL 0/3/2,
SECURITY PASS**. GLM gave **FAIL 0/1/2, SECURITY PASS**. The reads
covered ADR 0015's trial amendment to Prerequisites.

GLM read ADR 0019, the cache spec and this record. It read the diffs
and cited context of ADR 0004 (overview, core and operations), ADRs 0015
and 0016, both indexes, callbacks, first mount, Rx, seams, VL/FS and
volume incarnation. It read the cited byte-account and workflow
sections and the git history and trailers. It did not read the
directory-format spec or other specs. Earlier session details came
from this record. It checked B12 against the text alone.

**Fix verification.** The range starts at `5d36f874` and ends at
`7dc85db5f77c8cedf711a80ebaa2bf088d13b4bf`, tree
`e9a1451e4cae5f84b7504aa6ce0e04bdf2f4ceff`. See the fix round 6
verdicts above. After `7dc85db5` only this record and the acceptance
marks change.

## Checks

- **EXECUTED** at `7dc85db5`, macOS Arm64: the full `cargo xtask check` ended
  with exit 0; 3,947 tests passed, 3 skipped. `check-seams`, a part of it,
  reports that its census of names is incomplete.
- **EXECUTED** · `cargo xtask reuse-report --require` from `6ab56a7d` to
  `7dc85db5`: no verdicts required.

## What is owed

The four gates of ADR 0019 on the revision that runs and the owner's
separate approval of each run are still owed after the merge.

Written by claude-code:claude-opus-5-6 and codex:gpt-6.2-sol for the maintainer.
