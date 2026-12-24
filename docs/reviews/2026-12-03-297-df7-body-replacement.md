<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# DF7 issue body replacement review

The proposed [#297](https://github.com/ironafs/ironafs/issues/297) body has SHA-256 `55ffd46734e5fc88165092044a9d6f5f3d6c3c88124f51fca55fd6ba10bbf11d`. This is the bounded replacement under [#295](https://github.com/ironafs/ironafs/issues/295) criterion 8. The controller read back the live body SHA-256 `07294ed2084883d84fb058ddb9b951d47eeedcb8e20f24939cf48e896889ce46` and checked that the complete diff `e62197c160e2ce60a8770785074ec59555e12f7a4ec7fe87e7f303b23853fd97` applied and reversed byte for byte.

The replacement records the accepted DF7 administrative close when a valid bounded no-go is reached before the DF7 decision. It keeps the grounds and bounds, outside shared-binding scope, and the matching evidence or decision needed to reopen that scope in the DF7 disposition and the open IC18.5 issue. The applicable accepted supersession still governs served-arm authorization. The later scope and provenance fixes record decisions already made and retain the same readiness, reopening and closure rules.

## Authority and source pins

- The [criteria acceptance receipt](https://github.com/ironafs/ironafs/issues/276#issuecomment-7380774803) names `fe4eb49ae0db`; [signed record `645d78591bc7`](https://github.com/ironafs/ironafs/commit/645d78591bc7364eac1ccfe7e860e278a6a496a1) records settlement of OP-1 under §4.1 and OP-18 for criteria acceptance.
- The [bounded-no-go correction receipt](https://github.com/ironafs/ironafs/issues/276#issuecomment-7385811145) names accepted draft `b42a157ad3ec`, applied at [signed revision `e3ca6b3dc59c`](https://github.com/ironafs/ironafs/commit/e3ca6b3dc59cc4d5328939d7ddae3ab0451472b8).
- The [#295 design acceptance receipt](https://github.com/ironafs/ironafs/issues/295#issuecomment-7398767911) names `faf2745234ea`. The [signed record at `840aa61d0467`](https://github.com/ironafs/ironafs/blob/840aa61d0467e86378dd29ea43384693cbe5db5d/docs/reviews/2026-12-03-295-df1c-design.md) contains that exact design. It assigns no field from #297 to #295. The record also provides for a changed replacement pin to take its own review and exact approval.
- The [original filing review record](https://github.com/ironafs/ironafs/blob/5fb29efe9b8f8a685f632a2e23e14d923d719724/docs/reviews/2026-12-02-276-df7-issue-brief.md) records the owner's filing approval for `213305e00374` and the live body hash above. The [original filing and naming receipt](https://github.com/ironafs/ironafs/issues/276#issuecomment-7365776687) identifies #297 under #275 and naming commit `4afb4257c8ad`.

## Review and findings

GLM 5.4 High held the full seat. DeepSeek Flash High held the focused seat. Neither family wrote retained text in the filed issue or replacement. The controller checked exact review inputs, the model and effort served, successful terminal responses, structured verdicts, nonces and end markers. The focused review of the final body ran during the peak window with the owner's approval on 2026-12-03 Pacific.

| Body | Full seat | Focused seat |
| --- | --- | --- |
| `fca2bdeec881` | FAIL on an implicit amendment dependency and missing acceptance evidence (`ec8ab4fbef8d`) | PASS with a traceability finding (`c12a6c1a6720`) |
| `c34d1e4c0c23` | Scoped PASS on fix 1 (`dd6cac077989`) | Scoped PASS on fix 1 (`b4bcdf52cea1`) |
| `dc32153f139c` | Exact-text check confirmed the editorial changes and found stale filing and acceptance status and incomplete present pins (`8868667a6fa2`) | Earlier focused PASS on `c34d1e4c0c23` only |
| `55ffd46734e5` | Fix 2 scoped PASS after confirming the signed `645d78591bc7` evidence (`827996f9a692`) | Fix 2 scoped PASS at 6:33:23 p.m. Pacific Dec 3 (`2c183d10c6a6`) |

Fix 1 made the named correction and design dependencies explicit and enumerated the evidence they supply. Fix 2 supplied the present-state pins and distinguished the historical source snapshot from the recorded filing, OP-1 settlement and DF1c acceptance. The full seat requested the source read-back for `645d78591bc7`, which resolved the final evidence observation on the same exact body. The focused seat verified the unchanged requirements and supported present-state facts. It noted historical OP-1 phrasing, prospective wording for completed filing steps and citation style. The historical source heading and current-state paragraph date the OP-1 text, the evidence lines identify the completed filing steps as inspected, and the section citation is unambiguous. The questioned individual source pins are recorded above. The body is unchanged from the jointly verified pin.

The replacement used five full-seat review runs (including the same-session source-evidence supplement) and three focused runs. The follow-up found the stale status and provenance in the proposed replacement before any edit to the live issue. No acceptance defect has been reported against an applied replacement. The original filing's counts remain in its separate record. There are no open confirmed correctness or contract findings on this proposal.

At the review cutoff, the filed body was verified unchanged and criterion 8 still awaited owner approval and a post-edit read-back.

## Acceptance and live read-back

On 2026-12-03 Pacific the owner separately approved the exact replacement:

> Approve #297 body replacement at 55ffd46734e5.

The controller applied the approved bytes and verified the live SHA-256 `55ffd46734e5fc88165092044a9d6f5f3d6c3c88124f51fca55fd6ba10bbf11d` at 18:44:37 Pacific. The criterion 9 cross-check then recorded criterion 8 as satisfied at 18:45:26 Pacific, and #295 closed as completed at 18:45:28 Pacific. #297 remains open for its DF7 disposition. The replacement is the live issue brief. Shared served code still requires the scoped supersession and contract change specified in that brief. [Approval and live read-back](https://github.com/ironafs/ironafs/issues/297#issuecomment-7399291542) · [DF1c closeout](https://github.com/ironafs/ironafs/issues/295#issuecomment-7399305950)

Written by codex:gpt-6 for the maintainer.
