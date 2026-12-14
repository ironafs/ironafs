<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #378, #385 and #386, sharing code in check-deps and check-pure

Group 2. Class I. Branch `group2-378-385-386`. The reviewed range is
`eabcb08b..b0e40289`. The review and local checks took place on
2026-12-14 UTC. Short source paths below start at `crates/xtask/src/`.

## What the change does

INSPECTED the nine Rust files in the range. Sharing the target list,
path conversion and writer keeps fixes to each rule in one place.

- **#378.** The pure dependency closure and the client source scan
  both accept `lib`, `rlib`, `test`, `bench` and `example`. They now
  read one crate-visible `pure::TARGET_KINDS`. Each check still reports
  its own violation for every other kind, in input order.
- **#385.** Two private helpers and two inline conversions become
  `metadata::Workspace::shown`. All 16 calls strip the workspace root
  by path component for display and keep the original path outside
  it. File reads and I/O errors still use the original path.
- **#386.** Three closures and three inline writes become one private
  `deps::self_test::report`. The five runners pass the same writer to
  all 14 sites. The helper writes a display value and a newline and
  maps a failure to `report check-deps self-test`. The three former
  inline sites use `format_args!`. The ordinary check retains its own
  operation.

## Seats and departures

INSPECTED the branch trailers and review results. Codex (`codex`,
`gpt-6.3-astra`, Codex CLI) wrote the implementation. The class I
implementation pin specifies xhigh by default. The available evidence
does not establish the effort or service tier actually served. Neither
review family wrote the implementation. No dispatch reported quota
headroom.

| Seat at `eabcb08b..b0e40289` | Agent, served model and effort | Result |
|---|---|---|
| First code review and consistency verdicts | `gemini`, `gemini-4-neon-high`, high | PASS, no findings, 22 verdicts (uncalibrated on IronAFS) |
| Second-family check, first dispatch | `deepseek`, `deepseek-flash`, max | Turn cap reached without a verdict |
| Same session resumed at the same pins | `deepseek`, `deepseek-flash`, max | PASS, all 22 labels upheld, one minor on a reason (uncalibrated on IronAFS) |

