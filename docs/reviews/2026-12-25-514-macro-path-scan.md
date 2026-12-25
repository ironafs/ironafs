<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: the path scan reads closing angles and macro input (#514)

Class S. Base `5fed9b43cf7bae8e817f9a520dde14d5ae0f3f2c`. The reviews read the
change before it was made one commit, on an earlier base; no commit between the
two bases touches `crates/xtask`. The one commit, `e162143b9847511fd58427b0b07decd3561af452`, holds the
result.

`check-deps` and `check-pure` look for paths that start at `std` or at
`ironafs_test_support`. After a `>` the scan guessed whether a generic list had
closed, and missed absolute paths behind a shift or a comparison
(`x << 1 > ::std::...`). In a macro's input it took a word that the macro chose
(`run!(go ::std::...)`) for the start of a local path. Now nothing is guessed:
after a `>`, `::std` always starts a path, and inside a macro's input, or the
rules of a `macro_rules!` definition, every mention of the root counts. Both
rules refuse more than is wrong. The comment of `named_paths` says what.

This departs from the issue in one point. It asks that nested qualified types
stay allowed, and names a blanket rule for angle brackets as a failure. The
controller ruled for the blanket rule: every version that guessed let compiling
code through, and what the rule refuses wrongly is only an associated item that
is itself named `std` or `ironafs_test_support`. No file of the workspace has
one: both checks pass on it.

## Seats

All verdicts are uncalibrated on IronAFS for this kind of seat. Quota headroom
was not reported for each run.

| Seat | Agent, served model, effort | Verdict |
|---|---|---|
| Accepted issue, with the contract | `codex`, `gpt-6.3-astra` | the task |
| Repair plan | `gemini`, `gemini-4-neon-high`, high | used as a lead, checked in the code by the implementer |
| Implementation | `claude-code`, `claude-opus-5-5`, through the Antigravity CLI, without a shell | the change |
| Whole change, first version | `gemini`, `gemini-4-neon-high`, high | FAIL 3/2/1 |
| Consistency lines, first version | `gemini`, `gemini-4-neon-high`, high | FAIL 0/0/1 |
| Fix round 1 | `gemini`, `gemini-4-neon-high`, without a shell, on the controller's simpler rule | see below |
| Fix rounds 2 to 5 | `claude-code`, `claude-opus-5-6` | see below |
| Whole change with the security read, after fix round 2 | `glm`, `glm-5.3`, max | FAIL 0/1/3; the 10 lines of that state PASS |
| Verification of fix round 3 | `glm`, `glm-5.3`, max | FAIL 0/0/1: three of its four findings fixed, the fourth not |
| Whole change, after fix round 3 | `gemini`, `gemini-4-neon-high`, high | FAIL 2/2/0 |
| Consistency pass, writer, after fix round 3 | `deepseek`, `deepseek-flash`, high | PASS, 11 lines, no open finding |
| Consistency pass, second family, all 11 lines | `gemini`, `gemini-4-neon-high`, high | FAIL: five reasons were wrong; it rewrote them |
| The five rewritten lines | `deepseek`, `deepseek-flash`, high | FAIL: four hold; it wants the fifth, `macro_opener`, as a finding. The controller ruled, see below |

GLM had no part in the issue, the plan or the code, so its reads are the
independent ones. Gemini wrote the plan and fix round 1, so its reads are extra.
The issue asks for an independent design review before the code. None is on file
for this change: the implementer's check of the plan is not one, and GLM read
the design only together with the code. No reviewer has read fix rounds 4 and 5.

There were more than two fix rounds. The owner's rule for that, of 2026-12-24:
"if we need more then 2, you can decide if you think a few more rounds might get
us there or we need to do something else". Rounds 1 to 3 made the guess smaller
each time, and the next read found more code that passed it. Round 5 is the
"something else": the guess is gone, with its two functions and the two tests
that held local names after a `>`.

## Findings

"Pre-existing" means that the base missed the same source and the version under
review still did.

| Finding | Severity, origin, kind | Disposition |
|---|---|---|
| Gemini: in a macro, an allowed path before `::std::...` swallows it (`run!(std::thread ::std::fs::read(p))`) | blocker, pre-existing, correctness | Fixed in round 1: inside a macro nothing is skipped after a path |
| Gemini: in a macro, `use` and `extern crate` read past the root, also after `as` | blocker, pre-existing, correctness | Fixed in round 1 by the same rule |
| Gemini: a shift whose left side ends in `>` (`x as Alias<u8> << 1 > ::std::...`) hides the path | blocker, pre-existing, correctness | Fixed in round 1 for two touching `<`, and in round 5 for every `>` |
| Gemini: in a macro, a path after `.` is not listed | major, pre-existing, correctness | Fixed in round 1 for a path, in round 3 for a bare name |
| Gemini: an earlier `>` between the shift and the comparison (`if x << 1 >= 2 { 1 } else { 2 } > ::std::...`) hides the path | major, pre-existing, correctness | Fixed in round 1 for some forms, and in round 5 for every `>` |
| Gemini: three guards of the first version have no test | minor, introduced by the change, tests | Fixed in round 1: two of the guards are gone, and a nested macro has its case |
| Gemini, lines: a second reader of macro names stands beside `plain_name` | minor, introduced by the change, consistency between parts | Fixed in round 1: `plain_name` is used |
| Controller: the place where the walk goes on was written in several places | minor, introduced by fix round 1, consistency between parts | Fixed in round 2: `past_head` |
| GLM: `support!(. ironafs_test_support)` with a macro that builds the path from the name passes `check-pure` | major, pre-existing, correctness | Fixed in round 3: inside a macro every mention of the root counts. `check-pure --self-test` plants it |
| GLM: no test has a root after `::` inside a `macro_rules!` body, so a repair that reads only invocations passes | minor, introduced by the change, tests | Fixed in round 3: `macro_opener` reads definitions, and the macro test has the case |
| GLM: `OPERAND_STARTS` moved within `seams.rs` without need | minor, introduced by fix round 1, other | Fixed in round 3: it is back in its place |
| GLM: the new self-test case does not pin the reason and the message, as the case before it does | minor, introduced by the change, tests | Not fixed in round 3, as GLM's verification says. Fixed in round 4: `is_test_support` holds both for the four predicates of the two cases |
| Gemini: in a macro, an import that lists nothing (`use std::{}`, `extern crate std::{}`) hides its root, which the macro can still use | blocker, introduced by fix round 1, correctness | Fixed in round 5: `past_head` passes over the root only if the import listed something. Four sources in the macro test, one in the test of `check-pure` |
| Gemini: a `<` before a block, a `=>`, a range or a closure still hides the path after a later `>`, in six compiling forms | blocker, pre-existing, correctness | Fixed in round 5: no look back from a `>`. All six are in `std_paths_find_every_absolute_root_after_a_closing_angle` |
| Gemini: `impl<T> ::std::...` is missed | major, pre-existing, correctness | Fixed in round 5 by the same rule; the type and the lifetime form are in the same test |
| Gemini: `&&` after a literal or a `?` does not end the look back | major, pre-existing, correctness | Fixed in round 5 by the same rule; both forms are in the same test |

## The disputed line

DeepSeek wrote the line of `macro_opener` as a departure and, when it checked
Gemini's rewrite, asked for a finding instead: `macro_group` of the purpose
check makes the same test and could be widened. Gemini accepted the departure.
The controller ruled that it stands. `macro_group` starts from the opening
delimiter and answers yes or no, while `paths` needs the delimiter from the `!`.
`macro_group` also takes a keyword before the `!` as a macro's name, which
`paths` must not. Widening it could change which groups the purpose check walks,
and this issue does not touch that check. The line now gives this reason.
DeepSeek's second point, six missing lines, is void: it was given only five.

These checks covered the state after fix round 3. Rounds 4 and 5 took one
definition away and changed or added eight. `claude-code`, `claude-opus-5-6`
wrote the lines of these eight; the other three are the checked ones with new
positions, and the reason that the ruling asks for. The second family's check of
the final lines: @@LINES-CHECK@@

## Known limits

- **Attribute input** (GLM, no finding). What stands in `#[...]` is input for an
  attribute macro, but the scan reads it by the rules outside a macro, so
  `#[attr(. std::net::TcpStream)]` is not listed. This has no consequence today:
  only a procedural macro can turn such input into code, no crate that the two
  checks read may depend on one, and the attributes of the language take no such
  input. If that changes, `paths` must treat `#[...]` as it treats a macro's
  input.
- **A macro that takes an allowed path apart** (found while round 5 was written).
  `grab!(ironafs_test_support::Property)` is an allowed path, but a macro with
  the matcher `$k:ident :: $p:ident` can build `$k::SeededClock` from it. A copy
  of this shape with local names compiles. `check-deps` refuses `$name::` in a
  macro's rules; `check-pure` has no such rule. This was so before the change,
  and the change does not close it.

## Evidence

EXECUTED on macOS Arm64, on the final content:

- `cargo xtask check`, `cargo clippy --all-targets --workspace` and `cargo test --doc --workspace`: passed.
- `cargo nextest run --workspace --retries 0 --no-tests fail`: 2,791 passed, two skipped.
- `check-pure --self-test`: 43 planted cases and 5 matrix controls failed as planted. `check-deps --self-test`: 159 planted cases. `check-seams --self-test`: 77 planted cases.
- With the base's scan put back, the three new tests fail, and `check-pure --self-test` stops at the new case with nothing found.
- With `past_head` passing over the root of every import, the macro test and the new test of `check-pure` fail.
- With the refusal's wording changed, `check-pure --self-test` stops at the older case, and with that case taken out, at the new one. This ran after fix round 4, which round 5 did not touch.

## Consistency pass

Commit: e162143b9847511fd58427b0b07decd3561af452

Floor 40, cap 5. The lines name what was compared. Candidates cut by the cap
were not read.

- [extends] crates/xtask/src/pure/self_test.rs:181 - is_test_support	fn	6953..7472 | Builds on is_source_in (pure/self_test.rs:174) and adds the reason and the whole message, so the case that held them inline and the three predicates of the new case share one text (pure/self_test.rs:270 and 291-293). The candidates is_source (pure/self_test.rs:170), which looks in the library root, and is_text (pure/self_test.rs:207) and is_planted_text (deps/self_test.rs:1593), which match another violation, compare no reason and no message.
- [extends] crates/xtask/src/pure/self_test.rs:249 - CASES	const	9819..29650 | Extends CASES (base crates/xtask/src/pure/self_test.rs:237) with one Case at pure/self_test.rs:273-295 that plants SeededClock after `x << 1 >` on planted line 3 and inside `run!(go ::...)` on line 6, and bare `ironafs_test_support` in `support!(. ironafs_test_support)` on line 7, and expects is_test_support at these lines (pure/self_test.rs:291-293). The Case before it now uses the same helper in place of its inline comparison. The five 40-score candidates are other modules' CASES constants: hmac256/rfc4231.rs:4 holds RFC 4231 test vectors, and bans/self_test.rs:87, bans/self_test/canary.rs:102, deps/self_test.rs:1675 and fuzz/manifest/self_test.rs:158 hold their own planted Case lists.
- [departure] crates/xtask/src/pure/tests.rs:326 - library_names_refuse_test_support_after_a_closing_angle_or_a_macro_marker	fn	12666..16303 | Sibling library_names_allow_property_source_and_unrelated_names (pure/tests.rs:312) asserts that nothing is refused, whereas this test expects the 20 refused (line, name) entries of pure/tests.rs:354-376, including "extern" at line 11, for paths after a `>` and in a macro's input, so its table stays separate. The report's only candidate, at 40, is that allow test.
- [extends] crates/xtask/src/rust_source.rs:863 - paths	fn	30137..33122 | Extends paths (base crates/xtask/src/rust_source.rs:849) to keep the closer of the enclosing macro, found with macro_opener (rust_source.rs:1208) and closing (rust_source.rs:1003), and to go on inside a macro at the next token (rust_source.rs:927), so that a path or an import hides no later root. The candidates serve other ends: rust_source/tests.rs:134 paths is the test wrapper over std_paths, repository.rs:112, fuzz.rs:222 and reuse_report/diff.rs:22 paths read git listings, bin manifests and diff names, and deps/purpose/walk.rs:889 word reads one identifier.
- [new] crates/xtask/src/rust_source.rs:884 paths past_head	closure	31057..31258 | No report candidates. It gives the index at which the walk goes on inside a macro after a use or extern crate head (rust_source.rs:884-890): behind the head if the head is the root and its tree listed something, else at the next token. starts_a_path (rust_source.rs:1228) only decides whether a name begins a path, and use_tree (rust_source.rs:1310) returns the index after the tree it reads, so neither supplies this index.
- [extends] crates/xtask/src/rust_source.rs:1193 - opens_macro	fn	42282..42579 | Extracts the bang-after-a-name opening test from seams::inside_macro (crates/xtask/src/seams.rs:1436) for shared use by macro_opener (rust_source.rs:1209) and inside_macro (seams.rs:1444), replacing the inline test that stood there. Its only report candidate, at 60, is macro_opener (rust_source.rs:1208), the new caller; deps/purpose/walk.rs:893 macro_group makes the same bang-after-a-name test from the delimiter's side and was in the base before this change, which does not extend it.
- [departure] crates/xtask/src/rust_source.rs:1208 - macro_opener	fn	42847..43250 | Stays separate from macro_group (deps/purpose/walk.rs:893), which tests the bang and macro_rules from the delimiter side, is private to deps::purpose, accepts any name before `!` and returns only a bool, whereas paths needs the opener index from the bang; macro_opener filters invocations through opens_macro with plain_name (rust_source.rs:1209) and returns bang+2 for a named macro_rules definition (rust_source.rs:1212-1216). Report candidates function_keyword (seams/census.rs:1225), attributing_module (deps/purpose/walk.rs:945), opening (rust_source.rs:1016) and angle_closing (rust_source.rs:1030) locate fn keywords, attributed mod declarations and delimiter matches, and opens_macro (rust_source.rs:1193) returns a bool for a macro invocation (`name!` plus an opening delimiter) without handling `macro_rules! name <delim>` or returning the opener index. Widening macro_group instead would need a second name filter and result in it, or change which groups the purpose check walks: it also takes a keyword before `!` as a macro's name, which paths must not (`return !(..)`), and this change does not touch that check.
- [extends] crates/xtask/src/rust_source.rs:1228 - starts_a_path	fn	43724..45276 | Extends starts_a_path (base crates/xtask/src/rust_source.rs:1157) with in_macro, which lets every root inside a macro begin a path (rust_source.rs:1229), and drops its look back from a `>`, so that `> ::root` always begins one (rust_source.rs:1265). Among the five 40-score candidates, source_mentions (deps/purpose.rs:796) and word_at (pure.rs:480) search raw bytes, listed (os/gate.rs:46) reads TARGETS from a build script string, and crate_private (grants.rs:276) and previous_is (rust_source.rs:1424) answer other questions about tokens.
- [departure] crates/xtask/src/rust_source/tests.rs:319 - std_paths_find_every_absolute_root_after_a_closing_angle	fn	8453..9825 | One table of 14 lines (rust_source/tests.rs:322-335) in place of the base's two tests that expected no path after a generic list. Lines 1 to 12 are comparisons, a range, a closure and impl headers before `::std::fs::read`, and lines 13 and 14 are the local names that the rule lists too. The siblings std_paths_find_absolute_roots_after_operators_and_where (rust_source/tests.rs:267) and std_paths_find_absolute_roots_after_higher_ranked_binders (rust_source/tests.rs:287) are unchanged and hold other shifts, binders and where clauses, and no local name.
- [departure] crates/xtask/src/rust_source/tests.rs:345 - std_paths_find_roots_after_any_marker_inside_a_macro	fn	9827..12500 | A table of 24 planted lines (rust_source/tests.rs:348-371) that expects 24 paths (rust_source/tests.rs:376-399): a root in a macro's input or in the rules of a macro_rules definition counts after any marker, after `.` and `::`, behind another path or import, and in an import that lists nothing, while line 1 and the lines 15, 18 and 19 outside a macro give nothing. The siblings std_paths_find_absolute_roots_after_operators_and_where (rust_source/tests.rs:267) and std_paths_find_absolute_roots_after_higher_ranked_binders (rust_source/tests.rs:287) have no macro, std_paths_find_expression_paths_and_ignore_other_crates (rust_source/tests.rs:248) expects nothing for the same local names outside one, and std_paths_see_through_raw_identifiers_and_list_a_bare_std (rust_source/tests.rs:405) is about raw names.
- [reuses] crates/xtask/src/seams.rs:1436 - inside_macro	fn	55298..55772 | Calls rust_source::opens_macro (crates/xtask/src/rust_source.rs:1193) at seams.rs:1444 in place of its inline bang-after-a-name test, keeping its walk from `from` to `at` that uses closing (seams.rs:1445) to return true when a macro encloses `at` (seams.rs:1447-1449) and skip past a non-enclosing macro's closer to `close + 1` (seams.rs:1450-1451). No report candidates.
