<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #429, inventory tests that derive live ADR lines

Issue #429, class I. Branch `issue-429`. The change was reviewed from
base `4cbdcb5e2ad610e16c31fc9475a2b5497b59d852` on `main`: implementation
commit `5013de5e` and fix commit `e4e1dabe` (fix round 1).

## What the change does

`crates/xtask/src/os/inventory/tests.rs` asserted diagnostics at fixed
line numbers of the live `docs/adr/0005-ironafs-os.md`, so any amendment
that added text to the ADR moved them; the #343 amendment failed ten
tests. Each expected live-ADR line is now computed from the planted text:
the ADR's line count for appended text, and the line of a located,
unique marker (`line_at`, over a shared `split_unique`) for positions
inside it. All 47 literals are replaced (the issue counted 29); every
planted case, reason and assertion stays. Test-only.

## Seats

| Seat | Revision | Agent, served model and effort | Result |
|---|---|---|---|
| Implementation | `5013de5e` | `codex`, `gpt-6.2-sol`, high | written |
| Fix round 1 | `e4e1dabe` | `codex`, `gpt-6.2-sol`, high | written |
| Code review, round 1 | `4cbdcb5e..5013de5e` | `glm`, `glm-5.4`, high | PASS, one minor (uncalibrated on IronAFS) |
| Fix verification | `5013de5e..e4e1dabe` | `glm`, `glm-5.4`, high, same session | PASS, zero findings (uncalibrated on IronAFS) |
| Consistency verdict writer | `4cbdcb5e..e4e1dabe` | `glm`, `glm-5.3`, high | 29 verdicts |
| Consistency verifier | `4cbdcb5e..e4e1dabe` | `deepseek`, `deepseek-flash`, default | one reason inaccurate, reworded, then VERIFIED |

The implementation family was OpenAI. Quota headroom was unreported.

## Findings

**F1** (minor, `kind:` consistency, `origin:` round 1). `line_at` repeated
`replace_once`'s unique-match assertion, the third copy of that step, and
four older sites found the closed-list heading without the uniqueness
guard. Fixed in `e4e1dabe`: a shared `split_unique` serves `table_body`,
`replace_once` and `line_at`, and the four sites use `line_at`. The fix
verification found it fixed and nothing new. `cell/definition/tests.rs`
keeps its own copy; it is another module's `pub(in crate::cell)` helper.

## Evidence

EXECUTED by the implementer on macOS arm64, 2026-12-15 PST. The 114
inventory tests pass on the base and on the change. With lines added near
the top of ADR 0005, with lines added inside the closed-list section, and
with the #343 amendment (`git diff ddb4a964 9ddf1282 -- docs/adr/`)
applied, the old tests fail (ten, six and ten) and the changed tests pass;
with one line removed they pass; shifting one expected line by one inside
the tests fails. After the fix the 114 tests pass with and without the
#343 amendment. Workspace nextest (2,285 passed, one skipped), doc-tests
(80), Clippy and `cargo fmt --all --check` exit 0; `cargo xtask check`
exits 0.

## Consistency pass

Commit: e4e1dabe7d019f49dc5433e333da93a25940a8a3

