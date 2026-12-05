<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #326 body correction: refusal classes for the stock root-view group

Class S, a correction of the filed issue #326 (stock group T, variant uc, root view path only, Ubuntu 24.04). Review date 2026-12-05 Pacific. It replaces criteria 2 and 3 of the body only. The filed body, as read back before the edit, has SHA-256 `4db2218490d253a0ed1187b5d2f9f7611c21e61b4f810d7e1aba62b11c900647`; the corrected body has SHA-256 `30ca19f7ecfd46b11d662b31bfc916cda8f594db5e3d8bbe2d5d989e19e644c4`, and the live body read back identical to it apart from the final line feed GitHub drops.

**Why.** #323's correction replaced its sentence-level refusal rules with one pinned classification. #326 still carried the older rules: no class order and no verdict per class, a control whose firing was defined by whether a refusal could be classed, no class for an absent member or an apparatus failure, and no classes for a second-account refusal other than the expected denial.

**What changed.** Criterion 2 pins one refusal-class rule for the follow of `/proc/<member-pid>/root`, with a bare follow pinned separately from the operation the three path observations use. Four controls serve it, each firing only when every value it records is determinate: the identity read (the member live before and through the attempt), the attempt record (the failing operation and its path), the basis record (ids against the member's, the follower's relation to the member's user namespace, the capability basis, `/proc` visibility and any applicable confinement from criterion 1) and the attribution control (the security modules' time-correlated denial records). Each first-account refusal takes the first class that applies in the order (a) condition not in place, (d) apparatus, (b) host-specific restriction, (c) ptrace check, step not identified, otherwise (e) undetermined; with every cited control fired, (e) does not occur. Each control is a control of a case only where that case's class depends on it. The second account's expected denial is placed at the ptrace check's id step by the basis and attempt records, with the member live and no module refusal; any other second-account refusal has its own class (a) (owner match, id match or capability, or member not live), then (d) and (b) as for the first account, otherwise (e). Criterion 3 maps each class to one IC16.9 agreement and verdict: (a) verdict 4, not comparable, flagged; (b) verdict 1, no prediction; (c) verdict 1, differs; (d) and (e) verdict 3, not comparable; and verdict 1 becomes verdict 3 where the authorized-access positive did not fire.

Departures from #323's text, named under workflow §3a, each with its reason: the second account's class (a) is defined separately, because under #323's wording ownership is always absent for the second account, so every other second-account refusal would take class (a); the second account's expected denial needs its controls fired, so that a module refusal or an unread record cannot pass as the expected denial; criterion 1's applicable confinement routes to class (b), as the plan gives host-specific restriction no prediction.

Author: Claude Code (Opus 5.5) wrote every revision. Both seats are other families, each reading the same exact text in every round, on a snapshot of main at `911c21e4`.

| Text | DeepSeek Flash High | GLM 5.4 High |
|---|---|---|
| `8552959c07fd` | 1 substantive point, 4 minor, `bed009b185a0` | accept, 7 minor, `847d0c677fbe` |
| `28bc4fc59838` (fix 1) | Verification: 1 new major, 6 minor, `fd9187eac3f2` | Verification: all fixed, 6 minor, `e154370de6c7` |
| `dfbedb7bd75b` (fix 2) | Verification: 2 major, 4 minor, `fceb7f275b78` | Verification: 4 minor, `06999da97481` |
| `4c6e9bd27347` (fix 3) | Verification: all fixed, 4 minor, `b1764f44aa90` | Verification: all fixed, 5 minor, `c9fcc1691b88` |
| `30ca19f7ecfd` (fix 4) | Verification: all fixed, no new defect, `367165d71b88` | Verification: all fixed, no new defect, `4f06cd64b654` |

Every continuation resumed its reviewer's original session; the controller checked the gate line, served model and effort, terminal completion, the end marker and the exact diff supplied. DeepSeek Flash High is **uncalibrated on IronAFS**. All DeepSeek dispatches were off-peak.

Convergence. Four fix rounds; rounds past the second ran under the owner's direction of 2026-12-05 to continue while the trend converges. Both majors after fix 2 were narrow and arose in the control set (the identity read was cited but not a control; fix 2 had dropped criterion 1's confinement check from class (c), which fix 3 restored). Fix 3 rewrote the control-and-class block as one unit; both seats traced the completeness claim as true for both accounts, and after fix 4 neither found a new defect. One residual stays recorded, not pressed by either seat and shared with #323: class (d)'s tool limbs take verdict 3 by the apparatus label with every cited control fired.

Both seats also found that #323's filed second-account rule has the class (a) defect named above (GLM: major). Its correction is separate work.

The owner's exact approval was:

> Approve the #326 body correction at 30ca19f7ecfd.

Written by claude-code:claude-opus-5-5 for the maintainer.
