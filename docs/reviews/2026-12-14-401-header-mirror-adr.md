<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #401, ADR 0011

Class S. [ADR 0011](../adr/0011-linux-abi-headers-before-implementation.md)
proposes partial supersession of ADR 0005's header mirror rule. The
pre-code design reviews on 2026-12-14 used repository pin
`eabcb08b55899977ed9f8f7860b29a0d1672dbc5`. Archived SHA-256
prefixes identify v1 as `827dbfc49d6aeadd`, v2 as `27e0e4b97d002c47`,
v3 as `d78fe2e0923976723` and v3a as `0e3b8739d971a62b7`. Codex
`gpt-6.3-astra` and `gpt-6.2-sol` wrote the converged design. Codex
`gpt-6.2-sol` drafted the ADR in the Codex CLI. The OpenAI family is
excluded from the independent seats. Zhipu, Google and DeepSeek wrote
none of the design or ADR.

## Design review and fix round 1

| Seat and run | Agent and served model | Effort or tier | Routing row or pin | Verdict |
|---|---|---|---|---|
| Design, v1 (`glm-design`) | `glm:glm-5.3` | high | Ordinary S design review before code | PASS, two ungraded observations (uncalibrated on IronAFS) |
| Security, v1 (`gemini-security`) | `gemini:gemini-4-neon-high` | high | Strongest, security reviews | FAIL, one major and two minors (uncalibrated on IronAFS) |
| Second design family, v1 (`deepseek-design`) | `deepseek:deepseek-flash` | default tier | Ordinary S design review before code | FAIL, two majors and one minor (uncalibrated on IronAFS) |
| Security verification, v2 (`gemini-security-v2`) | `gemini:gemini-4-neon-high` | high | Finding seat's Strongest security pin | PASS, one remaining minor (uncalibrated on IronAFS) |
| Design verification, v2 (`deepseek-verify`) | `deepseek:deepseek-flash` | default tier | Ordinary S design verification | PASS, zero findings (uncalibrated on IronAFS) |

