<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The design of one scheduled workflow

Class S, design before code. The change adds [the scheduled workflow route](../specs/scheduled-workflow.md) for [#75](https://github.com/ironafs/ironafs/issues/75), with its rows in the [specification index and register](../specs/README.md). It holds no code and no workflow file. Its base is `93150b39e2ae51599949e40b2acb39ce291c0f87`.

`claude-code:claude-opus-5-6` wrote the design and this record.

## Rounds

Both rounds ran on 2026-12-24. Gemini read a clone of the repository and ran nothing. The lane did not report its quota headroom.

| Round | Head | Seat | Served model | Verdict (blocker/major/minor) |
|---|---|---|---|---|
| 1, design review | `7f5f877d2a9a8dc4a45d5507144f577798f64c86` | First review, Gemini | `gemini:gemini-4-neon-high` | FAIL 0/7/5 |
| 2, fix round 1 verified, and the whole change read | `98134e4178f1dbdf1bb054e40795692b9d458857` | The same | `gemini:gemini-4-neon-high` | PASS 0/0/2 (uncalibrated on IronAFS) |

Round 2 found no blocker or major left. Fix round 2, `2ec9a807fb0f45fc1dfac6af270661ce5e6113c6`, adds planned test cases only, for the two minors of round 2. No seat has read it.

## Findings of round 1

All are pre-existing: they were in the first draft. All were accepted, and the evidence for each fix is the text of the section named.

| No. | Severity | Kind | Finding | Fixed in |
|---|---|---|---|---|
| 1 | Major | Contract | `defaults` had no stated value, so a shell of `true {0}` passed every rule but the pin | 5.2, point 3 |
| 2 | Major | Contract | `timeout-minutes` only had to be present | 5.2, point 4 |
| 3 | Major | Consistency between parts | Coverage and mutation jobs came before the runner that captures test output | 2, 5.4 and 8 |
| 4 | Major | Contract | The page claimed all of the test strategy's 5.5, point 4 | 1, and the index |
| 5 | Major | Correctness | Rule 8 of the policy was said to limit every context; it limits `github` alone | 8 |
| 6 | Major | Consistency between parts | An observation of actionlint was used but not recorded | 12.1 |
| 7 | Major | Contract | Several wrong implementations would have passed the planned tests | 10 |
| 8 | Minor | Correctness | The measurement workflows that the policy recognises were left out | 1 |
| 9 | Minor | Contract | Key lists could be read as required or as allowed, and the form of a step was open | 5.2, points 3, 4 and 6 |
| 10 | Minor | Contract | The needs of the hosted freshness check were incomplete | 2, and Q1 |
| 11 | Minor | Correctness | The hosted check and the publisher's check were not told apart | 5.3 |
| 12 | Minor | Other | The page carried the history of a draft | 5.5 |

The author searched for other holes like 1 and 2. As a result `env` is refused at every level, `name`, `runs-on` and `permissions` have fixed values, and the checkout's `ref` is the only expression allowed.

## Findings of round 2

Both were introduced by fix round 1, and are of the kind contract. The new rules lacked planned cases.

| No. | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | Minor | The names of required checks were tried on one job only | Fixed in section 10, fix round 2 |
| 2 | Minor | No case for an extra key on the checkout step, an empty `name`, or an expression in a `name` | Fixed in section 10, fix round 2 |

## Evidence

- EXECUTED: actionlint 1.7.12 with ShellCheck 0.12.0, on macOS, on the file of 5.2, as section 12.1 says.
- EXECUTED: the full `cargo xtask check` on macOS at `7f5f877d`, exit 0. It was not run at `98134e41`. The run on the last head is in the pull request, with its system.
- INSPECTED: the refusals that section 10 expects were derived by reading the policy's code. None was run.
- `cargo xtask reuse-report --worktree HEAD` ranked no definition before any of the commits. The last run, before this record, was on Linux; the others were on macOS.

## Still open before the merge

- The security review that class S requires.
- The second family that class S requires.
- A whole-change read in a fresh session (`docs/workflow.md` §3, step 8), if fix round 2 is verified and so counts as complete.
- A consistency pass is not needed for definitions, because the change has none.

Written by claude-code:claude-opus-5-6 for the maintainer.
