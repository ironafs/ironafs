<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #403, ADR 0010

Class S. [ADR 0010](../adr/0010-linux-role-id-and-capability-validators.md)
proposes two additions to the Firm validator list. The reviews took
place on 2026-12-14. The design and first change review used base
`eabcb08b55899977ed9f8f7860b29a0d1672dbc5`. Both whole-change reads used
the target base recorded with their pins below.

## Review routing

At `main` `b0ef67c1`, `docs/workflow.md:267–268` pins ordinary class S
reviews at `glm-5.3` high and DeepSeek default. The Strongest row for
architecture ADRs and security reviews pins `glm-5.3` max and DeepSeek
max. Line 310 allows `glm-5.4` only by owner's choice for the seat.
The owner chose `glm-5.4` for final seats in this period.

The classification of ADR 0010 as an architecture ADR is undecided.
The controller applies the Strongest row conservatively.
The DeepSeek change review ran at max and the Gemini security seats ran
at `gemini-4-neon-high`, both Strongest pins. The `glm-5.3` high design
and change seats are ordinary-tier. The
[Strongest-row GLM seat](#strongest-glm-whole-change-read) served
`glm-5.4` at max and passed at the pins below.
No Claude seat ran under the owner's "No Claude subagents" instruction
for this period.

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
verdicts cover `f3b00536`. See the later rounds for verification and
the [ADR's acceptance evidence](../adr/0010-linux-role-id-and-capability-validators.md#acceptance-evidence)
for the remaining gates.

## Fix round 1 verification

DeepSeek Flash (`deepseek:deepseek-flash`) verified fix commit `9bf2c9df`
off-peak at max effort. The verdict was PASS (uncalibrated on IronAFS).
The seat verified six distinct findings across eight rows. The two
duplicate pairs were GLM 1 / DeepSeek 1 and GLM 2 / DeepSeek 5.
Verification found one new minor. Evidence below uses the fix pin
`9bf2c9df` unless another revision is named.

| Verified fix | Acceptance evidence |
|---|---|
| DeepSeek 1 and GLM 1 | `docs/reviews/2026-12-14-403-validator-adr.md:1–95` is the new record. `docs/reviews/README.md:153` indexes it. ADR 0010 at `9bf2c9df`, lines 311–312, links it and :409–416 requires both recording locations. ADR 0002:204–212 sets the review-record rule. |
| DeepSeek 2 | The sweep at ADR 0010:384–385 now covers ADR 0005:1417–1418,1573–1576 (sheet 23 safe validator and fuzz and stand-in obligations), and ADR 0008:13–18,106–110 (Context and Alternatives), checked at `eabcb08b`. |
| DeepSeek 3 | ADR 0010:333 and this record at :22 carry the DeepSeek design verdict's calibration label. The inconclusive calibration is at `docs/reviews/2026-12-01-48-deepseek-calibration.md:6`, supporting the label required by `docs/workflow.md:340–343`. |
| DeepSeek 4 | ADR 0010:343–348 tags each design finding. This record at :29–34 and :71–80 tags the design and change findings with the fields required by `docs/workflow.md:481–484`. |
| DeepSeek 5 and GLM 2 | ADR 0010:409–416 requires the platform, date, actual output, exit 0 and unchanged census for both targeted checks, plus a rerun if the base moves. |
| DeepSeek 6 | ADR 0010:21 and :149–151 point to the definitions at `crates/ironafs-os/src/peer.rs:205` and `crates/ironafs-os/src/peer/tests/invariants.rs:102`. The earlier targets pointed to the read struct and fixture setup. |

| Finding | Tags | Disposition and evidence |
|---|---|---|
| Minor. The calibration citation in the DeepSeek 3 disposition pointed to blank line 7. | `origin: fix round 1`, `kind: other` | Fixed in `b984b780` by citing line 6, which records the inconclusive calibration. |

## Whole-change read and fix round 2

On 2026-12-14 `glm:glm-5.4` served at high and returned PASS with
seven minor findings (uncalibrated on IronAFS). The lane reported 27
files read and gave no quota headroom. The read pinned the target base
`b0ef67c152772909fd8e67bee471d72080aed43c`, PR head
`b984b780eca52e1ef98456f561fe1f11be5cef42` and candidate squash tree
`30dd66a9ffec6c31f78f06d09657915b90e774d6`. The seat checked the changed
blobs against the inlined diff. It reported that the target base and
candidate squash tree were unavailable in its checkout and it could
not run the targeted checks there. The fix round reproduced this pinned
candidate tree locally with `git merge-tree --write-tree b0ef67c1 b984b780`.

### Files read

The lane's files-read list groups the CI and coding standards references
and includes the Git pin check.

- ADRs 0005, 0008 and 0010 and `docs/adr/README.md`.
- This record, the reviews index, the ADR 0005 review and the DeepSeek
  calibration record.
- `docs/specs/testing.md`, `docs/workflow.md`, coding standards rules
  15 and 20, and the relevant lines in `.github/workflows/ci.yml` and
  `.github/workflows/ci-main.yml`.
- `crates/xtask/src/fuzz/manifest.rs`, its tests and self-test,
  `crates/xtask/src/fuzz/registry.rs` and `crates/xtask/src/os/inventory.rs`.
- `crates/ironafs-os/sites.json`, `fuzz/decoders.tsv`, and the `statvfs`
  and `clock` fuzz targets.
- `crates/ironafs-os/src/peer/tests/invariants.rs`, `linux_peercred.rs`,
  `peer.rs`, `unix_nodump.rs`, `dump.rs` and `fdpass.rs` in that crate.

The seat also read Git history to confirm the head and its source pin.

### Dispositions and acceptance evidence

| Finding | Tags | Disposition and evidence |
|---|---|---|
| W1, minor. The ADR itself omitted the first change review and its fix verification. | `origin: fix round 1`, `kind: contract` | Fixed. The ADR's [change review](../adr/0010-linux-role-id-and-capability-validators.md#change-review-round-1) gives the seats, findings and dispositions, and its [fix verification](../adr/0010-linux-role-id-and-capability-validators.md#fix-round-1-verification) gives the verdict and new minor's disposition. These sections satisfy the rounds rule in [the ADR index](../adr/README.md#what-every-adr-contains). |
| W2, minor. The new harnesses could not directly reuse the private `u32_at`. | `origin: pre-existing`, `kind: contract` | Fixed in [Owned fixtures and D9 bounds](../adr/0010-linux-role-id-and-capability-validators.md#owned-fixtures-and-d9-bounds). The controller confirmed the private definition at `crates/ironafs-os/src/peer/tests/invariants.rs:102`. The implementation moves that reader to shared test support used by the peer fixture and both new harnesses. The new harnesses check exact width before using it. |
| W3, minor. The range check left its operands ambiguous. | `origin: pre-existing`, `kind: contract` | Fixed in [Wrapper and validator boundaries](../adr/0010-linux-role-id-and-capability-validators.md#wrapper-and-validator-boundaries), consistent with [Expected outcomes](../adr/0010-linux-role-id-and-capability-validators.md#expected-outcomes). The controller confirmed the ambiguity at `b984b780`. Only expected UID and GID are range-checked. The actual IDs are compared for equality, and an actual zero or `0xffffffff` yields `Mismatch` with valid expected IDs. |
| W4, minor. ADR 0008's status cross-reference lacked a Review note and index entry for the supplement. | `origin: pre-existing`, `kind: consistency between parts` | Fixed. ADR 0008's [dated Review note](../adr/0008-os-validator-fuzz-targets.md#status-cross-reference-2026-12-14) and its [index row](../adr/README.md) record the prospective supplement and its accepted base. The ADR 0008 appendix is byte-identical to the one at `b984b780`. |
| W5, minor. Eight finding rows appeared to conflict with six verified fixes. | `origin: fix round 1`, `kind: consistency between parts` | Fixed in [Fix round 1 verification](#fix-round-1-verification). It identifies six distinct findings across eight rows and names both duplicate pairs. |
| W6, minor. Fix round 1 lacked per-fix acceptance evidence. | `origin: fix round 1`, `kind: contract` | Fixed in [Fix round 1 verification](#fix-round-1-verification). The six evidence rows cite the verified text at `9bf2c9df` and the source that establishes each fix, following [workflow §3 step 7](../workflow.md#3-how-a-change-runs). |
| W7, minor. Final review, check results, owner acceptance and merge evidence were outstanding. | `origin: pre-existing`, `kind: contract` | Recorded this read at its pins and the check results in [Acceptance evidence](../adr/0010-linux-role-id-and-capability-validators.md#acceptance-evidence). The Strongest-row read is [recorded below](#strongest-glm-whole-change-read). Owner acceptance, the squash merge and reviewed-tree equality remain pending. |

## Strongest GLM whole-change read

On 2026-12-14 the Strongest-row `glm` seat served `glm-5.4` at max
and returned PASS with four minors (uncalibrated on IronAFS). The lane
reported 29 files read and gave no quota headroom. The target base was
`b0ef67c152772909fd8e67bee471d72080aed43c`, the PR head was
`31c0913c212d92d608667f9b26d26104dd87dd5e`, and the candidate squash
tree was `ffcdc05585d0ffeb8ab5f4935dbe802a5d92081c`. The seat checked
the checkout against the supplied diff. The base and candidate objects
were unavailable in its checkout. The fix round reproduced the
candidate with `git merge-tree --write-tree b0ef67c1 31c0913c`.

### Files read

- ADRs 0005, 0008 and 0010, the ADR index, this record, the reviews
  index, the ADR 0005 review and the DeepSeek calibration record.
- The testing spec, workflow, both CI workflows and `REUSE.toml`.
- The OS inventory, fuzz registry, tracked seed listing,
  `ironafs-os_statvfs` target, and the manifest, registry and inventory
  readers in `xtask`.
- The OS crate's `peer.rs`, `linux_peercred.rs`, `unix_nodump.rs`,
  `dump.rs`, `fdpass.rs`, peer and space invariants and space seed
  replay. The lane counted its Git history and diff inspection in
  the read list.

## Convergence and permission for fix round 3

All seats reported zero blockers. The table counts open confirmed
correctness or contract findings at each seat's report, before that
report's dispositions. The design and change reviews have separate
counts.

| Seat | Blockers and majors over time | Open correctness or contract findings at the seat |
|---|---|---|
| GLM design and deferral refutation, `glm-5.3` high | 0 blockers and 0 majors in both reads | 0 in both reads |
| DeepSeek design, `deepseek-flash` max | 0 blockers and 0 majors | 2 contract minors, fixed in design v2 |
| Gemini design and change security, `gemini-4-neon-high` high | 0 blockers and 0 majors in both reads | 0 in both reads. The design's parser finding was a missing mechanism. The refutation seat accepted the deferral to #282. |
| GLM change and whole-change reads | 0 blockers and 0 majors at `glm-5.3` high, `glm-5.4` high and `glm-5.4` max | 2, then 5, then 3 contract findings. The change seat's two findings duplicate DeepSeek findings. The remaining three are M1, M3 and M4 below. |
| DeepSeek change and fix round 1 verification, `deepseek-flash` max | 0 blockers in both reads, majors fell from 2 to 0 | 5 contract findings fell to 0. The verification found one citation minor. |

Fix round 2 introduced two of the four Strongest-read findings. M1
became due when the second fix round finished, and M2 concerns the
citation added in that round. M3 concerns wording from the original
ADR, and M4 concerns the original comparison requirement. The findings
narrowed from change-round contract majors and implementation wording
to three review-record points and one harness wording clarification.
The dispositions below resolve the three open contract minors on
the author's check.

The controller requested and recommended one fix round for M1–M4. The
owner approved it for #403 on 2026-12-14, including the M3 clarification
of the `check_input` sentence in ADR 0010. The remaining fixes were
record-only. Before editing, the controller checked the note against the
pinned verdicts. Majors had fallen to zero, and the last fix introduced
one citation issue and one newly due record. The remaining findings
could be addressed within the existing decisions.

### Fix round 3 dispositions

| Finding | Tags | Disposition and evidence |
|---|---|---|
| M1, minor. The convergence note was missing. | `origin: fix round 2`, `kind: contract` | The note above gives the per-seat trends, open findings, origins and permission required by [workflow §3 step 7](../workflow.md#3-how-a-change-runs). The [ADR Review](../adr/0010-linux-role-id-and-capability-validators.md#strongest-glm-whole-change-read) links to it. |
| M2, minor. The review-record link citation needed an exact pin. | `origin: fix round 2`, `kind: consistency between parts` | The row names `9bf2c9df`. The Git blob at that commit has the link and continuation at 311–312, with blank line 313. |
| M3, minor. The harness sentence implied a shared `check_input`. | `origin: pre-existing`, `kind: contract` | The ADR gives each harness its own `check_input` calling `check_twice`. The existing definitions follow that pattern at `crates/ironafs-os/src/fdpass/tests/invariants.rs:193–194`, `peer/tests/invariants.rs:201–202`, `space/tests/invariants.rs:60–61` and `clock/tests/invariants.rs:95–96` within the same source directory. The shared helper is at `crates/ironafs-os/src/tests/determinism.rs:12`. |
| M4, minor. The required manual comparison was absent. | `origin: pre-existing`, `kind: contract` | The [consistency pass](#consistency-pass) records the source, governing text and registry comparisons and their result. |

### Convergence and permission for fix round 4

On 2026-12-14 `glm:glm-5.4` at max verified fix round 3 over
`1f35904e230d9983e5b26bf68c516a58aff34828..6f3e7de3ec4d95385b04393783f39d43f0f8953c`
and returned PASS (uncalibrated on IronAFS). Blockers and majors stayed
at zero for that seat. The three previous contract minors were fixed.
Fix round 3 introduced both new minors, one about agreement between
the approval note and the ADR wording (N1) and one open contract
finding about consistency-pass evidence (N2). Both concern the review
record.

The controller checked the updated note and recommended one record-only
round for N1 and N2. The owner approved that round for #403 on
2026-12-14. On 2026-12-14, `glm:glm-5.4` at max verified the N1 and N2
dispositions on the fix round 4 patch (SHA-256 prefix `3566b9c19cdb5a70`).
The verdict was PASS with no new findings (uncalibrated on IronAFS).

| Finding | Tags | Disposition and evidence |
|---|---|---|
| N1, minor. The permission note described fix round 3 as record-only. | `origin: fix round 3`, `kind: consistency between parts` | The round 3 note records the owner's approval of the M3 exception. ADR 0010's harness sentence and the M3 disposition show the scope of that exception. |
| N2, minor. The consistency pass omitted coverage and CI status. | `origin: fix round 3`, `kind: contract` | The [consistency pass](#consistency-pass) records the pinned empty verdict list, both verdict roles' coverage and the PR CI check. |

### Fix round 5

The controller checked the updated note before fix round 5. Blockers
and majors had stayed at zero since round 3. Fix round 4 introduced F1
and F2, both record-only. The controller requested one record-only
round for F1 and F2 and recommended it over landing with the wrong
credit or editing without verification. The owner approved that round
for #403 on 2026-12-14 at 12:03 PST.

On 2026-12-14 `glm:glm-5.4` at max returned PASS (uncalibrated on
IronAFS) in scoped verification of fix round 5. The seat confirmed F1
and F2 were fixed and reported one new minor, F3.

| Finding | Tags | Disposition and evidence |
|---|---|---|
| F1, minor. The fix round 4 disclosure gave the wrong served model ID. | `origin: introduced by fix round 4`, `kind: other` | Corrected the disclosure to `codex:gpt-6.2-sol`, which the session header and all 24 rollout model entries identify as the served model. |
| F2, minor. The fix round 4 verification status still said pending. | `origin: introduced by fix round 4`, `kind: consistency between parts` | Recorded the scoped PASS on N1 and N2 with no new findings in the fix round 4 note above. |
| F3, minor, `glm:glm-5.4` at max. “The round 5 permission note records only the owner's answer ... It omits the controller's request, its recommendation, and the controller's check of the updated note before that round, which docs/reviews/README.md:176-179 and docs/workflow.md:501-503 require”. | `origin: introduced by fix round 5`, `kind: consistency between parts` | Fixed in this record-only edit under the stop rule. The updated note above records the controller's check, request and recommendation and the owner's dated approval. |

Under the stop rule, the count stopped after fix round 5 with only
minor findings, and this record-only edit fixes F3.

## Consistency pass

Commit: 6f3e7de3ec4d95385b04393783f39d43f0f8953c

The controller compared merged candidate `1f35904e` with target base
`10f3901a`. The non-author GLM max seat's comparison at `31c0913c`
covered the same OS boundaries, governing rules and active registry.
The base movement left those inputs byte-identical to the previous
candidate. The archived seat compared the pinned diff and its checkout.

| Comparison | Result |
|---|---|
| Production boundaries and the proposal | The controller traced the owned result checks at `peer.rs:205` and the dump reset sequence at `dump.rs:87–110` in `crates/ironafs-os/src/`. GLM also checked those citations and the existing wrapper and fixtures. They supply the precedent for copying foreign results into owned inputs for safe checks. Both proposed validator boundaries exist only in ADR 0010 and have zero current callers. |
| Governing text and fixtures | The controller and GLM compared ADR 0005 §6.5, ADR 0008 and testing spec D9 with ADR 0010. The proposal extends the enumerated validators and retains the owned-input, top-level fuzz and Miri rules. Each proposed fixture has eight 32-bit fields, so both prospective rows specify D9 `fixed_width 32`. The accepted ADR 0008 appendix still governs the active entries. |
| Inventory and registry | The controller and GLM compared the 24 inventory rows, ten implemented IDs, four active OS targets and six `none` classifications with ADR 0005 and the ADR 0008 appendix. Target bounds and `none` reasons agree with `fuzz/decoders.tsv`. Both proposed IDs are absent from the active inventory and registry. `check-fuzz-manifest` still reads the ADR 0008 appendix. |

The merge-base reuse report at base
`10f3901a3bd75917f1398adda48fe06bdf53f5ad` and head
`6f3e7de3ec4d95385b04393783f39d43f0f8953c` has zero added or changed
definitions. It uses score floor 40 and a cap of five candidates per
definition, with zero candidate rows or cuts. At these pins the non-author
verdict writer has zero identities to label, and the second non-author
verifier has zero labels or reasons to check. Both verdict roles are
unassigned for the empty list and have no served model pins. The manual
comparison by the controller and the `glm:glm-5.4` max seat found
agreement across the production boundaries, governing text and registry.

A local `cargo --locked xtask reuse-report --require 10f3901a 6f3e7de3` exited 0
with `no verdicts required`. PR #404 CI is pending for this round. It
runs `cargo --locked xtask reuse-report --require <base_sha> <head_sha>`
with the PR base and head.

Written by codex:gpt-6.2-sol for the maintainer.
Fix round 4 corrections written by codex:gpt-6.2-sol for the maintainer.
Fix round 5 corrections written by codex:gpt-6.2-sol for the maintainer.
