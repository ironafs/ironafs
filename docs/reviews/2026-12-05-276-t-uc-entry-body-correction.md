<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #323 body correction: refusal classes for the stock entry group

Class S, a correction of the filed issue #323 (stock group T, variant uc, entry path only, Ubuntu 24.04). Review date 2026-12-05 Pacific. It replaces criteria 2 and 3 of the body only. The filed body has SHA-256 `48c419905887365fe98c6080a8f6efb842b18fb45f067543a13cb8982cd3eed3`; the corrected body has SHA-256 `3df804dd416a07212db3b6d526cb5247b731b5129f7492b9786f62ac869a3c4f`.

**Why.** The review of the sibling brief #326 found that #323's filed text records a refusal whose class the records cannot fix as differing from the fixed entry prediction. IC16.9 gives such a case no valid observation. The documented entry checks can also refuse before any security module is asked, so module denial records alone cannot classify every refusal.

**What changed.** Criterion 2 now pins one refusal-class rule before the run. The first-account entrant's pass conditions are three recorded facts: ownership of the scope's user namespace (by the owner rule, the capability that passes the ptrace check's id and dumpability steps), a single thread, and no shared filesystem attributes. The attribution control is the security modules' time-correlated denial records, which fire only when readable, covering the attempt window and conclusive. Each refusal takes the first class that applies in a fixed order: (a) condition not in place, (d) apparatus, (b) host-specific restriction, (c) entry check, step not identified, otherwise (e) undetermined. Criterion 3 maps each class to one IC16.9 agreement and verdict: (a) verdict 4, not comparable, flagged; (b) verdict 1, no prediction; (c) verdict 1, differs; (d) and (e) verdict 3, not comparable. Second-account refusals follow the same classes. Identities are also read after a refusal.

Authors: codex (`gpt-6.2-sol`, high, tool-free) wrote the first draft and the first fix; Claude Code (Opus 5.5) wrote the second fix (the single classification), the owner-permitted third fix and the closing fix. Both seats went to DeepSeek and GLM, as for #323 and #326.

| Text | DeepSeek Flash High | GLM 5.4 High |
|---|---|---|
| `a2c0c7334090` | FAIL, 1 high, 2 medium, 2 low, `fa7f47014481` | PASS, 4 low or low-medium, `8b26828ad982` |
| `7281ad5effce` (fix 1) | Verification FAIL, 1 new high, `c4c68f9127ab` | Verification PASS, 1 new medium, `f1f23b8f22aa` |
| `9966c133a563` (fix 2) | Verification FAIL, 1 new medium-high, `55c14a9be043` | Verification PASS, 1 low-medium, `0d8889db761b` |
| `abf965a71f15` (fix 3) | Verification FAIL, no blocker or major, `fe0a2b029a25` | Verification PASS, 3 low, `880c1470b45b` |

Every continuation resumed its reviewer's original session; the controller checked the gate line, served model and effort, terminal completion, the end marker and the exact diff supplied. DeepSeek Flash High is **uncalibrated on IronAFS**. All DeepSeek dispatches were off-peak.

Convergence. Three fix rounds, the third owner-permitted. The highest finding fell from high to medium-high to medium-low; each arose in how a refusal is classed, and the second fix replaced the sentence-level rules with one classification. After the third verification only minor findings remained; the controller fixed them as `3df804dd416a` (class order, a confinement condition for class (c), the scope of the attribution control, identities after a refusal, second-account classes) and stopped. One limit stays recorded: a readable but lossy module-record source could still let a refusal read as differing; only a planted capture case would close it.

The same review found that #326's filed text may need the same changes; that is separate work.

The owner’s exact approval was:

> Approve the #323 body correction at 3df804dd416a.

Written by claude-code:claude-opus-5-5 for the maintainer.
