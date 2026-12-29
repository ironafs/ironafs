<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# One wait for the Linux mount (#632)

Class S, strongest tier. This approval covers a finite wait in ADR 0005
row 31 and an owned result validator in ADR 0018. The site and its fuzz
target follow owner acceptance and the ADR 0011 pin.

- Base of both rounds: `9cd9bcf48639ff97cf515ab4a7f8d412b847fdce`.
- Authors: `codex:gpt-6.2-sol` wrote the proposal and repairs.
  The controller, `claude-code:claude-opus-5-6`, made four wording changes
  at `826c0307`. The join at `f3226ccc` adds the mount brief review record.
- `gemini:gemini-4-neon-high`, high, holds the credited review and
  security seats. This security pin is uncalibrated on IronAFS.
- `claude-code:claude-mythos-5-2`, effort not separately recorded, supplied
  an extra read in each round. It is the controller's family and receives
  no required-seat or attribution credit. Quota headroom was unreported.

## Rounds

| Round | Reviewed pin | Gemini | Mythos (extra) |
|---|---|---|---|
| 1 | `f945f878ed07a402a6093616699c6463f5d4ea16` | FAIL 0/3/2, SECURITY FAIL | FAIL 0/2/6, SECURITY FAIL |
| 2 | `93ab0623ab30bc712aeb3487e0bce50ace536921` | PASS 0/0/1, SECURITY PASS | PASS 0/0/3, SECURITY PASS |

Counts are blockers, majors and minors. Both final verdicts cover the
repair pin. Four wording changes followed, then the join and hosted evidence.

## Findings and dispositions

Round 1 findings have origin **pre-existing** in the proposal. All were accepted.

| Seat and grade | Kind | Finding and disposition |
|---|---|---|
| Mythos 1, major | correctness | No-progress pause could delay device work under bad datagrams. Capped at 1 ms awake, earliest due time and the stop watch. |
| Mythos 2, major | correctness | A second device request makes the active wait spin or hides fast UDP replies. The serial owner keeps row 30 while awaiting the answer. |
| Mythos 3, minor | correctness | Probe used the wrong release metadata API. Moved to `platform.freedesktop_os_release`, records `OSError` and tests both outcomes. |
| Mythos 4, minor | contract | ADR 0005 5.2 omitted row 31. Added the row-local declaration and differentiated calls by count. |
| Mythos 5, minor | missing mechanism | The opener's `O_NONBLOCK` source and proof were absent. Deferred the constant and native opener proof to the service-loop issue. |
| Mythos 6, minor | contract | Proposal markings would survive the merge and make acceptance ambiguous. §14 now records the review; controller converts all listed approval wording at acceptance. |
| Mythos 7, minor | correctness | Retiring a required role leaves no valid wait. Terminal states end service. A live UDP error-only report first gets a nonblocking receive. |
| Mythos 8, minor | contract | No reason given for the 250 ms cap. The proposal uses the margin inside #476's proposed 1 boot second socket-gap rule. |
| Gemini 1, major | correctness | Both the blind pause and in-flight device readiness could starve work. Bounded the pause and kept row 30 for the serial request. |
| Gemini 2, major | consistency between parts | ADR 0005 status, 5.2 and glibc accounting omitted row 31. All three now cover it. |
| Gemini 3, major | consistency between parts | Index and appendix links and actor sweep were incomplete. Added the cross-references, search terms, dispositions and actor checks. |
| Gemini 4, minor | correctness | A late failed check could leave a row marked reached. Mark success once after the checks and cleanup. Test a late companion failure. |
| Gemini 5, minor | correctness | Unused fourth fd could alias stdin and an error-only UDP report could end service without a receive. Require `fd = -1` and attempt the receive. |

Round 2 findings have origin **introduced by fix round 1**. The controller
took the four wording repairs at `826c0307`.

| Seat and grade | Kind | Finding and disposition |
|---|---|---|
| Mythos a, minor | correctness | A repeated UDP error could end service without a terminal condition. A receive returning the error counts as progress. A repeat without progress takes the bounded pause. |
| Mythos b, minor | consistency between parts | A fractional wait at each periodic UDP check could double the quiet wake count. Run that check up to 1 ms early. |
| Mythos c, minor | other | Review entries used loose model names. ADR 0005 uses exact IDs and ADR 0018 refers to the verdict record. |
| Gemini 1, minor | contract | A future caller that can serve all roles while a request runs had no 1 ms cap. Restored the cap for any active wait. |

## Evidence and remaining work

- **EXECUTED.** [Criterion 1](evidence/632/README.md), run 52500872496 at
  `e0f8d7fbd3453041607a9d87a2772186608f7bf9`: 160/160 reached and four
  exits 0. The independent row check agreed with the reducer, including
  both device modes and mixed readiness.
- **INSPECTED.** The approval adds row 31 to `EXPECTED` and mirrors
  `poll.h` in the approved inventory. The full-change reuse report has
  that one Rust definition and the manual inventory, licence and
  evidence files. Consistency verification for the final tree: @@WHOLE@@.
- Criterion 4 still owes real site wake, timing and idle-cost evidence.
  #553 owns idle deadline startup and waiting through clock faults. The
  service-loop issue owns the nonblocking opener proof and the dispatch
  evidence in criterion 5. #97 owns the optional network source.

## Final whole-change read

| Seat and effort | Base / head / candidate tree | Files read | Verdict and carry-forward |
|---|---|---|---|
| @@WHOLE@@ | @@WHOLE@@ | @@WHOLE@@ | @@WHOLE@@ |

Written by codex:gpt-6.2-sol.
