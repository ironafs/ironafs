<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Kept listings in the anonymous lab trial (#41): reviews

Class S, text only: [ADR 0019](../adr/0019-kept-listings-lab-trial.md), [the client cache](../specs/cache.md), and the pointers in ADRs 0004, 0015 and 0016 and the neighbouring specifications. ADR 0019 lists the supersession sweep and the evidence that a run still needs. No Rust definition changes, so the consistency pass needs no verdict.

## Seats

- **Authors.** `codex:gpt-6.2-sol` (xhigh, codex CLI) wrote the text and fix rounds 1 to 4. `86bf4e3f` also holds words of `codex:gpt-6.3-astra`. The maintainer's session, `claude-code:claude-opus-5-6`, decided on the findings and wrote parts of `b8710623` and `a04fba07`, this record, and the repair after the whole-change read (`129cd23e`). Anthropic models also wrote parts of what the change amends: ADRs 0015 and 0016 and `first-read-only-mount.md`.
- **First seat, security review and whole-change read.** `gemini:gemini-4-neon-high`, effort high, with repository access. Its family wrote none of the change. It alone holds the independent seats.
- **Second seat.** `claude-code:claude-mythos-5-2`, in a session of its own, at its lane's default effort, which was not reported. It ran under the fallback of `docs/workflow.md`, section 2, "The second seat", because Anthropic wrote parts of the text and of the amended decisions. GPT wrote most of the change. GLM's quota was scarce until 2026-12-31. DeepSeek is used only when the owner asks for it, and was not asked for. This seat is not listed in `AI-Reviewed-by:`.
- `*` marks a use that is uncalibrated on IronAFS. Quota headroom was not reported.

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

Counts are blockers, majors and minors. The security verdicts are for the whole change at that revision.

## Departures for the owner to accept

1. **Fix rounds past the second had no request of their own.** The workflow asks for the owner's permission for that change alone. For fix rounds 3, 4 and 5 the maintainer's session relied on what the owner wrote on 2026-12-24: "if we need more then 2, you can decide if you think a few more rounds might get us there or we need to do something else". That names no change. There was no separate request or recommendation, so the owner accepts its use here with the merge.
2. **DeepSeek was passed over for the second seat.** The fallback is for the case that no independent family can take the seat at its pin without using scarce quota. Not asking for DeepSeek is a choice and not a lack of quota.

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

**A rule considered and withdrawn** (`40bc0a71`). An abort, or a call without an answer, would have ended the kept proof. The abort part needs an exception to ADR 0006, decision 1, and the age limit already bounds the gain. ADR 0019 names the price.

**The compared words were checked against recordings** of the lab's servers, by hashes only: the 8,227 location answers for one volume in one run were identical, and in the other recordings that were examined each volume had one version.

## Convergence

| Seat, in the order of its reads | Blockers and majors | Findings of any severity | Of these, correctness or contract, consistency between parts included |
|---|---|---|---|
| Gemini, rounds 1 to 4, the whole change, fix round 5 | 8, 2, 2, 0, 4, 0 | 9, 3, 3, 0, 6, 5 | 9, 3, 3, 0, 5, 5 |
| Mythos, rounds 1 to 4 | 3, 0, 0, 0 | 13, 8, 4, 3 | 12, 7, 4, 3 |

Fix round 1 left the missing location values unfixed and introduced the count filter of round 2's blocker. Fix round 2 introduced both majors of round 3. Fix round 3 introduced the three minors of round 4, and fix round 4 none in the specifications (it wrote the first draft of this record, which drew three majors). From the whole-change read one finding of six concerns a rule of the trial; three concern this record. No order of events was found in which the trial serves an answer that its rules forbid.

## Whole-change read

`gemini:gemini-4-neon-high`, effort high, in a fresh session. Base `cc98045504b26e3142fc6a92bee832e40f6d8a26`, whose tree is that of `main` at `28c2866e0dfd85b7c6c60e14f3c63475d9bcb6e0`; head `e4e3e3eef2d6a9ab7ffff9f1046262eca1e458cb`; candidate tree `3cc5dee6c1654644e1e1eba936d4dbd658d84184`. **FAIL 0/4/2, SECURITY PASS.** It read the whole difference and its history; `AGENTS.md`, `workflow.md` and the ADR and review rules; ADR 0004, parts 1 and 3, ADRs 0006, 0015, 0016 and 0019; the record of #66 and this one; and `README.md`, `cache.md`, `callbacks.md`, `first-read-only-mount.md`, `rx.md`, `seams-and-scheduling.md`, `vl-fs-read.md` and `volume-incarnation.md` of the specifications.

**After it.** Fix round 5 (`129cd23e`) repaired its six findings. The same seat, in another session, checked them at `129cd23e` over the whole change (tree `8e8da65717b8a886c644deabcc2e1546be41288e`): **PASS 0/0/5, SECURITY PASS**, all six fixed. The five minors concern only this record and are repaired in its words; no seat read them again.

## What is owed

- The four gates of ADR 0019 on the revision that runs, and the owner's approval of each run.
- A measurement whether a move, release, restore or re-creation of a volume always changes the compared words.
- The owner's decision on ADR 0019 and on the departures above, recorded here.

Written by claude-code:claude-opus-5-6 for the maintainer.
