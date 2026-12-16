<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #435, per-target fuzz allocation limits

Class P. #435 adds an optional per-target allocation limit to the fuzz
registry and sanitizer replay. Branch `issue-435`, PR #438. Base
`a14b580f7e5ed572a2010d641ad46da8fc8a33bd`. The contract is
`2e9fea1931ee2016054adcfb6419939aa8b1830e`, its fix is
`b7d75a8f503cb4808c3057949bcd8595f036ff8a`, and the implementation is
`e0fb6d8a27768a6a039d71158f8c8402ea8ab0c6`.

## What the change does

D9 specifies an optional `malloc_limit_mb` suffix on the existing
`target` row. The limit uses ASCII decimal digits, from 1 through
2,147,483,647, and has a nonempty reason. Omission uses the engine
default. One parser checks both row forms and rejects duplicate target
names. Sanitizer replay looks up the target once, checks original seed
lengths against the engine limit derived from its input-length bound,
and forwards one allocation flag for an opted-in target. It still
requires evidence that every tracked seed ran and reports engine failures
by target and digested input. The tracked registry data rows and seeds
remain unchanged.

The suffix preserves the separation between the length bound and the
per-allocation threshold. A distinct refusal names an unknown suffix key
or an invalid allocation value. The parser borrows the validated reason.
The D9 addition follows the existing length-bound list so #288 can settle
length bounds for uncapped formats. #436 owns its two targets'
registrations and its buffer probe. #75 owns scheduled adoption and the
check for a missing, different or unexpected limit.

## Pickup and contract review

INSPECTED at `a14b580f`. The pickup re-check read the D9 input-bound rules
from #245, the registry and replay from #45, ADR 0004 O30 and O47, the
engine documentation and pins, the two CI fuzz jobs, and the scopes of
#288, #436 criterion 8 and #75. It found no contradiction.

`codex:gpt-6.2-sol` at high effort wrote the contract, its fix and the
implementation through the Codex CLI. OpenAI is the author family.
`claude-code:claude-opus-5-5` supplied briefs and controller rulings.
The controller contributed no retained text to the reviewed tree. The
GLM 5.4 High contract seat is covered by the document calibration,
and the code seat by the code calibration. [GLM document calibration](2026-11-27-48-glm54-document-calibration.md)