[Workflow §2](../workflow.md#seats-by-class) lists GLM first for
Codex-written code. Gemini 4 Neon took the first review here at high,
the consistency pass pin, above the usual medium for class I code.
Gemini reported running commands in a read-only checkout, a departure
from the inline-only review in §2.
DeepSeek Flash used max, above the default for consistency verification.
The owner's exception allowed the DeepSeek run during peak hours.
Only the resumed session returned a verdict.

## Implementation and code review

EXECUTED by the implementer on macOS arm64. Before each commit,
`cargo xtask reuse-report --worktree HEAD` exited 0 on the isolated
change. The first parent was the merge base. The cumulative runs used
`cargo xtask reuse-report --worktree eabcb08b`. The counts below are
per commit. A caller hint is a possible reference.

| Issue | Parent | Commit | Added / changed / removed | Strong matches | Caller hints |
|---|---|---|---:|---:|---:|
| #378 | `eabcb08b` | `38799c17` | 4 / 2 / 1 | 0 | 102 |
| #385 | `38799c17` | `6984c9eb` | 3 / 6 / 2 | 3 | 111 |
| #386 | `6984c9eb` | `b0e40289` | 3 / 5 / 3 | 9 | 10 |

EXECUTED during record preparation. Each committed parent-to-child
report reproduced its isolated definition and candidate rows in order.
The two edits to `deps::pure_source::scan` account for the difference
between 23 isolated additions or changes and 22 in the full range.

INSPECTED Gemini's code review. It confirmed both target consumers,
all 16 display calls, the two `NotNoStd` branches, the 14 writes and
the unchanged error and cleanup paths. Gemini reported exit 0 for the
range report, xtask nextest suite, workspace Clippy with warnings denied,
doc-tests, formatting, both dependency commands and ordinary
`check-pure`. Its line 53 ruling was by inspection. Its run excluded
the pure self-test, paired binaries, scratch mutations, tests outside
xtask in nextest, the aggregate, other platform builds and hosted CI.

The target base `eabcb08b55899977ed9f8f7860b29a0d1672dbc5` is the
merge base. The three commits lead directly to the reviewed head
`b0e40289` with tree
`6922a3dca9f9b2c131cb1c6a3270e326c168a593`. There was no merge of
`main` and no code fix round. Neither trigger for a separate fresh
whole-change read in [§3 step 8](../workflow.md#3-how-a-change-runs)
applied. The minor correction affects this record alone.

### Target kinds and display paths

EXECUTED by the implementer. The two target tests passed at `38799c17`
and in the combined change. `closure_checks_target_kinds` checked
`Target` on the reachable `ironafs-xdr`. `scan_checks_target_kinds`
checked `ShippedTarget` on `ironafs-client` and the same single scanned
library before and after adding refused kinds. Both accepted all five
allowed kinds, then reported `bin`, `custom-build`, `proc-macro` and
`future-kind` in that order. Admitting `custom-build` lost the second
finding. Dropping `bench` broke the clean assertion. Both tests failed
on each mutation and passed on restoration.

EXECUTED on the combined change. The two metadata tests distinguished
nested paths with equal basenames, root equality, a sibling with a
common prefix, outside paths and non-UTF-8 Unix components on both
sides of the root. Returning only a basename or an empty fallback
failed the corresponding assertion.

Seven temporary Unix probes passed at the base and head. All 20 traces
matched after replacing only the fixture PIDs. Marking the method's
result at the head placed one marker at every expected display position.
Bypassing either `NotNoStd` call separately failed its own assertion.
A shortened read path lost a readable manifest. Shortening only the
scan list failed the clean dependency self-test despite zero findings.
A missing manifest and three denied reads preserved the operation,
full path and error kind. Substituting a shortened error path failed
each path comparison. The restored probes passed.

### Dependency self-test output and failure handling

EXECUTED at `b0e40289`. The byte-vector test checked two consecutive
lines including their final newlines. The bounded slice took all four
bytes of `case` and failed only on the newline with `WriteZero`.
Removing the newline or using the ordinary check's operation failed
the respective test. Both passed after restoration.

EXECUTED with temporary fixtures at the base and head. The table shows
the expected and observed output in execution order. A marker on the
shared helper reached each of the 161 lines exactly once. At each
site a separate writer refused the newline on the first line shown.

| Caller and source lines in `deps/self_test.rs` | Output lines | Expected and observed |
|---|---:|---|
| `run_in` 1994, 2005, 2022 | 1, 2–136, 137–139 | Clean fixture with two sources, 135 planted cases with first findings and three controls |
| `run_named` 2127 and `run_inactive` 2175 | 140–145, 146–148 | Six namesake cases and three inactive declarations with their first findings |
| `run_own_fixtures` 2227, 2250, 2290 | 149, 150, 151 | Dependency table, escaped key and outside dependency |
| `run_xdr_fixtures` 2322, 2380 | 152, 153–157 | Development-only control and five full XDR diagnostics |
| `run_in` 2045, 2060, 2076, 2077 | 158, 159, 160, 161 | Missing member, three absent crates, empty workspace and summary of five controls and 154 planted cases |

All 28 failures left the exact prefix, made no later write, returned
`Error::Io` with the self-test operation and `WriteZero`, gave status 1
and cleaned up. `self_test::run` still saves the result of `run_in`,
removes the fixture and then returns that result if cleanup succeeds.
Ignoring the inactive write allowed 46 more writes. Ignoring the
summary failure returned success. Both mutations failed the probe.
Bypassing the reporter in `run_named` lost just the six expected markers.
Omitting the XDR message changed only lines 153–157 even though the
command still reported success.

### #385 acceptance-criterion defect on line 53

**One defect in the brief** (`origin: pre-existing`, `kind: contract`).
The brief required identical output after replacing only the fixture
process ID. The strict comparison **failed** for `check-pure --self-test`
even between two runs of the unchanged base. Both reviewers endorsed
the substitute comparison below. The change leaves target selection alone.

EXECUTED by the implementer with separate binaries built at `eabcb08b`
and `b0e40289`, run from the same checkout with the same toolchain.
Every command exited 0 with empty stderr. The comparison script exited
1. Only the literal fixture directory component containing the PID
was normalised.

| Command | Strict comparison of stdout |
|---|---|
| `check-deps` | Identical, 286 bytes, no replacements |
| `check-deps --self-test` | Identical, 161 lines, three PID replacements per stream |
| `check-pure` | Identical, 3,113 bytes, no replacements |
| `check-pure --self-test` | One PID replacement per stream, line 53 alone differed |

EXECUTED the substitute comparison on the five captured streams
during record preparation.
Each pure self-test run had 57 lines. Lines 1–52 and
54–57 matched byte for byte, including line endings. On line 53 the
missing dependency-info diagnostic retained the same text, crate
(`ironafs-xdr`), profile (`dev`) and path structure. Both target
occurrences agreed and belonged to the six in `rust-toolchain.toml`.
Only the selected target and Cargo artifact hash varied after the PID
replacement. The comparison checked the complete line with just those
fields allowed to vary.

| Pair | First target | Second target |
|---|---|---|
| Base and head | `aarch64-unknown-linux-gnu` | `aarch64-apple-darwin` |
| Base and repeated base | `aarch64-unknown-linux-gnu` | `aarch64-pc-windows-msvc` |
| Base and head with `CARGO_BUILD_JOBS=1` | `x86_64-apple-darwin` | `aarch64-apple-darwin` |

INSPECTED both rulings against `pure/self_test.rs:829–853`,
`pure.rs:1121–1170` and `pure/matrix.rs:70–76`. The fifth control
follows one clean header, six report lines, 41 cases and four earlier
controls. `pure::compile` appends artifacts in Cargo's emission order.
`remove_first_dep_info` selects the first reported XDR library across
targets. `Gap::NothingRead` renders the triple and dependency-info
path directly. This path never goes through `Workspace::shown`.

- **Gemini** ruled the implementation correct. Parallel builds can
  change which target arrives first. The scratch sysroot passed in
  the compiler flags contains the PID, so the artifact hash can also
  vary. Gemini called for strict comparison elsewhere and a check of
  the diagnostic format and both target occurrences here. It left
  deterministic selection to a separate change if wanted.
- **DeepSeek** independently traced the control and agreed the
  criterion was defective. Neither the control nor artifact collection
  changed, and the replacement display method preserves the old rule.
  It accepted strict comparison on every other line. It relied on the
  quoted criterion and the reported variation, without running the
  binaries.

The [earlier finding-lines review](2026-12-13-383-384-finding-lines.md#limits-of-the-paired-runs)
records the same limitation. The paired runs above establish it again
for this base.

### Workspace checks

EXECUTED by the implementer on macOS arm64 with Rust and Cargo 1.100.0
at `b0e40289` or its identical pre-commit contents.

| Command | Result |
|---|---|
| `cargo fmt --all --check` and `cargo clippy --all-targets --workspace` | Exit 0. Clippy also exited 0 without warnings with `--target` for `x86_64-unknown-linux-gnu`, `aarch64-apple-darwin` and `x86_64-pc-windows-msvc`. |
| `cargo nextest run --workspace --retries 0 --no-tests fail` | Exit 0, 2,251 passed. The sole ignored subprocess fixture ran through its passing supervisor test. All 15 required xtask selections also passed individually. |
| `cargo test --doc --workspace` | Exit 0, 80 passed. |
| `cargo xtask check-deps` and its `--self-test` | Both exited 0. The workspace had 15 crates and no client library. The self-test checked five controls and 154 planted cases. |
| `cargo xtask check-pure` and its `--self-test` | Both exited 0. Eight crates across six targets and two profiles gave 96 triples. The self-test caught 42 planted cases and five matrix controls. |
| `cargo xtask check` | Exit 1 at the advisory database lock in a read-only location. The offline rerun exited 0 and matched the standalone test identities. |

The rerun used a writable copy of the cached advisories and a temporary
launcher passing `--offline` to cargo-deny. The direct and forwarded
checks agreed, including 11 unused licence allowance warnings. The
aggregate skipped `check-abi` because the platform had no applicable
foreign item. The separate xtask documentation build was clean. The
workspace documentation build reported five private-link warnings in
unchanged `ironafs-fuse`.

INSPECTED the unchanged [CI workflow](../../.github/workflows/ci.yml).
It runs both commands and their self-tests, workspace tests, doc-tests
and the same-repository PR check with `reuse-report --require`.
MISSING at this pin are hosted CI results and a squash revision.

## Consistency pass

Commit: b0e40289af28755698e02e403f4923a2119c8370

EXECUTED `cargo xtask reuse-report eabcb08b..HEAD` at this commit.
The result matched the implementer's range output byte for byte.
All nine paths are covered. At floor 40 and cap 5, 10 added and 12
changed definitions had 63 displayed candidates, 12 scoring at
least 100. The maximum was 126. Five definitions had no displayed
candidate. The single list below contains 15 reuses, two extensions,
two new items and three departures.

INSPECTED the two non-author reviews at these pins against that list.
Gemini (`gemini-4-neon-high`, high) ran the full range report and
wrote all 22 verdicts. Its reasons name the leading matches, sibling
checks and manual comparisons, including all five rows without hits.
It agreed with 21 implementer labels. The earlier negative tests used
inline values. There was no shared `REFUSED_TARGETS` to extend, so
Gemini marked that constant `[new]`.

DeepSeek (`deepseek-flash`, max) checked all 22 labels and reasons
against the head code and the named candidates, including the no-hit
rows. It agreed on every label and found no hidden partial copy in
those comparisons. It also checked the per-command reporters in
`pure/self_test.rs`, `wipe/self_test.rs` and `os/self_test.rs`. A
writer parameterised by operation was possible. The local reporter
follows those neighbours and fixes the operation for every caller.

**Minor, fixed in this record** (`origin: pre-existing`,
`kind: consistency between parts`). DeepSeek found that the reason
for `deps/self_test/tests.rs:12` omitted three closer output tests.
INSPECTED all three at the head. `length/tests.rs:111` compares a full
ranked report, `cell/tests.rs:379` compares the emitted pin text and
`seams/tests.rs:165` decodes the output for a substring assertion.
None checks consecutive lines from the dependency self-test writer.
The reason now includes DeepSeek's three comparisons. The label
stands. The report confirms there was no candidate at the floor.

**Coverage limits.** DeepSeek sampled spans and checked positions
and behaviour. It did not regenerate scores or cuts, run tests or
finish an exhaustive search beyond the named sites. The results do
not establish independent inspection of all 63 candidates by both
seats. The local reconciliation checked the complete report and all
22 identities. There was no separate review round for the wording
of the corrected reason.

### Manual comparisons and callers

INSPECTED the six removals. `deps/pure_source.rs:176` at the base
held `SCANNED_TARGETS`. Its consumer now imports `TARGET_KINDS`.
The private `shown` functions at `deps/pure_source.rs:283` and
`pure.rs:731` moved to the workspace method along with the manifest
expressions. The three local `report` closures in `run_in`,
`run_inactive` and `run_own_fixtures` gave way to the private writer.
There were no moved, declaration, context or manual rows.

INSPECTED the imports and test module declarations outside the ranked
rows. Sharing `pure::tests` under `cfg(test)` follows `files.rs:13–14`
and `hooks/tests.rs:12`. The dependency reporter's tests stay private.
No workflow, operational configuration or dependency changed.

The final worktree report gave 121 possible caller sites. The
implementer traced 23 to the edited functions. The other 98 comprised
93 unrelated `scan` references in length, OS and reuse code and five
`run_in` calls local to bans, fuzz deny, grants, pure and wipe.
The new method, reporter and constants also required manual tracing.
The reporter table above covers all five runners.

| Callers | Expected and observed behaviour |
|---|---|
| `static_violations` through `closure_violations`, and `deps::check` through `scan` | Both checks caught their build-script plants. The pure walk kept closure, features and links checks. The real workspace returned an empty client scan and the clean fixture listed exactly `codec.rs` and `lib.rs` under the client source directory. |
| `scan` tests in `deps/pure_source/tests.rs` at 302, 327, 335, 362, 386, 425, 457 and 487 | Gated modules stayed out of the token scan. Target refusals preceded `NoLibrary`. Broken and missing source gave distinct findings. The text pass still covered gated and integration files, followed file links and refused a directory link. |
| `scan` through `check_file` and `text_violations` | The display path reached both the scanned list and the finding. The three calls at 234, 260 and 270 preserved nested names, finding order and full read-error paths. |
| `deps::check` and the two dependency-table test calls, plus `lint_violations` and `edition_violations` through `read_manifest` | The table check used declared metadata even when manifest text differed. The two calls in `deps.rs` at 1092 and 1110 retained the displayed member manifest. Four text/path pairs, both lint findings, the edition finding and absolute `NotFound` errors matched. |
| `pure::run` and `Build::check_with` through `static_violations` and `source_violations` | The configuration finding from pure.rs:795 preceded source and closure checks. The ten source calls retained outside-library, symlink, extern, macro, root, token and decoding diagnostics. Both a parsed root lacking the declaration and an absent root produced `NotNoStd` at the expected path. |

INSPECTED other conversions. `seams::WorkspaceFiles::project_architecture` and
`os::outside_violations` take bare roots. Keeping their signatures
also avoids touching concurrent seams work. `grants::check` and
`seams::unsupported_source` borrow paths. The bans canary uses a
fixture root and `Census::shown` tries the canonical root first.
Member-relative lookups and source filters can reject an unmatched
prefix. None has the same workspace display contract at its call site.

### Candidate cuts

The cap excluded 141 candidates across eight definitions. Every other
definition had zero cut.

| Cut per definition | Definitions |
|---:|---|
| 2 | `scan_checks_target_kinds` |
| 8 | `read_manifest` |
| 18 | `run_named`, `run_own_fixtures` |
| 19 | `deps::self_test::report`, `run_inactive` |
| 28 | `deps::pure_source::scan` |
| 29 | `deps::self_test::run_in` |

### Verdicts

- [reuses] crates/xtask/src/deps.rs:1071 - dependency_table_violations	fn	39727..40814 | Calls Workspace::shown at deps.rs:1092 for metadata::declarations. The two 56-point matches, lint_violations at 935 and edition_violations at 1122, call read_manifest to inspect text. Doing so here would add a disk read.
- [reuses] crates/xtask/src/deps.rs:1106 - read_manifest	fn	40974..41276 | Calls Workspace::shown at deps.rs:1110 after fs::read_to_string. The read and Error::path_io keep the original manifest. Neither fuzz.rs:630 read_registry nor os.rs:1354 read_inventory (both 60) nor pure.rs:732 read returns manifest text paired with a workspace display path.
- [reuses] crates/xtask/src/deps/pure_source.rs:205 - scan	fn	8166..9556 | Uses pure.rs:134 TARGET_KINDS at 213 and Workspace::shown at 234 for both check_file and the scanned list. The scans at os/scan.rs:556 (45) and length.rs:67 (44) consume tokens with a Place and staged Git blobs respectively. Neither selects Cargo members.
- [reuses] crates/xtask/src/deps/pure_source.rs:252 - text_violations	fn	9941..10848 | Calls Workspace::shown at 260 and 270 and shares pure::package_files and pure::file_macro_words with pure.rs:819 source_violations (100). This pass follows file links and checks raw macro names. The pure pass rejects all links and also checks extern, tokens and the crate root. Reads and Error::path_io keep the original file.
- [reuses] crates/xtask/src/deps/pure_source/tests.rs:322 - scan_checks_target_kinds	fn	10375..11244 | Uses pure/tests.rs:509 ALLOWED_TARGETS and :512 REFUSED_TARGETS with the local workspace and member builders to exercise scan on the client. The sibling closure_checks_target_kinds at pure/tests.rs:515 (54) passes the same inputs to the pure closure check on ironafs-xdr.
- [departure] crates/xtask/src/deps/self_test.rs:1983 - report	fn	74040..74209 | One private helper covers all 14 dependency self-test writes. The ABI helper at abi/self_test.rs:955 (126) hard-codes "report check-abi self-test". The local writer guarantees "report check-deps self-test" at every site. The ordinary reporters at pure.rs:1286 and length.rs:132 also own different operations.
- [reuses] crates/xtask/src/deps/self_test.rs:1987 - run_in	fn	74211..77985 | Calls the shared report at 1994, 2005, 2022, 2045, 2060, 2076 and 2077, including the tail result. Compared grants/self_test.rs:302 run_in (120), fuzz/manifest/self_test.rs:821 run_cases (100) and the sibling run_named, run_inactive and run_own_fixtures. Each checks its own fixtures before writing.
- [reuses] crates/xtask/src/deps/self_test.rs:2094 - run_named	fn	78173..79814 | Calls report with format_args! at 2127. Compared run_in at 1987 and run_inactive at 2141 (both 100) and run_own_fixtures at 2188. Here the non-member ID and Source must match before the first finding is written.
- [reuses] crates/xtask/src/deps/self_test.rs:2141 - run_inactive	fn	80003..81603 | Calls report at 2175 after checking the unresolved declaration and absence of resolved edges. Compared run_in at 1987 and run_named at 2094 (both 100), run_own_fixtures at 2188 and grants/self_test.rs:302 run_in. Their prerequisites differ.
- [reuses] crates/xtask/src/deps/self_test.rs:2188 - run_own_fixtures	fn	81756..86126 | Delegates to run_named and run_inactive and calls report at 2227, 2250 and 2290. Compared run_in at 1987, run_named at 2094, run_inactive at 2141 and fuzz/manifest/self_test.rs:821 run_cases (all 96). The table, escaped key and outside dependency need their own fixture setup.
- [reuses] crates/xtask/src/deps/self_test.rs:2301 - run_xdr_fixtures	fn	86264..89265 | Calls report with format_args! at 2322 and 2380. Compared run_own_fixtures at 2188 (66), run_in at 1987 and fuzz/manifest/self_test.rs:821 run_cases. The XDR runner checks the full diagnostic and returns the count only after the final write succeeds.
- [new] crates/xtask/src/deps/self_test/tests.rs:12 - report_writes_each_line_with_a_newline	fn	237..630 | No displayed candidates. Compared routing at args/tests.rs:97, failure rendering at tests.rs:9, the full length report at length/tests.rs:111, pin output at cell/tests.rs:379 and the self-test substring check at seams/tests.rs:165. None checks the exact bytes and trailing newlines of two successive deps::self_test::report calls.
- [departure] crates/xtask/src/deps/self_test/tests.rs:25 - report_fails_when_only_the_newline_does_not_fit	fn	632..1066 | No displayed candidates. Repeats "report check-deps self-test" from deps/self_test.rs:1984 as an independent expectation so the wrong operation fails the test. The adjacent test at line 12 covers successful writes. Here only the newline exceeds the slice.
- [extends] crates/xtask/src/metadata.rs:28 impl(Workspace) shown	fn	799..925 | Extends metadata::Workspace with the two private shown helpers from pure.rs and deps/pure_source.rs and both inline conversions from deps.rs. Census::shown at seams/census.rs:253 (118) tries canonical_root first. Site::shown at 82, fuzz/manifest.rs:657, fuzz_deny.rs:124 and crates/ironafs-os/src/unix_nodump/tests/kernel.rs:284 format other data. Also compared seams.rs:2046,2097, os.rs:1133, grants.rs:170 and bans/canary.rs:173 as detailed above.
- [reuses] crates/xtask/src/metadata/tests.rs:270 - shown_keeps_nested_paths_and_leaves_outside_paths_intact	fn	11396..11966 | Uses metadata/tests.rs:11 METADATA and parse_workspace to check nested names, root equality, a sibling prefix and outside paths. The sibling at metadata/tests.rs:289 (53) checks Unix non-UTF-8 bytes.
- [reuses] crates/xtask/src/metadata/tests.rs:289 - shown_preserves_non_utf8_components_inside_and_outside_the_workspace	fn	11968..12535 | Uses metadata/tests.rs:11 METADATA and parse_workspace for non-UTF-8 components inside and outside the root. Compared the portable test at 270 (53), os/scan/tests.rs:451 which classifies Place and hooks.rs:214 hooks_directory which resolves a Git hooks path.
- [extends] crates/xtask/src/pure.rs:134 - TARGET_KINDS	const	6406..6492 | No displayed candidates. Widens pure::TARGET_KINDS to pub(crate) beside FILE_MACROS at 129 so the existing caller at 936 and deps/pure_source.rs:213 share one list. It replaces SCANNED_TARGETS. The lib and rlib match at pure/matrix.rs:133 selects compiled library artifacts only.
- [reuses] crates/xtask/src/pure.rs:789 - static_violations	fn	30479..31302 | Calls Workspace::shown at 795 for CargoConfig after read(file) on the original path. The match at pure.rs:1121 compile (40) runs Cargo for the build plan.
- [reuses] crates/xtask/src/pure.rs:819 - source_violations	fn	31680..34880 | Calls Workspace::shown at 827, 834, 841, 847, 866, 869, 873, 883, 891 and 901. Both NotNoStd paths remain and read uses the original file. Compared deps/pure_source.rs:252 text_violations (100), which follows file links for raw macro checks, and os.rs:1130 outside_violations (60), which accepts a bare root for confinement.
- [departure] crates/xtask/src/pure/tests.rs:509 - ALLOWED_TARGETS	const	18740..18830 | No displayed candidates. Repeats the five allowed literals independently of pure.rs:134 TARGET_KINDS so a wrong production list breaks both tests. The two suites share one test-only fixture following files.rs:13–14 and hooks/tests.rs:12.
- [new] crates/xtask/src/pure/tests.rs:512 - REFUSED_TARGETS	const	18886..18985 | No displayed candidates. The tests at pure/tests.rs:536 and deps/pure_source/tests.rs:348 held inline negative cases at 544, 550 and 356. Neither supplied a shared ordered list of refused kinds including future-kind for both tests.
- [reuses] crates/xtask/src/pure/tests.rs:515 - closure_checks_target_kinds	fn	18987..19637 | Uses ALLOWED_TARGETS at 509 and REFUSED_TARGETS at 512 with the local workspace and package builders to test pure::closure_violations. Compared deps/pure_source/tests.rs:322 scan_checks_target_kinds (54), which exercises the client scanner with the same inputs.
