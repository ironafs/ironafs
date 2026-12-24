<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #395, ADR 0005 closed-list rendering

Class S. Branch `issue-395`. Base
`697fbc12f71dcd31ee1b1806d8ed1d172964a318`.

| Change | Commit | Tree |
|---|---|---|
| Implementation | `4fe39a89` | `e31ef36b` |
| Code fix round 1 | `f65ce8f5` | `afc01b72` |
| N3 test fix | `afe26dd2` | `75fe2198` |

## What the change does

The shared inventory reader accepts a restricted Markdown form that
renders one unambiguous section 2 heading and one visible table. The
rendered row order, IDs, five clause cells and ordered Linux ABI headers
agree with the source read by `check-os`. The restriction covers the
whole document, including content before the section and possible
competing headings later in the ADR. Both inventory entry points and the
ABI guard use the same reader. The live ADR and `sites.json` match the
base. [ADR 0005](../adr/0005-ironafs-os.md) · [#393 deferral](2026-12-13-393-inventory-reader.md) · [#402 header mirror](2026-12-14-402-header-mirror-check.md)

## Seats and departures

`codex:gpt-6.2-sol` wrote the design and implementation through the codex
CLI at high effort. OpenAI was the author family. The required reviews
used the class S design and code routes and a separate security seat.
The Gemini security seats received tracked-only clones with repository
access under the #397 arrangement. Quota headroom was not reported by
any lane. [Workflow routing](../workflow.md#model-routing)

| Void run | Agent | Served model | Effort | Disposition | Quota headroom |
|---|---|---|---|---|---|
| First design author run | `codex` | `gpt-6.2-sol` | high | The provider's cybersecurity filter stopped the run. The redrafted brief framed the task as agreement between rendered and parsed Markdown, and a fresh run produced the design. | not reported |
| First GLM design dispatch | `glm` | `glm-5.3` | high | The dispatch stopped at its 60-turn cap. The completed continuation supplies the design verdict below. | not reported |

## Pre-code design

Design v1 has SHA-256 prefix `9a3ff2a542c0930e`. The reviewed design v2 has
prefix `7f905c4ccde08e5b`. Both use the base above. The rendering model
applies CommonMark with GFM tables and inline extensions, followed by
HTML5 parsing with raw HTML enabled.

EXECUTED on macOS arm64 at the base. cmarkgfm 2025.10.22 and Chromium
156.0.8078.4 showed one visible H3 and one closed-list table for the live
ADR and the accepted code and bare-header control. All 27 ordered rows
and eight fields agreed with the copy in both forms. Chromium initially
could not start its multiprocess renderer in the sandbox. The repeated
observation used single-process mode and blocked browser requests.

| Plant at the base | Renderer observation | `check-os` exit |
|---|---|---:|
| Three early comment closes | The injected table was visible and the 27 checked rows were hidden. | 0 |
| Inline, quote and list HTML | The H3 was visible and the 27 checked rows were hidden. | 0 |
| Escaped, entity and Setext headings with a hidden earlier list | A different one-row table was visible. The alternate heading was H3 in the ATX cases and H2 in the Setext case. | 0 |
| Alternate headings alone | Two visible headings had the reserved title. | 0 |
| Existing F2 control | The injected table followed the visible inventory. Line 629 had the existing literal HTML table-tag diagnostic. | 1 |

| Seat | Agent | Served model | Effort | Verdict | Quota headroom |
|---|---|---|---|---|---|
| Design, resumed | `glm` | `glm-5.3` | high | PASS, one minor G1 (uncalibrated on IronAFS) | not reported |
| Design | `deepseek` | `deepseek-flash` | max | FAIL, one major D1 and two minors D2 and D3 | not reported |
| Security | `gemini` | `gemini-4-neon-high` | high | PASS, two minors S1 and S2 (uncalibrated on IronAFS) | not reported |

## Design fix round 1

The controller confirmed all six findings. Each raising seat verified its
disposition on v2. This Gemini verification was the first with its tool
reads recorded. All 14 reads were within its three-file manifest.

| Seat | Agent | Served model | Effort | Verdict | Quota headroom |
|---|---|---|---|---|---|
| Scoped design verification | `glm` | `glm-5.3` | high | PASS, G1 fixed (uncalibrated on IronAFS) | not reported |
| Scoped design verification | `deepseek` | `deepseek-flash` | max | PASS, D1–D3 fixed, one new minor count claim refuted below | not reported |
| Scoped security verification | `gemini` | `gemini-4-neon-high` | high | PASS, S1 and S2 fixed, zero findings (uncalibrated on IronAFS) | not reported |

| Finding | Origin and kind | Disposition |
|---|---|---|
| G1, GLM minor. The BOM and NUL diagnostic format was ambiguous. | `origin: pre-existing`, `kind: contract` | V2 pins the full ADR path, physical line and `unsupported control in ADR 0005` reason. |
| D1, DeepSeek major. The indentation exemption had no rule establishing a code block in paragraphs or containers. | `origin: pre-existing`, `kind: missing mechanism` | V2 applies the same literal-angle and proved-span rules to indented lines. The live scan found 21 angle-bearing lines, and all pass without an indentation exemption. |
| D2, DeepSeek minor. The existing `tíme.h` test expected a semantic header finding before the proposed presentation check. | `origin: pre-existing`, `kind: consistency between parts` | V2 pins the complete vectors. Non-ASCII header payloads, empty spans and display-changing spacing draw the presentation diagnostic. Stable cells still reach semantic validation. |
| D3, DeepSeek minor. The changed existing vectors were unspecified. | `origin: pre-existing`, `kind: contract` | V2 enumerates the ordered results and physical lines for the affected tests. |
| S1, Gemini minor. The rule for a pipe inside the angle-bearing span itself was implicit. | `origin: pre-existing`, `kind: correctness` | V2 requires the entire prefix through the matching closer to contain no raw pipe. A two-line GFM table control pins the result. |
| S2, Gemini minor. The cell grammar omitted nonempty, nonadjacent spans and single spacing in plain runs. | `origin: pre-existing`, `kind: correctness` | V2 requires those constraints and pins exact presentation findings for the relevant cells. |
| DeepSeek verification minor. The count was said to be 18 angle-bearing lines. | `origin: introduced by fix round 1` (alleged), `kind: other` | Refuted. `git show 697fbc12:docs/adr/0005-ironafs-os.md \| grep -c '<'` returned 21, matching GLM's scan. Counting individual characters in the same input gave 28 occurrences. |

## Implementation and code review round 1

EXECUTED on macOS arm64. With the new assertions on the unchanged reader,
focused nextest exited 100 with 86 passes and 22 failures. The missing
findings appeared as empty actual vectors in the new comment, HTML,
heading, span and BOM cases. A scratch run of the grouped cases showed
53 mismatched vectors. The same focused selection passed all 108 tests
after the implementation.

A comment-only fix still missed the closing angle, inline, quote, list
and alternate heading findings. With the copy held byte for byte, the
isolated early-comment fixture exited 0 on the base and exited 1 on the
implementation. The latter reported exactly the raw-angle findings at
ADR lines 452 and 1838.

Code review covered `697fbc12..4fe39a89` across the reader, fixture
builder and tests.

| Seat | Agent | Served model | Effort | Verdict | Quota headroom |
|---|---|---|---|---|---|
| Code | `glm` | `glm-5.3` | high | PASS, one minor G1 | not reported |
| Code, second family | `deepseek` | `deepseek-flash` | max | PASS, two minors D1 and D2 | not reported |
| Security | `gemini` | `gemini-4-neon-high` | high | FAIL, one major S1 and one minor S2 (uncalibrated on IronAFS) | not reported |
| Consistency writer | `glm` | `glm-5.3` | high | 74 verdicts, one reuse finding C1 (uncalibrated on IronAFS) | not reported |

| Finding | Origin and kind | Disposition |
|---|---|---|
| S1, Gemini major. A multi-line link reference title or label could conceal a heading that the reader treated as structural. | `origin: pre-existing`, `kind: missing mechanism` | Fixed in `f65ce8f5`. The security seat reproduced acceptance on `4fe39a89`. The design-v2 addendum below closes the grammar gap. |
| S2, Gemini minor. Per-start trims and separator scans could take quadratic time on a single line. | `origin: pre-existing`, `kind: correctness` | Fixed in `f65ce8f5`. The heading scan trims once and the separator scan finds the eligible suffix once. The two 40 KB controls retained their accepted results. |
| G1, GLM minor. The same two loops repeated work on nested prefixes. | `origin: pre-existing`, `kind: correctness` | Fixed with S2 and verified by GLM. |
| D1, DeepSeek minor. The positional SPDX exception lacked negative tests on its own lines. | `origin: pre-existing`, `kind: other` | Fixed in `f65ce8f5` with exact findings for malformed and swapped prologue lines. The scratch reader with a weakened double-dash check failed the test. N3 isolates the suffix condition. |
| D2, DeepSeek minor. The bare-autolink, trailing-angle and cell-alphabet rules lacked direct test coverage. | `origin: pre-existing`, `kind: other` | Fixed in `f65ce8f5`. Removing each bare-autolink, trailing-angle or cell-alphabet predicate in separate scratch runs produced the intended assertion failures. |
| C1, GLM consistency finding. `assert_forged_table_refused` duplicated the HTML fixture text. | `origin: pre-existing`, `kind: consistency between parts` | Fixed in `f65ce8f5` by reusing `FORGED_HTML`. The helper's five callers kept their exact refusal vectors. |

### Design-v2 addendum

CommonMark 0.31.2 permits a multi-line link reference title or label. A
physical `###` line inside it can disappear from the rendered headings.
Design v2 omitted definitions even though the security brief named them.
The accepted grammar now refuses `]:` outside a proved code span anywhere
in the ADR. It uses the existing ordered line diagnostic with the reason
`link reference definition syntax in ADR 0005`. The live ADR contains
zero occurrences of the marker. [CommonMark 0.31.2 §4.7](https://spec.commonmark.org/0.31.2/#link-reference-definitions)

## Code fix round 1 and minor closure

EXECUTED at `4fe39a89` and `f65ce8f5`. The three link-reference plants
returned empty vectors on the old reader against the exact expected
findings at lines 629, 452 and 454. Focused nextest exited 100 before the
fix and 0 with all 10 tests passing afterwards. The direct reader,
shared CLI self-test and ABI guard all exercised the new refusal. The
serial debug timings fell from 18.124 s to 0.046 s for the quote prefix
and from 4.428 s to 0.060 s for the list prefix.

| Seat | Agent | Served model | Effort | Verdict | Quota headroom |
|---|---|---|---|---|---|
| Scoped code verification | `glm` | `glm-5.3` | high | PASS, G1 fixed, zero findings | not reported |
| Scoped code verification | `deepseek` | `deepseek-flash` | max | PASS, D1 and D2 fixed, three new minors N1–N3 | not reported |
| Scoped security verification | `gemini` | `gemini-4-neon-high` | high | PASS, S1 and S2 fixed, zero findings (uncalibrated on IronAFS) | not reported |

Gemini exercised bypass attempts during the scoped verification, with
about 49,000 thinking tokens. Its single read beyond the clone was its
own task log from the same run, within the #397 scope.

| Finding | Origin and kind | Disposition |
|---|---|---|
| N1, DeepSeek minor. An SPDX payload containing `]:` is refused. | `origin: introduced by fix round 1`, `kind: contract` | Closed as intended conservative narrowing. The document-wide rule allows the marker only inside a proved code span. The live SPDX prologue has zero occurrences of the marker. |
| N2, DeepSeek minor. Some literal `]:` in prose or indented text is harmless in Markdown and still refused. | `origin: introduced by fix round 1`, `kind: contract` | Closed as intended conservative narrowing. The grammar excludes uses outside a proved span so a source heading cannot be consumed by a link reference definition. The live ADR uses no such syntax. |
| N3, DeepSeek minor. The prologue tests failed other predicates before they could isolate the closing suffix. | `origin: introduced by fix round 1`, `kind: other` | Fixed by one test line in `afe26dd2`. It omits the suffix on line 1 and uses a single-dash close on line 2. A scratch reader with an optional suffix passed the old test and failed the new exact two-line assertion with exit 100. The real reader passed with exit 0. |

The stop rule closed the scoped review. The confirmed major and the
quadratic scans were fixed. N3 was a test-only minor fix recorded with
its acceptance evidence under the stop rule.

## Command evidence

EXECUTED on macOS arm64. The implementation passed the locked xtask
suite (1,228 tests), workspace nextest (2,277 passed, one skipped),
formatting, workspace Clippy, doc-tests and both OS check commands. An
isolated implementation-stage `cargo xtask check` reached Cargo Deny
after REUSE passed and hit the sandbox's read-only advisory lock. The
controller's later aggregate run passed, including Cargo Deny.

| Command or path | Result |
|---|---|
| `adr_row_cells` and `inventory::problems` | Both paths produced the same ordered line findings, including actual file lookups for present and absent IDs and `os::read_inventory`'s violation conversion. The live and extended positives kept ordered identities, five clause cells and ordered headers. |
| ABI inventory guard | `invalid_inventory_writes_no_abi_or_build_input` passed on the same refusals for `check-abi` and asserted empty output, empty proof directories and an absent build directory. |
| `cargo --locked xtask check-os` | Exit 0 at `f65ce8f5`. Matched 27 rows and 62 sites in 100 files. |
| `cargo --locked xtask check-os --self-test` | Exit 0 at `f65ce8f5`. Passed 30 accepted forms and caught 326 plants, including the three link-reference findings at shared fixture lines 10, 4 and 6. |
| `cargo nextest run --workspace --retries 0 --no-tests fail` | Exit 0 at `f65ce8f5`. 2,284 passed and one skipped. |
| `cargo fmt --all --check`, `cargo clippy --all-targets --workspace`, `cargo test --doc --workspace` | Exit 0 at `f65ce8f5`. 80 doc-tests passed. |
| `cargo xtask check` | Controller exit 0 at `f65ce8f5`, including the advisory, bans, licenses and sources checks. |
| Focused `malformed_spdx_prologue_is_refused`, formatting and workspace Clippy | All exited 0 on the N3 test fix. |

This pull request's CI supplies the hosted evidence for workspace tests,
doc-tests, Clippy, OS gates and the native ABI lanes.

## Whole-change read

The branch merged `main` after review (`1580614e`), so step 8's read
applies. The step 3 re-check on the merged tree found no changed
contract: `main` had added only #381's event-encoder tests and record,
and ADR 0005 and `sites.json` are unchanged from the base.

| Item | Value |
|---|---|
| Seat | `glm`, `glm-5.3`, high, fresh session |
| Target base | `d33665df22c2b2b66f1555e7fd4cb1b290e18833` |
| PR head | `c9557ce77619f9afc592735d161f02bff274dd99` |
| Candidate squash tree | `3ee485cd40a423e638df806cdab35806fc534d98` |
| Files read | the full diff from the base, this record, the review index, ADR 0005, `sites.json`, and the reader, fixtures, tests and their callers |
| Verdict | PASS, no correctness or contract defect; the merge brought no code change, and the record's pins, counts, dispositions, addendum and consistency pass agree with the code |

Every later change is to this record, so the read carries forward to the
landing candidate.

The branch merged `main` again after #389 landed (`cd0e3455`), keeping both review index rows. `main` had added only #389's state-test change and record, which touch no contract this change relies on. The reuse rows for `d554e5c5..cd0e3455` are identical in status, identity and kind to those the read covered, the substantive diff is unchanged, and the read carries forward on that basis.

The branch merged `main` a third time after #397 and #415 landed
(`f614b113`), keeping all review index rows. #397 changed
`docs/workflow.md` and the `review-lanes` skill: Gemini review seats read
a tracked-only snapshot, with their reads checked against the brief. This
change's Gemini seats already ran that way as recorded departures; the
recorded reads of its code fix verification were repository files and
the CLI's own task log from the same run, which the new rule counts as in
scope. #415 changed only workflow comments, their pins and the workflow
policy's tests. No contract this change relies on changed. The reuse rows
for `dcdccd43..f614b113` are identical in status, identity and kind, the
substantive diff is unchanged, and the read carries forward.

## Consistency pass

The verdicts were written for `697fbc12..afe26dd2`. After the merge of
`main` (`1580614e`, which brought only #381's event-encoder tests and
record), the report for `d33665df..1580614e` has the same added, changed,
removed and manual rows, byte for byte in status, identity and kind, so
the verdicts carry over to the merged head.

Commit: f614b113411e38e29fb733e322af3de776d48a5d

- [extends] crates/xtask/src/os/inventory.rs:655 - adr_rows	fn	23755..27503 | Extends the previous reader (from=) with Section tracking, the reject_controls prepass and one linear pass per line (inline_refusal, plain table_separator) while keeping the Identities duplicate check shared with the sites.json parse; complete_rows is its test caller and sizes, the fuzz and sites parses and split_list are scanners it does not call.
- [extends] crates/xtask/src/os/inventory.rs:670 adr_rows problem	closure	24457..24516 | Delegates to the new malformed_row where the old closure formatted the prefix inline, so reject_controls shares the wording; the adoption and scan problem closures build unrelated failure values.
- [new] crates/xtask/src/os/inventory.rs:763 - reject_controls	fn	27580..27998 | lint_workspace, stage, left_behind and judge collect workspace, container and assembly findings, so no existing item scans lines for NUL or a leading BOM before structure is read.
- [new] crates/xtask/src/os/inventory.rs:774 - table_start_findings	fn	28077..28633 | No candidate met the floor; it pairs the new cell_whitespace checks with the after-blank requirement for an otherwise canonical header pair.
- [new] crates/xtask/src/os/inventory.rs:792 - malformed_row	fn	28635..28755 | No candidate met the floor; it extracts the malformed-row prefix the old inline adr_rows closure formatted so the closure and reject_controls share one wording.
- [new] crates/xtask/src/os/inventory.rs:797 - Section	enum	28757..28846 | No candidate met the floor; a three-state Before/Inside/After enum replacing the old saw_section/inside booleans.
- [new] crates/xtask/src/os/inventory.rs:804 - structural_starts	fn	28920..29642 | The record.rs heading candidate parses one ATX form, and no existing item enumerates indented, quoted and list-marker container starts.
- [extends] crates/xtask/src/os/inventory.rs:824 - adr_heading	fn	29724..31424 | Extends the earlier form of this change by trimming trailing whitespace once before the starts loop and checking Setext on the trimmed start, so a 20 000-mark prefix needs one pass; the record.rs heading candidate remains just an ATX parser.
- [new] crates/xtask/src/os/inventory.rs:861 - heading_title	fn	31500..32237 | literal decodes quoted YAML, percent_decode decodes escapes, and identifier, expressions and stable_cell are flat charset checks, so none decodes a backtick-code-span ATX title.
- [extends] crates/xtask/src/os/inventory.rs:888 - table_separator	fn	32303..32789 | Extends this change's earlier table_separator (4fe39a89), rewritten to one linear check — the delimiter suffix with a hyphen overlapped by a structural start's width — so adr_rows no longer scans starts separately; table_heading splits a heading row, html_table_tag matches tag names, and clippy_reads, held_by_a_thread and names_a_ban are unrelated predicates.
- [new] crates/xtask/src/os/inventory.rs:901 - LINK_REFERENCE_SYNTAX	const	32791..32874 | No ranked item above the test twin held this message; it names the new link-reference-definition refusal, with tests.rs:466 keeping the same text as an independent expected diagnostic (the named §3a departure).
- [extends] crates/xtask/src/os/inventory.rs:903 - inline_refusal	fn	32876..33739 | Extends this change's angle_refusal (4fe39a89): it now also refuses `]:` link reference definitions, even inside the SPDX prologue, and returns the specific reason; the in_fenced_code candidate is called by adr_heading, not here.
- [new] crates/xtask/src/os/inventory.rs:934 - spdx_prologue	fn	33805..34270 | No candidate met the floor; it narrows the old block_refusal comment allowance to the two positional SPDX lines, printable-ASCII and without '--'.
- [new] crates/xtask/src/os/inventory.rs:948 - printable_ascii	fn	34272..34371 | is_word's lowercase-only alphabet, the identifier predicates, stable_cell's backtick-span cell rule (which itself calls printable_ascii at inventory.rs:1183) and is_oid's 40-hex test are different jobs; supported_characters is the closest shape but lives in workflows/yaml.rs as pub(super) for a different contract and is not callable here.
- [new] crates/xtask/src/os/inventory.rs:953 - literal_angles	fn	34457..34958 | plain_block_line tests a line's first byte, linux looks up a triple, identifier and is_triple are flat predicates and pipe_outside_span walks backticks from the right, so none recognises complete literal header names left to right.
- [new] crates/xtask/src/os/inventory.rs:969 - bare_autolink	fn	34960..35181 | clippy_reads, inherits_workspace_edition, inherits_workspace_lints, names_a_ban and the rewritten table_separator are unrelated predicates; no existing item recognises email, scheme or www autolinks.
- [extends] crates/xtask/src/os/inventory.rs:980 - inline_span_refusal	fn	35329..36803 | Extends this change's proved_angles (4fe39a89), keeping the right-to-left run/closer cache and now returning which refusal applies (`]:` or raw HTML); the placeholders candidate splits a different bracket grammar.
- [new] crates/xtask/src/os/inventory.rs:1022 - literal_inline_refusal	fn	36805..37042 | forbidden and debug_level return reasons from fixed tables rather than scanning text, so no existing item maps `]:` to the link-reference reason and everything else to literal_angles' verdict.
- [new] crates/xtask/src/os/inventory.rs:1030 - certified_plain	fn	37044..37176 | plain_block_line checks a line shape, stable_cell is the sibling cell rule, shell_variable delegates to matrix::identifier, pipe_outside_span tracks backtick runs and starts_like_date reads digits, so none composes the bracket, autolink and angle refusal for plain prose.
- [extends] crates/xtask/src/os/inventory.rs:1084 - adr_row	fn	39134..41411 | Extends the previous row reader with escaped-pipe, cell-whitespace and stable-cell refusals; parse_u64, read_type, bound_value and well_formed are validators it does not call, and valid_header_name is reached through parse_headers_cell/validate_headers.
- [departure] crates/xtask/src/os/inventory.rs:1160 - CELL_WHITESPACE	const	41413..41498 | Holds the production message; the byte-identical test const at tests.rs:471 is kept on purpose as an independent expected diagnostic (the §3a departure named in the implementation report), so no reference between the two is required.
- [new] crates/xtask/src/os/inventory.rs:1163 - cell_whitespace	fn	41565..41696 | supported_characters allows non-ASCII and refuses only controls, whitespace and BOM for workflow text while this refuses every control and every non-ASCII-space whitespace on the raw line, and stable_cell, held_by_a_thread, names_a_ban and html_table_tag do different jobs.
- [new] crates/xtask/src/os/inventory.rs:1169 - stable_cell	fn	41777..42700 | target_option, symbol_name and identifier are single-alphabet identifier predicates, cell_whitespace is the raw-byte sibling, and printable_ascii (which it calls for code spans) has no plain-separator, double-space or autolink rules.
- [new] crates/xtask/src/os/inventory.rs:1170 stable_cell stable_plain	closure	41818..42097 | No candidate met the floor; it is the plain-segment rule (alphabet, no double space, no autolink) local to the new stable_cell.
- [extends] crates/xtask/src/os/inventory.rs:1217 - validate_headers	fn	43211..43582 | Extends the previous check by extracting the inline name test into the new valid_header_name while keeping the duplicate-set half; no candidate reached the floor.
- [new] crates/xtask/src/os/inventory.rs:1230 - valid_header_name	fn	43584..44080 | Extracts the old inline validate_headers name test; symbol_name, target_option and identifier are flat predicates without the .h extension and per-component first-byte rules, is_journald_name checks an upper-case name, and tree::rust only checks an extension.
- [extends] crates/xtask/src/os/inventory/fixtures.rs:695 - rendering_cases	fn	23937..26613 | Extends this change's earlier rendering_cases (4fe39a89) with the reference-heading family, calling the new reference_heading_cases; table_cases, eligibility_cases, placement_cases, name_cases and malformed_adr_cases each build other rule families, so none is reused.
- [new] crates/xtask/src/os/inventory/fixtures.rs:779 - REFERENCE_SECTION_END	const	26615..26754 | No candidate met the floor; the planted link-reference block shared with tests.rs:962 so the CLI self-test replays the same bytes.
- [new] crates/xtask/src/os/inventory/fixtures.rs:781 - REFERENCE_HEADING_TITLE	const	26755..26845 | No candidate met the floor; the title-hiding reference block shared with tests.rs:969.
- [new] crates/xtask/src/os/inventory/fixtures.rs:782 - REFERENCE_HEADING_LABEL	const	26846..26930 | No candidate met the floor; the label-hiding reference block shared with tests.rs:982, the label test's replace_once of the reserved heading.
- [new] crates/xtask/src/os/inventory/fixtures.rs:784 - reference_heading_cases	fn	26932..28124 | No candidate met the floor; it builds the three link-reference-definition cases from the shared REFERENCE_* blocks for the same-bytes CLI self-test contract (fixtures.rs:929-930).
- [extends] crates/xtask/src/os/inventory/fixtures.rs:930 - cases	fn	32862..34700 | Extends the previous aggregation (unchanged body) with the families added inside rendering_cases and keeps calling the existing sibling live_cases; the snapshot, mirrors, property and wipe-self-test cases are separate aggregators.
- [extends] crates/xtask/src/os/inventory/tests.rs:168 impl(Table) extended	fn	5721..5827 | Still a one-line delegator, now to the renamed extended_inputs(false); the sibling extended_with_staged_headers delegates the same way and Builder::new, file_too_large, default and Counter::new are unrelated constructors.
- [extends] crates/xtask/src/os/inventory/tests.rs:173 impl(Table) extended_with_staged_headers	fn	5833..5958 | Still a one-line delegator, now to the renamed extended_inputs(true); extended is its sibling and the four constructor candidates are unrelated.
- [extends] crates/xtask/src/os/inventory/tests.rs:178 impl(Table) extended_inputs	fn	5964..7755 | Renames the removed extended_copy and now also returns the extended copy text for the rendering test; the listed tests are callers or unrelated, though approved_linux_row_accepts_its_staged_headers repeats its staged splice (see findings).
- [new] crates/xtask/src/os/inventory/tests.rs:464 - LATE_FENCE	const	16073..16143 | No candidate met the floor; the expected message for a fence after the section, following the existing DIGITS/OUTSIDE/FENCE const pattern.
- [new] crates/xtask/src/os/inventory/tests.rs:465 - RAW_ANGLE	const	16144..16213 | No candidate met the floor; the expected message for the raw-HTML/unproved-span refusal, in the module's established const style.
- [departure] crates/xtask/src/os/inventory/tests.rs:466 - LINK_REFERENCE	const	16214..16290 | Kept on purpose as an independent expected diagnostic in the tests' established style (the same §3a departure named in the implementation report), not a reference to production's LINK_REFERENCE_SYNTAX; it is the expectation asserted at tests.rs:964, 974, 984 and 1002.
- [new] crates/xtask/src/os/inventory/tests.rs:467 - ATX	const	16291..16354 | No candidate met the floor; the expected message for adr_heading's unsupported-ATX refusal, in the established const style.
- [new] crates/xtask/src/os/inventory/tests.rs:468 - SETEXT	const	16355..16412 | No candidate met the floor; the expected message for the Setext refusal, in the established const style.
- [new] crates/xtask/src/os/inventory/tests.rs:469 - CELL	const	16413..16471 | No candidate met the floor; it mirrors adr_row's inline "cell syntax can change when rendered" literal, which is not a named item to call, matching the DIGITS/OUTSIDE precedent.
- [new] crates/xtask/src/os/inventory/tests.rs:470 - CONTROL	const	16472..16528 | The three CONTROL candidates are a u8 sentinel value and two source-text fixtures in other modules, so the matches are name-only with different bytes.
- [departure] crates/xtask/src/os/inventory/tests.rs:471 - CELL_WHITESPACE	const	16529..16614 | The implementer kept it as an independent expected diagnostic rather than referencing super::CELL_WHITESPACE, per the §3a departure named in the implementation report; it is used only as an expectation (the CELL_WHITESPACE tuple at tests.rs:1196 passed to assert_extra, and assert_malformed at tests.rs:1214), so the duplication is deliberate.
- [new] crates/xtask/src/os/inventory/tests.rs:472 - TABLE_PLACEMENT	const	16615..16697 | No candidate met the floor; it mirrors table_start_findings' inline placement literal, which is not a named item, matching the established const style.
- [new] crates/xtask/src/os/inventory/tests.rs:473 - STRAY_SEPARATOR	const	16698..16776 | No candidate met the floor; it mirrors adr_rows' inline stray-separator literal, not a named item, in the established const style.
- [new] crates/xtask/src/os/inventory/tests.rs:474 - ESCAPED_PIPE	const	16777..16844 | No candidate met the floor; it mirrors adr_row's inline escaped-pipe literal, not a named item, in the established const style.
- [extends] crates/xtask/src/os/inventory/tests.rs:714 - unframed_delimiter_cannot_start_another_table	fn	23072..23440 | Unchanged by the fix commit and still extending the old expectations: a "# | Site id" line reads as a heading (ATX) under structural_starts while the remaining lines stay OUTSIDE; short_delimiters, blockquotes, assert_forged_table_refused and fenced_headings cover different plants.
- [extends] crates/xtask/src/os/inventory/tests.rs:743 - html_cannot_hide_a_second_table_behind_a_heading	fn	24149..24800 | Unchanged by the fix commit: the open and close lines draw RAW_ANGLE (the retired HTML_BLOCK is gone) and a complete comment drops the close-line finding; fenced_headings and the delimiter siblings cover other plants.
- [extends] crates/xtask/src/os/inventory/tests.rs:766 - assert_commented_table	fn	24802..25150 | Unchanged by the fix commit: the planted comment blanks the line before the heading and the finding is RAW_ANGLE at the heading's line; assert_detached_row (93) is the structurally similar neighbour for detached rows, not a comment planter.
- [extends] crates/xtask/src/os/inventory/tests.rs:787 - only_a_complete_comment_can_start_with_a_less_than_sign	fn	25397..25682 | Unchanged by the fix commit: plants after the two SPDX lines via after_prologue (comments are legal only there) and expects one RAW_ANGLE per line at line 4.
- [extends] crates/xtask/src/os/inventory/tests.rs:794 - fences_before_the_closed_list_are_refused	fn	25684..25874 | Unchanged by the fix commit: plants after the prologue via after_prologue so the four fence openers report EARLY_FENCE at line 4; closed_list_heading_variants is the sibling that plants heading variants the same way.
- [extends] crates/xtask/src/os/inventory/tests.rs:800 - a_backtick_in_the_info_string_prevents_a_backtick_fence	fn	25876..26226 | Unchanged by the fix commit: the info-string prose is planted after the prologue with after_prologue instead of prefixing the file; block_checks, the new reference-marker and long-prefix siblings cover the refused forms.
- [extends] crates/xtask/src/os/inventory/tests.rs:811 - block_checks_cover_the_whole_document	fn	26228..26982 | Unchanged by the fix commit: renames and inverts the removed block_checks_stop_at_section_end, with structural checks continuing past the section end (LATE_FENCE) while a table after a closing level-3 heading stays unread; the listed siblings are other plants it does not duplicate.
- [extends] crates/xtask/src/os/inventory/tests.rs:837 - closed_list_heading_variants_are_refused_anywhere	fn	26984..27880 | Unchanged by the fix commit: the variant block is planted after the prologue (findings at line 4) via after_prologue; the trailing-duplicate sibling at 871 still covers the after-the-section case.
- [extends] crates/xtask/src/os/inventory/tests.rs:863 - only_the_closed_list_title_is_reserved	fn	27882..28231 | Unchanged by the fix commit: the four-space-indented reserved title draws NON_CANONICAL and the trailing-hash spelling draws ATX where the old test accepted them, while the seven-hash (level 7), no-space and continued-title spellings remain accepted; the heading-variants sibling covers non-canonical spellings of the reserved title.
- [extends] crates/xtask/src/os/inventory/tests.rs:879 - assert_hidden_copy	fn	28520..28974 | Unchanged by the fix commit: takes a findings list instead of one reason, because a hidden table yields the opener's RAW_ANGLE or EARLY_FENCE, a closing LATE_FENCE and the trailing NON_CANONICAL.
- [extends] crates/xtask/src/os/inventory/tests.rs:890 - an_earlier_comment_cannot_supply_the_table	fn	28976..29114 | Unchanged by the fix commit: passes the new findings (RAW_ANGLE at line 1 plus NON_CANONICAL at 37) through the widened assert_hidden_copy; an_earlier_fence is the fence twin, not a copy.
- [extends] crates/xtask/src/os/inventory/tests.rs:895 - an_earlier_fence_cannot_supply_the_table	fn	29116..29302 | Unchanged by the fix commit: adds the closing fence's LATE_FENCE at line 35 alongside EARLY_FENCE and NON_CANONICAL; the comment twin supplies the parallel comment case.
- [extends] crates/xtask/src/os/inventory/tests.rs:904 - assert_forged_table_refused	fn	29304..29653 | Extends the helper and now reuses the FORGED_HTML const (tests.rs:905) instead of inlining the forged markup, closing the earlier consistency-pass finding; a multi-line prefix still also draws RAW_ANGLE for its invalid prose prefix.
- [new] crates/xtask/src/os/inventory/tests.rs:940 - after_prologue	fn	30166..30326 | without, executed, without_lines, staged and impl_key are name/shape matches in other modules; no existing helper plants after the two SPDX prologue lines.
- [new] crates/xtask/src/os/inventory/tests.rs:945 - POINT_THREE	const	30328..30388 | No candidate met the floor; the "### 3." anchor from the ADR that close_template's plant needs.
- [new] crates/xtask/src/os/inventory/tests.rs:946 - FORGED_HTML	const	30389..30457 | No candidate met the floor; the forged-table markup, now shared by both the comment-end tests (tests.rs:1052) and assert_forged_table_refused (tests.rs:905).
- [new] crates/xtask/src/os/inventory/tests.rs:947 - ALTERNATE_HEADINGS	const	30458..30646 | No candidate met the floor; pairs the three escaped, entity and Setext spellings of the reserved title with their ATX/SETEXT reasons.
- [reuses] crates/xtask/src/os/inventory/tests.rs:953 - before	fn	30648..30772 | Calls the existing replace_once helper (tests.rs:441) so the anchor is asserted to occur once; with_adr_headers builds a different edit, os::tests::planted (os/tests.rs:20) does a replacen with only a change check, and cell/definition/tests.rs:92 planted asserts the same exact-once count before its replacen.
- [new] crates/xtask/src/os/inventory/tests.rs:957 - close_template	fn	30774..30862 | Composes the new before with the POINT_THREE anchor; name, quote, escaped, regression_test_name and abi::identity are unrelated string builders.
- [new] crates/xtask/src/os/inventory/tests.rs:962 - reference_title_cannot_hide_the_end_of_the_section	fn	30864..31079 | Replays the shared fixtures::REFERENCE_SECTION_END block for the reader while reference_heading_cases runs it through the CLI self-test; blockquotes, html_table_tags and the pipe siblings cover other hiding forms.
- [new] crates/xtask/src/os/inventory/tests.rs:968 - reference_title_cannot_hide_the_closed_list_heading	fn	31081..31337 | Plants the shared REFERENCE_HEADING_TITLE block in place of the reserved heading and expects LINK_REFERENCE at line 452; the label twin at 978 (75) plants the label form, a different injection.
- [new] crates/xtask/src/os/inventory/tests.rs:978 - reference_label_cannot_hide_the_closed_list_heading	fn	31339..31595 | Plants the shared REFERENCE_HEADING_LABEL block and expects LINK_REFERENCE at line 454; the title twin at 968 hides the heading inside the title, a different position.
- [new] crates/xtask/src/os/inventory/tests.rs:988 - reference_marker_needs_a_proved_code_span	fn	31597..32140 | longer_names (50), a_backtick, long_list_prefix, a_conforming_row_passes and block_checks cover other proved or refused forms; this one proves `]:` is safe only inside code spans, with a proved counterexample plus four refused plants.
- [new] crates/xtask/src/os/inventory/tests.rs:1007 - long_quote_prefix_with_trailing_spaces_is_accepted	fn	32142..32454 | The list twin (60) covers "- " repeats and the other candidates are unrelated; this pins the linear single-pass behaviour on a 20 000-mark quoted prefix with trailing spaces.
- [new] crates/xtask/src/os/inventory/tests.rs:1017 - long_list_prefix_without_a_separator_is_accepted	fn	32456..32735 | The quote twin (60) covers ">" repeats; this pins the linear behaviour on a 20 000-item list prefix with no separator, and the remaining candidates are other plants.
- [new] crates/xtask/src/os/inventory/tests.rs:1027 - malformed_spdx_prologue_is_refused	fn	32737..33623 | No candidate met the floor; it plants five malformed SPDX payload pairs plus swapped prologue lines, each drawing RAW_ANGLE, to exercise spdx_prologue's narrow allowance.
- [new] crates/xtask/src/os/inventory/tests.rs:1051 - early_comment_ends_cannot_hide_the_inventory	fn	33625..33978 | alternate_headings_cannot_select (51) and inline_and_container_html (43) plant other forms; this family closes a </template> at POINT_THREE so the three early comment-end spellings cannot end the raw HTML.
- [new] crates/xtask/src/os/inventory/tests.rs:1060 - inline_and_container_html_cannot_hide_the_inventory	fn	33980..35040 | unproved_spans (51) and the fence siblings cover other plants; this test walks each container form of a raw <template> opener plus the proved code-span counterexample.
- [new] crates/xtask/src/os/inventory/tests.rs:1092 - alternate_headings_cannot_select_a_different_inventory	fn	35042..36180 | early_comment_ends (51) is the other family; this one asserts escaped, entity and Setext spellings of the reserved title cannot select a different table, alone or mixed with a hidden original.
- [extends] crates/xtask/src/os/inventory/tests.rs:1120 - unproved_spans_cannot_mask_raw_html	fn	36182..37813 | Extends the earlier form with four more plants (www, https and user autolinks and a bare `<` before the span) alongside the original five; inline_and_container_html (51) accepts proved forms and the remaining candidates cover other behaviour.
- [extends] crates/xtask/src/os/inventory/tests.rs:1169 - closed_list_table_rejects_unproved_layout	fn	37815..39670 | Extends the earlier consolidation with one more cell case — emphasis markers around a code span ("*`decl(...)`*") draw CELL — on top of the CONTROL, placement, separator, escaped-pipe and whitespace expectations.
- [reuses] crates/xtask/src/os/inventory/tests.rs:1219 - extended_tables_preserve_rendered_rows_and_lookup_cells	fn	39672..41169 | Calls the new Table::extended_inputs for both staged states and the existing complete_rows instead of re-splicing the fixture; adr_rows_match_expected_identities, lookup_refuses, none_omits and unproved_spans are assertions it does not duplicate.
- [extends] crates/xtask/src/os/inventory/tests.rs:1257 - longer_names_inside_proved_code_spans_are_accepted	fn	41171..41515 | Keeps the accepted half of the removed longer_names_are_not_html_table_tags; long_list_prefix (55), reference_marker (50), a_backtick, long_quote_prefix and unproved_spans cover refused or other proved forms.
- [new] crates/xtask/src/os/inventory/tests.rs:1268 - exposed_longer_html_names_are_refused	fn	41517..41722 | The refused half of the removed test under the RAW_ANGLE rule; html_table_tags_are_refused (56) covers only the six tag names and the pipe/heading siblings cover other refusals.
- [extends] crates/xtask/src/os/inventory/tests.rs:1279 - html_table_tags_are_refused_anywhere_in_the_section	fn	41868..42496 | Unchanged by the fix commit: the bare "\n<table>" plant expects HTML_TABLE (the old HTML_BLOCK message retired with block_refusal); exposed_longer_html_names and the cell-span sibling are neighbouring cases.
- [extends] crates/xtask/src/os/inventory/tests.rs:1293 - a_fence_cannot_turn_the_table_into_code	fn	42498..43031 | Unchanged by the fix commit: the blank line between the fence's info string and the planted heading lets the pair still open a table under the after-blank rule while the fence lines stay FENCE; data_rows and the escaped-pipe sibling cover other malformations.
- [extends] crates/xtask/src/os/inventory/tests.rs:1305 - fenced_headings_cannot_hide_a_following_row	fn	43033..43447 | Unchanged by the fix commit: the closing fence after the section also yields LATE_FENCE alongside FENCE; html_cannot_hide and the delimiter siblings plant other blocks.
- [extends] crates/xtask/src/os/inventory/tests.rs:1316 - assert_detached_row	fn	43449..44245 | Unchanged by the fix commit: an interruption of "### End" plus the reserved heading reports only DUPLICATE because later lines stop being read, while the plain heading restart keeps DUPLICATE plus OUTSIDE.
- [extends] crates/xtask/src/os/inventory/tests.rs:1375 - data_rows_cannot_stand_in_for_the_header_pair	fn	45548..45927 | Unchanged by the fix commit: the sixth body line draws RAW_ANGLE under the angle rules while the rest stay OUTSIDE; a_fence_cannot, malformed_header_candidates and the siblings cover other substitutions.
- [extends] crates/xtask/src/os/inventory/tests.rs:1411 - lookup_refuses_a_missing_or_empty_table	fn	46884..47601 | Unchanged by the fix commit: the renamed-heading variant is built from the already-emptied table so only the heading differs, since adr_rows checks inlines on every line before the section gate; the abi-test candidates are unrelated fixture tests.
- [extends] crates/xtask/src/os/inventory/tests.rs:1512 - adr_rows_keep_leading_zeroes_and_literal_id_text	fn	50114..50554 | Unchanged by the fix commit: renames and narrows the removed adr_rows_keep_number_and_id_text_and_escaped_bars, with spaces-in-id and escaped bars now refused elsewhere; the 44-45 candidates are unrelated tests.
- [extends] crates/xtask/src/os/inventory/tests.rs:1884 - adr_header_cells_require_the_exact_code_span_list_syntax	fn	62454..64182 | Extends the exact-message table with one more row-level CELL refusal ("`time.h` &") alongside the moved empty-span, non-ASCII and double-space cells; the 48-score siblings are other header-eligibility assertions.

### Removed rows

- `block_refusal` gave way to the whole-document heading and inline
  checks. The latter keep the two positional SPDX comments as the raw
  HTML exception.
- `Table::extended_copy` became `extended_inputs`, sharing the same
  extended ADR and inventory bytes with the file-based lookup test.
- `HTML_BLOCK` gave way to the whole-document raw-angle expectations.
- `block_checks_stop_at_section_end` became
  `block_checks_cover_the_whole_document`, with an unrelated suffix
  Markdown table as an accepted control.
- `longer_names_are_not_html_table_tags` split into an accepted proved
  code example and a refusal of an exposed longer HTML name.
- `adr_rows_keep_number_and_id_text_and_escaped_bars` became
  `adr_rows_keep_leading_zeroes_and_literal_id_text`. Its former padded
  ID and escaped-bar inputs are covered by the layout refusals. The
  generic splitter still has its escaped-bar control.
- In the fix-only range, `inline_refusal` and `inline_span_refusal`
  replace `angle_refusal` and `proved_angles`, sharing the span proof
  across the two diagnostics.

### Coverage and verifier corrections

| Scope | Agent | Served model | Effort | Verdict | Quota headroom |
|---|---|---|---|---|---|
| `697fbc12..f65ce8f5`, verdict writer, resumed | `glm` | `glm-5.3` | high | 88 verdicts, C1 closed (uncalibrated on IronAFS) | not reported |
| `697fbc12..afe26dd2`, verifier | `deepseek` | `deepseek-flash` | max | PASS with 10 minor verdict-text corrections | not reported |
| Corrected list, scoped re-check | `deepseek` | `deepseek-flash` | max | PASS | not reported |

The writer compared the changed helpers and tests with their displayed
candidates and neighbours, including the shared heading, fence, pipe
and header helpers and the fixture builders and runners. The verifier
checked each identity above against the diff, code and full candidate
report, including rows without hits. Manual comparisons traced the
shared reader into lookup, OS and ABI callers and checked the existing
fuzz appendix consumer of the splitter. The report has six removed rows
and no separate manual, declaration or context rows.

The candidate floor was 40 and the display cap was five. Nonzero cut
counts at the final pin were as follows.

- In `inventory.rs`, `heading_title` had 3, `adr_row` had 6,
  `table_separator`, `printable_ascii`, `literal_angles`,
  `bare_autolink`, `certified_plain` and `cell_whitespace` had 47
  each, `stable_cell` had 50 and `valid_header_name` had 52.
  In `fixtures.rs`, `rendering_cases` had 1.
- In `tests.rs`, `Table::extended` had 19 and
  `Table::extended_with_staged_headers` had 18. `close_template` had
  26. `html_table_tags_are_refused_anywhere_in_the_section` had 1.
  `a_fence_cannot_turn_the_table_into_code` and
  `data_rows_cannot_stand_in_for_the_header_pair` had 2 each.
- In `tests.rs`, `unframed_delimiter_cannot_start_another_table`,
  `before` and `reference_title_cannot_hide_the_end_of_the_section`
  had 3 each. `assert_forged_table_refused`,
  `long_quote_prefix_with_trailing_spaces_is_accepted` and
  `longer_names_inside_proved_code_spans_are_accepted` had 4 each.
  `assert_commented_table`, `block_checks_cover_the_whole_document`,
  `reference_marker_needs_a_proved_code_span`,
  `long_list_prefix_without_a_separator_is_accepted` and
  `exposed_longer_html_names_are_refused` had 5 each.
- In `tests.rs`, `a_backtick_in_the_info_string_prevents_a_backtick_fence`,
  `inline_and_container_html_cannot_hide_the_inventory` and
  `assert_detached_row` had 6 each. `after_prologue`,
  `unproved_spans_cannot_mask_raw_html` and
  `lookup_refuses_a_missing_or_empty_table` had 7 each.

The controller re-pinned 17 test-function identities shifted by the N3
insertion, with names and reasons carried forward. The independent
`CELL_WHITESPACE` expectation is a `[departure]` so the diagnostic test
pins its own expected text.

The 10 verifier findings below concern the refreshed verdict text. Each
has `origin: introduced by fix round 1` and
`kind: consistency between parts`. The controller applied all ten
proposed corrections verbatim. The verifier passed the corrected list.

| Verdict | Disposition |
|---|---|
| `table_separator` | Changed the label to `[extends]` and identified its earlier per-start check. |
| `rendering_cases` | Named its earlier form as the extension point and identified its caller in `cases`. |
| `only_the_closed_list_title_is_reserved` | Named the indented-title and trailing-hash diagnostic cases and the seven-hash accepted case. |
| `printable_ascii` | Compared the actual ranked candidate `stable_cell`. |
| `adr_row` | Recorded its indirect call to `valid_header_name` through the header reader. |
| `malformed_spdx_prologue_is_refused` | Recorded the five prologue pairs and the swapped-line check after N3. |
| `REFERENCE_HEADING_LABEL` | Corrected the shared test reference. |
| `reference_heading_cases` | Corrected the citation of the shared fixture contract. |
| `CELL_WHITESPACE` | Corrected the test references for the independently expected diagnostic. |
| `before` | Distinguished the exact-once check in the cell test helper from the OS test helper's replacement check. |

Written by codex:gpt-6.2-sol.
