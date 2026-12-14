<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #380, #387 and #388, sharing helpers in xtask

Group 3. Class I. Branch `group3-380-387-388`. The code review covered
`b0ef67c1..b19fb485` on 2026-12-14 UTC. Short source paths below start at
`crates/xtask/src/`.

## What the change does

INSPECTED the 21 Rust paths in the reviewed range.

- **#380.** Six self-tests and `repository::with_scratch` use
  `fixture::with_fresh_dir`. It removes any old tree, calls the original
  callback with the absent path and attempts cleanup after either callback
  result. A cleanup error takes precedence. Otherwise the callback's value
  or error passes through.
- **#387.** `rust_source::line` supplies the recorded line for a token and
  returns zero for an absent index. OS and seams readers share the lookup.
  The readers still choose their own indices, including after the seams
  filter removes test items.
- **#388.** The ABI and OS self-test modules import their respective
  parent's private `CHECK`. Each command has one name for diagnostics and
  its main scratch fixture. The OS target cases use their own fixture name.

## Seats and departures

INSPECTED the implementation trailers and review results. Codex (`codex`,
`gpt-6.2-sol`, Codex CLI) wrote the implementation. The served model differs
from the workflow's default implementation pin. The served effort and quota
headroom are unrecorded.

| Seat at `b0ef67c1..b19fb485` | Agent, served model and effort | Result |
|---|---|---|
| First code review and consistency verdicts | `gemini`, `gemini-4-neon-high`, high | PASS, no code findings, 31 labels (uncalibrated on IronAFS) |
| Second-family check, first dispatch | `deepseek`, `deepseek-flash`, default, off-peak | Reached its turn cap |
| Second-family check, same session resumed | `deepseek`, `deepseek-flash`, default, off-peak | PASS with two record findings, all 31 labels upheld (uncalibrated on IronAFS) |

