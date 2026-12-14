<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #403, ADR 0010

Class S. [ADR 0010](../adr/0010-linux-role-id-and-capability-validators.md)
proposes two additions to the Firm validator list. The design and ADR
reviews took place on 2026-12-14 against repository base
`eabcb08b55899977ed9f8f7860b29a0d1672dbc5`.

## Pre-code design review

The round 1 design had SHA-256 prefix `58fc5f00f8f076b0`. One fix round
produced v2, prefix `7947d38a79642515`. Codex wrote the design and
corrections using `gpt-6.3-astra` and `gpt-6.2-sol`. Zhipu, Google and
DeepSeek were eligible as non-author families. The archived results
give no quota headroom for these seats.

| Seat | Agent and served model | Effort | Verdict |
|---|---|---|---|
| Design, v1 | `glm:glm-5.3` | high | PASS, no findings (uncalibrated on IronAFS) |
| Second design family, v1 | `deepseek:deepseek-flash` | max | PASS, three minors (uncalibrated on IronAFS) |
| Security, v1 | `gemini:gemini-4-neon-high` | high | PASS, one minor (uncalibrated on IronAFS) |
| Refutation, v2 parser deferral | `glm:glm-5.3` | high | PASS, #403 deferral accepted (uncalibrated on IronAFS) |

GLM served the design and refutation seats at high. The refutation
verdict covers the deferral and its disposition at the source pin.

| Finding | Tags | Disposition and evidence |
|---|---|---|
| Gemini 1, minor. The appendix reader could skip malformed lines and headers, re-enter a duplicate appendix, keep parsing after a subheading and discard a target's reason. | `origin: pre-existing`, `kind: missing mechanism` | Confirmed in `crates/xtask/src/fuzz/manifest.rs:245–301` and `crates/xtask/src/os/inventory.rs:757–780,854–886`. Deferred to #282's Appendix parser validation item. Before integration, specify validation for both ADRs and add controls for missing or escaped closing pipes, trailing whitespace, malformed headers, nonempty target reasons, duplicate headings and unexpected subheadings. Existing controls are at `crates/xtask/src/fuzz/manifest/self_test.rs:425–431,485–498` and `crates/xtask/src/fuzz/manifest/tests.rs:53–70`. |
| DeepSeek 1, minor. Reproducing the source checks through a moving ref could read a different tree. | `origin: pre-existing`, `kind: contract` | Fixed in v2 by using the immutable commit for all source reads. Comparing the cited sources with `27b23d19` yielded an empty diff. The pinned inventory has 24 rows and ten implemented IDs. |
| DeepSeek 2, minor. The explicit acceptance plan could be read to require one consistency seat and no author report or caller evidence. | `origin: pre-existing`, `kind: contract` | Fixed in v2 by naming both author reports, caller checks, the controller's pinned report, the non-author writer, the second non-author verifier and the CI check. The requirements are at `docs/workflow.md:405–433,456–459`. |
| DeepSeek 3, minor. #403 omitted a source-doc disposition for the future ID-changing site. | `origin: pre-existing`, `kind: consistency between parts` | Fixed in v2 by naming both #394 Working changes at `docs/adr/0005-ironafs-os.md:771–773` and `crates/ironafs-os/src/unix_nodump.rs:14–18`. The omission in #394 itself was refuted by its design v3 line 154 and issue lines 65–67. The existing reset checks are at `crates/ironafs-os/src/dump.rs:87–110`. |

The refutation seat ruled that the parser defect was real and the
deferral met both workflow conditions. The live table is well formed
at `docs/adr/0008-os-validator-fuzz-targets.md:202–215` and
`crates/xtask/src/fuzz/manifest.rs:41–46` pins it as the checker's
sole source. The proposal adds a dormant supplement, so the
acceptance criteria hold while #282 specifies enforcement. The seat
accepted the named supplier, the pre-integration gate and controls,
and the pinned source evidence in the disposition.

The v2 clarification separates the retained rule and the list at the
closing parenthesis in `docs/adr/0005-ironafs-os.md:2488` and spells out
the DNS fixture and Miri obligations at lines 2489–2493. The design
dispositions checked the archived issue, design and approval snapshots
and the published Linux references that the offline seats marked
uncertain. Target ABI proof and executable evidence belong to #282
after site acceptance.

## Change review round 1

The three independent seats reviewed
`eabcb08b55899977ed9f8f7860b29a0d1672dbc5..f3b00536e86d25849b0d4761668e7e34d6594664`.
GPT wrote the design and ADR. Zhipu, DeepSeek and Google supplied the
first change, second-family and security seats. On this document
change GLM served at high and its code-review calibration does not
cover the seat. The archived results give no quota headroom.