At main `b0ef67c1`, the ordinary Class S review and design-before-code
row pins GLM at `glm-5.3` high and DeepSeek Flash at default. The
Strongest row, which includes architecture ADRs and security reviews,
pins GLM at `glm-5.3` max and DeepSeek Flash at max where eligible.
The workflow reserves `glm-5.4` for seats the owner chooses it for.
[Workflow, lines 267–268 and 310](../workflow.md#model-routing)

The architecture-ADR classification was left undecided. The controller
applies the Strongest row to ADR 0011 as a precaution. The earlier
GLM high seats and DeepSeek default-tier seats count as ordinary-tier
reviews. Strongest-row coverage of the decision and change requires
the two whole-change reads recorded below. The Gemini security seats
ran at the Strongest Gemini pin, `gemini-4-neon-high`. The owner's
standing instruction for this period, “No Claude subagents,” made
the preferred Claude Mythos 5.2 seat unavailable. No Claude seat
ran. Quota headroom was not reported for the completed dispatches
in this record.

| Finding | Origin and kind | Disposition |
|---|---|---|
| Gemini G1, major. Duplicate and misplaced JSON members could escape the mirror check. | origin: pre-existing<br>kind: contract and missing mechanism | Confirmed for first-match selection. V2 added decoded-key and placement checks before lookup and preserved exact field names. The broad claim was narrowed because the reader already rejects repeated status triples and expression validation checks every name's syntax. Two well-formed expressions for one declared constant can still reach first-match selection. Behavior of other tools was unverified. V2 held the inventory-wide policy for what is now #405. |
| Gemini G2, minor. The optional staged field could interpret `null` as absence. | origin: pre-existing<br>kind: contract | Fixed in v2. A present key must be a string array. The controls cover both wholly approved and implemented rows, non-arrays and non-string elements. |
| Gemini G3, minor. The mirror comparison could select the staged field when implemented code was missing. | origin: pre-existing<br>kind: correctness | Fixed in v2 by selecting on implementation status. It keeps the paired missing-code and header mismatch, diagnoses malformed arrays independently even on a forbidden dual mirror and retains copy checks on table failure. |
| DeepSeek D1, major. Losing the last implementation can leave a mandatory qualified absence probe without inputs. | origin: pre-existing<br>kind: contract and missing mechanism | Confirmed for the hypothetical state. The live and reviewed #394 rows do not create it. Row 14 has GNU code supplying the musl probe's ordered headers, defines and qualified name. V2 preserved that obligation and added a synthetic wholly approved contrast. The unresolved transition is held for #407. |
| DeepSeek D2, major. The mixed example omitted targets with different required sites. | origin: pre-existing<br>kind: contract and missing mechanism | Confirmed for concurrent implementation with different requirements. Sequential switches already move source, status and the complete record together. V2 made the common-site assumption explicit and specified a synthetic row 11 switch from Linux to macOS, with a stale-`prctl` control. Concurrent differing sites are held for #406. |
| DeepSeek D3, minor. The source and users of independent expected identities were ambiguous. | origin: pre-existing<br>kind: other (citation precision) | Fixed in v2. One ordered `EXPECTED` in the inventory suite supplies `Table.expected` to both suites for the current and extended cases. |
| GLM L1, ungraded. Empty code records fail at different stages. | origin: pre-existing<br>kind: other (citation precision) | V2 distinguishes malformed shells rejected at parse time from a parseable zero-site record rejected by the status check. |
| GLM L2, ungraded. The negative-control citation ended inside the raw-read variant. | origin: pre-existing<br>kind: other (citation precision) | V2 expanded the citation to `crates/xtask/src/os/self_test.rs:262–346`. |

The v2 checks confirmed all six original findings had dispositions.
The reviewers' evidence requests overlapped. The archived issue bodies
and review inputs were verified by digest. The #394 update assigns
identity coverage to #393/#398 and preserves the separate #402
enforcement prerequisite. A pinned reproduction replay yielded two
passing named tests, 24 matching rows, three accepted forms and 204
caught self-test plants. Both row 23 plants failed with the intended
single diagnostic. Another run selected 15 prior inventory, contract,
OS and ABI controls, all passing. Those runs establish behavior at
the review pin. The #402 tests and target ABI proof are future evidence.

## Fix round 2 and refutation ruling

| Seat | Agent ID | Served model | Effort and routing | Verdict |
|---|---|---|---|---|
| Independent deferral refutation, design v2 | `glm` | `glm-5.3` | high, ordinary Class S refutation pin | PASS with one minor (uncalibrated on IronAFS) |

The seat verified that each mechanism can be decided separately
without changing the scoped design or its acceptance checks. It
found the deferrals incomplete under workflow step 3 because the
supplying issues and first-dependent blocker links were missing.

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| GLM refutation minor. The three deferrals lacked tracked suppliers and blocker links. | origin: introduced by design fix round 1<br>kind: contract | Fixed in v3. The GLM 5.3 high refutation re-check returned `deferrals_ok` (PASS with minors) for the v2-to-v3 changes. V3 lines 104, 120 and 130 give each named draft, the decision, repository evidence and first-dependent blocker placement, reciprocated by each draft. V3a links to brief v2 (`fd06ecfef72444d3`), preserving each anchor. #405, #406 and #407 were filed from brief v3 (`185d364077c5fe4d`). |
| Gemini verification minor. The v2 placement check used an open-ended set of keys. | origin: introduced by design fix round 1<br>kind: contract | Fixed at v3 line 102 and retained in v3a and ADR 0011 point 2. The three mirror and record paths are `rows[*].approved_headers`, `rows[*].code.headers` and `rows[*].code`. The direct children confined to `rows[*].code` are `module`, `defines`, `qualified`, `expressions`, `extern_blocks`, `impls`, `c_facts` and `stand_in`. Inspection against `inventory.rs:262,303,534` confirms the three `blocks` paths at `rows[*].blocks`, `rows[*].code.blocks` and `rows[*].code.stand_in.blocks`. Traversal under unread or repeated members and substitution controls remain explicit. #405 carries the broader policy. Gemini's PASS on the draft ADR security review covers that decision text at `8ca77362`. |

| Filed issue | Ruling on independence | First dependent work |
|---|---|---|
| #405 | Exact names and paths close the staged mirror ambiguity whichever inventory-wide policy wins. | First checker or schema issue that relies on the broader member policy. |
| #406 | Same-site concurrent rows and complete single-side switches preserve per-target checks. | First concurrent implementation needing different site sets, such as adding macOS to row 11 while retaining Linux. |
| #407 | GNU code preserves row 14's musl probe. Ordinary last-implementation removal is independent of the wholly approved state with a retained proof obligation. | First addition or status change that would leave every target approved with a mandatory qualified probe. |

The issue numbers record filing. The review checked the dependency
conditions above. GitHub blocker metadata remains unverified in this
offline drafting pass. #402's scoped staging checks and the reviewed
#394 rows do not meet those triggers.

### Review of the follow-up briefs

The design's deferral re-check and the original brief review shared the
`glm-deferral-issues` dispatch. Both families used the ordinary Class S
pins for brief review and verification. The brief author used the
Codex CLI, `codex:gpt-6.2-sol`.

| Seat and run | Agent and served model | Effort | Revision and verdict |
|---|---|---|---|
| Refutation re-check and brief review (`glm-deferral-issues`) | `glm:glm-5.3` | high | Design v3 `deferrals_ok`. Briefs `840b723b906c29f8` PASS with three minors (uncalibrated on IronAFS). |
| Focused brief review (`gemini-deferral-issues`) | `gemini:gemini-4-neon-high` | high | Briefs `840b723b906c29f8` FAIL with five majors and two minors (uncalibrated on IronAFS). |
| Brief verification (`gemini-deferral-issues-v2`) | `gemini:gemini-4-neon-high` | high | Briefs `fd06ecfef72444d3` PASS, zero findings (uncalibrated on IronAFS). |
| Brief verification (`glm-deferral-issues`, resumed) | `glm:glm-5.3` | high | Briefs `fd06ecfef72444d3` PASS with two new minors (uncalibrated on IronAFS). |

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| GLM 1, minor. The footer used a family label. | origin: pre-existing<br>kind: other (attribution) | Brief v2 footers give the served model `codex:gpt-6.2-sol`. GLM accepted that the route belongs in the review record under workflow §2. |
| GLM 2, minor. Executable checks lacked a supplier. | origin: pre-existing<br>kind: contract | Brief v2 criterion 2 assigns the decision and pinned evidence to each specification issue. The Checker handoffs assign execution to the named follow-on enforcement issues. GLM confirmed both. |
| GLM 3, minor. The ABI citation conflated validation and lookup. | origin: pre-existing<br>kind: other (citation precision) | Brief v2 distinguishes `abi.rs:878–895` (validation of every expression name) and `1239–1245` (first matching expression). GLM checked both spans. |
| Gemini 1, major. The briefs omitted Firm partial supersession and its sweep. | origin: pre-existing<br>kind: contract | Brief v2 Contracts require the status, index, affected text, sweep and strongest-row review for a Firm change. Gemini and GLM passed the revised contracts. |
| Gemini 2, major. The briefs lacked closure and baseline rules and conditioned handoffs loosely. | origin: pre-existing<br>kind: contract | Brief v2 requires an owner-accepted decision and merge pin, gives pinned main as the checker baseline if #402 is open and assigns downstream executable evidence by outcome. Gemini and GLM passed the revised handoffs. |
| Gemini 3, major. Concurrent agreement omitted ABI facts, operand checks and Miri stand-ins. | origin: pre-existing<br>kind: contract | Brief v2's second case matrix and handoff name C-fact, operand and stand-in checks, plus the ABI self-test. Gemini and GLM passed those controls with the mechanism open. |
| Gemini 4, major. Existing self-tests did not feed malformed members through the readers. | origin: pre-existing<br>kind: contract | Brief v2's first handoff requires self-tests or nextest to send the malformed input through both inventory paths and prove refusal before row use or C generation. Gemini and GLM passed this requirement. |
| Gemini 5, major. Wholly approved proof could be bypassed by empty implemented-row selection and the execution venues were unspecified. | origin: pre-existing<br>kind: contract | Brief v2's third case matrix and handoff cover empty selection, the existing GNU and musl lanes and isolated-header positive and negative proof if allowed, or refusal before C input if prohibited. Gemini and GLM passed the branch-specific evidence. |
| Gemini 6, minor. The JSON source citation skipped row parsing and repeated status validation. | origin: pre-existing<br>kind: other (citation precision) | Brief v2 cites `inventory.rs:215–229,252–550`, `json.rs:38–47,145–171` and `abi.rs:1239–1245` for lookup, the row parser and the assertion loop. Gemini passed the revision and GLM checked the cited spans. |
| Gemini 7, minor. The live inventory cannot exercise a concurrent row 11. | origin: pre-existing<br>kind: consistency between parts | Brief v2's second handoff assigns concurrent agreement to synthetic nextest and self-test fixtures and the staging control to the live inventory. Gemini passed the revision and GLM confirmed the live/synthetic distinction. |
| GLM re-check 1, minor. Design v3 linked the first follow-up draft. | origin: introduced by brief fix round 1<br>kind: consistency between parts | Three design v3a links now resolve to brief v2 (`fd06ecfef72444d3`) at the same anchors. The ADR links the filed issues by number. The inspected v3-to-v3a link diff supplies the evidence for this minor disposition. |
| GLM re-check 2, minor. Criterion 2 required partial supersession unconditionally. | origin: introduced by brief fix round 1<br>kind: contract | Each criterion 2 in brief v3 (`185d364077c5fe4d`) requires partial supersession and its sweep for a Firm change or extension, or evidence under ADR 0005 §7 that the Working-amendment route suffices. Both routes require Class S review. Inspection of the three revised criteria supplies the evidence for this minor disposition. |

The author addressed GLM's two v2 minors in design v3a and brief v3.
V3a's three links retain the reviewed brief v2 as their target. The
three filed issue bodies use brief v3. These are recorded fixes of
the seat's own minor findings under
[ADR 0002](../adr/0002-ai-use-and-attribution.md#decision).
No further seat reviewed the minor fixes.

### Convergence after design fix round 2

Gemini's blocker/major counts went from 0/1 at v1 to 0/0 at v2.
Its open in-scope correctness or contract findings went from three to
one (key placement), then zero in v3. DeepSeek went from 0/2 to 0/0
at v2 and its two open contract findings narrowed to the named
mechanisms. GLM's first design seat had 0/0 and two citation observations
only. The GLM refutation seat had 0/0 at v2 and v3, with one tracking
contract finding at v2 closed by the v3 `deferrals_ok` re-check.
The last design round surfaced two minors introduced by revising the
brief set, both dispositioned above. Brief Gemini blocker/major counts
went from 0/5 to 0/0 and its five open contract findings went to zero.
Brief GLM stayed at 0/0. Its open contract findings went from one
(evidence supplier) to one (criterion 2) to zero after the recorded
minor disposition. Across the design and the briefs, the defects
narrowed to exact wording, tracking and cross-references. Zero confirmed
in-scope correctness or contract findings remain open in the pre-code
design. Live blocker metadata remains unverified. The pre-code design
stopped after two fix rounds.

## ADR change review and fix round 1

The first change review used `b0ef67c1..8ca77362`.

| Seat and run | Agent and served model | Effort or tier | Routing row or pin | Verdict |
|---|---|---|---|---|
| Change review (`glm-change`) | `glm:glm-5.3` | high | Ordinary S review pin | PASS with two minors (uncalibrated on IronAFS) |
| Second-family change review (`deepseek-change`) | `deepseek:deepseek-flash` | default tier | Ordinary S review pin | FAIL, three majors and three minors (uncalibrated on IronAFS) |
| Security (`gemini-security-change`) | `gemini:gemini-4-neon-high` | high | Strongest, security reviews | PASS, zero findings (uncalibrated on IronAFS) |

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| D1, major. Strongest-row eligibility and preferred security-seat availability were missing. | origin: pre-existing<br>kind: other (review routing) | Still open after fix round 1. The controller applies the Strongest row and requires the two final reads below. The routing evidence above records the ordinary-tier seats, Gemini's Strongest security pin and the owner's instruction on Claude. |
| D2, major. V3/v3a verification and convergence were missing. | origin: pre-existing<br>kind: other (review evidence) | Recorded the GLM `deferrals_ok` re-check, exact path evidence, Gemini and GLM PASS on revised briefs, and both minor dispositions from the revised links and criterion 2. The pinned revisions, findings and count trends are above. |
| D3, major. The supersession sweep omitted evidence of full reads and bounded dispositions. | origin: pre-existing<br>kind: other (sweep evidence) | The [supersession sweep](../adr/0011-linux-abi-headers-before-implementation.md#supersession-sweep) records the full-file reads and their dispositions. `header_problems` and the named inventory tests still enforce the old baseline. #402 changes the checker, tests and stale text together. |
| D4, minor. Seats, finding tags and routing evidence were incomplete. | origin: pre-existing<br>kind: other (review-record format) | Fix round 1 added the finding tags and seat metadata. Fix round 2 identifies agent `glm` and served model `glm-5.3` for the independent v2 refutation seat. Quota headroom was not reported. |
| D5, minor. The ADR did not list each round's findings and dispositions. | origin: pre-existing<br>kind: other (ADR review format) | The [ADR Review](../adr/0011-linux-abi-headers-before-implementation.md#review) lists each round and finding, as required by the [ADR format](../adr/README.md#what-every-adr-contains). |
| D6, minor. The ADR omitted the no-migration, live-row, #402 scope and prior approval constraints. | origin: pre-existing<br>kind: consistency between parts | Point 3 and Consequences carry the v3a “Prior acceptance” and “Migration and #402 controls” constraints. This fix changes only the ADR and review record, with the live inventory identical to `8ca77362`. |
| G1, minor. Full-file reads for the sweep were not evidenced. | origin: pre-existing<br>kind: other (sweep evidence) | Same sweep and read evidence as D3. |
| G2, minor. The preferred-seat availability and quota evidence were incomplete. | origin: pre-existing<br>kind: other (review routing) | Same routing and availability evidence as D1. GLM's high effort matches the ordinary pre-code pin, Gemini Neon high matches the security pin and quota headroom was not reported. |

## ADR change verification and fix round 2

DeepSeek's scoped verification of `3a1bdadd` (`deepseek-change-verify`,
`deepseek:deepseek-flash`, ordinary tier) returned FAIL (uncalibrated
on IronAFS). D1 and D4 carried over, with three new findings.

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| V1, major. The GLM and DeepSeek change seats fell short of the Strongest row. | origin: introduced by ADR change fix round 1<br>kind: other (review routing) | The earlier GLM and DeepSeek change seats count on the ordinary row. The required final whole-change reads below cover both the decision and the change. |
| V2, minor. The plan lacked the owner's choice of `glm-5.4`. | origin: introduced by ADR change fix round 1<br>kind: other (review routing) | For final seats in the 2026-12-14 review period, the owner chose `glm-5.4`. GLM's whole-change read used that model at max under the workflow's owner-choice provision. |
| V3, minor. The design links, filed brief revision and review basis were unclear. | origin: introduced by ADR change fix round 1<br>kind: consistency between parts | Checked the v2 and v3 brief SHA-256 prefixes, all three v3a link targets and the archived issue bodies. The v3a links use brief v2. The filed bodies use brief v3, with both minor dispositions recorded under ADR 0002 above. |

## Whole-change reads and security verification

Both Strongest-tier whole-change reads covered the decision and change at
base `b0ef67c152772909fd8e67bee471d72080aed43c`, head
`ec19c42915102e3ed35d8f62ad27b318c41ef237` and candidate squash tree
`2300c085a723e1185d6171b3937806269d6d5e21`. These are the original read
pins. The branch subsequently merged main at `10f3901a`.

| Seat and run | Agent and served model | Effort | Verdict |
|---|---|---|---|
| Whole-change (`glm54-strong`) | `glm:glm-5.4` | max, owner's choice for final seats | PASS, two minors, 16 reported read entries |
| Whole-change (`ds-strong`) | `deepseek:deepseek-flash` | max | PASS, two minors, 23 reported read entries. Resumed once after hitting the turn cap. |
| Security delta (`gemini-security-delta`) | `gemini:gemini-4-neon-high` | high | PASS, zero findings, at `8ca77362..ec19c429` |

### GLM files read

- `docs/adr/README.md` (1–109), `docs/adr/0005-ironafs-os.md` (1–60, 430–600, 588–613, 2495–2570), `docs/adr/0011-linux-abi-headers-before-implementation.md` (1–461).
- `docs/reviews/2026-12-14-401-header-mirror-adr.md` (1–223), `docs/reviews/README.md` (153), `docs/workflow.md` (240–360, 355–585).
- `crates/xtask/src/os/inventory.rs` (150–180, 245–330, 520–550, 935–1080), `crates/xtask/src/os/inventory/tests.rs` (1485–1545, 1640–1685), `crates/xtask/src/json.rs` (1–200), `crates/xtask/src/os/self_test.rs` (260–349), `crates/xtask/src/abi.rs` (870–905, 1235–1255), `crates/ironafs-os/sites.json` (all 24 rows).
- The read list also includes ADR 0005 at `b0ef67c1` (550–585, 2505–2525), the ADR and review record diffs from `8ca77362` and `3a1bdadd` to `ec19c429`, the head commit object and the diff stat from base to candidate tree.

### DeepSeek files read

- `docs/adr/README.md`, `docs/adr/0005-ironafs-os.md` (base and head, status, points 2, 5.6–5.7, 6, 7 and Review endings), `docs/adr/0011-linux-abi-headers-before-implementation.md`, `docs/adr/template.md`.
- `docs/adr/0008-os-validator-fuzz-targets.md` (status, Review and sweep), `docs/adr/0009-bind-macos-cell-host-guard-to-directory-descriptors.md` (status), `docs/adr/0002-ai-use-and-attribution.md` (headings).
- `docs/reviews/2026-12-14-401-header-mirror-adr.md`, `docs/reviews/README.md` (end of index), `docs/workflow.md` (routing, steps 3–8 and §3a), `AGENTS.md`.
- `crates/xtask/src/os/inventory.rs`, `crates/xtask/src/os/inventory/tests.rs` (selected tests and `EXPECTED`), `crates/xtask/src/json.rs`, `crates/xtask/src/os.rs` (allowlist, `expected_for` and binding selection), `crates/xtask/src/os/binding.rs` (`current_for`).
- `crates/xtask/src/os/contract.rs` (domain, withheld targets and Linux declarations), `crates/xtask/src/os/contract/tests.rs` (table and `EXPECTED`), `crates/xtask/src/os/self_test.rs` (255–354), `crates/xtask/src/abi.rs` (proof selection, `prove_declarations`, `prove_withheld` and compilation), `crates/xtask/src/abi/qualified.rs`, `crates/ironafs-os/sites.json`.
- The read list also includes local history for `27b23d19`, `eabcb08b`, `b0ef67c1`, `8ca77362`, `3a1bdadd`, `ec19c429`, candidate tree `2300c085a723` and proposed ADR 0010.

### Gemini delta files

The submitted diff covered `docs/adr/0011-linux-abi-headers-before-implementation.md`
and `docs/reviews/2026-12-14-401-header-mirror-adr.md`. It included the
sentence “An implementation PR cannot approve its own header list.”

## ADR change fix round 3

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| GL1, minor. The whole-change verdicts and coverage were missing. | origin: introduced by ADR change fix round 2<br>kind: other (review evidence) | Recorded both completed Strongest-tier reads, their base, head, candidate tree, files read and verdicts above and in the ADR Review. |
| GL2, minor. Recorded security coverage predated the self-approval sentence. | origin: introduced by ADR change fix round 1<br>kind: other (review evidence) | The Gemini delta PASS above covers the sentence added in ADR point 3. |
| DS1, minor. Scoped verification of fix round 2 was missing from the record. | origin: introduced by ADR change fix round 2<br>kind: other (review evidence) | Recorded the pending scoped verifications below at the finding seats' pins. |
| DS2, minor. The old-rule source wording lacked in-file annotations. | origin: pre-existing<br>kind: consistency between parts | The module, `Code.headers`, `header_problems` and the empty-mirror test have pointers to ADR 0011's partial supersession and #402. The [sweep](../adr/0011-linux-abi-headers-before-implementation.md#supersession-sweep) records their locations. The Rust diff consists of four comment lines. |

### Convergence and owner permission

Across the ADR change reviews, GLM's blocker/major counts were 0/0
at the ordinary and Strongest reads. DeepSeek went from 0/3 at the
ordinary read to 0/2 (D1 and V1) verifying fix round 1, then 0/0 at the
Strongest read. Gemini was 0/0 at the initial security read and delta
verification. Each of these seats reported zero open confirmed
correctness or contract findings at those pins. Two of the four
latest findings date to fix round 2, one to fix round 1 and one
predates the fixes. Findings narrowed from routing and missing review
and sweep evidence to recording completed reviews, tracking scoped
verification and adding source pointers.

Under [workflow §3 step 7](../workflow.md#3-how-a-change-runs), the
request and recommendation were for one record-only round on #401
to address those four minors. The owner approved one record-only fix
round 3 for #401 on 2026-12-14, covering the review record and sweep
annotations.

### Pending scoped verification

| Fix scope | Finding seat's pin | Status |
|---|---|---|
| Round 2, `3a1bdadd..ec19c429` (D1, D4 and V1–V3) | `deepseek:deepseek-flash`, ordinary default tier | Pending controller dispatch |
| Round 3 fix commit (GL1–GL2) | `glm:glm-5.4`, max | Pending controller dispatch |
| Round 3 fix commit (DS1–DS2) | `deepseek:deepseek-flash`, max | Pending controller dispatch |

The controller runs these scoped verifications after fix round 3.

## Reproduction and ADR handoff

The design and the drafting replay used the same sequence on a clean
copy at their respective pins. Run the two exact-name inventory tests
with `cargo nextest run -p xtask --retries 0 --no-tests fail -E` and
this expression.

```text
test(=os::inventory::tests::none_means_an_empty_mirror_even_for_a_row_without_code) | test(=os::inventory::tests::approved_extension_refuses_code)
```

Run `cargo --locked xtask check-os` and then
`cargo --locked xtask check-os --self-test`. In the copy, change only
row 23's header cell from `none` to `linux/rtnetlink.h` and run
`cargo --locked xtask check-os` again. Keep the edit and add a row 23
`code` record with module `linux_rtnetlink`, matching `headers`,
empty `extern_blocks`, `blocks` and `impls` and empty `structs`,
`constants` and `aliases` arrays under `c_facts`. Run the same
command. The ADR Context gives both diagnostics. Each plant exited 1.
The clean drafting replay at `b0ef67c1` on macOS arm64 matched 24 rows.
Both baseline commands exited 0, the two named tests passed, and the
self-test caught all 204 plants with three accepted forms. Local
checks here establish the proposal's compatibility with the current
checker. The proposal has no target ABI execution evidence.

The design and ADR change review verdicts cover their stated
revisions. Verification of fix round 1 returned FAIL as recorded
above. Scoped verification, owner acceptance of the ADR, landing
and checker enforcement remain pending. See the
[ADR Review](../adr/0011-linux-abi-headers-before-implementation.md#review)
for the supersession sweep and landing evidence.

Written by codex:gpt-6.2-sol for the maintainer.
