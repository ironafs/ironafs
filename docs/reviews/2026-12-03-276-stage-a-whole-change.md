<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #276 Stage A whole-change review

Class S. Review on 2026-12-03 Pacific for [PR #313](https://github.com/ironafs/ironafs/pull/313). Under workflow §3 step 8, the fresh DeepSeek Flash Max design seat read the full base-to-candidate diff of all 28 changed files, including the research note, criteria, plan, research index, and review records with the exact accepted DF1c design. The comparison manuscript is held for C. The seat wrote none of the material and had previously reviewed the plan. This pin is **uncalibrated on IronAFS**. Quota headroom was not reported.

| Read | Target base | Head | Candidate squash tree | Verdict SHA-256 prefix |
|---|---|---|---|---|
| Full diff | `3c90e6b042be` | `9246220158fe` | `942777d8a267a96f52750f820a20c68cd70c85a8` | FAIL, `45d93a678ede` |
| Scoped fix verification | `3c90e6b042be` | `01f823fdf44e` | `a095382dc1ffb499cb341e2313e069f25f35c15a` | PASS, `3500417d379d` |

The full substantive diff SHA-256 is `07b76ee767c956980c1bfc300c325c178f7c0861033039a464e8c5b14ccdc010`. The controller matched the GitHub synthetic merge tree to the local squash candidate. The two tool-free results were terminal and matched the model and effort, nonce and end markers, and exact packet pins. The verification resumed the original review session.

- **F1, Major, pre-existing acceptance-record consistency.** The historical #297 review note showed the approval as due. At the live check the approved replacement was already in force. The dated tracker receipts prove the owner separately approved the exact replacement, its live body matched the approved digest, and criterion 8 was recorded before #295 closed. The follow-up to the review record dates both states and links the receipts. #297 remains open for its actual DF7 decision. [#297 approval and live read-back](https://github.com/ironafs/ironafs/issues/297#issuecomment-7399291542) · [#295 criterion 9 closeout](https://github.com/ironafs/ironafs/issues/295#issuecomment-7399305950)
- **F2, Minor, pre-existing consistency.** The plan's K4, K1-kr lookup and K1-gl evidence-based exclusions apply across the F24 findings. As IC16.13 requires, they have no experiment rows or arms. The index now identifies that scope.
- **F3, Minor, pre-existing supplier consistency.** The criteria's row 15 implementation statements date from before #195. The accepted plan §3 gives the current working supplier for its typed interface. The index directs mounted B briefs to that source and their applicable approval gates. The controller checked the typed interface and the merged #195 receipt. [#195](https://github.com/ironafs/ironafs/pull/195)
- **F4, Minor, pre-existing status consistency.** The criteria's draft label is historical. The index records the owner's criteria and plan acceptances and identifies A's close as the point at which the criteria govern.

The original and fixed trees have byte-identical accepted criteria, plan, research note and exact DF1c design. The controller also checked local Markdown targets across the 28 changed files. The one trailing two-space Markdown break in the exact accepted DF1c payload is intentionally retained, and its recorded SHA-256 matches. Hosted CI passed on the first candidate. The final candidate's checks and owner approval are separate merge evidence.

The only difference from the verified fixed candidate introduced with this record is this review-only document. The base, substantive changes and relied-on contracts are unchanged. The whole-change review covers that substantive diff under workflow §3 step 8 and ADR 0002.

Written by codex:gpt-6 for the maintainer.
