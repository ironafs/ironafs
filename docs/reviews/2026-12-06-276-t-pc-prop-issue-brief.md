<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #276 Stage B stock pc propagation issue-brief review

Class S, stock group T, variant pc, propagation only, Ubuntu 24.04. Review date 2026-12-05 Pacific. Proposed issue title is “Measure stock mount propagation for a privileged scope on Ubuntu 24.04 (B, T pc propagation)”. Parent #275, milestone M2b: rxkad and tokens, labels class:S, type:research, area:os, p2. No blocker fields are proposed.

The approved card, with its four header lines, has SHA-256 `1dfbe4c1ca50` (full digest in the owner's approval record); the filing body is the card below its header lines. It applies the [accepted experiment plan](https://github.com/ironafs/ironafs/issues/276#issuecomment-7401707911), the pc row of §1, the T row of §4.1 and the propagation row of §4.3, at main `911c21e4` with plan SHA-256 `876c06b328ec4e2717c52bfec76bfc64f5bffb7ea4838908fcabf7a94f0346ad`, the K2-p row of the criteria and note §2.7. It adapts the live text of #328 (uc propagation) for the method and #332 (pc entry) for the fixture.

Authors: codex (`gpt-6.2-sol`, high, tool-free, one session) wrote the draft and three fix rounds; Claude Code (Opus 5.5) wrote the #328 and #332 text it adapts and applied the final edits, which are Gemini's exact replacements and DeepSeek's minors. Three seats were reserved before the author was chosen: DeepSeek Flash High (full), GLM 5.4 High (focused) and Gemini 4 Neon High (third family, every round, all sources inline), each reading the same exact text in every round. DeepSeek and GLM read a snapshot of main at `911c21e4`.

| Brief | DeepSeek Flash High full | GLM 5.4 High focused | Gemini 4 Neon High |
|---|---|---|---|
| `732190d68fb4` | 2 major, 6 minor | 1 major | FAIL, 3 major, 3 minor |
| `da3eaf4a284b` (fix 1) | Verification: fixed; 1 major, minors | Verification: fixed; 1 major, 1 minor | FAIL, 3 major, 2 minor |
| `36d3103db7b4` (fix 2) | Verification: fixed; 1 major, 1 minor | Verification: fixed; 1 major | FAIL, 2 major, 1 minor |
| `2f382cb327e2` (fix 3) | Verification: fixed; 1 minor, 1 nit | Verification: fixed; no finding | FAIL, 2 major, 1 minor |
| `1dfbe4c1ca50` (final) | | | Scoped verification: PASS, no finding |

- **Contract, fix 1** (origin: the draft). A successful outside access was scored verdict 1 whatever its controls showed; the "no appearance" guard covered one view and one agreement; only one mount namespace's owner was read; the result was not bounded to the stock tool that made the scope (a `pam_namespace` set-up is a separate scope).
- **Contract, fix 2** (origin: fix 1). Scattered scoring sentences gave appearance observations and access successes more than one verdict; they were replaced by one ordered rule each, with the refusal classes kept for refusals. The shared configuration became a recorded detectability check that voids nothing.
- **Contract, fix 3** (origin: fix 2). The owner read had become a precondition of every refusal class; it is now a control only where the class depends on it (IC16.9). An access success gained a step for an unrun dependency; an unmet intended parent relationship gained verdict 4; #328's verdict-2 sentence, dropped by fix 2, was restored.
- **Final** (origin: fix 3). Review flags and receipt wording on the access-success steps, the owner-read limb of class (a) for fixture operations, a dependent verdict-3 appearance, and a failed positive kept at verdict 3.

Convergence. Three fix rounds and a scoped final check; rounds past the second ran under the owner's direction of 2026-12-05 to continue while the trend converges. The seats split once: GLM proposed that a shared configuration without appearance void other configurations; DeepSeek and Gemini held that shared propagation is only a prediction and each view has its own known-mount control; the controller ruled with them and GLM accepted. The controller checked every gate line, served model and effort, terminal completion, end marker and exact diff. GLM 5.4 High has IronAFS calibration. DeepSeek Flash High and Gemini 4 Neon High are **uncalibrated on IronAFS** for issue briefs; all DeepSeek dispatches were off-peak. No issue had been filed before this record.

This brief is stock pc propagation only. pc entry (#332), pc root view (#341), the uc groups (#323, #326, #328), Ubuntu 26.04 and a changed restriction setting are separate groups.

The owner’s exact filing approval was:

> Approve filing the T pc propagation card at 1dfbe4c1ca50.

Written by claude-code:claude-opus-5-5 for the maintainer.