Both review families were independent of the author. Gemini took the first
review in place of GLM at the high consistency pass pin, above the usual
medium for class I code. Gemini reported executing checks in a review checkout,
a departure from the inline-only procedure in [workflow §2](../workflow.md#model-routing).
DeepSeek reached its verdict after resuming the same session at the same pin.
Neither review reports quota headroom.

## Implementation and code review

EXECUTED by the implementer on macOS arm64 on 2026-12-14 UTC.
`cargo xtask reuse-report --worktree HEAD` returned no rows on the clean
implementation base and was rerun before each of the three commits with
the corresponding change isolated. The whole-change reports used
`cargo xtask reuse-report eabcb08b..HEAD` and
`cargo xtask reuse-report --worktree eabcb08b` at `181eea2e`.

| Issue | Implementation parent | Implementation commit | Rebased commit | Added / changed / removed | Strong matches | Caller hints |
|---|---|---|---|---:|---:|---:|
| #380 | `eabcb08b` | `cb81b52e` | `ed76afe4` | 6 / 7 / 0 | 6 | 3,895 |
| #387 | `cb81b52e` | `64cb6f46` | `bce82c5b` | 10 / 3 / 2 | 0 | 450 |
| #388 | `64cb6f46` | `181eea2e` | `b19fb485` | 0 / 0 / 2 | 0 | 0 |

INSPECTED the rebase from `181eea2e` onto `b0ef67c1`. The range diff
shows the same three changes. The #380 hunk in `deps/self_test.rs` has new
context from #400's reporter immediately after the wrapper. Gemini read
the rebased diff at base `b0ef67c152772909fd8e67bee471d72080aed43c`, head
`b19fb485c936de1f793ccc3bffe0db029d7722a0` and tree
`66156e2f52086aa9b9bd8313a05ec1b39adec585`. DeepSeek checked the same
range. The findings below affect only this record.

Gemini reported passing the range report, formatting, Clippy, xtask unit
tests, workspace doc-tests and the host-runnable dependency, grants, fuzz
deny and fuzz manifest self-tests, length, seams and reuse checks. The paired
binary comparisons, scratch mutations, cross-target pure and OS self-tests,
native Linux ABI runs and hosted CI were outside that review execution.

### #380 fixture lifecycle

EXECUTED the caller inventory on the implementation base and candidate.

```sh
git grep -nE 'with_fresh_dir|fresh_dir\(|remove_dir\(' -- crates/xtask/src
```

INSPECTED one helper and seven delegations. The five edited `run` wrappers
each had 778 advisory hints. Each audit resolved one owning command caller,
one advisory without a reference and 776 other bindings or occurrences.
The six strong matches pair the dependency, grants and fuzz-manifest
wrappers in both directions. Each wrapper now reaches the shared lifecycle.

| Caller | Expected and observed behaviour |
|---|---|
| `deps::run` → `deps::self_test::run` | Same Cargo target directory and writer reach `run_in`. The clean, planted and empty workspace output matched. A forced unclassified-crate expectation failure kept its finding and exit 1. |
| `grants::run` → `grants::self_test::run` | Same target directory and writer reach the guard fixtures. Both clean fixtures and the empty workspace still pass. A forced guarded-name expectation failure kept its finding and exit 1. |
| `pure::run` → `pure::self_test::run` | Same target directory, toolchain, target slice and writer reach `run_in`. The report matched except for the pre-existing Cargo emission-order variance below. |
| `fuzz_deny::run` → `fuzz_deny::self_test::run` | Same root, target directory and writer reach `run_in`. The clean policy and planted-case report matched. |
| `fuzz::manifest::run` → `fuzz::manifest::self_test::run` | Same target directory and writer reach `run_cases`. The clean registry and planted-case report matched. |
| `os::self_test::run` → `outside_cases` | `outside_in` receives the same fixture path and returns its count to the parent. The full report matched, with three accepted forms and 204 planted cases. |
| `length::run` and the worktree arm of `reuse_report::run` → `repository::with_scratch` | The callback still receives the canonical Git root and executable-relative scratch path. On a shared staged tree both streams matched byte for byte, including the added Rust definition and length report of 463 Rust files. |
| Range and requirement arms of `reuse_report::run` → `repository::with_scratch` | Same revision arguments and scratch location reach the callbacks. The historical range `8d2ca9a7..1c322414`, empty requirement, historical ancestry refusal and missing-record refusal matched in full. |

EXECUTED the two fixture tests individually with nextest. They covered a
stale tree, an absent path at callback entry, a callback writing a child,
`Ok(7)`, exact case error fields and success without a write. A regular file
established the native `NotADirectory` error. The preparation case called
the callback zero times. Both cleanup-failure cases called it once and
retained the blocking file for inspection. A scratch early return left the
tree behind and a separate mutation preferring the case error returned the
wrong error. Both compiled, failed at the expected assertions and passed
again after restoration.

EXECUTED the base, #380 and final implementation binaries against fixed
inputs, replacing only the invocation PID in fixture paths. Both streams
matched for the dependency, grants, fuzz-deny, fuzz-manifest and OS
self-tests. The two forced failure pairs also matched. The strict
`check-pure --self-test` comparison differed in the dependency-info
removal case, including between two runs of the unchanged base.
`pure/self_test.rs::remove_first_dep_info` selects the first matching
artifact Cargo emits. Every run exited zero and all other lines matched.
The criterion that allows only a PID difference remains unmet for this
case. The [group 2 review](2026-12-14-group2-check-sharing.md#385-acceptance-criterion-defect-on-line-53)
documents the same ordering dependency.

### #387 token source locations

EXECUTED the line and reader inventory on the implementation base and candidate.

```sh
git grep -nE '(^|[^[:alnum:]_])line[[:space:]]*[(,};]|[.]line\b|\bline as |at_line|map_or\([01],|unwrap_or\(0\)|rust_source::|read_unsafe|grammar::|allowlist::|starts_item|without_test_items' -- crates/xtask/src
```

INSPECTED 44 direct lookups and 18 calls through `Walk::line`. All kept
the original slice and index. `starts_item` and `without_test_items` have
no diff. The #221 record and the seams specification describe the filter
behaviour tracked by #347.

| Callers | Expected and observed behaviour |
|---|---|
| `seams::check` and its helpers, 20 sites | Fourteen paired fixtures preserved complete ordered findings and rendered diagnostics. Witnesses covered a path attribute at 2, a retained include at 4, home imports and shadowing, a forbidden seam, a provided method, two distinct parameter refusals, missing `from`, constructor and allowance findings, sampling calls and misplaced bindings and uses. The closure and nested function produced distinct `Hides` findings at 5 and 6. |
| `seams::census`, 18 sites | Twelve paired fixtures preserved ordered rows and full refusals. Witnesses covered function and block scopes, a gated initializer, macro shadowing and expansion, inline and external module redirection and errors, import forms, declarations, implementation headers and unresolved attributes. `Clock` and `Double` stayed at 1 and 3, the local block and implementation at 1 and 4, and the unresolved `make!` row at 18. |
| `os::grammar::items`, `item` and `Walk::line`, four direct sites | Four paired fixtures preserved the complete parse and walk results. The trailing attribute stayed at 1, the bare `fn` and the keyword after visibility at 3, and the shadowing problem and imported pattern reference at 5 and 6. All 18 walker uses still take positions from `self.tokens`. |
| `os::scan::scan` → `read_unsafe` | The same unsafe index supplies the two site lines, 7 and 17, and the full `TWO_NAMES` problem at 17. |
| `os::allowlist::guard` and recursive `read` | The initial and recursive reads keep their original offsets. The full errors for the unknown nested predicate and the key without a string stayed on lines 3 and 4. |

EXECUTED scratch changes to return an index-based hit, return one on a
miss, use the attribute index for the bare `fn`, use index zero for a
nested predicate, and shift only the retained include line. Each failed its
position assertion. The two filter tests passed during the include plant.
Adding 1000 only to successful lookups moved the predicted findings and
rows, including `Clock` to 1001, `Double` to 1003, the block and its
implementation to 1001 and 1004, and `make!` to 1018. The independent
`orphan.rs:1` fallback stayed at 1. Restoring either inline lookup alone
left that reader's fields unshifted and failed the offset comparison.

Both binaries also produced identical `check-seams` output on the
candidate tree. Its new imports named `line` trigger the census's existing
possible `line!` shadowing notes. The same input gave those notes on both
binaries.

### #388 command names

INSPECTED the ABI `stage_of`, `failure` and `qualified::exact` bindings,
the OS direct diagnostic calls and the `clauses` and `forms` adapters,
including `caught_as_planted`, `check_guard_span` and `crate_attribute_case`.
The ABI directory already used the parent name. The OS outside-case
directory now gets the same `check-os` name through the parent import.
The active Rust count drops from 17 `CHECK` declarations to 15.

The issue's 44-call count describes `99ed5cfc`. `1c322414` had already
moved some callers to `Error::self_test_findings` at the implementation
base. The source audit followed the 43 direct `Error::self_test` calls
(ABI 2, OS 16, clauses 24, forms 1) and the 28 findings calls (OS 17,
clauses 10, forms 1). Both routes preserve the command name. The tests
followed the current adapters and checked the full output.

EXECUTED six failure plants on both implementations. They covered the
ABI unterminated string and GNU proof mismatch, and the OS glob refusal,
clauses expectation and ordered clauses and forms findings. Each unmarked
pair exited 1 with full matching streams after PID substitution. Marking
the parent alone changed the candidate diagnostic prefix. Restoring the
child copy restored the original prefix. Both ordered-finding controls
kept `roles.rs:22: alpha` before `roles.rs:11: beta`, each once.
Changing either parent's name left the other command's report identical.

All ten directory controls exited zero and found the expected path absent
after cleanup. The ABI directory followed the parent marker on both
revisions. The OS outside-case directory followed it on the candidate.
The clean `check-abi --self-test` passed with matching streams, including
the synthetic GNU and musl probes. Normal `check-abi` returned the same
host refusal on both. A native Linux comparison remains MISSING.

### Workspace checks

EXECUTED by the implementer at `181eea2e` on macOS arm64 on 2026-12-14 UTC
with the pinned Rust 1.100.0 toolchain.

| Command | Result |
|---|---|
| `cargo fmt --all --check` and `cargo clippy --all-targets --workspace` | Exit 0, zero Clippy warnings. |
| `cargo nextest run --workspace --retries 0 --no-tests fail` | Exit 0, 2,255 passed and one skipped. Nextest marked one slow and two leaky passes. |
| `cargo test --doc --workspace` | Exit 0, 80 passed. |
| `cargo xtask check` | First run exited 100 when the existing reuse verdict fixture timed out while scratch jobs were running. An offline retry reached the advisory database lock. A retry using a writable copy of the cached advisories and offline cargo-deny exited 0. The aggregate reported the expected native ABI skip. |

EXECUTED at rebased `b19fb485` on 2026-12-14. Formatting, workspace
Clippy with warnings denied, nextest and doc-tests passed. `cargo xtask
check` exited 1 once at `lint-workflows` with `unexpected output from
actionlint`. Three reruns passed through cargo-deny. The range contains
no workflow or workflow-lint changes. Hosted CI remains MISSING.

## Consistency pass

Commit: b19fb485c936de1f793ccc3bffe0db029d7722a0

EXECUTED `cargo --locked xtask reuse-report b0ef67c1..b19fb485` during
record preparation. The implementer's report uses the pre-rebase IDs
`eabcb08b..181eea2e`. The rebased report covers 16 additions and 10
changed definitions, four removals and one manual path. With floor 40
and cap 5, it displayed 68 candidates, six at or above 100, with a
maximum of 140. Five ranked rows had no displayed candidate. The verdict
list has 16 reuses, one extension, six new definitions and three departures.

Gemini (`gemini-4-neon-high`, high) reported running the full range
report and wrote the labels below. It compared the leading candidates,
nearby tests and existing helpers named in the reasons, including the
rows without hits. DeepSeek (`deepseek-flash`, default) checked every
label against the rebased diff and code, inspecting the named candidates,
including the no-hit neighbours and additional fixture lifecycle callers.
It could not run Cargo. Scores and cuts came from the supplied reports.
The review results establish comparison of the named candidates. They
leave independent inspection of all 68 displayed candidates unconfirmed.

**Medium, fixed in this record** (`origin: pre-existing`,
`kind: consistency between parts`). DeepSeek found that the original
`with_fresh_dir` reason omitted six callers with the same lifecycle and
the nearby OS `Planting` case. INSPECTED the pinned bodies, the four
early-return paths and census's reversed precedence against #380's
Contracts. #380 prescribes seven callers and gives a reason for each
exclusion. The verdict reason and the table below account for them.

**Low, fixed in this record** (`origin: pre-existing`,
`kind: consistency between parts`). DeepSeek found four removed
definitions and a manual import-only path among the verdict entries.
INSPECTED those rows in the pinned diff and `reuse_report/require/rows.rs`
and `reuse_report/require.rs`. The requirement collects only added and
changed definitions and refuses unexpected identities. The five rows
are accounted for in the manual comparisons below. The accepted
labels for the 26 ranked definitions are Gemini's.

### Manual comparisons and departures

| #380 excluded site | Checked against the issue's scope |
|---|---|
| `workflows/lint.rs:32`, `run` | The `actionlint.yaml` write can return before lint or cleanup. |
| `bans.rs:1186`, `lint` | Template refusal or failed isolated-build setup can return before cleanup. |
| `bans.rs:1469`, `run` | The environment check or snapshot step can return before cleanup. Tree findings are merged after cleanup. |
| `abi.rs:1859`, `run` | The host target lookup can fail before cleanup. |
| `fuzz.rs:618`, replay in `run` | Has separate target and registry inputs and needs nightly and cargo-fuzz to verify replay. |
| `wipe.rs:390`, `run` | Passes tools, release profile and harness source to `check_targets`. #380 keeps it out alongside the wipe self-test. |
| `wipe/self_test.rs:104`, `run` | Chains the harness cases, binary fixtures and report before cleanup. Its verification stays paired with normal wipe. |
| `bans/self_test.rs:318`, `run` | Has its own manifest, lint and toolchain inputs and the time-crate pair. #380 excludes this self-test. |
| `os/self_test.rs:1087`, `target_cases` | Owns the `check-os-targets` scratch path in `Planting` for two checks. |
| `fuzz/self_test.rs:330`, `run` | Checks the planted repository's result after cleanup, then reads the manifest and checks tracked seeds. |
| `reuse_report/self_test.rs:527`, `run` | Checks the fixture and requirement result after cleanup, then runs the historical checks. |
| `seams/census/self_test.rs:28`, `run` | Attempts cleanup but returns the case error first when both steps fail. |
| `fixture.rs:424`, `test_dir` | The test-only primitive creates the directory eagerly so tests own their fixture roots. |

INSPECTED all five non-verdict rows. The removed `os/grammar.rs:475` and
`seams.rs:551` lookups have the same body as `rust_source::line`.
Grammar's four direct sites and all 18 walker sites retain their
arguments. The 20 seams sites do likewise. The manual `seams/census.rs`
row changes only the import source and preserves the 18 expressions.
The removed `abi/self_test.rs:63` and `os/self_test.rs:39` constants
had the same values as the private parents now imported. Their diagnostic
and scratch callers are accounted for in the #388 audit above.

For #387, `reuse_report/items.rs` retains its one-based fallback and
`pure.rs` omits missing tokens. `os.rs` reports a file, line and column.
Grammar's imports and name map carry their own positions. `bans/canary.rs`
counts generated lines and `cell/definition.rs` parses lines. Readers
holding a token can read its field directly. The tests derive fixture
paths and expected positions independently and spell full diagnostics so
an incorrect production value still fails the assertion.

For #388, the deps, grants and pure children have no parent `CHECK` to
import. Fuzz replay and manifest, and workflow inspection and lint, name
distinct commands. `args` parser cases and the gap diagnostic test use
independent literals to test routing and rendering. CLI usage, generated C
comments, build paths, `check-os-targets`, progress reports and the ABI and
OS I/O operation strings each name their own context. The historical and
workflow fixtures carry fixed inputs.

### Candidate cuts

| Cut per definition | Definitions |
|---:|---|
| 1 | `outside_cases`, `rust_source::line` |
| 11 | Fixture test's local `CASE` |
| 42 | `os::allowlist::read` |
| 53 | `fuzz_deny::self_test::run`, `pure::self_test::run` |
| 67 | `deps::self_test::run`, `grants::self_test::run`, `fuzz::manifest::self_test::run` |

### Verdicts

- [reuses] crates/xtask/src/deps/self_test.rs:1975 - run	fn	73769..73929 | Compared against crates/xtask/src/grants/self_test.rs:295 - run (140) and crates/xtask/src/fuzz/manifest/self_test.rs:814 - run (101). Delegates fixture setup and cleanup to crates/xtask/src/fixture.rs:404 - with_fresh_dir while retaining CHECK and run_in(dir, output). (Line shifted from 1972 to 1975 on rebase.)
- [reuses] crates/xtask/src/fixture.rs:404 - with_fresh_dir	fn	14723..14977 | Composes fixture.rs:393 fresh_dir (44) and fixture.rs:459 remove_dir for the seven selected callbacks, with cleanup-error precedence. #380 excludes workflows/lint.rs, both bans.rs sites and abi.rs for early returns, and seams/census/self_test.rs for case-error precedence. It keeps replay in fuzz.rs with its separate nightly and cargo-fuzz verification, wipe.rs and wipe/self_test.rs together for tools, release profile and harness or binary checks, and bans/self_test.rs with its manifest, lint, toolchain and time-crate inputs. os/self_test.rs target_cases retains Planting across two checks. fuzz/self_test.rs and reuse_report/self_test.rs continue after cleanup with seed and historical checks respectively. The table above gives each comparison.
- [new] crates/xtask/src/fixture/tests.rs:13 - FIXTURE_CHECK	const	296..340 | No ranked candidate. Compared against crates/xtask/src/fixture.rs:424 - test_dir and the two new tests in crates/xtask/src/fixture/tests.rs. Shared synthetic check name used under distinct test roots.
- [reuses] crates/xtask/src/fixture/tests.rs:16 - fresh_fixture_cleans_up_before_and_after_the_callback	fn	342..2264 | Compared against crates/xtask/src/fixture/tests.rs:71 - fresh_fixture_removal_errors_take_precedence (50) and crates/xtask/src/fixture.rs:393 - fresh_dir (45). Reuses test_dir, write_file, remove_dir, Error::self_test, and FIXTURE_CHECK to verify stale cleanup, absent-path callback, result/error passthrough, and no-write success while deriving the expected path independently per #380.
- [new] crates/xtask/src/fixture/tests.rs:17 fresh_fixture_cleans_up_before_and_after_the_callback CASE	const	415..451 | Compared against crates/xtask/src/abi/self_test.rs:426 missing_fact_case CASE (40). Matches only on the local constant name and &str type, and provides an independent planted case label for the with_fresh_dir test.
- [reuses] crates/xtask/src/fixture/tests.rs:71 - fresh_fixture_removal_errors_take_precedence	fn	2266..4223 | Compared against crates/xtask/src/fixture/tests.rs:16 - fresh_fixture_cleans_up_before_and_after_the_callback (50) and crates/xtask/src/fixture.rs:393 - fresh_dir (43). Reuses test_dir, write_file, remove_dir, Error::self_test, and FIXTURE_CHECK to test preparation and cleanup Error::PathIo precedence using an OS-measured control file error kind.
- [new] crates/xtask/src/fixture/tests.rs:81 fresh_fixture_removal_errors_take_precedence assert_removal_error	closure	2721..3163 | No ranked candidate. Compared against existing Error::PathIo assertions in crates/xtask/src/fixture/tests.rs (for build_dir_of). Local closure reused across all three removal-error checks in this test to verify operation, path, control error kind, and preserved blocking file.
- [reuses] crates/xtask/src/fuzz/manifest/self_test.rs:814 - run	fn	28347..28512 | Compared against crates/xtask/src/deps/self_test.rs:1975 - run (101) and crates/xtask/src/grants/self_test.rs:295 - run (101). Delegates fixture lifecycle to crates/xtask/src/fixture.rs:404 - with_fresh_dir while keeping CHECK and run_cases(root, output).
- [reuses] crates/xtask/src/fuzz_deny/self_test.rs:116 - run	fn	3830..4009 | Compared against crates/xtask/src/deps/self_test.rs:1975 - run (82) and crates/xtask/src/fuzz_deny/self_test.rs:120 - run_in (66). Delegates fixture lifecycle to crates/xtask/src/fixture.rs:404 - with_fresh_dir while forwarding root, dir, and output to run_in.
- [reuses] crates/xtask/src/grants/self_test.rs:295 - run	fn	10347..10507 | Compared against crates/xtask/src/deps/self_test.rs:1975 - run (140) and crates/xtask/src/fuzz/manifest/self_test.rs:814 - run (101). Delegates fixture lifecycle to crates/xtask/src/fixture.rs:404 - with_fresh_dir while keeping CHECK and run_in(dir, output).
- [reuses] crates/xtask/src/os/allowlist.rs:243 - read	fn	9409..10861 | Compared against crates/xtask/src/abi.rs:572 - read_struct (66) and crates/xtask/src/os/scan.rs:687 - read_unsafe (66). Replaces its inline token line lookup with crates/xtask/src/rust_source.rs:812 - line(tokens, at) at the same index for both guard and recursive read callers.
- [departure] crates/xtask/src/os/allowlist/tests.rs:72 - guard_reports_the_nested_predicate_line	fn	2656..3202 | Compared against crates/xtask/src/os/allowlist/tests.rs:46 - guard_refuses_a_root_with_no_allowlist_or_an_unknown_predicate (49). Reuses tokens_with_strings and guard while deliberately spelling independent multiline fixtures and full expected error strings (lines 3 and 4) so production changes cannot silently update test expectations.
- [new] crates/xtask/src/os/grammar/tests.rs:534 - items_report_the_line_where_reading_stops	fn	18322..18758 | Compared against crates/xtask/src/os/grammar/tests.rs:549 - items_record_the_keyword_line_after_visibility (57) and crates/xtask/src/os/grammar/tests.rs:526 - an_extern_item_s_diagnostic_carries_its_line. This unit test covers both unreadable line sites in os/grammar.rs (trailing attribute at line 1 and bare fn at line 3 after attribute on line 1).
- [new] crates/xtask/src/os/grammar/tests.rs:549 - items_record_the_keyword_line_after_visibility	fn	18760..19484 | Compared against crates/xtask/src/os/grammar/tests.rs:534 - items_report_the_line_where_reading_stops (57). This unit test verifies full Parsed Item output when visibility is on line 1 and the fn keyword is on line 3 (os/grammar.rs:543).
- [reuses] crates/xtask/src/os/grammar/tests.rs:574 - walk_records_lines_for_shadowing_and_imported_patterns	fn	19486..19892 | No ranked candidate. Compared against crates/xtask/src/os/grammar/tests.rs neighbours (names_are_neither_reserved_nor_shadowed, patterns_are_read_by_the_closed_grammar) and reuses existing test helpers lined and refs to verify Walk::line problem (line 5) and NameRef (line 6) locations.
- [reuses] crates/xtask/src/os/scan.rs:687 - read_unsafe	fn	26870..30148 | Compared against crates/xtask/src/os/allowlist.rs:243 - read (66) and crates/xtask/src/seams.rs:547 - kind (41). Replaces its inline token line lookup with crates/xtask/src/rust_source.rs:812 - line(tokens, index) for its single caller scan, preserving Site.line and Problem.line.
- [extends] crates/xtask/src/os/scan/tests.rs:180 - scan_records_a_site_with_no_name_and_refuses_two_names	fn	5211..6085 | Extends the existing test (compared against crates/xtask/src/os/scan/tests.rs:56 - scan_reads_a_named_extern_block_and_block_with_their_items_and_operation (54)) on the existing CLOCK two-name plant to assert exact site lines [7, 17] and full Problem { line: 17, what: TWO_NAMES }.
- [reuses] crates/xtask/src/os/self_test.rs:1569 - outside_cases	fn	57594..57716 | Compared against crates/xtask/src/os/self_test.rs:1573 - outside_in (60) and crates/xtask/src/deps/self_test.rs:1975 - run (40). Delegates fixture lifecycle to crates/xtask/src/fixture.rs:404 - with_fresh_dir passing outside_in directly and preserving its Result<usize, Error> return value while leaving Planting/target_cases separate.
- [reuses] crates/xtask/src/pure/self_test.rs:772 - run	fn	29137..29390 | Compared against crates/xtask/src/deps/self_test.rs:1975 - run (74) and crates/xtask/src/pure/self_test.rs:859 - run_in (72). Delegates fixture lifecycle to crates/xtask/src/fixture.rs:404 - with_fresh_dir while capturing toolchain, targets, and output for run_in.
- [reuses] crates/xtask/src/repository.rs:24 - with_scratch	fn	737..1320 | Compared against crates/xtask/src/cell/archive/tests.rs:2412 - scratch_with (43, Unix test-only shell helper creating a 'with space' dir) and crates/xtask/src/workflows/lint.rs:23 - run (40, excluded early-return path). Keeps git root canonicalization and current_exe lookup here and delegates scratch lifecycle to crates/xtask/src/fixture.rs:404 - with_fresh_dir for all four callers in length.rs and reuse_report.rs.
- [reuses] crates/xtask/src/rust_source.rs:812 - line	fn	28426..28535 | Compared against crates/xtask/src/abi.rs:504 - skip_visibility (52), crates/xtask/src/os/scan.rs:791 - statement_start (52), crates/xtask/src/bans/canary.rs:86 - line (40), crates/xtask/src/cell/definition.rs:393 - line (40), and crates/xtask/src/os/grammar.rs:1494 - Walk::line (40). Consolidates the identical token-line lookup from os/grammar.rs, seams.rs, os/scan.rs, and os/allowlist.rs beside rust_source::ident while leaving distinct line functions separate.
- [new] crates/xtask/src/rust_source/tests.rs:12 - SEPARATED_TOKENS	const	416..478 | No ranked candidate. Compared against crates/xtask/src/rust_source/tests.rs multiline lexer test tokens_count_lines_through_multi_line_comments_and_strings. Shared fixture placing three tokens on lines 1, 4, and 7 for both new line tests.
- [reuses] crates/xtask/src/rust_source/tests.rs:15 - line_keeps_source_locations_after_slicing	fn	480..695 | Compared against crates/xtask/src/rust_source/tests.rs:22 - line_returns_zero_for_absent_tokens (46). Reuses tokens and SEPARATED_TOKENS to assert original lines [1, 4, 7] and line(&lexed[1..], 0) == 4.
- [reuses] crates/xtask/src/rust_source/tests.rs:22 - line_returns_zero_for_absent_tokens	fn	697..924 | Compared against crates/xtask/src/rust_source/tests.rs:15 - line_keeps_source_locations_after_slicing (46). Reuses tokens and SEPARATED_TOKENS to verify absent-token indices (&[], lexed.len(), usize::MAX) return 0.
- [departure] crates/xtask/src/seams/tests.rs:490 - seams_check_keeps_the_include_line_after_a_test_item	fn	14946..15531 | No ranked candidate. Compared against crates/xtask/src/seams/tests.rs:480 - seams_check_refuses_an_include_macro. Reuses core_file and check while deliberately spelling an independent fixture and full expected diagnostic string at line 4 to prove retained-line fidelity after cfg(test) removal.
- [departure] crates/xtask/src/seams/tests.rs:507 - deadline_check_locates_a_closure_and_nested_function	fn	15533..16195 | Compared against crates/xtask/src/seams/tests.rs:1812 - deadline_check_fails_a_sampling_function_whose_parameters_do_not_close (56) and crates/xtask/src/seams/tests.rs:92 - deadline_check_ignores_cfg_test_items (51). Reuses CONTROL, core_file, and SAMPLING while deliberately spelling independent Violation::Hides reason strings and source lines (5 and 6).

Written by codex:gpt-6.2-sol.
