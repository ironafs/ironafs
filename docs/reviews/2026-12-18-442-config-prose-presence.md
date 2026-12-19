<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Schema prose, presence width and escape case

Class I review of #442 on `ec571463..74775904`, from the #436 whole-change
read ([record](2026-12-15-436-config-validators.md#whole-change-read)). The
[configuration schema](../specs/config-schema.md) and
[syntax specification](../specs/config-syntax.md) govern the change; it
changes neither.

## What changed

- Every schema expectation and hint follows the crate's prose rule.
  Five strings changed: the byte order mark expectation ("valid UTF-8
  without a byte order mark"), the interface expectation (ends "excluding
  '.' and '..'"), the bare carriage return expectation and hint ("a line
  feed or carriage-return line feed"), and the DNS scope hint ("select a
  supported resolver scope"). The last two were outside the issue's list;
  the new exhaustive test refused them, so the writer reworded them.
- `schema_expectations_and_hints_follow_prose_rules` checks every
  `Feature`, `ValueRule`, catalogue row, `SyntaxReason`, `Expected` token
  and `SchemaErrorKind`. Its lists come from the crate's `variants!`
  macro, so a new variant fails to compile until it is listed.
- A compile-time assertion keeps the catalogue within the `u32` presence
  set, and `presence_bits_cover_catalogue_and_stop_at_bitset_width` checks
  the bit for every requirable row and the boundary at positions 31 and 32.
- `write_quoted` writes lower-case hex, like the events escaper
  ([events §](../specs/events.md), "two lower-case hex digits"). The
  schema's `\xHH` leaves the case open.

## Authorship and review seats

`gemini:gemini-4-neon-medium` wrote the change in a read-only run that
returned exact edits, which the controller applied: the implementation
(`3aaf546e`, with one test input corrected before review) and fix rounds 1
(`22c0c86d`) and 2 (`74775904`). Google is the sole author family. The
Codex CLI was out of quota, so Gemini took the implementation row at its
Neon medium pin ([workflow §2](../workflow.md#model-routing)). The
controller, `claude-code:claude-opus-5-5`, wrote this record and no other
retained text. The controller decided the hex case; `glm:glm-5.3` at high,
in a refutation read, found no rule, consumer or example that relies on
upper case.

| Seat and served model | Effort | Scope | Verdict | Quota headroom |
|---|---|---|---|---|
| First code reviewer, `glm:glm-5.3` | high | `ec571463..3aaf546e`, review mode, tracked-only clone, 44 turns, GATE OK | PASS, one minor | not reported |
| Fix round 1 verification, `glm:glm-5.3` | high | `3aaf546e..22c0c86d`, resumed session, GATE OK | PASS, zero findings | not reported |
| Consistency writer, `glm:glm-5.3` | high | `ec571463..22c0c86d`, then `ec571463..74775904`, research mode | 18, then 16 verdicts (uncalibrated on IronAFS) | not reported |
| Consistency verifier, `claude-code:claude-opus-5-5` | default | Same pins, every row against the code | FAIL with one code finding and five verdict corrections, then PASS (uncalibrated on IronAFS) | not reported |
| Whole-change read, `glm:glm-5.3` | high | Fresh session and clone, `ec571463..74775904`, 37 tool calls, GATE OK | PASS, zero findings | not reported |

`glm-5.3` at high passed the IronAFS code-review suite
([calibration record](2026-11-21-lane-calibration.md#what-the-pass-covers)),
so its code review, fix verification and whole-change read carry no label.

| Finding | Origin and kind | Disposition and evidence |
|---|---|---|
| G1, minor. The five variant lists and their exhaustiveness guards were written separately, so a variant could gain a guard arm without a list entry. | `origin: pre-existing`, `kind: consistency between parts` | Fixed in fix round 1 (`22c0c86d`). The lists now use `crate::variants!` (exported like `define_config_prose_assertion!`). Evidence: the variant names in each list match `3aaf546e` (`Feature` 14, `ValueRule` 13 distinct in 15 entries, `EnvelopeForm` 3, `Expected` 8, `SyntaxReason` 21, `SchemaErrorKind` 21); 145 tests pass. GLM verified it. |
| C1, major. The `ROW_LIST` const behind `ROWS` was unnecessary: a const assertion can measure the static. | `origin: pre-existing`, `kind: consistency between parts` | Fixed in fix round 2 (`74775904`). `ROWS` is again the single static and the assertion measures `ROWS.len()`. Evidence: 33 rows fail to compile with E0080 "catalogue exceeds presence bitset width", 32 compile; 145 tests pass. The verifier confirmed it. |
| C2–C6, verdict corrections. The `write_quoted` reason named the prose checker, which never sees its output; the prose test was labelled `[extends]`; the interface reason and three citations were wrong. | `origin: pre-existing`, `kind: other` | Fixed in the verdict list below; the writer checked each at source. |
| Writer's test input. The `NotATable` trigger was `a = 1` then `[a]`, which the parser reports as a redefinition. | `origin: pre-existing`, `kind: correctness` | Fixed before review: `[a.b]`, as `syntax/tests.rs` tests both cases. |

Two fix rounds completed, so no owner permission was needed and the
whole-change read below was required.

## Gates

EXECUTED at `74775904` on macOS Arm64: `cargo fmt --all --check`,
`cargo clippy --all-targets --workspace` and `cargo xtask check` exit 0;
`cargo nextest run --workspace --retries 0 --no-tests fail` passes 2,319
tests with one fixture skipped; `cargo test --doc --workspace`,
`reuse lint` and `cargo deny check` exit 0. The 33-row probe fails to
compile and the 32-row probe compiles, each on a temporary edit restored
before the commit.

## Consistency pass

Commit: 74775904fc45a6653bfcedfc76663c8cc71c83ae

- [new] crates/ironafs-config/src/schema/catalogue.rs:255 - _	const	6270..6379 | Compile-time width assert on the catalogue itself: after the 74775904 fix it measures ROWS.len() on the static directly (:255-258), so no ROW_LIST split exists to reuse; compared all five listed candidates, each a `const _: () = assert!` on a different local invariant — cell_name/tests.rs:17 and syntax/tests.rs:1088 (macro-generated variant-exhaustiveness matches inside variants!), ironafs-fuse/src/init.rs:97 (allowlist/never-list disjointness), ironafs-fuse/src/reply.rs:160 (NAME_MAX equals vfs MAX_NAME_BYTES), ironafs-os/src/linux_fdpass.rs:93 (control-buffer size/alignment); a const assert is the crate's idiom, not a callable item, and each guards its own invariant (catalogue fits u32::BITS), so none fits; top score 40 < 100.
- [new] crates/ironafs-config/src/schema/catalogue.rs:343 - presence_bit_in	fn	8962..9187 | Compared the listed candidate known_row (:260, 45): it shares the `row.path == path && row.requirable()` predicate but returns the row reference via find, whereas the shift needs the position; find_entry (:295) and security_path (:322) also return references; no existing item yields an index, so extracting presence_bit's own base body (base catalogue.rs:339) into a rows-parameterised helper is minimal and lets tests drive synthetic catalogues; top score 45 < 100.
- [reuses] crates/ironafs-config/src/schema/catalogue.rs:351 - presence_bit	fn	9260..9349 | Delegates wholly to presence_bit_in(ROWS, path) at :352 with the identical position predicate and checked_shl; behaviour checked at both production callers, unchanged in this range: reader.rs:610 still ORs the same bit into presence, schema.rs:634 has_value still tests it; no candidates listed.
- [departure] crates/ironafs-config/src/schema/diagnostic.rs:284 - syntax_error	fn	8131..12948 | Difference: the BareCarriageReturn pair now spells out "a line feed or carriage-return line feed" / "use a line feed or carriage-return line feed" (:301-302) replacing "an LF or CRLF line end"; necessary because LF/CRLF are upper-case abbreviations outside the prose rule's UTF-8/ASCII/U+ allowances (prose_is_lowercase, syntax/tests.rs:1219-1235) and the new schema_expectations_and_hints_follow_prose_rules test enforces that rule on every SyntaxReason via syntax_reason_error; the listed candidate reader.rs:158 impl(...Validator...) source_failure (40) is the file-level Unreadable/Untrusted/TooMany constructor with its own prose — a separate job, not a reuse target.
- [departure] crates/ironafs-config/src/schema/diagnostic.rs:427 - feature_expectation	fn	12950..13730 | Two named differences: widened to pub(super) as the §3a minimal widening for the new schema-test caller (schema/tests.rs:875; production caller diagnostic.rs:329 unchanged), and the ByteOrderMark expectation gains its "valid" prefix (:429) because the old string began with upper-case "UTF-8" and assert_prose rejects an upper-case first character (syntax/tests.rs:1240-1243); the listed candidate syntax/tests.rs:997 specified_hint (51) is the spec-pinned hint table (no wildcard, config-syntax.md table 5.5 per its comment at :994-996) covering hints, not expectations — different contract, not a reuse target.
- [departure] crates/ironafs-config/src/schema/diagnostic.rs:457 - write_quoted	fn	14650..15092 | Difference: \\x{byte:02X} → \\x{byte:02x} at :466. Corrected reason (round 1's prose-checker claim was false — no assert_prose input contains write_quoted output, which reaches only SourceName's Display at schema.rs:48 and render_path at diagnostic.rs:485, text the integration tests check with starts_with/contains at tests/it/schema.rs:913, :917): the lower-case hex matches the events escaper's two lower-case hex digits (crates/ironafs-events/src/field.rs:289-295, hex_digit table, per docs/specs/events.md:374), while docs/specs/config-schema.md:1060's \\xHH leaves this crate's case open, so cross-crate consistency is the necessity; both callers unchanged and the three pinning tests updated in this range; no candidates listed.
- [departure] crates/ironafs-config/src/schema/tests.rs:272 - source_names_share_storage	fn	6756..7689 | Only change: the expected rendering at :282 is now lower-case "\\xff\\x0a", tracking write_quoted's escape case; compared the two listed candidates — syntax/tests.rs:28 refused_str (45) is a (kind, line, column) parse-error tuple helper and tests/it/schema.rs:101 presence_is_explicit_and_existential (40) a presence-contract test — neither shares storage-assertion logic, so nothing to reuse.
- [new] crates/ironafs-config/src/schema/tests.rs:708 - syntax_reason_error	fn	19937..22516 | No candidates listed; compared by hand the nearby sites: the syntax tests trigger each error with inline literals (e.g. "a = 01" at syntax/tests.rs:194) and render kinds constructed directly (diagnostic_kinds :1150, render_diagnostic :1164) without parsing, while schema's syntax_error (diagnostic.rs:284) requires a real parse error per SyntaxReason; the exhaustive input table is new coverage and shares its variant list with SYNTAX_REASONS through the crate::variants! macro (:656), so no existing item does the job.
- [new] crates/ironafs-config/src/schema/tests.rs:770 - assert_schema_error_prose	fn	22518..26839 | Compared the listed candidates: tests/it/schema.rs:16 local (42) is a private helper in the separate integration binary returning Result, unreachable from unit tests and shape-different; the 40 candidates tests.rs:299 envelope_is_raw_in_policy_and_unknown_locally, :388 retirement_retains_replacement_and_report_kind and :415 retired_rows_do_not_keep_tables_known are contract tests, not prose helpers; the arms reuse the existing read (:27), outcomes (:34), local_with_catalogue and policy_with_catalogue helpers and repeat only minimal inline Row fixtures per the file's idiom (:500-513, :924-930); top score 42 < 100.
- [reuses] crates/ironafs-config/src/schema/tests.rs:771 assert_schema_error_prose check	closure	22592..22763 | Body asserts the kind and runs the shared assert_prose (generated by define_config_prose_assertion!, syntax/tests.rs:1204, instantiated at schema/tests.rs:25) on expected and hint for each of the twenty-one SchemaErrorKind arms; the five listed 40-score candidates — bans/self_test.rs:560 cargo_configs, os/binding/tests.rs:255, :595, :701 and os/gate.rs:268 verdict_problems — are name-only matches: local dispatch closures in another crate with different contracts, not callable here.
- [new] crates/ironafs-config/src/schema/tests.rs:776 assert_schema_error_prose local_err	closure	22768..22877 | No candidates listed; it factors this file's repeated validate_local(outcomes(FileOutcome::Read(read(input)))).unwrap_err() pattern (cf. :497) over the existing read (:27) and outcomes (:34) helpers; compared tests/it/schema.rs:16 local by hand: same shape but it lives in the separate integration-test binary and returns the Result rather than the refusal, so it cannot be called from unit tests.
- [new] crates/ironafs-config/src/schema/tests.rs:873 - schema_expectations_and_hints_follow_prose_rules	fn	26841..27853 | Relabelled from round 1's [extends]: the 77 candidate feature_hints_follow_prose_rules (syntax/tests.rs:1289) is a sibling prose test, unchanged in this range and not called by this test, so nothing is extended; this test instead covers the schema prose surface — feature expectations via the shared feature_expectation (:875), every ValueRule via VALUE_RULES and every catalogue row via ROWS (:878-887), every SyntaxReason and Expected token via syntax_reason_error (:888-897), every SchemaErrorKind via assert_schema_error_prose (:898-900) — all through the same shared assert_prose, so no existing item fits; the named overlap is the feature.hint() assertion at :876, which re-checks what the sibling already asserts (syntax/tests.rs:1291), a deliberate coverage overlap with no copy to drift; top score 77 < 100.
- [new] crates/ironafs-config/src/schema/tests.rs:904 - presence_bits_cover_catalogue_and_stop_at_bitset_width	fn	27855..28926 | Compared the two listed 40 candidates — :415 retired_rows_do_not_keep_tables_known and :485 local_typo_suggestions_are_ordered — which build custom catalogues for different contracts and never touch presence bits; this test checks the bijection between requirable ROWS entries and distinct single bits (:907-918) and the width stop through presence_bit_in on a 33-row synthetic catalogue (:920-933, index 32 → None via checked_shl), the runtime counterpart to the compile-time assert at catalogue.rs:255-258 that a const check cannot give for synthetic catalogues; top score 40 < 100.
- [departure] crates/ironafs-config/src/schema/value.rs:126 impl(ValueRule) expectation	fn	4153..6525 | Prose-only, with corrected grounding: the DnsScope hint is now "select a supported resolver scope" (:140) because "DNS" is an upper-case abbreviation prose_is_lowercase rejects (syntax/tests.rs:1219-1235), now asserted through the VALUE_RULES/ROWS loops; the Interface expectation quotes '.' and '..' (:143) because the old tail "excluding . and .." ends in a period and fails assert_prose's trailing-period rule (fn at syntax/tests.rs:1238, the !ends_with('.') assert at :1248-1251), and the single quotes follow the token style of Expected::description (syntax/error.rs:313-317: "'='", "'.' or ']'"), not the double-quoted value literals of sibling arms (:139); no candidates listed.
- [departure] crates/ironafs-config/tests/it/schema.rs:821 - policy_unknowns_are_bounded_and_value_free	fn	27749..29842 | Only change: the rendered unknown-path expectation at :864 is now lower-case "u\\xc3\\xa9", tracking write_quoted; compared all five listed candidates — src/schema/tests.rs:299 envelope_is_raw_in_policy_and_unknown_locally (50), :518 failed_policy_exposes_only_rule_evidence_and_report (50), :793 failed_policy_hides_envelope (47), :1136 arbitrary_sources_are_deterministic (47) and :30 source_syntax_precedes_schema (40) — different contracts, none renders escaped paths, so nothing to reuse.
- [departure] crates/ironafs-config/tests/it/schema.rs:871 - diagnostics_retain_sites_and_redact_data	fn	29844..33097 | Only changes: the escape expectations at :913 ("\\"src\\xff\\x0a\\"") and :917 ("futur\\xc3\\xa9") are now lower-case, tracking write_quoted through SourceName's Display (schema.rs:48); compared the listed candidates — src/schema/tests.rs:529 diagnostics_project_sentinel_causes_at_construction (46, unit-side construction-time causes) and the 40-score integration tests :30, :57, :259, :586 — none pins the rendered escape case.

### Coverage, pins and manual comparisons

Writer `glm:glm-5.3` at high and verifier `claude-code:claude-opus-5-5`
read every row and its listed candidates at `22c0c86d` (18 rows), then at
`74775904` (16 rows: fix round 2 removed the `ROW_LIST` and changed
`ROWS` rows). `cargo xtask reuse-report ec571463..74775904` printed 8
added and 8 changed identities and one manual path. The floor was 40 and
the cap five ranked candidates; the top score was 77. Cut counts: the
width assertion 34, the `check` closure 1, and the two integration tests
4 each.

The manual path `crates/ironafs-config/src/syntax/tests.rs` changes only
by `#[macro_export]` on `variants!`; its own invocations and the
unrelated `variants` macro in `cell_name/tests.rs` are unaffected.

**Named departure.** The `Feature` and `Expected` lists in
`schema/tests.rs` repeat those in `syntax/tests.rs`. Each `variants!`
expansion carries its own exhaustive match, so a new variant fails to
compile in both files until both are updated; sharing the lists would
mean widening a `cfg(test)` module. The duplicated coverage of
`feature.hint()` is harmless for the same reason.

## Whole-change read

`glm:glm-5.3` at high, review mode, in a fresh session and a fresh
tracked-only clone, 37 tool calls, GATE OK. Pins: target base
`ec571463752c22cf942316367be078d7661ac6e2` (main), pull request head
`74775904fc45a6653bfcedfc76663c8cc71c83ae`, and candidate squash tree
`fea4b04b4e8bd349aea04c95bee918b8af314845`, the head's tree. It read the
full diff and the changed files in full (catalogue, diagnostic, value and
the schema tests) and the callers in `reader.rs`. Verdict: **PASS**, zero
findings.

After the read, this record was added in a review-only bookkeeping commit
(ADR 0002). It changes only this file, so the substantive diff and the
contracts it relies on are unchanged and the read still covers the
candidate.
