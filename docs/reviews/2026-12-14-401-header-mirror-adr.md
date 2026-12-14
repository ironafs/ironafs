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

| Seat | Agent and served model | Effort | Verdict |
|---|---|---|---|
| Design, v1 | `glm-design`, `glm:glm-5.3` | high | PASS, two ungraded observations (uncalibrated on IronAFS) |
| Security, v1 | `gemini-security`, `gemini:gemini-4-neon-high` | high | FAIL, one major and two minors (uncalibrated on IronAFS) |
| Second design family, v1 | `deepseek-design`, `deepseek:deepseek-flash` | max | FAIL, two majors and one minor (uncalibrated on IronAFS) |
| Security verification, v2 | `gemini-security`, `gemini:gemini-4-neon-high` | high | PASS, one remaining minor (uncalibrated on IronAFS) |
| Design verification, v2 | `deepseek-verify`, `deepseek:deepseek-flash` | max | PASS, zero findings (uncalibrated on IronAFS) |

The GLM design run used the ordinary class S pre-code design tier.
The strongest architecture ADR row requires GLM max for a GLM seat.
Gemini Neon high and DeepSeek Flash max have the strongest-row pins
for their eligible seats. The record covers the design, and lacks
the routing evidence for preference availability or quota headroom
for these runs. The separate ADR change and security reviews use
the strongest row.
[Workflow](../workflow.md#model-routing)

| Finding | Origin and kind | Disposition |
|---|---|---|
| Gemini G1, major. Duplicate and misplaced JSON members could escape the mirror check. | Pre-existing, contract and missing mechanism | Confirmed for first-match selection. V2 added decoded-key and placement checks before lookup and preserved exact field names. The broad claim was narrowed because the reader already rejects repeated status triples and expression validation checks every name's syntax. Two well-formed expressions for one declared constant can still reach first-match selection. Behavior of other tools was unverified. V2 held the inventory-wide policy for what is now #405. |
| Gemini G2, minor. The optional staged field could interpret `null` as absence. | Pre-existing, contract | Fixed in v2. A present key must be a string array. The controls cover both wholly approved and implemented rows, non-arrays and non-string elements. |
| Gemini G3, minor. The mirror comparison could select the staged field when implemented code was missing. | Pre-existing, consistency and correctness | Fixed in v2 by selecting on implementation status. It keeps the paired missing-code and header mismatch, diagnoses malformed arrays independently even on a forbidden dual mirror and retains copy checks on table failure. |
| DeepSeek D1, major. Losing the last implementation can leave a mandatory qualified absence probe without inputs. | Pre-existing, contract and missing mechanism | Confirmed for the hypothetical state. The live and reviewed #394 rows do not create it. Row 14 has GNU code supplying the musl probe's ordered headers, defines and qualified name. V2 preserved that obligation and added a synthetic wholly approved contrast. The unresolved transition is held for #407. |
| DeepSeek D2, major. The mixed example omitted targets with different required sites. | Pre-existing, coverage and missing mechanism | Confirmed for concurrent implementation with different requirements. Sequential switches already move source, status and the complete record together. V2 made the common-site assumption explicit and specified a synthetic row 11 switch from Linux to macOS, with a stale-`prctl` control. Concurrent differing sites are held for #406. |
| DeepSeek D3, minor. The source and users of independent expected identities were ambiguous. | Pre-existing, citation precision | Fixed in v2. One ordered `EXPECTED` in the inventory suite supplies `Table.expected` to both suites for the current and extended cases. |
| GLM L1, ungraded. Empty code records fail at different stages. | Pre-existing, citation precision | V2 distinguishes malformed shells rejected at parse time from a parseable zero-site record rejected by the status check. |
| GLM L2, ungraded. The negative-control citation ended inside the raw-read variant. | Pre-existing, citation precision | V2 expanded the citation to `crates/xtask/src/os/self_test.rs:262–346`. |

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

The independent GLM refutation seat (`glm:glm-5.3`, high,
uncalibrated on IronAFS) gave a PASS ruling on v2 with one minor.
The seat verified that each mechanism can be decided separately
without changing the scoped design or its acceptance checks. It
found the deferrals incomplete under workflow step 3 because the
supplying issues and first-dependent blocker links were missing.

| Finding | Origin and kind | Disposition |
|---|---|---|
| GLM refutation minor. The three deferrals lacked tracked suppliers and blocker links. | Fix round 1, deferral record | V3 named the decisions, evidence and first-dependent work. The follow-up briefs were reviewed below and filed as #405, #406 and #407. |
| Gemini verification minor. The v2 placement check used an open-ended set of keys. | Fix round 1, reader contract, follow-up to G1 | V3 enumerated the exact decoded names and paths, including the three valid `blocks` paths. It retained inspection inside unread or repeated members and confined broader unknown-member and nested-duplicate policy to #405. V3a updated the brief links to the revised drafts. |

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

GLM 5.3 high reviewed the three original briefs (prefix
`840b723b906c29f8`) and passed with three minors. Gemini 4 Neon high
failed the focused review with five majors and two minors. Both
verdicts were uncalibrated on IronAFS. Revised briefs (prefix
`fd06ecfef72444d3`) received a Gemini PASS with zero findings and a
GLM PASS with two new minors, both uncalibrated on IronAFS.

| Finding | Disposition |
|---|---|
| GLM 1, minor. The footer used a family label. | Recorded the served Codex model in each footer. The route belongs in this review record. |
| GLM 2, minor. Executable checks lacked a supplier. | Assigned the decision and pinned source evidence to each specification issue and executions to its follow-on checker issue. |
| GLM 3, minor. The ABI citation conflated validation and lookup. | Distinguished validation of expression names from the first matching expression selected by the assertion loop. |
| Gemini 1, major. The briefs omitted Firm partial supersession and its sweep. | Required the status, index, affected text, sweep and strongest-row review for a Firm change. |
| Gemini 2, major. The briefs lacked closure and baseline rules and conditioned handoffs loosely. | Required owner-accepted decisions and merge pins, specified a fallback base if #402 is still open and assigned executable evidence for either outcome. |
| Gemini 3, major. Concurrent agreement omitted ABI facts, operand checks and Miri stand-ins. | Added those obligations and controls to #406 while leaving the recording mechanism open. |
| Gemini 4, major. Existing self-tests did not feed malformed members through the readers. | Required both consumers' inventory paths to exercise the decided refusal cases in self-tests or dedicated nextest tests. |
| Gemini 5, major. Wholly approved proof could be bypassed by empty implemented-row selection and the execution venues were unspecified. | Added the empty-selection case and existing GNU and musl lanes. The allowed case needs isolated-header positive and negative proof, and the prohibited case needs refusal before C input. |
| Gemini 6, minor. The JSON source citation skipped row parsing and repeated status validation. | Extended the source spans to cover the row parser, decoded-key lookup and expression assertion loop. |
| Gemini 7, minor. The live inventory cannot exercise a concurrent row 11. | Assigned concurrent-agreement evidence to synthetic fixtures and the staging control to the unchanged live inventory. |
| GLM re-check 1, minor. V3 still linked the first follow-up draft. | V3a links the revised briefs. The ADR uses filed issue numbers. |
| GLM re-check 2, minor. Criterion 2 required partial supersession unconditionally. | The final briefs require partial supersession and its sweep for a Firm change or extension, or evidence that the Working-amendment route suffices. Both routes retain Class S review. |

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

The design dispositions cover their stated revisions. The ADR change
review, security review, final pinned whole-change read, owner decision,
merge and resulting checker enforcement remain pending. See the
[ADR Review](../adr/0011-linux-abi-headers-before-implementation.md#review)
for the supersession sweep and landing evidence.

Written by codex:gpt-6.2-sol for the maintainer.
