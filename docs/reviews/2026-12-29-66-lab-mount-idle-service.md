<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Idle service of the lab mount: the ADR 0015 amendment (#66)

Class S, text only. It amends the Working part "Prerequisites" of [ADR 0015](../adr/0015-callback-admission.md) and brings the specifications it governs in line. No Firm line and no Rust definition changes, so the consistency pass needs no verdict. The words were written by `claude-code:claude-mythos-5-2`; the last minor repairs use words of `codex:gpt-6.3-astra`.

- **First seat and security review.** `gemini:gemini-4-neon-high` (high). Its family wrote none of this text.
- **Second seat.** `codex:gpt-6.3-astra` (xhigh, codex CLI, read-only), under "The second seat" of [§2](../workflow.md#seats-by-class). Its family co-wrote the lab-mount text that stood in ADR 0015 before (#590, #606, #625), the common callback rules (#636) that the amendment relies on, and the words of round 3's repairs named above. No independent family was free at its strongest pin: GLM's quota was scarce, and DeepSeek takes no security seat. It is not listed in `AI-Reviewed-by:`.
- Both are uncalibrated on IronAFS for a strongest-tier review of an ADR amendment and for its verification. Quota headroom was not reported.
- Whole-change read after the join with `main`: `gemini:gemini-4-neon-high` (high), fresh session, base `2403a7e639382a1af667bbe0d660481e7c0ad078`, head `c833321cce2b197c932ad8bb6b9c9a0829c39b83`: PASS 0/0/4, SECURITY PASS. Its four minors concern this record and one link in the ADR; they were repaired in its words and not read again.

## Rounds

Counts are blockers/majors/minors. Base `29da1429b0095d068b8595998101ffecc6976468`.

| Round and head | Gemini 4 Neon | GPT-6.3 Astra |
|---|---|---|
| 1 · `130b513687d2234ca2c9ee4e6362be1232efa773` | FAIL 0/3/2, SECURITY FAIL | FAIL 0/3/3, SECURITY FAIL |
| 2 · fix 1, `e532b6915f59f5d2b90c808128edaae00b9d0d44` | FAIL 0/2/2, SECURITY PASS | FAIL 0/2/3, SECURITY FAIL |
| 3 · fix 2, `73a5af877568797f1c82a8751d5b66d33f1c3559` | PASS 0/0/1, SECURITY PASS | PASS 0/0/3, SECURITY PASS |

**Convergence.** Majors fell 3, 2, 0 in both seats. The two majors of round 2 were parts of round 1's subjects that fix 1 had left: the mount specification still gave a time for a late write, and the condition for revisiting still depended on what was counted. Round 3's minors were repaired in the reviewers' words and verified by the whole-change read above.

## Findings

| Round and finding | Origin | Kind | Disposition |
|---|---|---|---|
| 1, both · an old answer was said to end with the request's deadline, with too few causes and operations | pre-existing | correctness | One statement of what remains, with every cause and kind of request. The deadline governs the claim sample. |
| 1, both · evidence of answered idle calls was asked of a silent build too, and named too few cases | pre-existing | contract | Separate duties with and without idle service. Both tables, A33, the Q28 loss cases on models and the terminal stops are named. |
| 1, both · "before any reply or drop" was false for the exact 65538 | pre-existing | correctness | The exception of callbacks.md, 5.1.1, point 2, is stated. |
| 1 and 2, both · the condition for revisiting missed broken fences and fired on permitted answers | pre-existing, then fix 1 | contract | It covers an old answer begun after the change, and any answer resting on a ticket crossed by an event that the counting rule names, from hand-off to claim sample. |
| 1 and 2, both · contents of the slots and other idle state | pre-existing, then fix 1 | consistency between parts | Both are listed, with what they never hold. |
| 1, both · passages missed by the sweep | pre-existing | consistency between parts | Corrected, and listed in the ADR's Review entry. |
| 2, both · first-read-only-mount.md, 5.2 and 5.3, gave 30 s of running time for a late write | pre-existing | correctness | No fixed bound: neither the helper nor the lab watcher acts while the process is stopped or the host sleeps. |
| 2, Astra · conditions of a successful run; Q28 on a short sleep | fix 1 | correctness | Child exit before the sending mark and proved detach before the end. The sleep does not itself advance the count. |
| 2, Neon · two missing causes | fix 1 | correctness | A loss report that rides on a later packet is added. For a server that sends no break, only a volume restored in place is named: dropping promise fields at the client does not stop a server from sending breaks. Both seats agreed in round 3. |
| 3, Astra · the trigger still asked for an old answer in its second branch; the heading "worst wait" | fix 1 (left by fix 2); fix 2 | contract; other | Repaired in its words. |
| 3, both · the mount specification's two evidence lists lacked the Q28 loss cases | fix 2 | consistency between parts | Added in both places. |

Checked and left: first-read-only-mount.md, 5.3, point 6. ADR 0004 L1, point 7 (Firm), forbids a wait without a deadline and promises no scheduling time, so it stays true beside a stopped process.

## What stays open

No idle-service code exists yet, and this merge approves no lab run. Still open: the code with its waiting and stop evidence (#66, #553, #497, #240, #498); reviewed evidence for the exact revision, with planted faults, and the owner's separate approval before each lab run; what a real server does after a loss that nobody saw; ADR 0015 rows 3 to 7, TC2 among them; idle service in any other build; and callback losses of a reachable daemon (Rx Q28).

## What the owner accepts

The sentences are in the pull request. In the lab, with made-up data, the one request in progress may show the state just before a change that the mount did not see, and that answer can arrive late, with no fixed limit, if the program is stopped or the machine sleeps at that moment. Every request begun after the change asks the server again or fails.

Written by claude-code:claude-opus-5-6 for the maintainer.
