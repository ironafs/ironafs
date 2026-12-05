<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #276 Stage B stock process-root view issue-brief review

Class S, stock group T, variant uc, root view path only, Ubuntu 24.04. Review date 2026-12-05 Pacific. Proposed issue title is “Measure stock process-root view on Ubuntu 24.04 (B, T uc root view)”. Parent #275, milestone M2b: rxkad and tokens, labels class:S, type:research, area:os, p2. No blocker fields are proposed.

The exact filing text has SHA-256 `a15742f0158532ea154e3388a75cc759a5bb18f3a5572095222833e3d4e50230` (draft revision `786f5f2a5bbc`). The owner approved this exact filing in chat on 2026-12-05 Pacific. It applies the [accepted experiment plan](https://github.com/ironafs/ironafs/issues/276#issuecomment-7401707911), the T row of §4.1 and the root row of §4.3, at main `343e00ab90f2` with plan SHA-256 `876c06b328ec4e2717c52bfec76bfc64f5bffb7ea4838908fcabf7a94f0346ad` and operative criteria SHA-256 `100321761e0c0e43dcb9774da150ff8f6237b3792861f6d43ab9495a027a8972`. It adapts the reviewed text of #323.

Authors: codex (`gpt-6.2-sol`, high, tool-free) wrote the draft and all three fix rounds in one session; Claude Code (Opus 5.5) wrote the #323 text it adapts, two mechanical edits (the full main commit in the links, a trailing newline) and the one-sentence closure fix below. GPT and Anthropic are not eligible required reviewers for arms built from this plan and the current A texts, so both seats went to GLM and DeepSeek, reserved before the author was chosen. No Gemini seat was used.

| Brief | DeepSeek Flash High full | GLM 5.4 High focused |
|---|---|---|
| `dc615db83691` | FAIL, 1 major, 2 minor, `4a06cc2d2989` | PASS, 1 minor, `60ad4efd84ad` |
| `e87563ca4e75` (fix 1) | Verification FAIL, 1 new major, 1 new minor, `3ae3867add86` | Verification PASS, 1 new minor, `df4fb5bb84ee` |
| `291b454c6ae0` (fix 2) | Verification PASS, 1 new minor, `a3ba21e5986c` | Verification FAIL, 1 new major, 1 new minor, `7ea57b083b9d` |
| `b2a60537e4fa` (fix 3) | Verification PASS, 1 new minor, `acd6608deb57` | Verification PASS, `d5452eff7882` |

Every continuation resumed its reviewer's original session. The controller checked the gate line, served model and effort, terminal completion, the end marker and the exact diff supplied. GLM 5.4 High has IronAFS calibration. DeepSeek Flash High is **uncalibrated on IronAFS**. All DeepSeek dispatches were off-peak.

- **Contract, fix 1** (origin: the #323 text). An attempt whose refusal class the security modules' records could not fix was recorded as differing from the fixed prediction. Under IC16.9 such a case has no valid observation. The own-view control fixed a propagation direction the plan leaves unpredicted; criterion 3 named no prerequisites; the second account's expected denial dropped the note's NOT VERIFIED qualifier.
- **Contract, fix 2** (origin: the controller's fix-1 disposition). Fix 1 made module denial records the only attribution control, but the documented ptrace sequence refuses the second account at the id step, before any module is asked, so that refusal leaves no module record. A refusal's class is now attributed first by its recorded basis against the documented sequence, with module records as corroboration where the sequence reaches them. A deferred verdict became a predeclared IC16.9 verdict 4; the own-view control joined criterion 3's prerequisites.
- **Contract, fix 3** (origin: fix 2; the owner permitted a third round). The owner-matched prediction had no route to "differs": a refusal at the link with `/proc` visible and module records showing no refusal is now recorded as differing. The first-account follower gained the same premise check as the second; the own-view control's firing condition now separates an unrun case from a void one.
- **Closure** (origin: fix 3). The new verdict 3 sentence, read without scope, would have voided the second account's id-step denial. The controller scoped it to the owner-matched follower and stopped under the stop rule.

Convergence. Three fix rounds, the third owner-permitted. Blocker and major counts per round: DeepSeek 0/1, 0/1, 0/0, 0/0; GLM 0/0, 0/0, 0/1, 0/0. Every major arose in one place, how a refusal's class and its case's verdict are predeclared, and each was introduced by the previous round's change. Every confirmed correctness and contract finding is resolved. No issue had been filed before this record.

The first fix's finding applies to the filed text of #323, which still records a refusal of undetermined class as differing. A correction of #323 is separate work.

This brief is stock root view only. Entry, propagation, pc root view, Ubuntu 26.04 and a changed restriction setting are separate groups. The venue's actual restriction, tools and observations are execution evidence.

The owner’s exact filing approval was:

> Approve filing T uc root view at a15742f01585.

Written by claude-code:claude-opus-5-5 for the maintainer.