- [new] crates/xtask/src/os/inventory/tests.rs:430 - split_unique	fn	14786..15029 | No equivalent to reuse: the ranked sealed_bytes (crates/ironafs-xdr/tests/it/support.rs:84) unwraps an encode result rather than splitting on a marker, and the one-match assertion inside planted (crates/xtask/src/cell/definition/tests.rs:92) replaces text instead of returning the halves.
- [reuses] crates/xtask/src/os/inventory/tests.rs:441 - table_body	fn	15111..15356 | Splits the header through split_unique (crates/xtask/src/os/inventory/tests.rs:430) instead of repeating the one-match assertion and split_once inline.
- [reuses] crates/xtask/src/os/inventory/tests.rs:450 - replace_once	fn	15358..15532 | Checks its one-match precondition through split_unique (crates/xtask/src/os/inventory/tests.rs:430) and keeps planting through os::tests::planted (crates/xtask/src/os/tests.rs:20), which requires the plant to take effect.
- [new] crates/xtask/src/os/inventory/tests.rs:457 - line_at	fn	15611..15757 | Departs from line_of (crates/xtask/src/cell/definition/tests.rs:625), which returns the first line starting with a prefix: a plant here must be proved unique and may start mid-line or span lines, and widening line_of's crate::cell visibility would buy neither.
- [reuses] crates/xtask/src/os/inventory/tests.rs:778 - assert_commented_table	fn	25143..25448 | Finds the heading's one-based line with line_at (crates/xtask/src/os/inventory/tests.rs:457) instead of lines().position plus one.
- [reuses] crates/xtask/src/os/inventory/tests.rs:799 - only_a_complete_comment_can_start_with_a_less_than_sign	fn	25695..26000 | Replaces the hard-coded line 4 with line_at (crates/xtask/src/os/inventory/tests.rs:457) on the planted prefix.
- [reuses] crates/xtask/src/os/inventory/tests.rs:806 - fences_before_the_closed_list_are_refused	fn	26002..26237 | Hoists the prefix into a binding and takes its line from line_at (crates/xtask/src/os/inventory/tests.rs:457) instead of the hard-coded 4.
- [reuses] crates/xtask/src/os/inventory/tests.rs:824 - block_checks_cover_the_whole_document	fn	26591..27500 | Derives the early and late finding lines from line_at (crates/xtask/src/os/inventory/tests.rs:457) on the planted prefix and appended suffix instead of the hard-coded 4-6 and 632-635.
- [reuses] crates/xtask/src/os/inventory/tests.rs:853 - closed_list_heading_variants_are_refused_anywhere	fn	27502..28421 | Locates the planted variant block with line_at (crates/xtask/src/os/inventory/tests.rs:457) instead of the hard-coded 4, keeping the appended case's count-based line.
- [reuses] crates/xtask/src/os/inventory/tests.rs:879 - only_the_closed_list_title_is_reserved	fn	28423..28823 | Takes the first prefix line and its ATX follow-up from line_at (crates/xtask/src/os/inventory/tests.rs:457) instead of the hard-coded 4 and 6.
- [new] crates/xtask/src/os/inventory/tests.rs:896 - assert_hidden_copy	fn	29112..29801 | No ranked candidates and no equivalent: unlike the planting siblings assert_commented_table (crates/xtask/src/os/inventory/tests.rs:778) and assert_detached_row (crates/xtask/src/os/inventory/tests.rs:1347), it builds its own hidden copy around table_body (crates/xtask/src/os/inventory/tests.rs:441) and so derives its expected lines from that copy's line count.
- [reuses] crates/xtask/src/os/inventory/tests.rs:911 - an_earlier_comment_cannot_supply_the_table	fn	29803..29918 | Delegates to assert_hidden_copy (crates/xtask/src/os/inventory/tests.rs:896), which now computes the expected line numbers itself, passing only its reasons.
- [reuses] crates/xtask/src/os/inventory/tests.rs:916 - an_earlier_fence_cannot_supply_the_table	fn	29920..30046 | Delegates to assert_hidden_copy (crates/xtask/src/os/inventory/tests.rs:896), passing its open and close reasons instead of a findings slice.
- [new] crates/xtask/src/os/inventory/tests.rs:963 - TEMPLATE_CLOSE	const	31133..31178 | No candidates: the neighbouring plant constants POINT_THREE (crates/xtask/src/os/inventory/tests.rs:962) and FORGED_HTML (crates/xtask/src/os/inventory/tests.rs:964) hold different marker text, so no constant to reuse exists.
- [reuses] crates/xtask/src/os/inventory/tests.rs:975 - close_template	fn	31564..31651 | Plants the shared TEMPLATE_CLOSE constant (crates/xtask/src/os/inventory/tests.rs:963) instead of a private string literal.
- [reuses] crates/xtask/src/os/inventory/tests.rs:986 - reference_title_cannot_hide_the_closed_list_heading	fn	31870..32135 | Locates the planted reference title with line_at (crates/xtask/src/os/inventory/tests.rs:457) instead of the hard-coded 452.
- [reuses] crates/xtask/src/os/inventory/tests.rs:993 - reference_label_cannot_hide_the_closed_list_heading	fn	32137..32461 | Computes the marker's last line from line_at (crates/xtask/src/os/inventory/tests.rs:457) plus the plant's line count instead of the hard-coded 454.
- [reuses] crates/xtask/src/os/inventory/tests.rs:1001 - reference_marker_needs_a_proved_code_span	fn	32463..33045 | Derives each plant's last line from line_at (crates/xtask/src/os/inventory/tests.rs:457) on the heading anchor instead of the hard-coded 452 and 453.
- [reuses] crates/xtask/src/os/inventory/tests.rs:1061 - early_comment_ends_cannot_hide_the_inventory	fn	34530..35008 | Finds both the plant and the template close with line_at (crates/xtask/src/os/inventory/tests.rs:457) instead of the hard-coded 452 and 1838.
- [reuses] crates/xtask/src/os/inventory/tests.rs:1076 - inline_and_container_html_cannot_hide_the_inventory	fn	35010..36253 | Takes the opening, template-close and plant lines from line_at (crates/xtask/src/os/inventory/tests.rs:457) instead of the hard-coded 452-454, 599 and 1838.
- [reuses] crates/xtask/src/os/inventory/tests.rs:1116 - alternate_headings_cannot_select_a_different_inventory	fn	36255..37666 | Uses line_at (crates/xtask/src/os/inventory/tests.rs:457) for the planted opening and template close and counts the appended heading's lines instead of the hard-coded 3631 and 3635.
- [reuses] crates/xtask/src/os/inventory/tests.rs:1151 - unproved_spans_cannot_mask_raw_html	fn	37668..39356 | Takes the section anchor's one-based line from line_at (crates/xtask/src/os/inventory/tests.rs:457) and keeps explicit per-plant finding-line offsets instead of the hard-coded 452 and 453.
- [reuses] crates/xtask/src/os/inventory/tests.rs:1201 - closed_list_table_rejects_unproved_layout	fn	39358..41262 | Finds the BOM, NUL, heading and planted-cell lines with line_at (crates/xtask/src/os/inventory/tests.rs:457) instead of the hard-coded 1, 3, 598-600.
- [reuses] crates/xtask/src/os/inventory/tests.rs:1324 - a_fence_cannot_turn_the_table_into_code	fn	44090..44572 | Replaces lines().position on the heading with line_at (crates/xtask/src/os/inventory/tests.rs:457), which also proves the heading occurs once.
- [reuses] crates/xtask/src/os/inventory/tests.rs:1406 - data_rows_cannot_stand_in_for_the_header_pair	fn	47089..47425 | Replaces lines().position plus one with line_at (crates/xtask/src/os/inventory/tests.rs:457) for the removed header pair's line.
- [reuses] crates/xtask/src/os/inventory/tests.rs:1494 - malformed_header_candidates_do_not_hide_the_body	fn	50104..50817 | Replaces lines().position plus one with line_at (crates/xtask/src/os/inventory/tests.rs:457) for the planted header's line.
- [new] crates/xtask/src/os/inventory/tests.rs:1905 - adr_site_row	fn	63548..63748 | No ranked equivalent: the production reader adr_row_cells (crates/xtask/src/os/inventory.rs:631) returns parsed cells rather than the raw row line a plant needs, and this extraction now serves both with_adr_headers (crates/xtask/src/os/inventory/tests.rs:1912) and adr_header_cells_require_the_exact_code_span_list_syntax (crates/xtask/src/os/inventory/tests.rs:1919).
- [reuses] crates/xtask/src/os/inventory/tests.rs:1912 - with_adr_headers	fn	63750..64012 | Gets the site's row through the extracted adr_site_row (crates/xtask/src/os/inventory/tests.rs:1905) instead of inlining the lines().find lookup.
- [reuses] crates/xtask/src/os/inventory/tests.rs:1919 - adr_header_cells_require_the_exact_code_span_list_syntax	fn	64014..65818 | Locates the malformed row with adr_site_row (crates/xtask/src/os/inventory/tests.rs:1905) and line_at (crates/xtask/src/os/inventory/tests.rs:457) instead of the hard-coded 601.

EXECUTED `cargo --locked xtask reuse-report 4cbdcb5e..e4e1dabe`: 29 rows,
four added and 25 changed, all in the test file; no candidate reaches the
`--require` threshold of 100 (the highest is 80). The writer read each
changed item and its ranked candidates; the closest, `line_of` in
`cell/definition/tests.rs`, finds the first line with a prefix and checks
no uniqueness, so `line_at` is `[new]`. The verifier, given the diff, the
full report and the list, confirmed every identity byte for byte, every
label, the use claimed by each `[reuses]` and the coverage. It found one
inaccurate reason (`unproved_spans_cannot_mask_raw_html`, which takes the
section anchor's line, not the first finding line), reworded in its own
words and confirmed.

Written by codex:gpt-6.2-sol and claude-code:claude-opus-5-5.