| Seat | Agent and served model | Effort | Verdict |
|---|---|---|---|
| First change review | `glm:glm-5.3` | high | PASS with two minor findings (uncalibrated on IronAFS) |
| Second family | `deepseek:deepseek-flash` | max | fail (changes requested), two majors and four minors (uncalibrated on IronAFS) |
| Security | `gemini:gemini-4-neon-high` | high | PASS, no findings (uncalibrated on IronAFS) |

Line numbers for the findings refer to the reviewed head. The
supersession sweep's source citations use the repository base.

| Finding | Tags | Disposition and evidence |
|---|---|---|
| GLM 1, minor. ADR 0010:404–428 omitted the review-record location. | `origin: pre-existing`, `kind: contract` | Fixed with DeepSeek 1. #403 lists `docs/reviews/` and design v2 migration item 2 requires both locations. The ADR's Review links this indexed record and Acceptance evidence requires both. |
| GLM 2, minor. ADR 0010:406–411 omitted run evidence fields and a rerun when the base moves. | `origin: pre-existing`, `kind: contract` | Fixed with DeepSeek 5. Acceptance evidence repeats design v2 migration item 2's platform, date, actual output, exit 0, unchanged census and base-movement reruns for both xtask commands. |
| DeepSeek 1, major. The tree lacked the indexed review record and the ADR's Review and acceptance requirements omitted it. | `origin: pre-existing`, `kind: contract` | Fixed with GLM 1. The new file, its index entry, ADR link and acceptance wording follow #403's file list, design v2 migration item 2 and ADR 0002's Review records section. |
| DeepSeek 2, major. ADR 0010:380–383 omitted the live sheet 23 reference and ADR 0008's Context and Alternatives references. | `origin: pre-existing`, `kind: contract` | Fixed after rerunning the sweep. The ADR accounts for ADR 0005:1417–1418 and the end of the related Test citation at 1576, and ADR 0008:13–18,106–110. Their owned-input, testing and classification rules retain their scope. |
| DeepSeek 3, minor. ADR 0010:330 omitted the DeepSeek design verdict's calibration label. | `origin: pre-existing`, `kind: contract` | Fixed in the ADR and this record. `docs/workflow.md:340–343` requires the label, and `docs/reviews/2026-12-01-48-deepseek-calibration.md:6` records the inconclusive calibration. |
| DeepSeek 4, minor. ADR 0010:340–345 omitted finding tags. | `origin: pre-existing`, `kind: contract` | Fixed in both records using the origin and kind fields required by `docs/workflow.md:481–484`. |
| DeepSeek 5, minor. ADR 0010:406–414 omitted the run evidence fields and base-movement reruns. | `origin: pre-existing`, `kind: contract` | Fixed with GLM 2. The ADR now records the requirements for both commands in Acceptance evidence. |
| DeepSeek 6, minor. ADR 0010:21 and :150 linked to the socket read struct and fixture setup. | `origin: pre-existing`, `kind: consistency between parts` | Fixed the links to `stream_checked` at `crates/ironafs-os/src/peer.rs:205` and `u32_at` at `crates/ironafs-os/src/peer/tests/invariants.rs:102`. At the reviewed line 58 the fixture destructures the byte array after the fill loop at lines 54–57. |

The change seats flagged archive and execution limits. The pinned
design dispositions carry the archive checks. The ADR specifies
immediate dump reset after required errno capture, exclusive
storage for each capability call and a single-threaded launcher.
The reviewed proposal
keeps ABI proof, executable evidence and target activation gated as
described in the ADR.

Round 1 had no blockers. DeepSeek's two majors and the minor findings
from both change seats have dispositions in fix round 1. The three
verdicts cover `f3b00536`. Final-tree review and the owner's acceptance
remain pending.

## Fix round 1 verification

DeepSeek Flash (`deepseek:deepseek-flash`) verified fix commit `9bf2c9df`
off-peak at max effort. The verdict was PASS (uncalibrated on IronAFS).
All six prior findings were fixed. Verification found one new minor.

| Finding | Tags | Disposition and evidence |
|---|---|---|
| Minor. The calibration citation in the DeepSeek 3 disposition pointed to blank line 7. | `origin: fix round 1`, `kind: other` | Fixed in this commit by citing line 6, which records the inconclusive calibration. |

Written by codex:gpt-6.2-sol for the maintainer.
