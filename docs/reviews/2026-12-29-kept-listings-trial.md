<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Kept listings in the anonymous lab trial (#41): reviews

Class S, text only: [ADR 0019](../adr/0019-kept-listings-lab-trial.md),
[the client cache](../specs/cache.md), and the pointers in ADRs 0004, 0015
and 0016 and the neighbouring specifications. ADR 0019 lists the
supersession sweep and the evidence that a run still needs.

## Seats

| Round | Revision | Seat | Verdict | Security |
|---|---|---|---|---|
| 1 | `86bf4e3f` | `gemini-4-neon-high`, repository access | FAIL: 2 blockers, 6 majors, 1 minor | not given |
| 1 | `86bf4e3f` | `claude-mythos-5-2` | FAIL: 3 majors, 10 minors | PASS |
| 2, whole change | `40bc0a71` | `gemini-4-neon-high` | FAIL: 1 blocker, 1 major, 1 minor | FAIL |
| 2, whole change | `40bc0a71` | `claude-mythos-5-2` | PASS: 8 minors | PASS |
| 3, the fixes | `708f3085` | `gemini-4-neon-high` | FAIL: 2 majors, 1 minor | FAIL |
| 3, the fixes | `708f3085` | `claude-mythos-5-2` | PASS: 4 minors | PASS |
| 4, the fixes | `b8710623` | `gemini-4-neon-high` | PASS: no finding | PASS |
| 4, the fixes | `b8710623` | `claude-mythos-5-2` | PASS: 3 minors | PASS |
| whole change after the join | @@HEAD@@ | @@WHOLE@@ | @@WHOLE@@ | @@WHOLE@@ |

The security verdicts are for the whole change at that revision. The
text was written by `gpt-6.2-sol` (xhigh). The decisions on the findings
were made by the maintainer's session (`claude-opus-5-6`), which also
wrote the last wording fixes. The Mythos seat is of that session's family.

## Findings and what became of them

| Finding | Kind | Disposition |
|---|---|---|
| A page from a kept listing had no last check, and one of the two drains was skipped | correctness | fixed: a table of the last check, both drains |
| The proof of an open and of an image did not carry the count from their own first question | correctness | fixed: both pairs are taken at the first hand-off and compared to the end |
| The trial decided about idle service, which ADR 0015 owns | contract | fixed: it uses that permission and adds none |
| The full key of shared records was in the change | other | taken out, a change of its own under #532 |
| A changed volume ended too little | correctness | fixed: every handle and image of the mount ends |
| Too few values were compared, and older handles were left out | correctness | fixed in round 3, then replaced: see below |
| A shared record that could start with gaps and be filled later hid a change, and a known difference in an unusable answer was passed over | correctness, introduced by the round 2 fix | fixed: the record is the raw words of one answer or does not exist, each handle keeps its own copy, and every accepted answer is compared before any refusal |
| Terms defined in a circle, pointers missing, prices not named | consistency between parts | fixed |
| Wording of the trial's result, the moment the record ends, two test cases | other | fixed after round 4 in the reviewer's words, not read again |

A rule that a call without an answer ends the kept proof was considered
and withdrawn: it needs an exception to ADR 0006, decision 1, and the age
limit already bounds the gain. ADR 0019 names the price.

## Convergence

Blockers and majors by round: 8, 2, 2, 0 for the Gemini seat; 3, 0, 0, 0
for the Mythos seat. Both majors of round 3 came from the fix of round 2
and concerned one rule. The third and fourth fix rounds ran under the
owner's general permission of 2026-12-24 to decide on further rounds; it
names no single change.

## What is owed

- The four gates of ADR 0019 on the revision that runs, and the owner's approval of each run.
- A measurement whether a move, release, restore or re-creation of a volume always changes the compared words.
- The owner's decision on ADR 0019, recorded here.

Written by claude-code:claude-opus-5-6 for the maintainer.
