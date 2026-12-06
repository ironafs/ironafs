<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #276 Stage B stock mount propagation issue-brief review

Class S, stock group T, variant uc, propagation only, Ubuntu 24.04. Review date 2026-12-05 Pacific. Proposed issue title is “Measure stock mount propagation on Ubuntu 24.04 (B, T uc propagation)”. Parent #275, milestone M2b: rxkad and tokens, labels class:S, type:research, area:os, p2. No blocker fields are proposed.

The approved card, with its four header lines, has SHA-256 `02401b3f02d927e6f0ef843b3bfb440ffe89f41a0f5b9482fbf74ff085354057`; the filing body is the card below its header lines. It applies the [accepted experiment plan](https://github.com/ironafs/ironafs/issues/276#issuecomment-7401707911), the T row of §4.1 and the propagation row of §4.3, at main `911c21e4` with plan SHA-256 `876c06b328ec4e2717c52bfec76bfc64f5bffb7ea4838908fcabf7a94f0346ad`. It adapts the settled refusal classification of #323 and #326 and applies the judgement on the authorized-access positive recorded with #326's follow-up: the positive covers only path observations.

Authors: codex (`gpt-6.2-sol`, high, tool-free, one session) wrote the draft and both fix rounds; Claude Code (Opus 5.5) wrote the #323 and #326 text it adapts and applied the final minor fixes. Both seats were reserved before the author was chosen: DeepSeek Flash High (full) and GLM 5.4 High (focused), other families, each reading the same exact text in every round on a snapshot of main at `911c21e4`.

| Brief | DeepSeek Flash High full | GLM 5.4 High focused |
|---|---|---|
| v1 | 1 blocker, 4 major, 9 minor, `d2b065d0b177` | 1 blocker (the same), 3 major, 5 minor, `ea480266fcd4` |
| `a9e749fc61f0` (fix 1) | Verification: all fixed; 2 new major, 6 minor, `fdefd8edcab0` | Verification: all fixed; 1 new major, 5 minor, `aef74617dd9d` |
| `482ec1760cfb` (fix 2) | Verification: no blocker or major; 3 minor, `d93405bce0d9` | Verification: no blocker or major; 3 minor, `540c7c0cb67d` |

- **Contract, fix 1** (origin: the draft). The blocker both seats found used IC16.9 verdict 2 for a case the plan gives no prediction; the majors covered the fixture's mount maker, the run-time expectations, the unique file and the denied path.
- **Contract, fix 2** (origin: fix 1). The new majors placed the authorized-access positive in the ptrace-check class and left a setup failure with two verdicts. Fix 2 applies the judgement (the positive gates path observations only) and gives each setup failure one verdict.
- **Final** (origin: fix 2). The controller applied the remaining minors and stopped under the stop rule. The plan §3 fields follow DeepSeek's stricter reading; the group key is kept as a named workflow §3a departure.

The controller checked every continuation's gate line, served model and effort, terminal completion, end marker and exact diff. GLM 5.4 High has IronAFS calibration. DeepSeek Flash High is **uncalibrated on IronAFS**; all DeepSeek dispatches were off-peak. No issue had been filed before this record.

This brief is stock propagation only. Entry (#323), root view (#326), the pc variant, Ubuntu 26.04 and a changed restriction setting are separate groups.

The owner’s exact filing approval was:

> Approve filing the T uc propagation card at 02401b3f02d9.

Written by claude-code:claude-opus-5-5 for the maintainer.
