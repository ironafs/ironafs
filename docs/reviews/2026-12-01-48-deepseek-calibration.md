<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# DeepSeek Flash and Pro calibration (#48)

Class I. [Issue #48](https://github.com/ironafs/ironafs/issues/48) and its [freeze record](https://github.com/ironafs/ironafs/issues/48#issuecomment-7305063668) govern this measurement. The document and code comparisons are **inconclusive**. The controller verified a control defect at source in each primary suite. The run plan permits a pin change after a qualifying result.

## Protocol

The comparison measured `deepseek-flash` and `deepseek-v4-pro` in the lane's research mode at requested effort `high`. A dedicated Linux virtual machine held one frozen case at a time. The two arms alternated which went first. The version-2 primary set covered six document cases and six code cases. Each kind had four planted cases, two intended clean controls, 12 planted defects and six critical plants. The reserve sets stayed sealed.

Each arm needed all six runs finished, all six critical plants found, at least nine of twelve plants found, zero false blockers and at most one false major. One critical miss with the other gates met could open the reserve for that arm and kind. A defect on an intended clean control makes that kind inconclusive for both arms. Hits are matched by locus and nature regardless of reported severity.

The registered run plan has SHA-256 `464cef383344b99e487c08b58fb192ea9a98cf31a7b9691b2210d473b2b0aa50`. The version-2 digest list has SHA-256 `d623c4565fa4ff81f0bdfafd031c09269e8d1f166e8926e21e62a2228b568e49`. The issue records the key digests. Cases, individual findings and the label mapping remain private while the cases are in use.

## Results

| Kind | Verified primary runs | Controls with a finding upheld by the adjudicator | Controls directly spot-checked by the controller | Result for both arms |
|---|---:|---:|---:|---|
| Documents | 12 of 12 | 2 of 2 | 1 of 2 | Inconclusive |
| Code | 12 of 12 | 2 of 2 | 1 of 2 | Inconclusive |

The final per-run check verified return code 0, the DeepSeek lane's `GATE OK` result, the assigned model, recorded `effort=high` and a scorer copy for all 24 counted pairs. The departures below record the separate dispatch and custody checks.

The controller sent the anonymous outputs and primary key to a fresh `gpt-6.2-sol` xhigh session. A second fresh session at the same pin received the referred findings and source snapshots. The primary key and arm map stayed sealed during source adjudication. Both commands requested the Codex CLI read-only sandbox. The controller checked the reported model, effort and completion footer, verified both packet digests and matched both output hashes to their receipts.

Scoring covered 24 labels. Source adjudication covered 31 referrals and cited 49 existing snapshot paths. Of the referrals, 25 stood, five were refuted and one remained unresolved. Twenty-one upheld referrals came from controls, across two document and two code controls. Repeated reports can concern the same defect. The controller verified a defect directly in one control of each kind.

The blind score records three uncertain plant matches. The unresolved source ruling concerns a planted case. With a confirmed control defect in each kind, the clean-control rule determines both outcomes. The model-to-label mapping stayed sealed during scoring and adjudication. Both reserve sets remained sealed.

## Departures and limits

- The owner approved a peak start after the preceding design lanes cleared. At 00:46 UTC the lane reported `off-peak`, 16 minutes after the approved 16:30–00:30 UTC off-peak window ended. The controller recorded the mismatch and applied the approved window.
- The dispatcher recorded 26 terminal attempts. Two early turn-cap failures were marked void after their reruns. The 24 counted attempts include both reruns. One additional VM attempt lost its terminal receipt when the dispatcher exited. Its replacement is among the 24 counted attempts.
- The scorer-copy step logged five zsh glob failures. The controller repaired the first four copies earlier and repaired the fifth before the final two reruns. After the reruns, the dispatcher verified all 24 scorer copies and emitted the marker that allowed scoring to start.
- The suite was briefly unlocked twice while other Mac model lanes were running. The first incident involved a listing of names. The second occurred during an interrupted staging attempt. The checked log or transcript for each incident contained zero literal occurrences of the suite path marker. The updated dispatcher checks for active Mac model lanes before opening staging or output.
- The first scorer completed, but its JSON transcript omitted the model and effort fields required for the record. A new scorer reran the same blind packet and recorded those fields and a completion footer. This record uses the second score.
- The registered limits include previously named document bases, requested effort as a limit on provider attestation, the dispatcher knowing one case’s planted-or-control status, and high plant density.

## Evidence and disclosure

This record reports the completed primary measurement and its clean-control decision. The private register links to the run receipts and blind adjudication. The public freeze records the pre-dispatch digests.

## Review of this record

| Round | GLM 5.4 High | Gemini Carbon Medium |
|---|---|---|
| Initial | Fail. The review found gaps in run accounting, control evidence, receipt support and custody wording. | Fail. Four major findings and one minor finding on scorer-copy repairs, transcript checks, orphan accounting, custody and the scope stated in the brief. |
| Fix verification 1 | Fail. Per-run checks and output-hash evidence needed a clearer account. | Fail. Three major findings and three minor findings. The draft still blurred the review gate and custody, left the window mismatch implicit, and omitted some receipt and repair details. |
| Fix verification 2 | Pass on all five fix groups, with reporting observations recorded below. | Pass, zero findings. The gated envelope recorded one turn. |

The first fix reconciled the run count and clarified what the controller checked. The second fix stated the gate fields, the adjudicator's blind inputs, the receipt checks, the window mismatch and the order of repairs. The final scoped reviews covered the substantive record at SHA-256 `02c8d309df098827d57a3cfb5f865051a0bb9b4f7881aeec018c5823443b8042`. The lanes received the draft and redacted evidence inlined. Quota headroom was unreported.

The GLM verification noted limits on auditing the per-arm thresholds and incomplete plant matching. The arm mapping and case-level results are still sealed. The run plan makes the control defect sufficient for the inconclusive outcome in each kind. The controller checked 24 distinct score labels covering each of the 12 cases twice and exactly 31 distinct ruling IDs matching the referral inventory. Both Codex invocations selected `--sandbox read-only`.

The fresh whole-change read required after two fix rounds passed with zero findings. `glm-5.4` at High checked the full diff of `docs/reviews/2026-12-01-48-deepseek-calibration.md` and `docs/reviews/README.md` against inlined aggregate evidence. The target base was `0f55a62b0c8406a70c3ae79058d709194274f5a6`, the reviewed branch head was `ff148dc608d5ecd9f67382bf7c0ade47e6a7039a`, and the reviewed candidate squash tree was `31e2181d85f700903b13bb3e338232d252501157`. The evidence supplied to the reviewer was limited to the redacted aggregate receipts. The follow-up revision adds this verdict as review-only bookkeeping.

Written by codex:gpt-6 for the maintainer.
