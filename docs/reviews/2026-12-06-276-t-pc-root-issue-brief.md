<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #276 Stage B stock pc root view issue-brief review

Class S, stock group T, variant pc, root view path only, Ubuntu 24.04. Review date 2026-12-05 Pacific. Proposed issue title is “Measure stock process-root view of a privileged scope on Ubuntu 24.04 (B, T pc root view)”. Parent #275, milestone M2b: rxkad and tokens, labels class:S, type:research, area:os, p2. No blocker fields are proposed.

The approved card, with its four header lines, has SHA-256 `cd0818a42b53` (full digest in the owner's approval record); the filing body is the card below its header lines. It applies the [accepted experiment plan](https://github.com/ironafs/ironafs/issues/276#issuecomment-7401707911), the pc row of §1, the T row of §4.1 and the root row of §4.3, at main `911c21e4` with plan SHA-256 `876c06b328ec4e2717c52bfec76bfc64f5bffb7ea4838908fcabf7a94f0346ad`, the K2-p row of the criteria and note §2.7. It adapts the live text of #326 (uc root view) for the method and classes and of #332 (pc entry) for the fixture, and applies the judgement on the authorized-access positive recorded with #326's follow-up.

Authors: codex (`gpt-6.2-sol`, high, tool-free, one session) wrote the draft and three fix rounds; Claude Code (Opus 5.5) wrote the #326 and #332 text it adapts and applied the final minor fixes. Both seats were reserved before the author was chosen: DeepSeek Flash High (full) and GLM 5.4 High (focused), other families, each reading the same exact text in every round on a snapshot of main at `911c21e4`.

| Brief | DeepSeek Flash High full | GLM 5.4 High focused |
|---|---|---|
| `f57dcaf6057b` | 1 blocker, 2 major, 7 minor, `d668d69a59cc` | 1 major, 6 minor, `3e72fa3ca38c` |
| `5333310545fd` (fix 1) | Verification: fixed; 1 new major, minors, `9bb89b8d6e5d` | Verification: fixed; 5 minor, 1 nit, `013477ce2f1e` |
| `282469a7b033` (fix 2) | Verification: fixed; 1 major, minors, `1b9191b3bd5b` | Verification: fixed; 3 nits, `be60d39e1aaa` |
| `8c18aa1e8af3` (fix 3) | Verification: fixed; no major; 3 minor, `7d10f232f9b2` | Verification: fixed; no major; 3 minor, 1 nit, `7db1a302b088` |

- **Contract, fix 1** (origin: the draft). The attempt record could fire only on a failure, so every first-account pass would have been void; a reported pass was voided by any fixture departure, including member-side ones that cannot enable it (looser than #326 and #332); the control-to-class mapping named limbs only the attempt record has.
- **Contract, fix 2** (origin: fix 1). The reported-pass rules overlapped and left a second-account pass with an id match unclassed; they are now one ordered list, voiding departures before apparatus faults, mirroring the refusal rule's (a) before (d).
- **Contract, fix 3** (origin: fix 2). A path observation after a void or apparatus-failed pass defaulted to verdict 1; it now inherits that pass's verdict with "not comparable".
- **Final** (origin: fix 3). The member's capability is judged on its permitted set, which the documented check compares; the unrun cases for an indeterminate `Dumpable` or an unavailable owner query read the same in the Outcome, criterion 2 and class (e); a path observation succeeding after a refused follow is recorded as contradictory. The controller applied these and stopped under the stop rule.

Convergence. Three fix rounds; rounds past the second ran under the owner's direction of 2026-12-05 to continue while the trend converges. Blockers and majors per round: DeepSeek 3, 1, 1, 0; GLM 1, 0, 0, 0. Declined with reasons, both accepted by both seats: an unexplained refusal with every cited control fired keeps #326's class (c), verdict 1 "differs"; the own-view control keeps #326's form. The controller checked every continuation's gate line, served model and effort, terminal completion, end marker and exact diff. GLM 5.4 High has IronAFS calibration. DeepSeek Flash High is **uncalibrated on IronAFS**; all DeepSeek dispatches were off-peak. No issue had been filed before this record.

This brief is stock pc root view only. pc entry (#332), pc propagation, the uc groups (#323, #326, #328), Ubuntu 26.04 and a changed restriction setting are separate groups.

The owner’s exact filing approval was:

> Approve filing the T pc root view card at cd0818a42b53.

Written by claude-code:claude-opus-5-5 for the maintainer.
