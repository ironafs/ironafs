<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #393, reading the ADR 0005 inventory

Class S. Branch `m2a-393-inventory-rows`. Work started on `08b6f471`.
The final substantive range is `dfb62f42..4df2b7c1`. The reviews and
checks below took place on 2026-12-13.

## What the change does

INSPECTED the [closed list](../adr/0005-ironafs-os.md), the reader and its
callers. The old tests rejected a valid extension because they expected
24 rows and `mem-wipe` last. The old reader could also skip a malformed
extra line. If the copy lacked the same line, both inventories still agreed.

The two test suites now compare the entire ordered sequence of row numbers
and site IDs with independent expectations and with `sites.json`. An
approved amendment must update those expectations. The reader reports each
malformed line in order and withholds partial tables from both inventory
validation and site lookup. Copy-only checks still run. This changes
enforcement of a Firm decision. The ADR, live copy, bindings and approvals
are unchanged.

## Seats and departures

INSPECTED the review outputs and the [routing rules](../workflow.md#model-routing).
Codex (`codex`, `gpt-6.3-astra`, Codex CLI) wrote the brief, design and
implementation. OpenAI held no required review seat. The tables use agent
IDs. GLM (`glm`) served `glm-5.3` at high. Gemini (`gemini`) served
`gemini-4-neon-high` at high. DeepSeek (`deepseek`) served
`deepseek-flash`. Its brief runs used max. The consistency checks have
the default routing in §2. The check results do not state the served effort.

- GLM used 5.3 despite the owner's standing preference for 5.4 and the
  proposed 5.4 design seat. The served pin matches §2.
  [The code suite](2026-11-21-lane-calibration.md#what-the-pass-covers)
  qualifies 5.3 high for ordinary class S code review. Document review,
  refutation and consistency have separate calibration requirements.
- For Gemini security verification 4, the owner approved repository
  access in chat on 2026-12-13. This was the first such Gemini seat.
  A tracked-only clone and a scope manifest replaced the inline-only
  brief. The run used 83,556 input tokens. This departure from §2
  also covered verification 5, pending #397.
- The owner approved running DeepSeek at peak for the consistency
  checks in chat on 2026-12-13, an exception to §2's off-peak rule.

## Issue brief

INSPECTED five completed reviews for one filed brief. This is the
brief-review record carried by its first implementing PR. The pins here
and in the design review are SHA-256 prefixes.

| Draft | Seat | Verdict | Quota headroom |
|---|---|---|---|
| v1 `6984896635b6` | `deepseek`, full | FAIL, two majors and minors (uncalibrated on IronAFS) | not reported |
| v1 `6984896635b6` | `gemini`, focused | FAIL, one major and two minors (uncalibrated on IronAFS) | not reported |
| v2 `a13224342c89` | `deepseek`, fix 1 | PASS, citation nit and attribution question (uncalibrated on IronAFS) | not reported |
| v2 `a13224342c89` | `gemini`, fix 1 | FAIL, one major (uncalibrated on IronAFS) | not reported |
| v3 `023970862e20` | `gemini`, fix 2 | PASS, zero findings (uncalibrated on IronAFS) | not reported |

| Finding | Tags | Disposition |
|---|---|---|
| DeepSeek v1, major. The copy alone could agree with an unapproved edit. | `origin: pre-existing`, `kind: contract` | v2 required independent ordered identities and raised the reader work from I to S. |
| DeepSeek v1, major. One-sided plants missed coordinated edits and silent skips. | `origin: pre-existing`, `kind: missing mechanism` | v2 required mirrored additions and removals, reorder, a damaged expected row and an extra malformed row. |
| Gemini v1, major. Reorder was absent and substitution and duplication were alternatives. | `origin: pre-existing`, `kind: contract` | v2 separated all three mirrored cases with expectations held fixed. |
| Gemini v1, two minors. The structural plants could miss the new check and the extension could skip full validation. | `origin: pre-existing`, `kind: contract` | v2 required the shared completeness check and zero inventory problems on both valid inputs. |
| DeepSeek v1, minors. Test citation, three row-24 dependencies, CI flags and doc-tests. | `origin: pre-existing`, `kind: other` | v2 corrected the citation, covered all three diagnostics and specified locked checks, the CI profile and workspace doc-tests. |
| DeepSeek v1 and v2, minor. The model signature appeared inconsistent with the routing reference. | `origin: pre-existing`, `kind: other` | Retained the actual writer's pin at the maintainer's direction. §2 names Astra 6.3. |
| Gemini v2, major. One unspecified malformed row could exercise only one skip path. | `origin: introduced by fix round 1`, `kind: contract` | v3 enumerated number, ID, width and framing errors, required each through `problems` and both readers, and added an isolated command failure. |
| DeepSeek v2, minor. The workflow citation did not establish mirror and status rules. | `origin: introduced by fix round 1`, `kind: other` | v3 cited ADR 0005 directly. |

After two fixes, DeepSeek had passed v2 and Gemini had passed v3. Filing
updated the prerequisite wording for the dependent amendment. The filed
body hashes to `b333e2e1`. Neither the implementer's initial check nor
the first code review found a defect in the acceptance criteria. The
security findings below concern how the reader handles crafted edits.

## Pre-code design review

INSPECTED the re-check at `08b6f471`. ADR 0005 points 2 and 6.7, the
copy, both tests and the error path agreed with the brief.

| Design | Seat | Verdict | Quota headroom |
|---|---|---|---|
| v1 `db507bee4bc4d9d9` | A, `glm` | PASS, two minors (uncalibrated on IronAFS) | not reported |
| v1 `db507bee4bc4d9d9` | B, `gemini` | PASS, three minors (uncalibrated on IronAFS) | not reported |

INSPECTED the dispositions in v2 `1fc2899491a5bd7b`, pinned before
tests or implementation.
Both seats passed with minors only. The design stop rule ended the
review after the corrections.

| Finding | Tags | Correction in v2 |
|---|---|---|
| A1. Undefined blank and body start after a broken header. | `origin: pre-existing`, `kind: contract` | Defined a trimmed blank and the body after two pipe-started candidates, even on mismatch. S1 later narrowed blank. |
| A2. Ambiguous plant template. | `origin: pre-existing`, `kind: other` | Named row 9001, `fixture-call`, and kept damaged extras out of expectations and copy. |
| B1. A pending header could disappear at EOF or consume the next line. | `origin: pre-existing`, `kind: correctness` | Validate the unmatched candidate as data and process its successor normally. |
| B2. Shallower headings could keep unrelated tables in scope. | `origin: pre-existing`, `kind: correctness` | End the section at headings of levels 1–3. |
| B3. A whitespace-only ID could pass. | `origin: pre-existing`, `kind: contract` | Test the trimmed payload for emptiness and preserve nonempty ID text. |

Gemini's excerpts omitted parts of the workflow, ADR, copy and caller
chain. The source re-check and the execution evidence below cover the
live table, extension and propagation. Neither design verdict establishes
that a command ran.

## Implementation and review rounds

INSPECTED the seat results. Fix numbers count submitted changes, so
verification 2 is review round 3. A re-read or a refutation adds no fix
round. Verification 1 was inconclusive for scope. The controller
retained its four checked findings and sought owner approval before
the third fix.

| Round and scope | Seat | Verdict | Quota headroom |
|---|---|---|---|
| 1, `08b6f471..8f497848` | `glm`, first code review | PASS, zero findings | not reported |
| 1, `8f497848` | `gemini`, security | FAIL, S1–S7 (uncalibrated on IronAFS) | not reported |
| 2, fix 1 `8f497848..1af4d89f` | `gemini`, security verification 1 | FAIL, V1–V4, incomplete scope (uncalibrated on IronAFS) | not reported |
| 3, fix 2 `1af4d89f..be52cb93` | `gemini`, security verification 2 | FAIL, W1–W3 (uncalibrated on IronAFS) | not reported |
| 4, fix 3 `be52cb93..b52823fe`, merged at `31046da9` | `gemini`, security verification 3 | FAIL, F1 and F2 (uncalibrated on IronAFS) | not reported |
| Step 8, `dfb62f42..31046da9` | `glm`, fresh whole-change read | PASS, zero findings | not reported |
| Deferral at `31046da9` | `glm`, refutation | DEFERRAL STANDS (uncalibrated on IronAFS) | not reported |
| 5, fix 4 `31046da9..4828f82c` | `gemini`, security verification 4 | PASS, F2 fixed (uncalibrated on IronAFS) | not reported |
| Fix 4 re-read | `glm`, code | PASS, zero findings | not reported |
| Consistency at `4828f82c` | `glm`, first family | 137 verdicts (uncalibrated on IronAFS) | not reported |
| Second family at `4828f82c` | `deepseek`, consistency | One major and five minors (uncalibrated on IronAFS) | not reported |
| 6, fix 5 `4828f82c..4df2b7c1` | `gemini`, security verification 5 | PASS, zero findings (uncalibrated on IronAFS) | not reported |
| Fix 5 re-read | `glm`, code | PASS, zero findings | not reported |
| Consistency at `4df2b7c1` | `glm`, regenerated pass | 139 verdicts (uncalibrated on IronAFS) | not reported |
| Fix 5 verification | `deepseek`, consistency | All six fixed, one new minor label corrected below (uncalibrated on IronAFS) | not reported |
| Step 8, `dfb62f42..e26ac7f4` | `glm`, fresh whole-change read | PASS, zero findings | not reported |

### Initial reproduction and acceptance

EXECUTED by the implementer on macOS arm64. In a full copy the valid
approved-only extension passed inventory validation. Both original
tests failed on 25 versus 24 rows. Removing only the inventory count
assertion exposed `fixture-call` versus `mem-wipe` last. Both runs
exited 100. A separate test confirmed the old reader lost a damaged
expected `mem-wipe` row.

Before changing the reader, all 27 exact path, line and reason assertions
against `inventory::problems` failed (exit 100).

- Twenty-three returned no findings. These covered four framing defects,
  widths one through seven and nine, three bad numbers, four ID framing
  defects, replayed heading, separator and pair, and a pipe after the body.
- Empty and blank backtick payloads gave only 25 versus 24. The damaged
  expected row and unframed first row gave 23 versus 24, with shifted
  identities for the latter.

The two-module run went from 40 passed and 32 failed (100) to 72 passed
(0) at `8f497848`. The five additional failures covered a damaged pair,
copy-only checks after a bad row, a heading at EOF, header replay and
body termination. `adr_rows_match_expected_identities_and_copy` and
`every_row_of_the_adr_reads` accepted the original and extended inputs,
including all clauses through row 9001, with zero inventory problems.
Present and absent lookups and `read_inventory` exposed the same errors.

In disposable copies, 20 separately weakened checks caused 30 intended
failures (100 each). Restoring them passed all 72 (0). The shared
comparison caught empty lists, mirrored additions, removals, reorder,
substitutions, duplicates and either missing tail. The validation plants
caught row 1's changed text, invalid `calls` in row 9001, row 23's
header mismatch, missing macOS coverage, missing implementation code
and code on an approved-only row.

An isolated full copy passed `cargo --locked xtask check-os` (0).
Adding just the bare-ID row produced one violation (1).

```text
docs/adr/0005-ironafs-os.md:608: malformed table row: site id missing both backticks
```

GLM read the source without running Cargo. Its uncertainty about
trailing whitespace was covered by the live check. The independent
identity list remains the check against coordinated removal. Gemini's
initial inline review had the reader and selected context. Later
verification and the tests below cover paths outside those excerpts.

### Fix 1 at `1af4d89f`

EXECUTED nine focused tests failing on `8f497848` (100) and passing on the fix
(0). Line numbers below refer to planted copies.

| Finding | Tags | Disposition and evidence |
|---|---|---|
| S1 major. Unicode whitespace could end the body early. | `origin: pre-existing`, `kind: correctness` | Only spaces and tabs count as blank. Previously silent lines 608–609 gave missing-pipe errors. |
| S2 major. Indented and unframed tables escaped. | `origin: pre-existing`, `kind: correctness` | Checked indented pipes and delimiter rows, including alignment. Silent lines 609 and 610–611 failed. V1 and V3 exposed remaining cases. |
| S3 major. A fenced heading could end the section. | `origin: pre-existing`, `kind: correctness` | Tracking fences exposed the hidden pipe at 613. Fix 2 superseded tracking. |
| S4 major. A detached row could extend the list and hide its neighbour. | `origin: pre-existing`, `kind: contract` | A blank ended the table. Lines 608–609 gave detached-row and missing-opener errors. V2 covered the heading path. |
| S5 minor. A bare carriage return could hide a line. | `origin: pre-existing`, `kind: correctness` | Count CR as well as LF and CRLF. The pipe at 610 became visible. |
| S6 minor. An escaped final bar counted as a closer. | `origin: pre-existing`, `kind: contract` | Odd backslash runs now give `missing closing pipe` at 607. An even run closes the row. Fix 2 confined this check to inventory. |
| S7 minor. Missing and empty tables looked like absent IDs. | `origin: pre-existing`, `kind: contract` | Lookup now returns `Error::Rules` for either. A valid table still allows an absent ID. |

A controller error omitted whole-file context from verification 1,
including the inventory and fence implementations. The FAIL was
inconclusive for coverage. The maintainer checked V1–V4 against
`1af4d89f`. Verification 2 explicitly confirmed S1–S7 and V1–V4.

### Fix 2 at `be52cb93`

V1 and V2 exposed incomplete repairs of S2 and S4.
The reader now permits one heading and separator at the first exposed
pipe and one contiguous body. Blanks and headings end it permanently.
Other pipes outside closed same-line backtick spans fail. Fence openers
and HTML table prefixes in the section also failed at this revision.

| Finding | Tags | Disposition and evidence |
|---|---|---|
| V1 major. One- and two-hyphen cells evaded S2. | `origin: pre-existing`, `kind: correctness` | `short_delimiters_cannot_start_another_table` flags all three lines regardless of delimiter width. |
| V2 major. A heading cleared the body without ending the table. | `origin: pre-existing`, `kind: contract` | `a_heading_cannot_restart_the_table` flags both detached rows, even on re-entry. |
| V3 minor. A blockquote hid a second table. | `origin: pre-existing`, `kind: correctness` | `blockquotes_cannot_hide_another_table` flags all three lines. |
| V4 minor. A fence could turn the real table into code. | `origin: pre-existing`, `kind: correctness` | `a_fence_cannot_turn_the_table_into_code` flags 582 and 610, or 582 alone for an unclosed fence. |

EXECUTED on the prior reader, these four plants returned no findings.
The focused run went from 75 passed and 15 failed (100) to 90 passed
(0). It also checked the revised S2–S4 diagnostics, six HTML prefixes,
unmatched spans and missing headers. The span scanner agreed with an
independent forward scan on 1,398,101 short inputs.

**Fuzz appendix regression** (`origin: introduced by fix round 1`,
`kind: correctness`). The implementer confirmed the neighbouring-reader
risk raised in verification 1. The shared splitter returned no cells for
an escaped last bar. The appendix treated that as a separator, dropped a
valid `linux-fdpass` row and accepted a short row. Both tests failed
(100). Restoring `split_cells` byte for byte from `08b6f471` made all
three appendix tests pass as on that base (0). Inventory still checks
escape parity in `adr_row`.

### Fix 3 at `b52823fe` and merge at `31046da9`

| Finding | Tags | Disposition and evidence |
|---|---|---|
| W1 major. An HTML block could hide the real table, end the scan early or substitute a second table. | `origin: pre-existing`, `kind: correctness` | From the ADR start through the section end, reject fences and leading HTML after 0–3 spaces except complete single-line comments. The three silent cases now flag their openers at 582, 609 and 582. The SPDX lines pass. |
| W2 major. An earlier hidden copy and a visually equivalent heading could redirect the scan. | `origin: pre-existing`, `kind: contract` | Require one byte-identical heading. Reuse the ATX reader across the ADR. All 12 heading variants, missing and duplicate headings, and decoys in comments and fences now fail. |
| W3 minor. Prefix matches rejected longer names and code examples. | `origin: introduced by fix round 2`, `kind: correctness` | Require a tag-name boundary and initially skip code spans. The false finding at 609 disappeared and ten exposed tags still failed. F2 later removed the span exemption. |

EXECUTED against `be52cb93`, 89 passed and 14 failed (100). All 103
passed on the fix (0). INSPECTED the merge of `main` at `dfb62f42`
into `b52823fe`. The incoming changes were simulation work and review
records. Rechecking the base showed no change to the ADR, copy,
reader contracts or workflow this change relies on.

### Refutation and fix 4 at `4828f82c`

Gemini found two majors at verification 3. It accepted the W3 boundary
and the earlier S and V fixes, with residual concerns about W1 and W2.

- **F1** (`origin: pre-existing`, `kind: missing mechanism`). An HTML
  parser may end a comment earlier than the Markdown block reader.
  Wrappers can hide rows in the rendered document while the reader
  still checks all 24 identities and mirrored cells. GLM ruled
  **DEFERRAL STANDS** (uncalibrated on IronAFS). The wrapper cases
  already passed at `be52cb93`. A display-only table cannot admit a
  site to the checked inventory. Issue #393 specifies row validation
  and propagation, leaving rendered and parsed agreement to
  [#395](https://github.com/ironafs/ironafs/issues/395).
- **Suggestion** (`origin: pre-existing`, `kind: missing mechanism`,
  outside the finding count). Inline or container HTML and escaped,
  entity or Setext headings raise the same display question. The
  deferral covers these too. GLM judged scope by inspection. Its
  historical comparison relied on supplied evidence. Inspection of
  `be52cb93` confirms it checked table prefixes and fences only.
- **F2** (`origin: introduced by fix round 3`, `kind: correctness`).
  Backticks consumed by markup could mask a literal table tag from
  the span scanner. Fix 4 checks raw lines for the six tag names
  followed by ASCII whitespace, slash, closing angle bracket or line
  end. Only pipes use the span scanner. This also catches F1 examples
  containing literal table tags. The broader rendering issue stays open.

EXECUTED on `31046da9`, 101 passed and seven failed (100). The comment,
attribute and autolink cases had no findings and now fail at 609.
The quote and list forms likewise fail at 610. Two more cases pin
literal tags in prose and cells. All 108 passed (0), including the
longer header and generic names and live row 6. GLM questioned some
renderings. The tests establish raw-line refusal independently of
rendering. Gemini's earlier question about a pipe-free, single-column
table was unverified and outside the row grammar.

### Consistency findings and fix 5 at `4df2b7c1`

INSPECTED DeepSeek's check of GLM's 137 verdicts. The numbers C1–C6
identify consistency findings separately from the security findings.
The four label-only corrections refer to the initial verdict draft.

| Finding | Tags | Disposition |
|---|---|---|
| C1 major. The local fence test duplicated `trailers::in_fenced_code`. | `origin: introduced by fix round 2`, `kind: consistency between parts` | Fix 2 added the manual test, later in `block_refusal`. Fix 5 calls the existing reader with fresh state per line. Existing visibility sufficed. |
| C2 minor. The test's identical `OUTSIDE` was labelled new. | `origin: pre-existing`, `kind: consistency between parts` | Marked departure. The diagnostic must be pinned independently of production. |
| C3 minor. `replace_once` repeated the planting helper. | `origin: pre-existing`, `kind: consistency between parts` | Moved binding's `planted` into shared OS tests under coding rules 13 and 15. Inventory first asserts one match. |
| C4 minor. A visibility change to `heading` was marked as an extension. | `origin: pre-existing`, `kind: consistency between parts` | Marked reuse. The parser body is identical. |
| C5 minor. The renamed inventory test was marked new. | `origin: pre-existing`, `kind: consistency between parts` | Marked extension. It retains the first identity and UDP operand checks. |
| C6 minor. The factored `read_clauses` loop was marked new. | `origin: pre-existing`, `kind: consistency between parts` | Marked reuse of `Contract::read`. |

EXECUTED on `4828f82c`, 148 passed and one failed (100).
`a_backtick_in_the_info_string_prevents_a_backtick_fence` received
spurious fence errors on 1, 2, 611 and 612. All 149 focused tests
passed after the fix (0), including the tilde control and all 23
binding tests. Only an opening run of at least three backticks after
0–3 spaces with a further backtick in its info string loses the fence
refusal. Gemini confirmed by inspection that applicable pipe and HTML
checks still run. The new test exercises benign prose.

DeepSeek verified all six corrections and found one further label
error (`origin: introduced by fix round 5`, `kind: consistency between parts`,
minor). The shared `os/tests.rs` helper was marked new despite the
identical body. Its verdict now says `reuses`. This editorial correction
required no code change or further fix round.

## Convergence and owner decisions

INSPECTED the sequence under [workflow §3 step 7](../workflow.md#3-how-a-change-runs).
No seat reported a blocker. GLM code review and both re-reads had zero
majors and zero open defects. The table counts Gemini's findings at
each handoff, before the next repair. Counts from verification 1
describe the reported cases only. The separate appendix regression
was introduced by fix 1 and closed in fix 2.

| Review | Majors | Minors | Open correctness or contract findings | Introduced by last fix |
|---|---:|---:|---:|---|
| 1, initial security | 4 | 3 | 7 | No prior fix |
| 2, verification 1 | 2 | 2 | 4 | 0 of 4, plus the appendix regression outside the four |
| 3, verification 2 | 2 | 1 | 3 | 1 of 3, W3 |
| 4, verification 3 | 2 | 0 | 1 after refutation | 1 of 2, F2 |
| 5, verification 4 | 0 | 0 | 0 | 0 |
| 6, verification 5 | 0 | 0 | 0 | 0 |

- **Before fix 3.** The controller checked the round 3 trend. The
  total fell from seven to four to three, but majors held at two.
  The focus drifted from individual delimiters and row boundaries to
  document-wide hiding and heading identity. The controller requested
  and recommended one bounded round for W1–W3 using closed rules.
  The owner approved fix 3 in chat on 2026-12-13.
- **Before fix 4.** The updated note still showed two reported majors.
  The controller checked the split against the earlier raw tag rule
  and the refutation. One regression remained in scope. The controller
  requested and recommended restoring raw tag checks with the W3
  boundary and tracking the wider mechanism in #395. The owner approved
  fix 4 for F2 only in chat on 2026-12-13.
- **Before fix 5.** The controller rechecked the clean security result
  and the separate consistency review. DeepSeek found one major and
  five minors, all consistency findings, none introduced by fix 4.
  The controller requested and recommended only the two reuse fixes
  and verdict corrections. The owner approved fix 5 for consistency
  findings only in chat on 2026-12-13.
- **After fix 5.** Security stayed at zero. The second-family check
  went to zero majors and one minor introduced in the regenerated
  labels, then zero open after correction. No confirmed correctness
  or contract finding remains open for #393. The rendering work
  remains in #395.

## Step 8 whole-change read

INSPECTED the commit parents, trees and changed paths. The merge and
fix history triggered the fresh read. The target base for all three
heads was `dfb62f42e8e2e747cd9a2a0eb1189952ab86df72`. It is an ancestor
of each, so the candidate squash tree at each pin is that head's tree.

| PR head | Candidate squash tree | GLM read |
|---|---|---|
| `31046da9e650eb348861c028b974efe46b06701d` | `455d2d75220d6f5e78c066713deb0ac4458ab2c5` | Fresh whole-change PASS |
| `4828f82c4db80be563b87b718b3113da59df53ef` | `a15989bea02d670126a2e62cac30b62619f03764` | Fix 4 re-read PASS |
| `4df2b7c12abe0923d53615536b6078db29f40494` | `da1b6a5e3c535a62946d097cb46cb8e65e552cba` | Fix 5 re-read PASS |

The fresh session covered the seven-file substantive diff under
`crates/xtask/src/`. It read `os/inventory.rs`, `os/inventory/tests.rs`,
`os/contract/tests.rs`, `fuzz/manifest/tests.rs`, `reuse_report.rs`,
`reuse_report/require.rs` and `reuse_report/require/record.rs`.
The extra paths beyond the design's three files cover the S6 regression
and ATX parser reuse. GLM checked span examples by hand and used prefix
counts for part of the ADR preamble. It did not run the commands.

Fix 4 changed the two inventory files. Fix 5 changed both again and
also `os/binding/tests.rs` and `os/tests.rs` for the shared helper.
The later verdicts cover those edits. The evidence establishes a fresh
whole-change read only at `31046da9`.

**INSPECTED** A second fresh session then read the full substantive
range after fixes 4 and 5: target base `dfb62f42`, PR head `e26ac7f4`,
candidate squash tree the head's tree. GLM (`glm-5.3`, high) read all
nine changed source files, this record and its index row, and passed
with zero findings and five uncertain items (none led to a change).
Later commits change only this record.

## Command evidence

EXECUTED by the implementer on macOS arm64 on 2026-12-13. Focused
runs above used xtask nextest with the CI profile, zero retries,
`--no-tests fail` and `--locked`. The main selection was
`test(/^os::(contract|inventory)::tests::/)`. Fix 1 selected the nine
affected tests. Fix 2 also ran the appendix cases separately. Fix 5
included the binding, trailer and review-record reader tests.

| Candidate | xtask tests passed in the restricted run | Full exit | Exit excluding only the fixture |
|---|---:|---:|---|
| `8f497848` | 1,153 | 100 | Separate workspace run below |
| `1af4d89f` | 1,162 | 100 | 0 |
| `be52cb93` | 1,172 | 100 | 0 |
| `b52823fe` | 1,185 | 100 | 0 |
| `4828f82c` | 1,190 | 100 | 0 |
| `4df2b7c1` | 1,191 | 100 | 0 |

The implementer's read-only Git environment blocked disposable repository
setup in `reuse_report::self_test::tests::report_reads_sha256_commits_and_blobs`.
That fixture had no usable result in these runs. At implementation the
aggregate stopped at setup (126), the length check rejected unstaged
files (1) and the filtered workspace run passed 2,123 with two skipped
(0). The maintainer's unrestricted results below supersede the setup
failures for the final candidate.

| Command | Revision and result |
|---|---|
| `cargo test --doc --workspace --locked` | `8f497848`, 80 passed, exit 0. The final aggregate also runs workspace doc-tests. |
| `cargo clippy --all-targets --workspace --locked` | Initial lint errors (101) corrected. Every candidate above passed without warnings, exit 0. |
| `cargo fmt --all --check` | All six candidates, exit 0. |
| `cargo --locked xtask check-os` | All six, exit 0. At `4df2b7c1`, 24 live rows, 62 sites in 100 files, seven targets, 325 operand keys and 12 existing pinned gaps. |
| `cargo --locked xtask check-os --self-test` | All six, exit 0. The crate and three accepted forms passed. All 204 planted failures were caught. |
| `cargo --locked xtask reuse-report --worktree` | Fixes 4 and 5, exit 0. Highest scores 68 and 98 on their individual diffs. |

EXECUTED by the maintainer at `4df2b7c1` on 2026-12-13.
`cargo xtask check` exited 0. The xtask run
`cargo nextest run -p xtask --profile ci --retries 0 --no-tests fail --locked`
passed all **1,192** tests (0), including the Git fixture.
The merge commit on `main` and handoff to #394 remain landing evidence.

## Consistency pass

Commit: 4df2b7c12abe0923d53615536b6078db29f40494

INSPECTED the GLM verdicts and the second-family check against
`cargo xtask reuse-report dfb62f42e8e2e747cd9a2a0eb1189952ab86df72..4df2b7c12abe0923d53615536b6078db29f40494`.
The report has floor 40, cap 5 and 316 candidate entries. The 127
added and 12 changed identities below account for every ranked item.
The final labels are 102 new, 24 reuses, 12 extensions and one departure.

GLM's comparisons include `adr_rows` and `complete_rows`, the ordinary
and test lookup paths, `table_heading` and `Column::heading`, the
existing contract and header parsers, and the appendix tests against
the shared splitter. The controller obtained a second-family check
from DeepSeek. It inspected 137 verdicts initially, then the fix 5
diff and all 139 regenerated verdicts. The six corrections and the
additional relocation label are reflected below. The checks covered
the following comparisons in particular.

- DeepSeek compared the fence code with `trailers::in_fenced_code`
  and its caller in `record.rs`, even though the scorer did not
  surface that reuse. It checked the old row test and clause loop,
  the visibility change, the two appendix rows and the independent
  diagnostic assertion. The two `OUTSIDE` constants score 100 against
  each other. Sharing them would let a changed error pass its own test.
- DeepSeek compared `replace_once` with the binding and cell-definition
  helpers. The relocated helper and the cell helper score 98. One
  requires an actual change and the other requires a unique match.
  Inventory needs both. The contract helper also reads the changed
  clauses. It has a different result.
- Another close pair,
  `assert_commented_table` and `assert_detached_row` (93), place the
  interruption at the header and the last row respectively. Both use
  the shared replacement and error assertions. DeepSeek judged some
  lower-ranked entries by signature and context, including `pin_once`
  and `sealed_bytes`. The evidence does not establish a full source
  read of every candidate.

The manual paths are `reuse_report.rs` and `reuse_report/require.rs`.
Both re-export the existing heading reader, the former as
`atx_heading`. Only visibility changed in `require/record.rs`.
Three removed rows account for the binding helper moved intact to
`os/tests.rs`, the contract tests' `adr_text` superseded by
`adr_row_cells` and the shared fixture, and
`adr_rows_read_all_twenty_four_rows` extended under the new identity
test name. There were no separate declaration or context rows.

The following counts give candidates cut by the cap for each item.
Every unlisted item had zero cut.

| Cut per item | Items |
|---:|---|
| 1 | `complete_rows_rejects_mirrored_addition`, `complete_rows_rejects_mirrored_removal`, `complete_rows_rejects_mirrored_reorder_and_duplicate`, `short_delimiters_cannot_start_another_table`, `html_cannot_hide_a_second_table_behind_a_heading`, `fenced_headings_cannot_hide_a_following_row`, `matching_backtick_runs_protect_pipes_before_and_after_the_table` |
| 2 | `row_cells`, `malformed_expected_row`, `a_backtick_in_the_info_string_prevents_a_backtick_fence`, `a_fence_cannot_turn_the_table_into_code`, `data_rows_cannot_stand_in_for_the_header_pair`, `malformed_header_candidates_do_not_hide_the_body` |
| 3 | `malformed_pipe_after_body`, `escaped_last_pipe_does_not_close_a_row`, `linux_header_eligibility_reads_the_parsed_targets_and_declarations`, `os::tests::planted` |
| 4 | `adr_row_cells`, `assert_forged_table_refused`, `malformed_unframed_first_row` |
| 5 | `strip_closing_pipe`, `complete_rows`, `assert_commented_table`, `none_means_an_empty_mirror_even_for_a_row_without_code` |
| 6 | `assert_detached_row` |
| 16 | `Table::current` |
| 18 | `Table::extended` |
| 23 | `no_table`, `adr_rows` |
| 39 | `html_table_tag`, `pipe_outside_span`, `table_heading`, `ends_with_escape` |

- [new] crates/xtask/src/fuzz/manifest/tests.rs:46 - appendix_reads_a_row_ending_in_an_escaped_bar	fn	1818..2014 | new test over existing appendix reader and shared split_cells escape rule
- [extends] crates/xtask/src/fuzz/manifest/tests.rs:53 - appendix_refuses_a_table_it_cannot_read	fn	2016..2951 | adds escaped-bar and missing-closer refused rows
- [reuses] crates/xtask/src/os/contract/tests.rs:13 - row_cells	fn	452..608 | calls adr_row_cells instead of duplicating read+find
- [reuses] crates/xtask/src/os/contract/tests.rs:22 - read_clauses	fn	693..1147 | calls Contract::read per row; factors the old every_row loop
- [extends] crates/xtask/src/os/contract/tests.rs:37 - every_row_of_the_adr_reads	fn	1149..1411 | loops both tables via complete_rows/read_clauses
- [reuses] crates/xtask/src/os/contract/tests.rs:45 - mirrored_bad_final_clause_fails_both_readers	fn	1413..2261 | calls Table::extended, complete_rows, problems
- [extends] crates/xtask/src/os/inventory.rs:559 - adr_row_cells	fn	20446..20933 | same lookup, forwards adr_rows errors via Error::rules
- [new] crates/xtask/src/os/inventory.rs:572 - no_table	fn	20935..21022 | one message shared by adr_rows/problems/adr_row_cells
- [extends] crates/xtask/src/os/inventory.rs:583 - adr_rows	fn	21333..24952 | same scan; rounds 4-5 refine tag and fence refusal
- [new] crates/xtask/src/os/inventory.rs:584 adr_rows OUTSIDE	const	21410..21469 | namesake of fixture.rs:69 and scan.rs:83 OUTSIDE, independent text
- [new] crates/xtask/src/os/inventory.rs:595 adr_rows problem	closure	21912..21998 | same idiom as os/scan.rs:583 scan problem closure, no shared call
- [reuses] crates/xtask/src/os/inventory.rs:685 - block_refusal	fn	24954..25749 | calls trailers::in_fenced_code for fence openers (round 5, ds-finding 1)
- [extends] crates/xtask/src/os/inventory.rs:709 - html_table_tag	fn	25883..26340 | round 4: raw line, no code-span protection, boundary kept
- [new] crates/xtask/src/os/inventory.rs:710 html_table_tag boundary	closure	25927..26002 | char predicate
- [new] crates/xtask/src/os/inventory.rs:722 - pipe_outside_span	fn	26488..27460 | round 4: outside_span narrowed to pipes, algorithm unchanged
- [reuses] crates/xtask/src/os/inventory.rs:749 - table_heading	fn	27462..27705 | calls COLUMNS.map(Column::heading)
- [reuses] crates/xtask/src/os/inventory.rs:757 - adr_row	fn	27707..29325 | calls shared split_cells and parse_headers_cell
- [new] crates/xtask/src/os/inventory.rs:855 - strip_closing_pipe	fn	30792..30934 | escape-aware framing check
- [new] crates/xtask/src/os/inventory.rs:860 - ends_with_escape	fn	30936..31090 | odd backslash-run test
- [extends] crates/xtask/src/os/inventory.rs:890 - problems	fn	31860..32165 | forwards findings, keeps row_problems last
- [reuses] crates/xtask/src/os/inventory.rs:901 - table_problems	fn	32167..33843 | old problems body, unchanged checks
- [new] crates/xtask/src/os/inventory/tests.rs:35 - Identity	type	985..1024 | shared pair alias
- [new] crates/xtask/src/os/inventory/tests.rs:39 - EXPECTED	const	1139..1868 | independent literal identity list
- [new] crates/xtask/src/os/inventory/tests.rs:66 - wipe_number	fn	1870..1971 | reads EXPECTED, no hard-coded 24
- [new] crates/xtask/src/os/inventory/tests.rs:71 - Table	struct	2040..2209 | shared test contract
- [reuses] crates/xtask/src/os/inventory/tests.rs:78 impl(Table) current	fn	2228..2427 | calls adr_text/parse/inventory_text
- [reuses] crates/xtask/src/os/inventory/tests.rs:87 impl(Table) extended	fn	2433..3674 | calls append_row/parse, self-checked
- [reuses] crates/xtask/src/os/inventory/tests.rs:124 - complete_rows	fn	3749..4861 | calls adr_rows, positional compare vs expectations and copy
- [extends] crates/xtask/src/os/inventory/tests.rs:163 - adr_rows_match_expected_identities_and_copy	fn	4863..5540 | renamed adr_rows_read_all_twenty_four_rows, kept first-row/udp6 checks (ds-finding 5)
- [new] crates/xtask/src/os/inventory/tests.rs:178 - complete_rows_rejects_empty_tables	fn	5542..6101 | design criterion 2
- [new] crates/xtask/src/os/inventory/tests.rs:200 - complete_rows_rejects_mirrored_addition	fn	6103..6435 | unexpected tail
- [new] crates/xtask/src/os/inventory/tests.rs:212 - complete_rows_rejects_mirrored_removal	fn	6437..7148 | missing tail
- [new] crates/xtask/src/os/inventory/tests.rs:233 - complete_rows_rejects_missing_adr_tail	fn	7150..7713 | ADR-only drop
- [new] crates/xtask/src/os/inventory/tests.rs:248 - complete_rows_rejects_missing_copy_tail	fn	7715..8161 | copy-only drop
- [new] crates/xtask/src/os/inventory/tests.rs:262 - complete_rows_rejects_mirrored_reorder_and_duplicate	fn	8163..9602 | order and duplicate
- [new] crates/xtask/src/os/inventory/tests.rs:299 - complete_rows_rejects_mirrored_id_and_number_substitutions	fn	9604..10582 | id/number substitution
- [new] crates/xtask/src/os/inventory/tests.rs:324 - HEADING	const	10584..10755 | literal anchor
- [new] crates/xtask/src/os/inventory/tests.rs:326 - SEPARATOR	const	10756..10816 | literal anchor
- [new] crates/xtask/src/os/inventory/tests.rs:327 - EXTRA	const	10817..11007 | row 9001 template
- [new] crates/xtask/src/os/inventory/tests.rs:332 - table_body	fn	11089..11389 | anchors on HEADING/SEPARATOR consts, not the reader
- [reuses] crates/xtask/src/os/inventory/tests.rs:342 - replace_once	fn	11391..11639 | calls os::tests::planted after one-match assert (round 5, ds-finding 3)
- [reuses] crates/xtask/src/os/inventory/tests.rs:352 - append_row	fn	11641..12032 | calls table_body/replace_once, line number checked
- [new] crates/xtask/src/os/inventory/tests.rs:361 - DIGITS	const	12034..12099 | reason literal
- [departure] crates/xtask/src/os/inventory/tests.rs:362 - OUTSIDE	const	12100..12159 | pins exact text of inventory.rs:584 adr_rows OUTSIDE independently (ds-finding 2)
- [new] crates/xtask/src/os/inventory/tests.rs:363 - FENCE	const	12160..12222 | reason literal
- [new] crates/xtask/src/os/inventory/tests.rs:364 - EARLY_FENCE	const	12223..12295 | reason literal
- [new] crates/xtask/src/os/inventory/tests.rs:365 - HTML_BLOCK	const	12296..12380 | reason literal
- [new] crates/xtask/src/os/inventory/tests.rs:366 - HTML_TABLE	const	12381..12450 | reason literal
- [new] crates/xtask/src/os/inventory/tests.rs:367 - DUPLICATE	const	12451..12507 | reason literal
- [new] crates/xtask/src/os/inventory/tests.rs:368 - NON_CANONICAL	const	12508..12572 | reason literal
- [reuses] crates/xtask/src/os/inventory/tests.rs:371 - assert_malformed	fn	12574..12729 | calls assert_malformed_lines
- [reuses] crates/xtask/src/os/inventory/tests.rs:378 - assert_malformed_lines	fn	12880..13531 | calls adr_rows, problems, complete_rows
- [reuses] crates/xtask/src/os/inventory/tests.rs:397 - assert_file_problems	fn	13533..14577 | calls adr_row_cells/read_inventory via fixture helpers
- [reuses] crates/xtask/src/os/inventory/tests.rs:424 - assert_extra	fn	14579..14771 | calls append_row/assert_malformed
- [new] crates/xtask/src/os/inventory/tests.rs:431 - malformed_missing_closing_pipe	fn	14773..14896 | refusal table
- [new] crates/xtask/src/os/inventory/tests.rs:436 - malformed_lone_pipe	fn	14898..14981 | refusal table
- [new] crates/xtask/src/os/inventory/tests.rs:441 - malformed_missing_opening_pipe	fn	14983..15106 | refusal table
- [new] crates/xtask/src/os/inventory/tests.rs:446 - malformed_missing_both_pipes	fn	15108..15233 | refusal table
- [reuses] crates/xtask/src/os/inventory/tests.rs:451 - assert_short_row	fn	15235..15464 | calls assert_extra
- [new] crates/xtask/src/os/inventory/tests.rs:460 - malformed_one_cell	fn	15466..15526 | cell count
- [new] crates/xtask/src/os/inventory/tests.rs:465 - malformed_two_cells	fn	15528..15589 | cell count
- [new] crates/xtask/src/os/inventory/tests.rs:470 - malformed_three_cells	fn	15591..15654 | cell count
- [new] crates/xtask/src/os/inventory/tests.rs:475 - malformed_four_cells	fn	15656..15718 | cell count
- [new] crates/xtask/src/os/inventory/tests.rs:480 - malformed_five_cells	fn	15720..15782 | cell count
- [new] crates/xtask/src/os/inventory/tests.rs:485 - malformed_six_cells	fn	15784..15845 | cell count
- [new] crates/xtask/src/os/inventory/tests.rs:490 - malformed_seven_cells	fn	15847..15910 | cell count
- [new] crates/xtask/src/os/inventory/tests.rs:495 - malformed_nine_cells	fn	15912..16025 | cell count
- [new] crates/xtask/src/os/inventory/tests.rs:500 - malformed_empty_number	fn	16027..16138 | refusal table
- [new] crates/xtask/src/os/inventory/tests.rs:505 - malformed_mixed_number	fn	16140..16243 | refusal table
- [new] crates/xtask/src/os/inventory/tests.rs:510 - malformed_non_ascii_digit	fn	16245..16348 | refusal table
- [reuses] crates/xtask/src/os/inventory/tests.rs:515 - assert_bad_id	fn	16350..16484 | calls assert_extra
- [new] crates/xtask/src/os/inventory/tests.rs:520 - malformed_empty_id	fn	16486..16566 | refusal table
- [new] crates/xtask/src/os/inventory/tests.rs:525 - malformed_bare_id	fn	16568..16671 | refusal table
- [new] crates/xtask/src/os/inventory/tests.rs:530 - malformed_closing_tick_only	fn	16673..16789 | refusal table
- [new] crates/xtask/src/os/inventory/tests.rs:535 - malformed_opening_tick_only	fn	16791..16907 | refusal table
- [new] crates/xtask/src/os/inventory/tests.rs:540 - malformed_empty_ticks	fn	16909..17007 | refusal table
- [new] crates/xtask/src/os/inventory/tests.rs:545 - malformed_blank_ticks	fn	17009..17111 | refusal table
- [new] crates/xtask/src/os/inventory/tests.rs:550 - malformed_expected_row	fn	17113..17457 | damaged live row
- [new] crates/xtask/src/os/inventory/tests.rs:562 - malformed_heading_in_data	fn	17459..17536 | replayed heading
- [new] crates/xtask/src/os/inventory/tests.rs:567 - malformed_separator_in_data	fn	17538..17619 | replayed separator
- [new] crates/xtask/src/os/inventory/tests.rs:572 - malformed_header_pair_in_data	fn	17621..17807 | replayed pair in order
- [new] crates/xtask/src/os/inventory/tests.rs:578 - malformed_pipe_after_body	fn	17809..17959 | lone bar after block
- [new] crates/xtask/src/os/inventory/tests.rs:584 - unicode_space_does_not_end_the_table	fn	17961..18356 | NBSP not blank
- [new] crates/xtask/src/os/inventory/tests.rs:597 - indented_pipe_after_the_table_is_checked	fn	18358..18606 | indent cannot hide
- [new] crates/xtask/src/os/inventory/tests.rs:605 - unframed_delimiter_cannot_start_another_table	fn	18608..18961 | second GFM table
- [new] crates/xtask/src/os/inventory/tests.rs:614 - short_delimiters_cannot_start_another_table	fn	18963..19306 | V1 short delimiters
- [new] crates/xtask/src/os/inventory/tests.rs:623 - blockquotes_cannot_hide_another_table	fn	19308..19668 | V3 blockquotes
- [new] crates/xtask/src/os/inventory/tests.rs:634 - html_cannot_hide_a_second_table_behind_a_heading	fn	19670..20077 | W1 hidden heading
- [reuses] crates/xtask/src/os/inventory/tests.rs:647 - assert_commented_table	fn	20079..20426 | calls replace_once/append_row
- [new] crates/xtask/src/os/inventory/tests.rs:656 - a_comment_cannot_hide_the_table	fn	20428..20513 | W1 hide
- [new] crates/xtask/src/os/inventory/tests.rs:661 - a_comment_cannot_replace_the_table	fn	20515..20671 | W1 replace
- [new] crates/xtask/src/os/inventory/tests.rs:668 - only_a_complete_comment_can_start_with_a_less_than_sign	fn	20673..20984 | comment boundary
- [new] crates/xtask/src/os/inventory/tests.rs:675 - fences_before_the_closed_list_are_refused	fn	20986..21172 | W2 early fences, tilde info with backtick
- [new] crates/xtask/src/os/inventory/tests.rs:681 - a_backtick_in_the_info_string_prevents_a_backtick_fence	fn	21174..21522 | round 5: info-string rule pinned both sides
- [new] crates/xtask/src/os/inventory/tests.rs:692 - block_checks_stop_at_section_end	fn	21524..21881 | gate scope
- [new] crates/xtask/src/os/inventory/tests.rs:703 - closed_list_heading_variants_are_refused_anywhere	fn	21883..22776 | W2 variants
- [new] crates/xtask/src/os/inventory/tests.rs:729 - only_the_closed_list_title_is_reserved	fn	22778..23170 | non-headings ignored
- [new] crates/xtask/src/os/inventory/tests.rs:740 - duplicate_closed_list_heading_after_the_section_is_refused	fn	23172..23457 | duplicate
- [new] crates/xtask/src/os/inventory/tests.rs:748 - assert_hidden_copy	fn	23459..23956 | hidden earlier table
- [new] crates/xtask/src/os/inventory/tests.rs:762 - an_earlier_comment_cannot_supply_the_table	fn	23958..24068 | W2 comment
- [new] crates/xtask/src/os/inventory/tests.rs:767 - an_earlier_fence_cannot_supply_the_table	fn	24070..24178 | W2 fence
- [reuses] crates/xtask/src/os/inventory/tests.rs:772 - assert_forged_table_refused	fn	24180..24456 | calls append_row/assert_malformed
- [new] crates/xtask/src/os/inventory/tests.rs:779 - inline_comment_cannot_mask_a_table	fn	24458..24556 | round-4 regression
- [new] crates/xtask/src/os/inventory/tests.rs:784 - attribute_cannot_mask_a_table	fn	24558..24659 | round-4 regression
- [new] crates/xtask/src/os/inventory/tests.rs:789 - autolink_cannot_mask_a_table	fn	24661..24759 | round-4 regression
- [new] crates/xtask/src/os/inventory/tests.rs:794 - quoted_html_block_cannot_mask_a_table	fn	24761..24864 | round-4 regression
- [new] crates/xtask/src/os/inventory/tests.rs:799 - list_html_block_cannot_mask_a_table	fn	24866..24967 | round-4 regression
- [new] crates/xtask/src/os/inventory/tests.rs:804 - longer_names_are_not_html_table_tags	fn	24969..25354 | span protection dropped, live Arc name kept passing
- [reuses] crates/xtask/src/os/inventory/tests.rs:815 - html_table_tags_in_cell_code_spans_are_refused	fn	25356..25498 | calls assert_extra; inverts old span-literal test
- [new] crates/xtask/src/os/inventory/tests.rs:820 - html_table_tags_are_refused_anywhere_in_the_section	fn	25500..26128 | 13 findings incl. span-masked tags
- [new] crates/xtask/src/os/inventory/tests.rs:834 - a_fence_cannot_turn_the_table_into_code	fn	26130..26661 | V4 fence
- [new] crates/xtask/src/os/inventory/tests.rs:846 - fenced_headings_cannot_hide_a_following_row	fn	26663..27044 | fence-hidden heading
- [reuses] crates/xtask/src/os/inventory/tests.rs:857 - assert_detached_row	fn	27046..27711 | calls table_body/replace_once
- [new] crates/xtask/src/os/inventory/tests.rs:875 - detached_row_and_its_unframed_neighbor_are_refused	fn	27713..27809 | V2 detached row
- [new] crates/xtask/src/os/inventory/tests.rs:880 - a_heading_cannot_restart_the_table	fn	27811..28020 | V2 restart
- [new] crates/xtask/src/os/inventory/tests.rs:887 - only_closed_same_line_spans_protect_pipes	fn	28022..28304 | span protection
- [new] crates/xtask/src/os/inventory/tests.rs:894 - matching_backtick_runs_protect_pipes_before_and_after_the_table	fn	28306..28747 | run lengths
- [new] crates/xtask/src/os/inventory/tests.rs:905 - first_exposed_pipe_fixes_the_only_table_position	fn	28749..29012 | single candidate
- [new] crates/xtask/src/os/inventory/tests.rs:914 - data_rows_cannot_stand_in_for_the_header_pair	fn	29014..29334 | no header substitution
- [new] crates/xtask/src/os/inventory/tests.rs:922 - bare_carriage_return_starts_a_new_line	fn	29336..29580 | CR/CRLF numbering
- [new] crates/xtask/src/os/inventory/tests.rs:929 - escaped_last_pipe_does_not_close_a_row	fn	29582..30040 | odd backslash run
- [new] crates/xtask/src/os/inventory/tests.rs:941 - inventory_requires_an_unescaped_closing_pipe	fn	30042..30289 | strip_closing_pipe units
- [new] crates/xtask/src/os/inventory/tests.rs:948 - lookup_refuses_a_missing_or_empty_table	fn	30291..31006 | no_table via files
- [new] crates/xtask/src/os/inventory/tests.rs:969 - malformed_unframed_first_row	fn	31008..31442 | unframed first row
- [new] crates/xtask/src/os/inventory/tests.rs:979 - unmatched_heading_is_data_even_at_end_of_section	fn	31444..32009 | B1 at EOF
- [new] crates/xtask/src/os/inventory/tests.rs:1000 - malformed_header_candidates_do_not_hide_the_body	fn	32011..32759 | damaged header
- [new] crates/xtask/src/os/inventory/tests.rs:1024 - body_ends_at_whitespace_or_section_boundary	fn	32761..33307 | body end rules
- [new] crates/xtask/src/os/inventory/tests.rs:1043 - header_recognition_does_not_restart_after_a_blank	fn	33309..33517 | A1 no restart
- [new] crates/xtask/src/os/inventory/tests.rs:1049 - adr_rows_keep_number_and_id_text_and_escaped_bars	fn	33519..33968 | text kept verbatim
- [new] crates/xtask/src/os/inventory/tests.rs:1060 - implemented_row_requires_code	fn	33970..34702 | validation plant
- [new] crates/xtask/src/os/inventory/tests.rs:1086 - approved_extension_refuses_code	fn	34704..35131 | validation plant
- [new] crates/xtask/src/os/inventory/tests.rs:1098 - malformed_table_still_checks_copy_rules	fn	35133..35705 | copy checks still run
- [extends] crates/xtask/src/os/inventory/tests.rs:1274 - problems_name_each_planted_departure	fn	40641..43493 | replace_once plus full message
- [extends] crates/xtask/src/os/inventory/tests.rs:1409 - with_adr_headers	fn	45443..45810 | replace_once, plant asserted
- [extends] crates/xtask/src/os/inventory/tests.rs:1493 - none_means_an_empty_mirror_even_for_a_row_without_code	fn	48466..50183 | wipe_number-driven expectations
- [extends] crates/xtask/src/os/inventory/tests.rs:1543 - linux_header_eligibility_reads_the_parsed_targets_and_declarations	fn	50185..52094 | wipe_number-driven expectations
- [extends] crates/xtask/src/os/inventory/tests.rs:1598 - statuses_cover_exactly_the_row_s_targets	fn	52096..53650 | replace_once plant
- [reuses] crates/xtask/src/os/tests.rs:20 - planted	fn	599..816 | verbatim relocation of os/binding/tests.rs:79 planted, now shared by the os/binding and os/inventory tests (second-family correction).
- [reuses] crates/xtask/src/reuse_report/require/record.rs:19 - heading	fn	546..1163 | body unchanged, only visibility widened (ds-finding 4)
