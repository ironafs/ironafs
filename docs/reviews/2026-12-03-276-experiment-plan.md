<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #276 Class S experiment-plan review · 2026-12-03 Pacific

Exact acceptance manuscript SHA-256 `876c06b328ec4e2717c52bfec76bfc64f5bffb7ea4838908fcabf7a94f0346ad`. The proposed tracked path is `docs/research/2026-12-03-per-account-identities-experiment-plan.md`. The owner accepted the [exact experiment plan](../research/2026-12-03-per-account-identities-experiment-plan.md) on 2026-12-03 Pacific. The controller checked that its file bytes match the accepted SHA-256.

The signed task head and GitHub task ref matched `caf745d54d959bb0385127e42a39e5cb01c8ca16`. Main and its successful CI matched `3c90e6b042bea559064519db6fa073f4026c5c7a` after #312 at each dispatch check. The changed XDR checks did not change the plan inputs. #276 remains open. The live #275 sub-issue list still has #276 and #297 only. #295 is closed as completed, #296 and #297 remain open, and the #297 body SHA-256 is `55ffd46734e5fc88165092044a9d6f5f3d6c3c88124f51fca55fd6ba10bbf11d`. [OP-17 closure](https://github.com/ironafs/ironafs/issues/276#issuecomment-7400795903) · [DF1c close](https://github.com/ironafs/ironafs/issues/295#issuecomment-7399305950) · [Live DF7 acceptance criteria](https://github.com/ironafs/ironafs/issues/297).

## Seats and revisions

| Round | Exact plan | DeepSeek Flash Max design | GLM 5.4 Max security |
|---|---|---|---|
| Full plan, 20:23 Pacific dispatch | `2b95f72cef90` | FAIL, `182c510a0bca` | FAIL, `bb201a4af729` |
| Fix 1, 20:34 Pacific dispatch | `feea891af29a` | PASS, `9e20690c6520` | PASS, `7b07ec358ca6` |
| Fix 2, 20:39 Pacific dispatch | `876c06b328ec` | PASS, `89fa87dc7c5a` | PASS, `4ef5af9ad8e9` |

Each pair ran in parallel. The first pair read identical full manuscript and packet bytes, context `b8249fb115e3`. Both verification pairs resumed the original conversations and read the identical delta for their revision. Fix 1's actual delta hash is `43e6d9ae23cf3c96d536c1cbd193943737e3edf5b172a2366ae04902fa6a1d9f`. Fix 2's is `ced276c818ab5666338c54725cdd32a5530be81c02e60ca4e3435f9fcc88e8ba`. The controller checked the frozen text, packets, terminal successful completions, model/effort receipts, same-session continuity, nonce and exact end markers, and tool-free review scope. Quota headroom was not reported. Each DeepSeek dispatch was in the workflow's off-peak window.

GLM and DeepSeek wrote none of the retained plan, governing design or other A text. Both had earlier supplied scoped independent reviews and research input. Anthropic and OpenAI retain authored text in the A set. GLM Max has an IronAFS calibration. DeepSeek Flash Max is **uncalibrated on IronAFS** at this pin. [GLM Max calibration](https://github.com/ironafs/ironafs/blob/3c90e6b042bea559064519db6fa073f4026c5c7a/docs/reviews/2026-11-24-glm54-max-pin.md) · [DeepSeek calibration record](https://github.com/ironafs/ironafs/blob/3c90e6b042bea559064519db6fa073f4026c5c7a/docs/reviews/2026-12-01-48-deepseek-calibration.md).

## Findings and evidence

Design findings D1–D3 were pre-existing contract provenance gaps. The controller checked OP-4, OP-23 and OP-27 against the accepted criteria and tracker record. Fix 1 records the accepted stand-ins, five-second bound and conditional login refusal, including completed-decision citations in affected briefs. D4 was a pre-existing consistency defect. The relevant F5 pl/ul cell now calls the IC6.6 control experiment. Both reviewers verified the new wording and source evidence. [Owner-decision receipt](https://github.com/ironafs/ironafs/issues/276#issuecomment-7301871392) · [Accepted criteria receipt](https://github.com/ironafs/ironafs/issues/276#issuecomment-7380774803).

Security S1 raised a pre-existing ambiguity about R2 availability via a factual premise of owner withdrawal. The live #294 body, its open state without comments, and the actual OP-20 clause show a pending decision and an active N2 deferral. The controller checked the scope against IC10.1, IC10.2 and IC10.5. Fix 1 explicitly keeps Dp as a stock-program measurement, with no R2 mechanism, operational startup or served arm. DeepSeek independently checked the corrected disposition. GLM acknowledged its mistaken source premise and closed the issue. [DF6 issue](https://github.com/ironafs/ironafs/issues/294).

Controller checks C1 and C2 were pre-existing contract ambiguities. Fix 1 separates the direct #195 mounting fixture from the codec recorder and specifies the independent handoff, scope and working-supplier evidence. It requires the actual L5 settings in the decisive F10 mapping case, plus a missing-operation or condition record if the venue and interface cannot produce it. Both reviewers verified both treatments. [#195 working mount](https://github.com/ironafs/ironafs/pull/195).

The first fix introduced one minor consistency question about the VFS supplier phrase. The controller re-read the live approved #297 body at criteria 5 and 6 and verified the existing draft VFS specification at the main pin. Fix 2 clarifies #67 as the baseline specification, #297 as the matching contract change and scope authority before code, and the working approved code as a separate prerequisite for pickup of a served test. Both seats verified the same single hunk and reported no new contract flaw. [Baseline VFS specification](https://github.com/ironafs/ironafs/blob/3c90e6b042bea559064519db6fa073f4026c5c7a/docs/specs/vfs-contract.md) · [DF7 contract and decision](https://github.com/ironafs/ironafs/issues/297).

**Convergence by seat.** Design went from two High, one Medium-High and one Low to zero open confirmed contract findings and the minor supplier wording, then to zero. Security went from one Medium to zero open confirmed contract findings and the same wording, then to zero. The first fix introduced the one wording issue. The final delta introduced none. Two fix rounds are complete. The merge-time whole-change review under workflow §3 step 8 remains a landing gate where applicable.

## Acceptance evidence

The controller checked all ten IC16.13 C-result rows, each live variant's cell and its gates, the Stage B inventory and all 18 carried findings. The reviews checked those same scopes, separate lookup/arrival/served work and their matching closure units, plus named decisions, actual code suppliers and the #195 interface boundary. Slurm is the proposed OP-7 scheduler, beginning with the Ubuntu 24.04 profile. Actual installation, hook behavior and venue availability are B evidence. This review establishes design readiness. The OP-17 exclusions and scope-bound open DF1 proof obligations remain recorded. The plan was reviewed as a design. Its experiment observations remain proposed. The owner accepted the exact revision with this reply.

> Accept the #276 experiment plan at 876c06b328ec.

Written by codex:gpt-6 for the maintainer.
