<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# What the lab run observe-1 showed of promises and breaks (#51): reviews

Class S, text only: `docs/specs/callbacks.md` (CB3, 12.1 and Q1),
`docs/specs/vl-fs-read.md`, `docs/specs/wire-time.md` and the
[run record](2026-12-28-observe-1.md). The change adds observations and
opens nothing: no rule, encoder or kept answer changes. It adds and changes
no Rust definition, so the consistency pass needs no verdict.

## Seats

| Round | Revision | Seat | Verdict | Security |
|---|---|---|---|---|
| 1 | base `f65d13e9`, head `b816030a` | `gemini:gemini-4-neon-high` | FAIL 0/5/2 | PASS* |
| 1 | the same | `claude-code:claude-opus-5-6` | FAIL 0/1/8 | PASS* |
| 2, fix round 1 | head `06755b1a` | `gemini:gemini-4-neon-high`* | PASS 0/0/1 | PASS* |
| 2, fix round 1 | the same | `claude-code:claude-opus-5-6`* | PASS 0/0/3 | PASS* |
| 3, whole change after the join with `main` | base `2f2a22f48d53afd0248a09d07dfa93128d3f66ff`, head `d2b7e85776f47a748399aad7661124ad8cabcbbc`, tree `8d9eda381c8f2f5a9759d06ffe8df009601b75e8` | `gemini:gemini-4-neon-high`*, fresh session | PASS 0/0/2 | PASS* |

Counts are blockers, majors and minors. `*` marks a use that is
uncalibrated on IronAFS. Every seat read the repository and the reduced
table. No model read the raw recordings. Quota headroom was not reported.

- **Authors.** `codex:gpt-6.2-sol` (xhigh, codex CLI) wrote the text. The
  maintainer's session, `claude-code:claude-opus-5-6`, wrote the brief,
  decided on the findings, compared the digests of the reads, put in the
  wording of the minors of rounds 2 and 3 and wrote this record.
- **First seat and security review.** `gemini:gemini-4-neon-high` (high).
  Its family wrote none of this change.
- **Second seat.** A fresh session of `claude-code:claude-opus-5-6`, at its
  lane's default effort, under "The second seat" in
  [§2](../workflow.md#seats-by-class). It is not listed in
  `AI-Reviewed-by:`.

## Findings and what became of them

Round 1's findings were pre-existing in the first text; round 2's were
introduced by the repair.

| Finding | Kind | Disposition |
|---|---|---|
| 1, Claude, major · the text said that the answered calls contradict A14, which the run does not decide | correctness | A14 stays open pending TC2. The property of ADR 0015, row 5, was not met in this case, and the uncapped branch stays closed. |
| 1, both (Gemini major, Claude minor) · what two early reads after the lost break showed was not in the table | correctness | A script compared the digests in the step records: the two early reads showed the old contents, the later twelve the new ones. |
| 1, both (Gemini major, Claude minors) · the run record named a cut that did not exist, and one client where there were two | correctness | Corrected: isolation by a closed segment, and both clients with their roles. |
| 1, Gemini, major · a contradiction with the lead of one promise record for each file was not reported | consistency between parts | Q1 names it. |
| 1, Gemini, major, and Claude, minor · two observations were matched to the wrong rules | correctness | Matched to the rules they bear on. |
| 1, both (Gemini major, Claude minor) · Q1's list of missing measurements was incomplete | contract | Completed. |
| 1, Claude, minors · the count of the reads, the wire-time span test and a sentence of `vl-fs-read.md` made out of date | correctness | Corrected. |
| 1, Gemini, minors · the form of the run record and two gaps in precision | contract | Repaired. |
| 2, both, minor · a source row did not name a section that uses it | consistency between parts | `cc404747`. |
| 2, Claude, minors · one sentence claimed more than one reading of two words allows, and one gave a time that the table lacks | correctness | `cc404747`. |
| 3, Gemini, minors (carried from round 1, on sentences outside the diff) · two older sentences of `vl-fs-read.md` still called a failed inline item unknown | consistency between parts | Both now say what the one run showed and that decoding stays closed. In the reviewer's words, not read again. |

Blockers and majors by round: Gemini 5, 0, 0; Claude 1, 0.

## Join with `main`

The change was reviewed on `f65d13e9`, the head of #638 before its squash.
The join with `2f2a22f48d53afd0248a09d07dfa93128d3f66ff` (`d2b7e857`, tree
`8d9eda381c8f2f5a9759d06ffe8df009601b75e8`) had no conflict against that base,
and its added and removed lines are the same as before it. Round 3 read
the joined change whole and checked round 2's repairs.

`main` then moved to `d2550ce38082a7d31fe7ca9bedd87e08e992c083` (#641). The
join (`d81b320f`, tree `98c82c5fa101c6850920ca523728a9384265c5ce`) had no
conflict, this change's added and removed lines are the same as before it,
and the two changes have no file in common. #641 decides how the client
counts its own memory and says nothing about what a server announces, so
round 3's read is carried forward. READ by the maintainer's session.

## What is owed

- The measurements that Q1 of `callbacks.md` and the open questions of the
  other two pages name.

Written by claude-code:claude-opus-5-6 for the maintainer.
