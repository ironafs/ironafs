<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #401, ADR 0011

Class S. [ADR 0011](../adr/0011-linux-abi-headers-before-implementation.md)
proposes partial supersession of ADR 0005's Linux ABI header mirror rule.
On 2026-12-14 at 10:50 PST the owner parked the record patch rounds and
directed one rewrite from the seat verdicts, fix evidence and owner
decisions. This is a redesign of the review record under workflow §3
step 7. Its fix-round count starts anew. The earlier reviews retain
their original scopes and verdicts.

The target base is `10f3901a`. The final candidate for landing is the
head that carries this entry, and its tree. The [fresh whole-change
reads of the rewrite](#fresh-whole-change-reads-and-fix-round-1) preceded
the fixes below.

## Seat routing

The controller applied the Strongest row conservatively while the
classification of ADR 0011 as an architecture ADR remained undecided.
At main `10f3901a`, workflow line 268 pins Strongest GLM at
`glm-5.3` max, DeepSeek Flash at max where eligible, and security at
Gemini Neon high when Gemini holds that seat. Under line 310, the
owner chose `glm-5.4` for final seats in the 2026-12-14 review period.
The preferred Claude Mythos 5.2 security seat was unavailable under the
owner's standing “No Claude subagents” instruction. The dispatch records
give no quota headroom. [Workflow model routing](../workflow.md#model-routing)

DeepSeek's max design and verification runs supply the Strongest
pre-code design coverage. Gemini's security reviews and verifications
use its Strongest pin. The GLM 5.4 max and DeepSeek Flash max whole-change
reads supply the Strongest change seats at `ec19c429`. The GLM 5.3 high
design, refutation, brief and change seats, the Gemini brief seats, and
the DeepSeek Flash high change and scoped verification seats are
ordinary-tier extras. Gemini Neon high is the same pin on the two rows
for these roles. DeepSeek's ordinary default served effort was high.
The max scoped runs use the Strongest-tier pin, subject to the
finding-seat rule for each scope.

Codex CLI models `gpt-6.3-astra` and `gpt-6.2-sol` wrote the
converged design. Codex CLI model `gpt-6.2-sol` drafted the ADR and the
issue briefs. OpenAI is excluded from the independent seats. GLM,
DeepSeek and Gemini reviewed the work and contributed no retained
design or decision text. The calibration labels below apply to
document and review-record seats. GLM 5.4 max has separate IronAFS code-review calibration.
[GLM 5.4 max calibration](2026-11-24-glm54-max-pin.md)

## Pre-code design and fix rounds

The design used repository pin `eabcb08b55899977ed9f8f7860b29a0d1672dbc5`.
The SHA-256 prefixes are v1 `827dbfc49d6aeadd`, v2
`27e0e4b97d002c47`, v3 `d78fe2e0923976723` and v3a
`0e3b8739d971a62b7`. Start times are UTC where recorded. The DeepSeek
and GLM lane gates accepted the completed outputs. Gemini's envelopes
report SUCCESS and give the structured review verdicts below.

| Scope (run label) | Agent ID | Served model | Effort | Row | Run date and UTC start | Verdict |
|---|---|---|---|---|---|---|
| Design v1 (`glm-design`) | `glm` | `glm-5.3` | high | Ordinary | 2026-12-14 10:02:59 | PASS, two ungraded observations<br>uncalibrated on IronAFS |
| Design v1 (`deepseek-design`) | `deepseek` | `deepseek-flash` | max | Strongest | 2026-12-14 10:02:59 | FAIL, two majors and one minor<br>uncalibrated on IronAFS |
| Design v1 security (`gemini-security`) | `gemini` | `gemini-4-neon-high` | high | Strongest | 2026-12-14 | FAIL, one major and two minors<br>uncalibrated on IronAFS |
| Fix round 1, design v2 (`deepseek-verify`) | `deepseek` | `deepseek-flash` | max | Strongest | 2026-12-14 10:24:39 | PASS, zero findings<br>uncalibrated on IronAFS |
| Fix round 1, design v2 security (`gemini-security-v2`) | `gemini` | `gemini-4-neon-high` | high | Strongest | 2026-12-14 | PASS, one minor<br>uncalibrated on IronAFS |
| Independent v2 deferral refutation | `glm` | `glm-5.3` | high | Ordinary | 2026-12-14 | PASS, one minor. Each mechanism can be deferred, with tracking still open at v2.<br>uncalibrated on IronAFS |
| Fix round 2, v3 deferral re-check (`glm-deferral-issues`, shared with brief review) | `glm` | `glm-5.3` | high | Ordinary | 2026-12-14 10:39:00 | PASS, `deferrals_ok`. Brief findings below.<br>uncalibrated on IronAFS |

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| Design G1, Gemini major. Duplicate decoded keys and misplaced members could escape the mirror check. | origin: pre-existing<br>kind: contract | V2 specifies duplicate checks before lookups at the rows map, row records, status map and code records, plus placement checks. Narrowed on inspection. The existing reader rejects repeated status triples and checks each expression's syntax. Competing well-formed expressions can reach first-match selection in `abi.rs:1239–1245`. The broader recursive member policy is deferred to #405 after independent refutation review. |
| Design G2, Gemini minor. The staged field could treat `null` as absence. | origin: pre-existing<br>kind: contract | V2 requires a string array whenever the key is present. Controls cover wholly approved and implemented rows, non-arrays and non-string elements. Gemini verified v2. |
| Design G3, Gemini minor. A missing implementation record could select the staged mirror. | origin: pre-existing<br>kind: correctness | V2 selects by target status and keeps both the missing-code and header-mismatch diagnostics. It checks malformed arrays independently, including forbidden copies and table failure. Gemini verified v2. |
| Design D1, DeepSeek major. An all-approved row with a mandatory qualified absence probe lacks its inputs. | origin: pre-existing<br>kind: missing mechanism | V2 preserves the live sheet 14 probe. Row 14 retains GNU code as the source of its musl headers, defines and qualified name. `withheld_on_musl` requires that record and a GNU implementation. The live and reviewed #394 rows therefore refute the immediate scope claim. V2 adds a synthetic all-approved contrast and holds that case for #407. DeepSeek verified v2 and GLM independently reviewed the deferral. |
| Design D2, DeepSeek major. The mixed example omitted targets that require different sites. | origin: pre-existing<br>kind: missing mechanism | V2 states the common-site requirement for concurrent implementation. Its synthetic row 11 switch moves source, status and the complete record together and plants stale `prctl`. `os.rs:344–374,707–719` compares the whole recorded set per implemented target. Concurrent unequal sets are deferred to #406. DeepSeek verified v2 and GLM independently reviewed the deferral. |
| Design D3, DeepSeek minor. The source of the independent identity list was ambiguous. | origin: pre-existing<br>kind: other | V2 identifies the single ordered inventory `EXPECTED` list and `Table.expected` as the mechanism for sharing it with the contract tests. DeepSeek verified v2. |
| Design L1, GLM observation. Malformed shells and zero-site records fail at different stages. | origin: pre-existing<br>kind: other | V2 distinguishes parser refusal of malformed shells from status-check refusal of a parseable code record on a wholly approved row. |
| Design L2, GLM observation. The self-test citation ended inside the raw-read control. | origin: pre-existing<br>kind: other | V2 cites `crates/xtask/src/os/self_test.rs:262–346`, including the raw-read variant. |
| V2 security minor, Gemini. Misplaced-member rules left their key set open. | origin: introduced by design fix round 1<br>kind: contract | V3 fixes the exact decoded keys and paths. The mirror and record paths are `rows[*].approved_headers`, `rows[*].code.headers` and `rows[*].code`. The eight code-only children are `module`, `defines`, `qualified`, `expressions`, `extern_blocks`, `impls`, `c_facts` and `stand_in`. The three legitimate `blocks` paths resolve at `inventory.rs:264,305,536` in the current reader. Traversal includes unread and repeated members. ADR point 2 carries the rule, covered by Gemini's change security PASS. #405 holds the wider policy. |
| V2 refutation minor, GLM. The three deferrals lacked named suppliers and blocker links. | origin: introduced by design fix round 1<br>kind: contract | V3 lines 104, 120 and 130 name each supplying brief, decision, evidence and first dependent work. GLM's `deferrals_ok` re-check accepted that text and the reciprocal dependency triggers in the briefs. The issues were filed as #405–#407. GitHub blocker metadata remains unverified. |

| Issue | Deferred decision and deciding evidence | First dependent work |
|---|---|---|
| #405 | Recursive duplicate and unknown-member policy. Compare equal and conflicting decoded keys and near misses through both readers, including first-match ABI expressions. | First checker or schema issue relying on policy beyond #401's exact keys. |
| #406 | Exact agreement for concurrent targets with different required sites. Compare the shared record with Linux and macOS requirements for row 11, including C facts, operands and stand-ins. | First concurrent unequal-set implementation, such as adding macOS to row 11 while retaining Linux. |
| #407 | Allow or prohibit a wholly approved row with mandatory qualified absence proof. Compare the live GNU-implemented row 14 with a wholly approved fixture, including the empty ABI selection path. | First addition or status change that would leave all targets approved with a mandatory qualified probe. |

#402's scoped staging checks and the reviewed #394 rows leave these
triggers for later work. The design's blocker/major counts were 0/2 to
0/0 for DeepSeek, 0/1 to 0/0 for Gemini and 0/0 throughout for GLM.
V2 had two new contract minors, on key placement and the deferral
record. V3's exact paths and named suppliers address both. The
in-scope correctness and contract findings went to zero after
disposition. The design stopped after two fix rounds.

## Follow-up issue briefs

The briefs were reviewed on the design's repository pin. Brief v1,
v2 and v3 have SHA-256 prefixes `840b723b906c29f8`,
`fd06ecfef72444d3` and `185d364077c5fe4d`. V3a of the design links
to brief v2 at the three reviewed anchors. The filed #405–#407 bodies
use brief v3.

| Scope (run label) | Agent ID | Served model | Effort | Row | Run date and UTC start | Verdict |
|---|---|---|---|---|---|---|
| Brief v1 (`glm-deferral-issues`) | `glm` | `glm-5.3` | high | Ordinary | 2026-12-14 10:39:00 | PASS, three minors. Shared with the v3 design deferral re-check.<br>uncalibrated on IronAFS |
| Brief v1 (`gemini-deferral-issues`) | `gemini` | `gemini-4-neon-high` | high | Ordinary | 2026-12-14 | FAIL, five majors and two minors<br>uncalibrated on IronAFS |
| Brief v2 (`gemini-deferral-issues-v2`) | `gemini` | `gemini-4-neon-high` | high | Ordinary | 2026-12-14 | PASS, zero findings<br>uncalibrated on IronAFS |
| Brief v2 (`glm-deferral-issues`, resumed) | `glm` | `glm-5.3` | high | Ordinary | 2026-12-14 10:55:34 | PASS, two new minors<br>uncalibrated on IronAFS |

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| Brief GLM 1, minor. The footer lacked the served model. | origin: pre-existing<br>kind: other | V2 gives `codex:gpt-6.2-sol`. This record gives the Codex CLI route. GLM accepted the fix. |
| Brief GLM 2, minor. Executable evidence lacked a supplier. | origin: pre-existing<br>kind: contract | V2 separates the pinned decision evidence in criterion 2 from execution in the named checker handoffs. GLM accepted both. |
| Brief GLM 3, minor. The ABI citation conflated validation and lookup. | origin: pre-existing<br>kind: other | V2 cites `abi.rs:878–895` for checking every expression name and `1239–1245` for the first-match assertion loop. GLM accepted the corrected spans. |
| Brief Gemini 1, major. Firm changes lacked supersession and sweep requirements. | origin: pre-existing<br>kind: contract | V2 requires the status, index, affected text, sweep and Strongest review for a Firm change. Both seats passed the revised contracts. |
| Brief Gemini 2, major. Closure, baseline and execution handoff were underspecified. | origin: pre-existing<br>kind: contract | V2 names the owner-accepted decisions, merge pins, pinned main as fallback while #402 is open and downstream suppliers by outcome. Both seats passed the revised handoffs. |
| Brief Gemini 3, major. Concurrent agreement omitted ABI facts, operands and Miri stand-ins. | origin: pre-existing<br>kind: contract | V2 adds them to the concurrent target matrix and requires an ABI self-test. #406 retains the mechanism decision. |
| Brief Gemini 4, major. The proposed evidence bypassed the inventory readers. | origin: pre-existing<br>kind: contract | V2 requires malformed JSON exercises through both consumers before row use or C generation. Both verification seats passed v2. |
| Brief Gemini 5, major. Empty selection could skip proof and execution venues were missing. | origin: pre-existing<br>kind: contract | V2 covers empty selection and names the existing Linux GNU and musl jobs. It asks for isolated-header success and failure when the case is allowed, or pre-C-generation refusal when prohibited. |
| Brief Gemini 6, minor. The citations skipped row parsing and repeated status refusal. | origin: pre-existing<br>kind: other | V2 extends the source spans to the row parser, decoded-key lookup and assertion loop. The current reader spans are `inventory.rs:217–231,254–552`. |
| Brief Gemini 7, minor. The live inventory cannot exercise concurrent row 11. | origin: pre-existing<br>kind: consistency between parts | V2 assigns concurrent cases to synthetic nextest and self-test fixtures and the live run to the staging control. |
| Brief v2 GLM 1, minor. Design v3 linked brief v1. | origin: introduced by brief fix round 1<br>kind: consistency between parts | The v3-to-v3a design diff changes all three links to v2, retaining their anchors. |
| Brief v2 GLM 2, minor. Criterion 2 required partial supersession unconditionally. | origin: introduced by brief fix round 1<br>kind: contract | The three v3 criteria require partial supersession and its sweep for a Firm change or extension, or a recorded basis under ADR 0005 §7 for a Working amendment. Both paths require Class S review. |

Gemini's blocker/major count went from 0/5 to 0/0 on v2. GLM stayed
at 0/0 and confirmed the earlier fixes. The two new GLM minors were
handled by recorded minor dispositions under
[ADR 0002](../adr/0002-ai-use-and-attribution.md#decision), with v3a link
inspection and v3 criterion inspection as evidence. These dispositions
used no further seat and add no fix round. The brief contract
findings went to zero after disposition.

## Initial ADR change review and fix round 1

| Scope (run label) | Agent ID | Served model | Effort | Row | Run date and UTC start | Verdict |
|---|---|---|---|---|---|---|
| Change at `b0ef67c1..8ca77362` (`deepseek-change`) | `deepseek` | `deepseek-flash` | high | Ordinary | 2026-12-14 15:31:15 | FAIL, three majors and three minors<br>uncalibrated on IronAFS |
| Same change (`glm-change`) | `glm` | `glm-5.3` | high | Ordinary | 2026-12-14 15:31:15 | PASS, two minors<br>uncalibrated on IronAFS |
| Same change, security (`gemini-security-change`) | `gemini` | `gemini-4-neon-high` | high | Strongest | 2026-12-14 | PASS, zero findings<br>uncalibrated on IronAFS |
| Fix round 1 at `3a1bdadd` (`deepseek-change-verify`) | `deepseek` | `deepseek-flash` | high | Ordinary | 2026-12-14 15:56:26 | FAIL. D1 and D4 open, with V1–V3 new.<br>uncalibrated on IronAFS |

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| Change D1, DeepSeek major. The record lacked Strongest coverage and preferred security-seat availability. | origin: pre-existing<br>kind: other | Round 1 recorded Gemini's security pin and why Claude was unavailable. D1 stayed open in round 1 and the round 2 high rerun. The rewrite records the actual max design seats, Strongest security and Strongest whole-change reads at their own pins. Both fresh whole-change reads and both scoped verifications below passed. |
| Change D2, DeepSeek major. Design v3/v3a verification, fix evidence and convergence were missing. | origin: pre-existing<br>kind: other | Round 1 recorded the `deferrals_ok` re-check, exact paths, v2 brief verdicts, v3a/v3 minor dispositions and convergence. DeepSeek verified this evidence. |
| Change D3, DeepSeek major. The supersession sweep lacked full reads and hit dispositions. | origin: pre-existing<br>kind: other | Round 1 recorded each old-rule file read in full and its disposition. DeepSeek accepted the #402 handoff in round 1 and the later Strongest read raised in-file annotations separately. See the [sweep](../adr/0011-linux-abi-headers-before-implementation.md#supersession-sweep). |
| Change D4, DeepSeek minor. Finding tags, seat identities and routing evidence were incomplete. | origin: pre-existing<br>kind: other | Round 1 added tags and seat details. Round 2 supplied the v2 refutation seat's agent and model. The high rerun accepted D4. The rewrite also gives the served efforts and separates agent IDs from run labels. |
| Change D5, DeepSeek minor. The ADR Review lacked individual findings and dispositions. | origin: pre-existing<br>kind: other | Round 1 added them, verified at `3a1bdadd`. The ADR Review records them through the redesign. |
| Change D6, DeepSeek minor. Prior acceptance and the limits on #402 were implicit. | origin: pre-existing<br>kind: consistency between parts | Round 1 added the self-approval prohibition in point 3 and the no-migration, live-row, file-scope and synthetic-extension limits in Consequences. DeepSeek verified the wording. Gemini reviewed the security delta separately. |
| Change G1, GLM minor. Full-file sweep reads lacked evidence. | origin: pre-existing<br>kind: other | Round 1 recorded the full reads and dispositions in the sweep, as for D3. |
| Change G2, GLM minor. Preferred-seat availability and quota reporting were missing. | origin: pre-existing<br>kind: other | Round 1 recorded the Claude instruction and quota reporting status. The rewrite records the actual routing of the additional design and change seats. |
| V1, DeepSeek major. The initial change seats fell short of the Strongest row. | origin: introduced by ADR fix round 1<br>kind: other | The initial GLM and DeepSeek change seats were ordinary. Two later Strongest reads cover `ec19c429`. The high rerun left V1 open on the round 2 text, which misstated served effort and listed the Strongest reads as pending. The rewrite supplies the actual effort and read pins. Both fresh whole-change reads and both scoped verifications below passed. |
| V2, DeepSeek minor. The plan lacked the owner's choice of GLM 5.4. | origin: introduced by ADR fix round 1<br>kind: other | Round 2 recorded the owner's choice for 2026-12-14 under workflow line 310. The high rerun verified that wording. |
| V3, DeepSeek minor. The design links and filed brief revision were unclear. | origin: introduced by ADR fix round 1<br>kind: consistency between parts | Round 2 reconciled the three v3a links to brief v2 with the filed v3 bodies and the ADR 0002 minor dispositions. Digest and text comparisons supplied the evidence. The high rerun accepted V3. |

## Whole-change reads and carry-forward

Both Strongest reads used base
`b0ef67c152772909fd8e67bee471d72080aed43c`, head
`ec19c42915102e3ed35d8f62ad27b318c41ef237` and candidate squash
tree `2300c085a723e1185d6171b3937806269d6d5e21`. The security delta
`8ca77362..ec19c429` submitted the ADR and review record changes to
Gemini, including “An implementation PR cannot approve its own
header list.”

| Scope (run label) | Agent ID | Served model | Effort | Row | Run date and UTC start | Verdict |
|---|---|---|---|---|---|---|
| Whole change (`glm54-strong`) | `glm` | `glm-5.4` | max | Strongest | 2026-12-14 16:08:56 | PASS, two minors, 16 read entries<br>uncalibrated on IronAFS |
| Whole change (`ds-strong`) | `deepseek` | `deepseek-flash` | max | Strongest | 2026-12-14 16:08:47 | PASS, two minors, 23 read entries. Resumed after the turn cap at 16:26:38 UTC.<br>uncalibrated on IronAFS |
| Security delta (`gemini-security-delta`) | `gemini` | `gemini-4-neon-high` | high | Strongest | 2026-12-14 | PASS, zero findings<br>uncalibrated on IronAFS |

**GLM files read at `ec19c429`.** ADR README (1–109), ADR 0005
(1–60, 430–600, 588–613, 2495–2570), ADR 0011 (1–461), this review
(1–223), review index (153), workflow (240–360, 355–585),
`os/inventory.rs` (150–180, 245–330, 520–550, 935–1080),
`os/inventory/tests.rs` (1485–1545, 1640–1684, reported through 1685
but ending at EOF), `json.rs` (1–200), `os/self_test.rs` (260–349),
`abi.rs` (870–905, 1235–1255) and `sites.json` (all 24 rows).
The seat also read ADR 0005 at the base (550–585, 2505–2525), the two
change-fix diffs for the ADR and record, the head object and the diff
stat from base to candidate.

**DeepSeek files read at `ec19c429`.** ADR README and template, ADR
0005 at base and head (status, points 2, 5.6–5.7, 6 and 7 and review
endings), ADR 0011, ADR 0008 (status, review and sweep), ADR 0009
(status), ADR 0002 (headings), this review, the review index tail,
workflow routing and steps 3–8 including §3a, and AGENTS.md. Checker
sources were `os/inventory.rs`, `os/inventory/tests.rs` (selected
tests and `EXPECTED`), `json.rs`, `os.rs` (allowlist,
`expected_for`, binding selection), `os/binding.rs` (`current_for`),
`os/contract.rs`, `os/contract/tests.rs`, `os/self_test.rs:255–354`,
`abi.rs` (proof selection, declarations, withheld proof and
compilation), `abi/qualified.rs` and `sites.json`. The seat also read
the local history for the design, change and candidate pins and
proposed ADR 0010.

Merge `9cdaf419` brought in main at `10f3901a`, including one
additional row in `docs/reviews/README.md`. Comparing
`b0ef67c1..ec19c429` to `10f3901a..9cdaf419` gave the same
proposal diff after accounting for that inherited row. The step 3
re-check found the governing ADRs, workflow, specs, validator
manifests, live inventory, reader, clause parser, ABI proof and JSON
parser consistent with the original pins. Main's shared checker
helpers preserve the existing self-test command names, fixture cleanup
error precedence and zero fallback for missing token lines.
Repeating the [supersession sweep](../adr/0011-linux-abi-headers-before-implementation.md#supersession-sweep)
found the same hits at `10f3901a` as at `b0ef67c1` and found only proposal,
review and index references added at merge `9cdaf419`, so the old-rule
dispositions still apply.

Beyond the main merge, the candidate delta from the whole-change
reads is review-record text, ADR Review text and four Rust comments.
The ADR decision and reader and test behavior are unchanged. This
supports carrying forward the reads on the substantive decision. The
[fresh Strongest-tier reads](#fresh-whole-change-reads-and-fix-round-1)
cover the rewritten candidate under workflow §3 step 8.

## ADR fix rounds 2 and 3

Round 2's fix was `3a1bdadd..ec19c429`. The whole-change reads
found the following four items, taken into round 3.

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| GL1, GLM minor. Whole-change verdicts and coverage were missing. | origin: introduced by ADR fix round 2<br>kind: other | Round 3 recorded the two verdicts, three pins and read lists. GLM verified them at `d5c44aab`. |
| GL2, GLM minor. Security coverage predated the self-approval sentence. | origin: introduced by ADR fix round 1<br>kind: other | The Gemini delta PASS covers the sentence in point 3. GLM verified the delta record at `d5c44aab`. |
| Strongest DS1, DeepSeek minor. Scoped round-2 verification was missing. | origin: introduced by ADR fix round 2<br>kind: other | Round 3 listed the pending scope. DeepSeek verified the listing and raised a new finding on the order. The table below gives both completed runs and which scope each can verify. |
| Strongest DS2, DeepSeek minor. The swept reader and test wording lacked in-file annotations. | origin: pre-existing<br>kind: consistency between parts | Round 3 annotated the module, `Code.headers`, `header_problems` and the empty-mirror test. DeepSeek verified the annotations. Round 4 corrected their wording and issue syntax in the same four comments. |

Before round 3, DeepSeek's blocker/major counts had gone from 0/3 in
the ordinary review to 0/2 in the round-1 verification to 0/0 at the
Strongest whole-change read. GLM and Gemini were 0/0 on both of their
change reads. The whole-change reads and security delta reported no
open correctness or contract findings. Of the four findings entering
round 3, two came from the last fix, one from round 1 and one
predated the fixes. They concerned recording reviews, scoped
verification and annotations. On that basis the controller requested
and recommended one record-only round. At 08:57 PST on 2026-12-14
the owner approved “record-only, one round each,” covering one round
for this record and its sweep annotations.

| Scope (run label) | Agent ID | Served model | Effort | Row | Run date and UTC start | Verdict |
|---|---|---|---|---|---|---|
| Round 2 and round 3 scopes at `d5c44aab` (`ds-verify3`) | `deepseek` | `deepseek-flash` | max | Strongest | 2026-12-14 17:12:01 | FAIL, two new majors and one minor. Marked D1, D4, V1–V3 and Strongest DS1–DS2 fixed.<br>uncalibrated on IronAFS |
| Round 3 at `d5c44aab` (`glm-verify3`) | `glm` | `glm-5.4` | max | Strongest | 2026-12-14 17:12:01 | PASS, GL1 and GL2 fixed, one new minor<br>uncalibrated on IronAFS |
| Round 2 at `3a1bdadd..ec19c429` (`ds-verify-r2-default`) | `deepseek` | `deepseek-flash` | high | Ordinary | 2026-12-14 18:15:26 | FAIL. D1 and V1 open, D4 and V2–V3 fixed, one new major and one new minor.<br>uncalibrated on IronAFS |

**Controller departure.** The round-2 brief mislabelled the max
DeepSeek design seats as ordinary-tier. The controller began round 3
with round-2 scoped verification outstanding, then first ran that
scope at max in the combined run. Max matched the Strongest DS1 and
DS2 finding seat for round 3. Round 2 required the high effort of its
finding seats. The later high rerun therefore supplies the round-2
verdict. Its FAIL leaves D1 and V1 open at that revision even though
the earlier max run marked them fixed.

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| High rerun major, DeepSeek. The round-2 record changed served design and change efforts into tier labels. | origin: introduced by ADR fix round 2<br>kind: other | The rewrite uses the served efforts. Both design runs were max. Both initial change scopes and the rerun served high, the lane's ordinary default. The routing and historical results are recorded above. Both fresh whole-change reads of the rewrite passed. |
| High rerun minor, DeepSeek. A run label stood in for a seat's agent ID and ordinary stood in for effort. | origin: introduced by ADR fix round 2<br>kind: other | The rewrite gives `deepseek` as the agent ID, `deepseek-change-verify` as the run label, `deepseek-flash` as the served model and high as the effort. |
| Round 3 DS1, DeepSeek major. Round 3 began before round 2 verification. | origin: introduced by ADR fix round 3<br>kind: other | The order departure stands. The rewrite records the later high rerun and its FAIL; round 2 did not close. |
| Round 3 DS2, DeepSeek major. After the main merge, the Strongest reads lacked refreshed candidate pins and carry-forward evidence. | origin: introduced by fix round 3<br>kind: other | The original pins, merged-tree comparisons and fresh whole-change reads are recorded here. |
| Round 3 DS3, DeepSeek minor. The source citations moved after the comments were added. | origin: introduced by ADR fix round 3<br>kind: other | Round 4 corrected the current `blocks` lines and parser spans and pinned the historical reads. Both round-4 seats verified these citations. |
| Round 3 GLM1, GLM minor. The four annotations implied the proposal had taken effect. | origin: introduced by ADR fix round 3<br>kind: consistency between parts | Round 4 says “proposed ADR 0011” at all four sites, matching the status and ADR 0005 annotations. Both round-4 seats verified the wording. |
| Round 3 C1, controller minor. The four annotations used a bare issue number. | origin: introduced by ADR fix round 3<br>kind: other | Round 4 uses `TODO(#402)` at all four sites. Both round-4 seats verified the syntax. |

## ADR fix round 4 and redesign

The controller requested and recommended one bounded round to address
two review-evidence majors and three citation and annotation minors.
The owner approved round 4 on 2026-12-14 at 09:53 PST. The convergence
check required before recommending it failed the falling-counts
condition. DeepSeek went from 0 blockers and 0 majors in `ds-strong`
to 0 blockers and 2 majors in `ds-verify3`. GLM stayed at 0/0.
The five findings arose in the merge or round 3 and concerned review
evidence and comments. No substantive correctness or contract finding
was reported. The controller recommended round 4 despite the
non-falling major count, a departure from workflow §3 step 7. Evidence
of a contemporaneous check by the controller before that
recommendation is absent from the round-4 record.

The owner's GitHub time window led the controller to verify the
uncommitted patch on `d5c44aab`, pinned by SHA-256 prefix
`b45d02e1b149bc77`, in place of a commit pin. This was a departure
from the scoped fix pinning rule.

| Scope (run label) | Agent ID | Served model | Effort | Row | Run date and UTC start | Verdict |
|---|---|---|---|---|---|---|
| Round 4 patch (`ds-verify4`) | `deepseek` | `deepseek-flash` | max | Strongest | 2026-12-14 18:00:21 | FAIL. Round 3 DS1, DS3, GLM1 and C1 marked fixed, DS2 partly fixed, one new major and two minors.<br>uncalibrated on IronAFS |
| Round 4 patch (`glm-verify4`) | `glm` | `glm-5.4` | max | Strongest | 2026-12-14 18:00:21 | FAIL. Round 3 DS1 and DS2 open, DS3, GLM1 and C1 fixed, zero new findings.<br>uncalibrated on IronAFS |

GLM's DS1 disposition kept the pin mismatch open. DeepSeek accepted
that the order and runs were disclosed in the patch. The high rerun
then established the correct-pin FAIL. Both seats kept DS2 open
because the patch deferred refreshed head and tree identification.
GLM cited interim head `d5c44aab` and its committed tree
`577893163a3ee0da86b863a1dc7ece0374d397a5`. Neither identifies
the uncommitted patch or the rewritten candidate.

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| Round 4 DeepSeek major. The controller recommended another round despite rising majors. | origin: introduced by ADR fix round 4<br>kind: other | Recorded the count comparison and departure. At 10:50 PST the owner parked the patch rounds and directed the redesign under §3 step 7. |
| Round 4 DeepSeek minor. The record put the convergence note after the patch and omitted evidence of the controller's prior check. | origin: introduced by ADR fix round 4<br>kind: other | The rewrite states the available count evidence, where it failed the condition and the missing evidence of a contemporaneous check. |
| Round 4 DeepSeek minor. The ADR described all pins as refreshed when only the base was identified. | origin: introduced by ADR fix round 4<br>kind: other | The rewrite gives the target base and identifies the final head and tree by the repository convention. The verdicts remain tied to their own pins. |

After round 4 DeepSeek still had the open candidate-pin major and one
new major on convergence. GLM still had the order and pin objections.
The high rerun added one major and one minor to the open D1 and V1
findings at the round-2 revision. The outstanding findings concerned
the record, with zero confirmed open correctness or contract findings
in the decision. The rewrite addresses the record as a redesign with
a new count. The four verified comment corrections carry forward.

## Fresh whole-change reads and fix round 1

Both Strongest seats read the rewritten candidate at target base
`10f3901a`, head `d5c44aab` plus the uncommitted rewrite, and candidate
squash tree `bbc4ea6ed1452c63ca9b55bbe8b9e2c3fc5f4ee8`.

| Agent | Served model | Effort | Verdict |
|---|---|---|---|
| `glm` | `glm-5.4` | max | PASS, three minors (G1–G3)<br>uncalibrated on IronAFS |
| `deepseek` | `deepseek-flash` | max | PASS, four minors (D1–D4)<br>uncalibrated on IronAFS |

Each seat read all seven changed files.

- `crates/xtask/src/os/inventory.rs`
- `crates/xtask/src/os/inventory/tests.rs`
- `docs/adr/0005-ironafs-os.md`
- `docs/adr/0011-linux-abi-headers-before-implementation.md`
- `docs/adr/README.md`
- `docs/reviews/2026-12-14-401-header-mirror-adr.md`
- `docs/reviews/README.md`

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| G1, GLM minor. The record omitted the §3a consistency-pass evidence. | origin: pre-existing<br>kind: contract | The [consistency pass](#consistency-pass) records the reuse-report results, the comment-only comparison and both non-author seats' coverage. |
| G2, GLM minor. Both OS checks were pinned to the clean drafting replay. | origin: pre-existing<br>kind: other | [Reproduction and handoff](#reproduction-and-handoff) records both commands at the final candidate and retains the earlier pins. |
| G3, GLM minor. The merged-tree re-check omitted a refreshed supersession sweep. | origin: introduced by the record rewrite<br>kind: other | The [merged-tree re-check](#whole-change-reads-and-carry-forward) records the repeated search and the disposition of its hits. |
| D1, DeepSeek minor. The round 3 DS2 origin combined a merge and a fix round. | origin: introduced by the record rewrite<br>kind: contract | Both records use `origin: introduced by fix round 3` and mention the main merge in the finding. |
| D2, DeepSeek minor. ADR 0011 points to the patch-protocol issue for later implementation and executed site proof. | origin: pre-existing<br>kind: consistency between parts | Refuted. ADR 0010 at `6f3e7de3` assigns #282 checker integration with the first implementation and executable evidence after site acceptance. Main commit `34dfe0e8` carries #282 stage B, criterion 4 piece 1. |
| D3, DeepSeek and controller minor. The footer named `codex:gpt-6` in place of the served model ID. | origin: introduced by the record rewrite<br>kind: other | The footer names `codex:gpt-6.2-sol`. It was the only “Written by” line the rewrite added across the two files. |
| D4, DeepSeek minor. The index row covered only the pre-code design, its fix rounds and the deferrals. | origin: pre-existing<br>kind: consistency between parts | The review index also names ADR change rounds 1–4, the whole-change reads, the security delta and the record redesign. |
| G4, `glm:glm-5.4` max, minor. The new Consistency pass `Commit:` line pins d5c44aab, but the final candidate's Rust files differ from d5c44aab in the four comment wordings ... docs/reviews/README.md:205-209 requires the paths in scope to agree at the reviewed commit and the head and says only record edits leave the pass current; comment edits are not record edits. | origin: introduced by record fix round 1<br>kind: consistency between parts | “Update the `Commit:` line to the head that carries the entry once it is committed”. The [consistency pass](#consistency-pass) now pins commit `9843ab77`, whose verified tree includes the four Rust comment wordings. The following commit edits only the record. |

Both seats completed scoped verification of record fix round 1 at
tree `5f3c4a88281be3228a540e6825ba6d9f04857cd7`.

| Agent | Served model | Effort | Date | Verdict |
|---|---|---|---|---|
| `glm` | `glm-5.4` | max | 2026-12-14 | PASS, G1–G3 fixed, one new minor (G4)<br>uncalibrated on IronAFS |
| `deepseek` | `deepseek-flash` | max | 2026-12-14 | PASS, D1, D3 and D4 fixed, D2 refutation sound, no new findings |

Under the stop rule in workflow §3 step 7, the record's new count
stopped after fix round 1 with only minor findings, and this
record-only edit fixes G4.

## Consistency pass

Commit: 9843ab773bbb3f0af79afd32cae68f3089aa8f98

The pass is at commit `9843ab77`, whose verified tree is `5f3c4a88`. The
following commit edits only the record, including the ADR Review section.

`cargo xtask reuse-report --worktree HEAD` exited 0 with two manual
paths, `crates/xtask/src/os/inventory.rs` and its `inventory/tests.rs`.
`cargo xtask reuse-report 10f3901a..d5c44aab` exited 0 with a context
row for `Code` and a manual row for `inventory/tests.rs`. The comparison
from `10f3901a` to commit `9843ab77` shows four comment additions in these files.
The delta from `d5c44aab` to commit `9843ab77` is comments and prose only. No Rust
definitions were added or changed, and the existing callers keep the same
behavior.
`cargo --locked xtask reuse-report --require 10f3901a d5c44aab`
exited 0 with `no verdicts required`. The floor is 40 and the cap is
five candidates per definition. There are no definition verdicts,
candidate rows or cuts. Both non-author seats, GLM 5.4 max and
DeepSeek Flash max, read both Rust files at the rewritten candidate
pinned above. The definition verdict and second-family label check
have an empty inventory.

## Reproduction and handoff

The design and drafting replay ran the two exact-name inventory
controls with `cargo nextest run -p xtask --retries 0 --no-tests fail -E`
and this expression.

```text
test(=os::inventory::tests::none_means_an_empty_mirror_even_for_a_row_without_code) | test(=os::inventory::tests::approved_extension_refuses_code)
```

Both tests passed at the design pin and at the clean drafting pin
`b0ef67c1` on macOS arm64. The design follow-up also passed 15
selected inventory, contract, OS and ABI controls at its pin.
`cargo --locked xtask check-os` matched 24 rows and 62 sites in 100
files at the drafting pin. `cargo --locked xtask check-os --self-test`
accepted three forms and caught 204 plants.

At commit `9843ab77`'s verified tree, both commands exited 0 on macOS arm64.
`cargo --locked xtask check-os`
matched 24 inventory rows and 62 sites in 100 files and reported the 12
pinned clause gaps (#343 and #348). `cargo --locked xtask check-os
--self-test` passed the crate's own files and three accepted forms and
caught all 204 planted cases.

The first plant changed row 23's ADR header cell from `none` to
`linux/rtnetlink.h`. The second kept that cell and added a parseable
code record with module `linux_rtnetlink`, a matching header list, and
empty external declarations, blocks, impls and C facts. Running
`cargo --locked xtask check-os` for each plant exited 1 with the
respective diagnostics in ADR Context. The evidence establishes the
old reader's response. #402 supplies staging enforcement and the
applicable target proof remains to be run.

The [ADR Review](../adr/0011-linux-abi-headers-before-implementation.md#review)
records the supersession sweep and acceptance gates. Owner acceptance,
landing and #402 checker enforcement remain pending.

Written by codex:gpt-6.2-sol for the maintainer.
