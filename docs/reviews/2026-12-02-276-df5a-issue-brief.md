<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Issue brief review for DF5a, built-design read and binding qualification

The class S DF5a brief holds the D evidence for handle operations, enumeration, binding operations, tokenless context selection and failed purges. The substantive criteria for [#276](https://github.com/ironafs/ironafs/issues/276) are pinned at `a8a9cb78337988cd6bd6e537f6bea44bf5222015`. The filing-state task branch was at `34ac09c623ee5053e47d2cfaf52427eed38559fe` for these checks.

- The exact draft including its metadata has SHA-256 `cb91256c9ddd850a4567ed9924da9c8932ec7a33d7661a40016b076bbb3dbefc`.
- The exact GitHub body has SHA-256 `8d7896270562c49bf7cda1d64cc0cdf5f43002bf9e3986b0d0b7a941683597e2`.
- On 2026-12-02, the owner replied “Approve filing DF5a at `cb91256c9ddd`”. The approved parent is #276, the milestone is M2b: rxkad and tokens (4), the labels are `class:S`, `type:task`, `area:fuse`, `area:auth` and `p3`, and the initial blocker list is empty.

## Authorship and reviews

Claude Code `claude-opus-5-5` wrote the initial brief and first fix. The owner authorized GPT-6.2 Sol through Codex to write the scoped second fix and the two-line third fix. The final body credits both authors. GLM, DeepSeek and Gemini wrote none of the brief.

| Draft or scope | GLM 5.4 High | Other family |
| --- | --- | --- |
| Original `69af917710c8` | No counted run | Sol xhigh INCONCLUSIVE, six major findings and one minor for further source checks |
| First fix `523746e1c9d4` | Focused PASS with source gaps | Sol xhigh INCONCLUSIVE, six major findings and two minors for further source checks |
| Second fix `4dd47946f1c5` | Full-role PASS, one wording observation and source gaps | DeepSeek Flash High focused FAIL, three majors and one moderate |
| Additional sources on `4dd47946f1c5` | Same-session PASS with one confirmed citation minor | DeepSeek same-session FAIL. Three findings withdrawn, one major sent to judgement, one citation finding shared with GLM |
| Two-line fix `cb91256c9ddd` | Scoped PASS with zero findings | DeepSeek same-session scoped PASS with zero findings |

The controller checked the served models and effort, exact inputs, check codes, terminal output, tool traces and session continuity. The final two verifications read the exact candidate's changes and dependencies. DeepSeek Flash High is uncalibrated on IronAFS. Its second-fix runs began off-peak, and the owner separately allowed one immediate peak start for the final two-line verification. The scheduled launch was cancelled before dispatch. These checks cover the issue brief. The later current-text agreement, #276 design and security reviews, and execution of D's cases have their own evidence.

## Findings and convergence

- **Valid purge reports.** The first-fix brief's blanket prohibition on changing authority conflicted with its required observation of a valid failed-purge report. The second fix carries the IC3.6 exception, restricts it to the prescribed grant withdrawal and retains the ban on context selection and minting. Criterion 8 expressly observes revocation in every context. The earlier pre-existing correctness defect is closed. Two second-fix findings about omitted observations were withdrawn after the surrounding lines were supplied.
- **Scope end and D evidence.** Pre-existing contract and evidence gaps concerned the route-defined event, the grounds revoking both token-bearing and anonymous handles, the reach of Linux FLUSH and FSYNC, and the distinction between B's deciding experiments and D's built-design observations. The second fix carries the conditions in IC3.5, IC3.8, IC5.4 and T-C14, including the positive-C determination for an anonymous handle on a surviving binding. The exact T-C14 passage supported the draft's amendment and trace alternatives. DeepSeek withdrew its revocation-ground finding. The per-row venue and actual supplier work are stated, and DF5b retains its separate store, recovery and mutating-cancel qualification.
- **Tokenless attribution and review gates.** The second fix requires evidence of selecting the actual context under IC3 before applying its tokenless result and names the accepted source restrictions in ADR 0007. It separates class S brief reviews, exact filing, the later current-text agreement and the design and security reviews under #276's four-text split. The independent `agy:gemini-4-carbon-high` High judgement reviewed the difference between “strongest tier” and “strongest row”. It ruled that no contract finding holds. The controller checked #276's own review requirement and the model-routing row and its precedence rule in workflow §2.
- **Third-fix scope and result.** Both source follow-ups confirmed a citation minor shared by lines 38 and 101. VFS contract §5.6 point 1 declares the operation. §5.10 points 5 and 6 specify the handling and validity of the failed-purge report. After the two-fix stop, the owner separately replied “Permit GPT‑6.2 Sol to correct only DF5a lines 38 and 101 at `4dd47946f1c5`”. The recommendation was limited to those citations because the judgement and source checks had left no open correctness or contract finding. The third fix added those two references and preserved all other bytes and fields. Both seats verified it with zero findings.

The full and focused second-fix checks and the source dispositions narrow the finding set from open contract issues to the two-line citation correction. Both reviewers closed that correction at the final pin. It introduced no confirmed defect in its verified scope.

## Counts

- Five attested primary brief checks across the fix revisions, three GLM and two DeepSeek. One of each covers the final pin. Two separately recorded same-pin source follow-ups and one independent judgement contributed to finding closure. The two earlier inconclusive Sol reports supplied findings.
- The count of acceptance defects found at pickup or in code review is pending pickup.

Written by codex:gpt-6.2-sol for the maintainer.