| Seat | Effort | Round and scope | Verdict | Quota headroom |
|---|---|---|---|---|
| `glm:glm-5.4`, non-author contract reviewer | high | Initial contract, `a14b580f..2e9fea19`, review mode, 44 turns | PASS, two minors | not reported |
| `claude-code:claude-opus-5-5`, controller | not reported | Fix round 1, `2e9fea19..b7d75a8f`, scoped disposition and acceptance checks | Both minors confirmed, fixed and recorded | not reported |

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| F1, minor. Testing §5.5 point 5 used “declared input-length limit” in the preflight sentence. Under `cap N`, that wording could call for refusing the required N+1 seed. | `origin: pre-existing`, `kind: contract` | Fixed at `b7d75a8f`. The text now names the engine limit derived from the D9 bound. The controller checked that replay uses N+1 for `cap N` and N for `fixed_width N`, then compares each seed's original size with that value. |
| F2, minor. D9's single-allocation rule and the signed 32-bit range lacked evidence labels, and E44 listed the flags without specifying the facts used. | `origin: pre-existing`, `kind: contract` | Fixed at `b7d75a8f`. On 2026-12-16 UTC the controller re-read the Options section. It documents one allocation and the zero-value fallback to the RSS limit of 2048 MB by default. It leaves the option's integer type unspecified. E44 names the documented facts. D9 tags the single-allocation rule `[E44: CONFIRMED]` and gives the signed 32-bit bound its `[OWN]` reason, with the range intact. [LLVM libFuzzer Options](https://llvm.org/docs/LibFuzzer.html#options) |

The controller also checked the question about the §5.5 failure wording
against `verdict`. A missing execution report names the target and seed.
An engine failure carries the digest when the seed can be identified,
and engine output stays withheld.

EXECUTED for the contract fix. `reuse lint`, `git diff --check` and
`cargo --locked xtask check-fuzz-manifest` each exited 0. The checker
matched nine targets and 65 tracked seeds. Both D9 forms had literal tabs.
The stop rule closed the one minor-only fix round without another
non-author verification round.

## Implementation review

| Seat | Effort | Scope | Verdict | Quota headroom |
|---|---|---|---|---|
| `glm:glm-5.4`, required first reviewer | high | `a14b580f..e0fb6d8a`, review mode, tracked-only checkout, 42 turns | PASS, zero findings | not reported |
| `gemini:gemini-4-neon-high`, extra code reviewer | high | `a14b580f..e0fb6d8a`, inlined diff and repository read access at the head, 17 tool calls | PASS, zero findings (uncalibrated on IronAFS) | not reported |

The controller added the second family because registry parsing is a
refusal boundary. Both code seats inspected the implementation. Runtime
evidence came from the separate executions below.

The [workflow §3 step 8](../workflow.md#3-how-a-change-runs) whole-change
read was not triggered. The branch did not merge `main` after substantive
review began and completed one minor-only contract fix round, fewer than
the two that trigger the read.

## Command evidence

EXECUTED on macOS Arm64. The red controls ran on implementation
work-in-progress against `b7d75a8f`. The green worktree diff matches the
implementation commit `e0fb6d8a`.

| Criterion | Red | Green |
|---|---|---|
| 2, validator | With the original four-field rule in place, `cargo --locked xtask check-fuzz-manifest --self-test` exited 1. The plain rows passed and the minimum valid suffix failed with the field-count refusal on registry line 9. | The self-test exited 0. Four controls passed, including limits 1 and 2147483647, and all 76 refusals matched. The 15 new cases checked line 11 for an unknown key, partial or extra fields, missing, empty or whitespace-only reasons, signs, hexadecimal and non-ASCII digits, zero, range overflow, numeric overflow, a repeated suffix, and a duplicate target name. `cargo --locked xtask check-fuzz-manifest` exited 0 with 15 crates, five decoders, 10 sites, nine targets and 65 seeds. |
| 3, replay argv | With flag forwarding absent, `cargo test --locked -p xtask replay_passes_only_the_targets_malloc_limit` exited 101. The capped opted-in row's argv lacked `-malloc_limit_mb=7`. | The test exited 0 and compared exact argv for both `cap` and `fixed_width`, with and without the suffix. It checked the target, ordered seed arguments, separator, artifact prefix, derived maximum length and allocation flag. `cargo --locked xtask fuzz --self-test` exited 0 and covered the length preflight, missing execution evidence and failure reporting. |

EXECUTED for criterion 5. The implementer's worktree nextest run passed
2,286 tests with one skipped. The workspace doc-test run passed 80.
Workspace Clippy on all targets and the formatting check exited 0.
The implementer's aggregate run reached the staged-byte gate, and the
staged run reached the advisory step, where the read-only cache blocked
an exclusive lock. The cached advisory check passed offline. The
controller then ran `cargo --locked xtask check` on macOS Arm64 at
`e0fb6d8a` after a full clean. It exited 0, with 2,286 tests passed, one
skipped, and advisories, bans, licences and sources OK. A stale build
before the clean contained an obsolete fixture path and failed seed
replay tests in untouched crates. The clean build resolved that failure.

## O30 evidence for explicit-file enforcement

EXECUTED on evidence PR #439, on branch `evidence-435-malloc-limit`.
The experiment in the `ironafs-xdr_decode` callback made one observable
allocation of 4 MiB plus one byte on a synthetic marker seed. The seed
digest was `0f0fc62185f409fd5c72063ecddc963e2ceea256`. Both sanitizer jobs
ran `cargo --locked xtask fuzz`, using the pinned
`nightly-2026-11-01`, `cargo-fuzz` 0.13.2 and `libfuzzer-sys` 0.4.13.
The evidence PR was closed without merging.

| Case | Revision and run ID | `ubuntu-24.04` x64 | `ubuntu-24.04-arm` Arm64 |
|---|---|---|---|
| A. Plant and `malloc_limit_mb 4` | `dc0d20b16770624aaf9beb31ebf2cce9823e557a`, `49741547296` | Exit 1, target and matching digest | Exit 1, target and matching digest |
| B. Same plant, engine default | `b8bb6621454b5a510c4bc0c6600accd00d24d092`, `49742471917` | Exit 0 | Exit 0 |
| C. Limit restored, plant removed | `115389b02ce3cbf3de1ca131d158708cf96cd1f9`, `49742777625` | Exit 0, all nine target seeds ran clean | Exit 0, all nine target seeds ran clean |

In A, both hosted jobs reported the target and the same reproducer digest
while withholding engine output. In C, replay accounted for all 66
tracked seeds across nine targets on each runner. The final reviewed
tree has the original registry rows and seed set.

The direct run used a disposable Linux x64 lab VM, Ubuntu 24.04.5 LTS,
at revision `dc0d20b1`. The pins were `nightly-2026-11-01`
(`rustc 1.101.0-nightly (f9ceb4a4d 2026-10-31)`), cargo-fuzz 0.13.2
and libfuzzer-sys 0.4.13. It ran from `fuzz/` with
`cargo fuzz run ironafs-xdr_decode seeds/ironafs-xdr_decode/plant-435 -- -artifact_prefix=<artifact-dir>/ -max_len=257 -malloc_limit_mb=4`.
The expanded engine command follows, with scratch directory placeholders.

```text
target/x86_64-unknown-linux-gnu/release/ironafs-xdr_decode -artifact_prefix=<fuzz>/artifacts/ironafs-xdr_decode/ -artifact_prefix=<artifact-dir>/ -max_len=257 -malloc_limit_mb=4 seeds/ironafs-xdr_decode/plant-435
```

The direct command exited 1 and reported this line for the planted
allocation.

```text
==24420== ERROR: libFuzzer: out-of-memory (malloc(4194305))
```

## Consistency pass

Commit: e0fb6d8a27768a6a039d71158f8c8402ea8ab0c6

- [extends] crates/xtask/src/fuzz.rs:489 - replay_command	fn	18555..19244 | Extends the prior replay_command (from 18544..19091) on in_fuzz_crate (fuzz.rs:481) to take &TargetRow, derive -max_len from target.bound.engine_limit(), and append -malloc_limit_mb when declared; sole candidate fuzz.rs:418 git_ls_files runs git ls-files.
- [reuses] crates/xtask/src/fuzz.rs:517 - registered_target	fn	19395..19602 | Body calls Registry::target (registry.rs:138), the one find-by-name lookup that Registry::bound and the replay path now share, keeping the NoBound refusal local.
- [reuses] crates/xtask/src/fuzz.rs:565 - replay	fn	20894..21738 | Same flow as before over the existing within_limit, replay_command, verdict and git_digest; only the limit source moved to target.bound.engine_limit() from the passed u64.
- [reuses] crates/xtask/src/fuzz.rs:649 - replay_all	fn	24337..25811 | The loop still drives the module's own registered_target, seeds and replay; the 40-score candidates (bans.rs:1441 run, manifest.rs:713 check_bins, manifest.rs:758 check_seeds, fuzz_deny.rs:225 run) are other checks' entry points or internal stages of check-fuzz-manifest, with no replay step to call.
- [extends] crates/xtask/src/fuzz/manifest/self_test.rs:158 - CASES	const	7713..35231 | Extends this table's own prior CASES list (from 7713..29907) with the fifteen target-suffix refusal cases; the sibling CASES (bans/self_test.rs:87, bans/self_test/canary.rs:102, deps/self_test.rs:300, fuzz/self_test.rs:77, fuzz_deny/self_test.rs:48) are each check's private case list over its own Case type.
- [extends] crates/xtask/src/fuzz/manifest/self_test.rs:977 - judge	fn	35350..35883 | Widens only the change parameter from fn to impl Fn so the allocation-limit cases can pass closures capturing their row text; pure.rs:1188 and wipe.rs:239 judge build and assembly verdicts and the 40s (abi/self_test.rs:905 stage_of, cell/ca/tests.rs:220 listing, fuzz/self_test.rs:187 planted_repository) build fixtures, none judges this check.
- [extends] crates/xtask/src/fuzz/manifest/self_test.rs:1006 - run_cases	fn	36198..40050 | Extends the prior driver (from 30869..33812) with the two malloc_limit_mb clean cases; the 100-score deps/self_test.rs:1984 run_in, 2091 run_named, 2138 run_inactive, grants/self_test.rs:299 run_in and 96-score deps/self_test.rs:2185 run_own_fixtures share only the report-loop skeleton, each running its own check's cases and fixtures through its own checker, so no item is callable here.
- [new] crates/xtask/src/fuzz/registry.rs:28 - MAX_MALLOC_LIMIT_MB	const	1056..1103 | No existing constant caps an allocation limit; it mirrors the neighbouring MAX_BOUND (registry.rs:25), which keeps the different D9 length ceiling of 2^32.
- [extends] crates/xtask/src/fuzz/registry.rs:119 - TargetRow	struct	3464..3732 | Extends the existing row struct with the optional malloc_limit_mb field (omission = engine default); the length bound keeps the shared Bound type.
- [new] crates/xtask/src/fuzz/registry.rs:138 impl(Registry) target	fn	4101..4231 | No existing item finds a registry row by name: clauses.rs:2281 target_diagnostic looks up site rows for diagnostics, golden.rs:30 builds a platform triple string, cell/state/tests.rs:18 creates a fresh test directory.
- [reuses] crates/xtask/src/fuzz/registry.rs:143 impl(Registry) bound	fn	4291..4405 | Body now calls Registry::target (registry.rs:138) instead of repeating the find inline, keeping the same Option<Bound> contract for its callers (manifest.rs check_sites, check_pairs, check_bins and check_seeds, and registry/tests.rs).
- [extends] crates/xtask/src/fuzz/registry.rs:150 - Refusal	enum	4436..5435 | Extends this parser's refusal enum with TargetSuffixKey and MallocLimitValue and the widened MissingReason doc; the 40-score peer/tests/invariants.rs:28 Refusal is an unrelated validator-refusal enum for peer credentials.
- [extends] crates/xtask/src/fuzz/registry.rs:187 impl(fmt,::,Display,for,Refused) fmt	fn	5730..7960 | Extends the existing match with the TargetSuffixKey and MallocLimitValue diagnostics and the target-guarded MissingReason arm; the 100/97/91/88-score fmt impls (cell/definition.rs:281, trace.rs:373 and trace.rs:75, fit.rs:91, property.rs:710) are one-write impls for other types with nothing this impl could call.
- [reuses] crates/xtask/src/fuzz/registry.rs:287 - row	fn	9550..12618 | Each row kind still resolves through the module's parse_bound, parse_malloc_limit, classify and reason_of, now over the required/trailing split; the 42-score os/tests.rs:26 row and reuse_report/require/rows.rs:42 Rows::row build site test rows and parse report lines, different tables.
- [reuses] crates/xtask/src/fuzz/registry.rs:373 - classify	fn	12685..13175 | Keeps delegating the required-reason rule to reason_of, its signature unchanged, adding only .to_owned() now that reason_of returns a borrow; the candidates (config parser.rs:514, linux_random.rs:116, wipe/options.rs:405, workflows/policy.rs:130) classify config tokens, getrandom results, rustc argv and workflows.
- [extends] crates/xtask/src/fuzz/registry.rs:385 - reason_of	fn	13223..13438 | The one required-reason rule, its reach extended to parse_malloc_limit, now returning a borrow so classify, the site arm and the suffix parser share it and own the copy where the row is kept.
- [reuses] crates/xtask/src/fuzz/registry.rs:398 - parse_bound	fn	13583..13888 | Calls decimal_in_range(value, MAX_BOUND) (registry.rs:422) — the removed bound_value with the ceiling parameterised — keeping the same BoundValue refusal and cap/fixed_width kinds.
- [reuses] crates/xtask/src/fuzz/registry.rs:408 - parse_malloc_limit	fn	13962..14482 | Validates the value with the shared decimal_in_range under MAX_MALLOC_LIMIT_MB and the reason with reason_of; only the suffix key/field-count shape is new.
- [new] crates/xtask/src/fuzz/registry.rs:422 - decimal_in_range	fn	14533..14778 | No existing validator takes a ceiling: trace.rs:464 parse_u64 also rejects leading zeros and empty text and bounds nothing, abi.rs:515 read_type checks array-length digits mid-token-stream, os/inventory.rs:1084 adr_row reads ADR table lines; this generalises the removed bound_value so both D9 caps share one digit-and-range check.
- [reuses] crates/xtask/src/fuzz/self_test.rs:77 - CASES	const	2841..6330 | Only the no-bound case's body changed, to call registered_target (fuzz.rs:517), the lookup the real replay uses; the sibling CASES tables (bans:87, canary:102, deps:300, fuzz/manifest:158, fuzz_deny:48) belong to other checks.
- [reuses] crates/xtask/src/fuzz/self_test.rs:187 - planted_repository	fn	6946..10113 | The changed limit_of path takes the limit via registered_target and Bound::engine_limit instead of the removed engine_limit; the candidates (bans/self_test.rs:555 cargo_configs, manifest/self_test.rs:128 remove, manifest/self_test.rs:977 judge, fuzz/self_test.rs:302 run) plant cargo configs, delete planted files, judge the manifest check and drive this self-test.
- [reuses] crates/xtask/src/fuzz/self_test.rs:209 planted_repository limit_of	closure	7805..8147 | Parses each planted row with the production registry::parse and reads the limit through registered_target(...).bound.engine_limit(), the same chain replay uses.
- [reuses] crates/xtask/src/fuzz/tests.rs:213 - assert_replay_args	fn	6839..7491 | Asserts the production replay_command driven by registered_target, so the expected options come from the same registry row the real replay reads; bans/tests.rs:1071 and 1053, sched/tests.rs:24, sink.rs:18 and abi/tests.rs:364 assert unrelated commands, deadlines, sinks and compiler flags.
- [reuses] crates/xtask/src/fuzz/tests.rs:236 - replay_passes_the_xdr_message_cap_plus_one	fn	7493..7630 | Calls the shared assert_replay_args with the target's registered options; the 46-score sibling at tests.rs:241 pins a different target's cap, one target per test.
- [reuses] crates/xtask/src/fuzz/tests.rs:241 - replay_passes_the_configuration_file_cap_plus_one	fn	7632..7782 | Calls the shared assert_replay_args; the 46-score sibling at tests.rs:236 pins the XDR cap, each test keeping its own target and expected options.
- [reuses] crates/xtask/src/fuzz/tests.rs:246 - replay_passes_a_fixed_width_bound_as_is	fn	7784..7915 | Calls the shared assert_replay_args, pinning the fixed_width target's unadjusted -max_len=18.
- [reuses] crates/xtask/src/fuzz/tests.rs:251 - replay_passes_only_the_targets_malloc_limit	fn	7917..8674 | Builds its four-row registry with the production registry::parse and covers cap/fixed-width × with/without-suffix through the shared assert_replay_args.
- [reuses] crates/xtask/src/fuzz/tests.rs:274 - a_target_without_a_registered_bound_has_no_engine_limit	fn	8676..8924 | Asserts the NoBound refusal from registered_target, the renamed lookup with unchanged meaning for a target with no row.
- [reuses] crates/xtask/src/fuzz/tests.rs:325 - replay_refuses_a_seed_that_the_engine_would_truncate	fn	10324..12015 | Resolves each row once via registered_target and replays through the production replay at both seed lengths; property.rs:537 failure is an unrelated Result-to-verdict adapter.

The verdict writer was `glm:glm-5.3` at high effort in research mode.
The verifier was `gemini:gemini-4-neon-high` at high effort. Both pinned
the diff and candidate report `a14b580f..e0fb6d8a`, covered all 29
identities above including rows without candidates, and checked the
shared reader and the two removed rows and manual paths. The verifier
read the full candidate report, the diff, the verdict list and the code.

| Seat | Effort | Scope | Verdict | Quota headroom |
|---|---|---|---|---|
| `glm:glm-5.3`, verdict writer | high | `a14b580f..e0fb6d8a`, consistency-pass routing pin, research mode, tracked-only checkout, 35 turns | 29 verdicts, zero findings (uncalibrated on IronAFS for this seat) | not reported |
| `gemini:gemini-4-neon-high`, second-family verifier | high | `a14b580f..e0fb6d8a`, consistency-pass routing pin, repository read access at the head, 59 tool calls | PASS, five minors (uncalibrated on IronAFS) | not reported |

INSPECTED `cargo xtask reuse-report a14b580f..e0fb6d8a`. The floor was
40 and the cap was 5. The cap cut 165 further candidates across six
rows. It cut 6 for the manifest self-test's `CASES`, 1 for `judge`,
53 for `run_cases`, 98 for `Refused::fmt`, 6 for the replay
self-test's `CASES`, and 1 for `assert_replay_args`. Both seats
inspected the displayed candidates. The four score-100 self-test
drivers in the dependency and grants checks share the reporting pattern
with the manifest driver and each runs its own fixtures. The score-96
`run_own_fixtures` belongs to the dependency check. The score-100
`Digest` debug formatter serves a different type from the registry
diagnostics. The three candidates for `Registry::target`, at scores
40–41, supply an OS-site diagnostic, a platform triple, or a test
directory. The remaining candidates and the comparisons appear in
the verdict reasons. The final list contains 18 `[reuses]`, eight
`[extends]` and three `[new]` verdicts.

The removed free function `fuzz::engine_limit` has its lookup and
`NoBound` refusal in `registered_target` and its length derivation in
`Bound::engine_limit`. The previous callers were the replay loop, the
missing-target and seed-bound self-test paths, the argv helper and the
missing-target unit test. The preflight unit test is a new caller of
`registered_target`. The removed `bound_value` supplies the original
body of `decimal_in_range`, now shared by `parse_bound` and
`parse_malloc_limit` with separate ceilings.

The manual row in `crates/xtask/src/fuzz/manifest.rs` documents the
existing parser call and the target row's optional field. The manual
row in `fuzz/decoders.tsv` updates the header comment. The checker and
replay share `registry::parse` and the name lookup. The appendix
continues to use `parse_bound`. The seats compared the digest doubles
and replay log fixtures with their neighbours and checked that
preflight and argv derive the length through the same
`Bound::engine_limit` method.

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| C1, minor. `replay_command` was labelled `[new]`. | `origin: pre-existing` in the verdict draft, `kind: other` | Corrected to `[extends]`. The prior builder still supplies the invocation and now takes a target row and adds its optional flag. This agrees with the implementer's label. The verifier upheld `[new]` for `Registry::target`, which returns the row and has no prior whole-row accessor. |
| C2, minor. The manifest `CASES` reason counted fourteen additions. | `origin: pre-existing` in the verdict draft, `kind: other` | Corrected to fifteen. The diff has fifteen inserted `Case` entries, and the manifest self-test caught all fifteen. |
| C3, minor. The `run_cases` reason grouped `run_own_fixtures` with the score-100 candidates and described all the other drivers as using their own `judge`. | `origin: pre-existing` in the verdict draft, `kind: other` | The reason now gives the 96 score and describes the different checker and fixture paths. The candidate report and the dependency and grants driver bodies establish the distinction. |
| C4, minor. The removed-row note counted the truncation test among the former callers of `engine_limit`. | `origin: pre-existing` in the verdict draft, `kind: other` | The old test passed its length straight to `replay`. The diff shows it gained the row lookup when `replay` began taking `&TargetRow`. The removed-row account above follows those call sites. |
| C5, minor. Three `[reuses]` reasons were imprecise. | `origin: pre-existing` in the verdict draft, `kind: other` | The reasons name all four manifest callers and the tests for `Registry::bound`, the `.to_owned()` after `reason_of` in `classify`, and `check_bins` and `check_seeds` as internal manifest stages. The diff and caller sites support all three labels. |

The controller applied all five corrections to the verdict list and
its removed-row account. They changed the review record only. The
minor-only pass closed without a further round. The GLM and Gemini
code verdicts cover the substantive tree at `e0fb6d8a` and supply the
two `AI-Reviewed-by` trailers.

Written by codex:gpt-6.2-sol for the maintainer.
