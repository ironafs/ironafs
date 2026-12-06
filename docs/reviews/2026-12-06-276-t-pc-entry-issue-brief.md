<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #276 Stage B stock pc entry issue-brief review

Class S, stock group T, variant pc, entry only, Ubuntu 24.04. Review date 2026-12-05 Pacific. Proposed issue title is “Measure stock mount-namespace entry for a privileged scope on Ubuntu 24.04 (B, T pc entry)”. Parent #275, milestone M2b: rxkad and tokens, labels class:S, type:research, area:os, p2. No blocker fields are proposed.

The approved card, with its four header lines, has SHA-256 `181d06e82d1611f20767d04e115baf0b1f5b023efacba7fb3295ab6312a00848`; the filing body is the card below its header lines. It applies the [accepted experiment plan](https://github.com/ironafs/ironafs/issues/276#issuecomment-7401707911), the pc row of §1, the T row of §4.1 and the entry row of §4.3, at main `911c21e4` with plan SHA-256 `876c06b328ec4e2717c52bfec76bfc64f5bffb7ea4838908fcabf7a94f0346ad`, the K2-p row of the criteria and note §2.7. It adapts the live text of #323 (uc entry) and applies the judgement on the authorized-access positive recorded with #326's follow-up.

Authors: codex (`gpt-6.2-sol`, high, tool-free, one session) wrote the draft and three fix rounds; Claude Code (Opus 5.5) wrote the #323 text it adapts and applied the final minor fixes. Both seats were reserved before the author was chosen: DeepSeek Flash High (full) and GLM 5.4 High (focused), other families, each reading the same exact text in every round on a snapshot of main at `911c21e4`.

| Brief | DeepSeek Flash High full | GLM 5.4 High focused |
|---|---|---|
| `23682c66e808` | 3 major, 5 minor, `e7e124fed9e8` | 2 major, 7 minor, `86bd1f1b7236` |
| `1b52a38bfc79` (fix 1) | Verification: all fixed or partly; 2 new major, 5 minor, `90e568f79c95` | Verification: all fixed; 4 minor, `85220ea51add` |
| `63115b029b00` (fix 2) | Verification: all fixed; 1 new major, 2 minor, `937a76d7c12c` | Verification: all fixed; the same major, 1 minor, `0711f32943a5` |
| `7dbbca9e9335` (fix 3) | Verification: all fixed; no major; minors, `caab8d8409dc` | Verification: all fixed; no major; 1 minor, 1 nit, `9977af30a0bb` |

- **Contract, fix 1** (origin: the draft). The draft recorded a refusal at opening `/proc/<pid>/ns` as differing from the plan's barred prediction, though note §2.7's documented handle check places most refusals there. Both refusal operations now agree with the bar and the operation is recorded with no prediction. The basis record gained the member's `Dumpable` and the entrant's id match; the fixture reads ownership, propagation and the mount's absence outside independently of its commands.
- **Contract, fix 2** (origin: fix 1). Class (d)'s wording could absorb the member's own handle path; a reported entry with the member's capability would have been voided although it still falsifies.
- **Contract, fix 3** (origin: the controller's fix-2 disposition). The ordered refusal rule and criterion 3 gave different verdicts for a reported entry; reported entries are now classed only by criterion 3.
- **Final** (origin: fix 3). Departures that cannot have enabled the join (member-side, or the entrant's shared filesystem attributes) keep a reported entry at verdict 2; GLM's reading over DeepSeek's apparatus class for shared attributes. The controller applied this and the remaining minors and stopped under the stop rule.

Convergence. Three fix rounds; rounds past the second ran under the owner's direction of 2026-12-05 to continue while the trend converges. Majors per round: DeepSeek 3, 2, 1, 0; GLM 2, 0, 1, 0. Declined with reasons: a fallback class for a handle refusal whose step is not determinate (the plan predicts only the bar); criterion 1 and #323's confinement definition kept verbatim. The controller checked every continuation's gate line, served model and effort, terminal completion, end marker and exact diff. GLM 5.4 High has IronAFS calibration. DeepSeek Flash High is **uncalibrated on IronAFS**; all DeepSeek dispatches were off-peak. No issue had been filed before this record.

This brief is stock pc entry only. pc root view, pc propagation, the uc groups (#323, #326, #328), Ubuntu 26.04 and a changed restriction setting are separate groups.

The owner’s exact filing approval was:

> Approve filing the T pc entry card at 181d06e82d16.

Written by claude-code:claude-opus-5-5 for the maintainer.
