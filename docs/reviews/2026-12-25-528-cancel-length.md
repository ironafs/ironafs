<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: one error code for a CANCEL of a wrong length (#528)

Class S, documents only. Base `5fed9b43cf7bae8e817f9a520dde14d5ae0f3f2c`. The
reviews read the change before it was made one commit, on the older base
`5ee18e2f5639ee641488412b3938c17492aa3bde`. The two specifications it changes
are the same at both bases. After the last reviews only two sentences changed,
as below. The one commit, `5729a199603be61039e8738c78d8c189cbb7e837`, holds the
result.

A `CANCEL` with a `length` of 20 broke two rules of `docs/specs/local-ipc.md`,
§5.4, point 8, each with its own error code, so two correct decoders could
answer differently. Now point 7 checks the length first: alignment and
minimum, then the endpoint's limit, and no envelope byte is read after a
failure. In point 8 the class cap is for `REQUEST` and `NOTICE` only, and a
`CANCEL` of a wrong length is `MalformedEnvelope`, code 5. §5.2, point 2, §7
and rules 5.2.1 and 5.6.4 of `docs/specs/local-ipc-resources.md` say the same.
§10.3 specifies the case `cancel_length_precedence`.

## Seats

All verdicts are uncalibrated on IronAFS for this kind of seat. Quota headroom
was not reported for each run.

| Seat | Agent, served model, effort | Verdict |
|---|---|---|
| Accepted issue, with the contract | `codex`, `gpt-6.3-astra` | the task |
| First draft | `gemini`, `gemini-4-neon-high`, high | rewritten in round 1 |
| Whole change, first draft | `gemini`, `gemini-4-neon-high`, high | FAIL 0/1/3 |
| Rewrite and fix rounds 1 to 3 | `claude-code`, `claude-opus-5-6` | see below |
| Whole change, after round 1 | `gemini`, `gemini-4-neon-high`, high | FAIL 0/1/0 |
| Whole change, after round 2 | `deepseek`, `deepseek-flash`, high | PASS 0/0/3 |
| Whole change with the security read, after round 2 | `glm`, `glm-5.3`, max | PASS 0/0/2 |
| The two sentences of round 3, on the one commit | `deepseek`, `deepseek-flash`, high | PASS 0/0/0 |

DeepSeek and GLM wrote nothing of the change or the issue, so their reads are
the independent ones. Gemini's reads are extra, because it wrote the first
draft. DeepSeek then read the
two sentences of round 3 on the one commit. That was a check of the fix, not a
security read, and GLM did not repeat its read.

## Findings

| Finding | Severity, origin, kind | Disposition |
|---|---|---|
| Gemini: while reads are paused, 5.6.4, rule 1 reads the envelope even when the length has failed, and §5.4, point 6 names only point 8's checks | major, introduced by the first draft, consistency between parts | Fixed in round 1 in both places |
| Gemini: the table gives a `NOTICE` a check against the mark, and two rows overlap | minor, introduced by the first draft, contract | Fixed in round 1: the table is new |
| Gemini: "no state is mutated" contradicts the closing step of point 13 | minor, introduced by the first draft, contract | Fixed in round 1: the sentence is gone |
| Gemini: the test case counts handler calls but never checks them, and repeats its common results in each row | minor, introduced by the first draft, tests | Fixed in round 1: the common results stand once, with "no handler call" |
| Gemini: the test case has a variant in AwaitBinding, which a control connection never enters | major, introduced by fix round 1, contract | Fixed in round 2: the variant is removed. Case B13 already covers a valid `CANCEL` there, the read-ahead, and a frame that the envelope checks refuse |
| DeepSeek and GLM: 5.2.1, rule 2 still reads the 16 envelope bytes whatever the length is | minor, introduced by the first draft, consistency between parts | Fixed in round 3: they are read if the length passes §5.4, point 7 |
| DeepSeek and GLM: "So each `length` has one result" is false, because the result also depends on the kind | minor, introduced by fix round 1, contract | Fixed in round 3: the clause is removed |
| DeepSeek: "passes" in the table is only point 8's result, and its last row leaves the rules for the fields to the bullets | minor, introduced by fix round 1, contract | Kept: the table's new first sentence names points 7 and 8, and the row names `number` and `request_id`, whose rules stand directly above |
| DeepSeek: the table's remark that the class cap equals the endpoint limit would be false for a request cap below the `Hello` cap of 92 | minor, introduced by fix round 1, contract | Kept: the table is for the control endpoint, where the caps are 65,536 and 92 |
| DeepSeek and GLM: no named test fails if point 8's class cap for `REQUEST` and `NOTICE` is left out, because on the control endpoint it equals the endpoint limit | minor, pre-existing, tests | Kept, and stated in the table: #528 asks to keep the rule, and no specified endpoint can reach it. The adapter endpoint's caps are open (Q3 of the specification); a case is owed if they make it reachable |
| DeepSeek, after round 3, as an open question: 5.2.1, rule 2 puts the 4 length bytes into the record's envelope buffer, which the record's charge calls a 16-byte buffer | not graded, pre-existing, consistency between parts | Not part of this change: both wordings are older than it. Reported to the maintainer |

## Rounds

Round 3 is past the second. The owner's words of 2026-12-24: "if we need more
then 2, you can decide if you think a few more rounds might get us there or we
need to do something else". The controller decided on round 3. The findings
converge: one major and three minor, then one major, then only minor ones, and
round 3 changes two sentences as both reviewers proposed. DeepSeek found both
findings fixed and no other meaning changed.

## Evidence

The change has no code and no test. `crates/ironafs-ipc` does not exist yet, so
nothing could show the case failing: `cancel_length_precedence` is written with
the decoder (#95), and it is owed there.

The workspace's tests were not run for this change of documents only. The
result of the repository's own checks is in the pull request.

## Consistency pass

Commit: 5729a199603be61039e8738c78d8c189cbb7e837

The change has no Rust definition, so the reuse report has no added or changed
row and there is no verdict line. Compared by hand by the author of the last
rounds, against the text that the change governs or that governs it:

- **§5.2, point 2, §5.4, points 6 to 8, and §7, codes 1, 2 and 5:** the same
  order and the same code for each length. Code 2 needed no change.
- **`docs/specs/local-ipc-resources.md`, 5.2.1, rule 2, and 5.6.4, rules 1 and
  2:** the envelope is read only after the length has passed, and the arrival
  is still recorded when the length is complete. Transition C4 and binding row
  B3 take the refused frame as before.
- **§5.6.2's state table and case B13 of §10.5:** a frame that the envelope
  checks refuse keeps its own code before the binding gate, as point 6 says.
- **§6, the row for `length` − 16:** it relies on point 7's minimum, which is
  still checked first.
- **§10.3, the entry for frames after the handshake:** its lengths 4, 8, 12, 18
  and 65,540 and its `CANCEL` cases agree with the new case. The new case
  repeats some of them on purpose: it checks the code, the bytes read and that
  nothing is cancelled, for #528.
- **`docs/specs/local-ipc-windows.md`:** it has no rule for a frame's length
  after the handshake.
- **ADR 0004, C39, points 2 and 3, C44, point 3, and C45, points 1 to 3:** no
  line of them is changed or contradicted. No ADR names these error codes.
- **Code:** no crate, fuzz target or test names these error codes or the cap of
  a `CANCEL`.

DeepSeek and GLM each compared the change with §5.2, §5.4, §7, §10.3 and the
resource rules in their whole reads. What they found there is in the table
above.

Written by claude-code:claude-opus-5-6 for the maintainer.
