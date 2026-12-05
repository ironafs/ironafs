<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #276 Stage B stock user-namespace entry issue-brief review

Class S, stock group T, variant uc, entry path only, Ubuntu 24.04. Review date 2026-12-05 Pacific. Proposed issue title is “Measure stock user-namespace entry on Ubuntu 24.04 (B, T uc entry)”. Parent #275, milestone M2b: rxkad and tokens, labels class:S, type:research, area:os, p2. No blocker fields are proposed.

The exact filing text has SHA-256 `48c419905887365fe98c6080a8f6efb842b18fb45f067543a13cb8982cd3eed3` (draft revision `21eb48dd514b`). The owner approved this exact filing in chat on 2026-12-05 Pacific. It applies the [accepted experiment plan](https://github.com/ironafs/ironafs/issues/276#issuecomment-7401707911), the T row of §4.1, at main `a4aeb8eee81f` with plan SHA-256 `876c06b328ec4e2717c52bfec76bfc64f5bffb7ea4838908fcabf7a94f0346ad` and operative criteria SHA-256 `100321761e0c0e43dcb9774da150ff8f6237b3792861f6d43ab9495a027a8972`.

Authors: Claude Code (Opus 5.5) wrote the first draft and two one-sentence closure fixes; codex (`gpt-6.2-sol`, high, tool-free) wrote both fix rounds. GPT and Anthropic are not eligible required reviewers for arms built from this plan and the current A texts, so both seats went to GLM and DeepSeek. No Gemini seat was used.

| Brief | DeepSeek Flash High full | GLM 5.4 High focused |
|---|---|---|
| `7a7f3afae7f3` | FAIL, 1 major, 6 minor, `32fe3ca033e5` | not run |
| `8aa3cd33e18a` (fix 1) | Verification PASS, 1 new minor, `a954f0edc8f4` | not run |
| `fb31291c45f7` | Scoped PASS, `0363997bd412` | FAIL, 2 medium, 6 low, `62a5a1656513` |
| `94df5139d33b` (fix 2) | Scoped PASS, no reopening, `57e66b54f28a` | Verification PASS, 1 new low, `0f59ec4dd277` |
| `884ff619be53` | Scoped FAIL, 1 major, `2b8d2caf35db` | Scoped FAIL, 1 minor, `2f57731e59a2` |
| `21eb48dd514b` | Scoped PASS, `0858300990ed` | Scoped PASS, `83e8930a1158` |

Every DeepSeek and GLM continuation resumed its original session. The controller checked the gate line, served model and effort, terminal completion, the end marker and the exact diff supplied. The first GLM run reached its 30-turn cap without a verdict and was resumed in the same session; the capped attempt is not counted. GLM 5.4 High has IronAFS calibration. DeepSeek Flash High is **uncalibrated on IronAFS**. All DeepSeek dispatches were off-peak. Quota headroom was not reported.

- **Contract, fix 1** (origin: first draft). The optional condition-departure cases in criterion 3 went beyond the plan's T row and had no fixed expected values: deleted. The group key gained the route and a no-approval-scope sentence; the #296 sentence names the result as one of B's measurements available to its K2 step 2 argument; the source list, criterion 1 citations, the route field and the settling-negative sentence were narrowed to their sources. The verification found the failed-control verdict conflated with "not run" (origin: fix 1); the Outcome now separates IC16.9 verdicts 3 and 4.
- **Contract, fix 2** (origin: first draft). A refusal's class was not evidenced before the run: each attempt now records its error and the security modules' time-correlated denial records, mapped by a rule pinned before the run. The scope was all-or-nothing: its four pieces are now separate, each observation names the pieces it needs, and only those observations go unrun. The six low findings added a no-attempt control for the path observations, fresh processes and a recorded post-state for refusals, per-process `Dumpable` and `NoNewPrivs`, the verdict for a known-denied path that is not denied, agreement labels for the path observations, and the plan's key order.
- **Contract, closure** (origin: fix 2 and its closure). The verification asked for handling when denial records are unavailable. The first wording introduced an agreement value outside IC16.9's four; both seats found it. The final text records the class as undetermined, names the MISSING evidence and records agreement as differing from the fixed entry prediction (IC16.11).

Convergence. Two fix rounds, none past the second. Blocker and major counts: DeepSeek 0/1, 0/0, then 0/1 on the closure wording, then 0/0; GLM 0/0 with two medium findings, then 0/0. Every confirmed correctness and contract finding is resolved. No issue had been filed before this record.

This brief is stock entry only. Root view, propagation, pc entry, Ubuntu 26.04 and a changed restriction setting are separate groups. The venue's actual restriction, tools and observations are execution evidence.

The owner’s exact filing approval was:

> Approve filing T uc entry at 21eb48dd514b.

Written by claude-code:claude-opus-5-5 for the maintainer.
