<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: the planted verdict cases as independent tests

Class I. The change has no issue number yet. Implementation commit
`460585f983c14dcb079e8b81568244c899019dfb`
(tree `9c28a563b35cf6ac03fade97796a71e4b3ef1031`) on base
`6f362e30bdca93b3e8cd56534dd3977ce5a7d9e4`.

Fix round 1 is `76c3318cef28bf73493eeb1b5a494b47f48c052c`
(tree `09f422f893b0bf928e7644206092e9a56632cc01`).

**State.** One review seat has run, and its findings are fixed. MISSING: the
verification of fix round 1, the second family's check of the verdict lines
and the full `cargo xtask check` at the final head.

## What the change does

`reuse_report_plants_enforce_verdicts` ran 50 planted cases in sequence and
reached the test runner's limit of 60 seconds in at least three full checks
on a busy Mac. The cases are now in eight groups, each with its own repository,
scratch directory and test. The limit, the names of the cases and their
expected results are unchanged. What a case finds in its repository before it
starts is not: see [Starting state](#starting-state).

| Seat | Agent, served model and effort | Result |
|---|---|---|
| Implementation and fix round 1 | `claude-code`, `claude-opus-5-6`, the lane's default effort | Implemented the two commits above |
| Round 1, code review and consistency pass (writer) | `gemini`, `gemini-4-neon-high`, high effort, through the Antigravity CLI | FAIL 0/1/2 (blocker/major/minor) at `67bebac1`; uncalibrated on IronAFS |

## Measurements

EXECUTED on macOS Arm64 on 2026-12-24, at `460585f9`. Fix round 1 adds file
writes to two groups and starts no process (INSPECTED). A wrapper in front of `git` and
`cargo` counted the processes.

| Test | Git | `cargo metadata` |
|---|---|---|
| Before: `reuse_report_plants_enforce_verdicts` | 782 | 94 |
| `records_must_be_current_at_the_head` | 188 | 18 |
| `records_without_exact_verdicts_are_refused` | 144 | 16 |
| `a_new_verdict_is_refused_from_the_threshold_up` | 127 | 14 |
| `records_without_a_valid_section_are_refused` | 112 | 12 |
| `ranges_ask_for_verdicts_on_definitions_only` | 100 | 16 |
| `other_labels_are_accepted_at_the_threshold` | 90 | 8 |
| `an_edited_item_keeps_its_origin` | 47 | 6 |
| `doctored_reports_are_refused` | 32 | 6 |

`cargo metadata` took about 37 ms and each Git command about 10 ms, 11 of
the 16 seconds of the counted run. Only a few of these processes are set-up.
The rest belong to the check under test, so none was removed.

Other builds ran on the machine, with a load average between 67 and 84. The
old test alone took 21.5, 10.6 and 10.6 seconds. A few minutes later the
slowest new test took 5.1, 5.2 and 5.7 seconds, with all of the self-test's
tests running side by side. MISSING: a time on a quiet machine.

In 85 recorded runs of the old test on this machine the times were between
3.3 and 60 seconds, with a median of 10.7. Fourteen took more than 40, and
three of those reached the limit.

## Evidence

EXECUTED at `460585f9`; the runs of fix round 1 are under
[Fix round 1](#fix-round-1).

| What | Result |
|---|---|
| `cargo clippy --all-targets -p xtask` | no warnings |
| `cargo nextest run -p xtask --retries 0 --no-tests fail reuse_report` | 55 passed, one reported as leaky (`sections_preserve_identity_and_stop_at_a_peer_or_parent`, not changed here) |
| `cargo fmt --all --check`, `cargo xtask check-length`, `reuse lint` | exit 0 |
| `cargo xtask reuse-report --self-test` | exit 0, the same line as before |
| one wrong expected result planted in each group | all eight group tests failed; the command exited 1 and named the planted cases |
| the case `finding` taken out of its group's list | `verdict_groups_hold_every_case_once` and the group's test failed |
| the case `finding` also listed in a second group | the same completeness test and the second group's test failed |
| the group `Edits` without a test, its cases taken off the full list | `verdict_groups_hold_every_case_once` failed |

Each planted fault was removed again before the commit.

## Starting state

Each group starts from a clean repository. Before, a case could find files
that an earlier case had left in the working tree. For nine cases that decided
what they checked: `below threshold`, `at threshold`, `above threshold`,
`test constant`, `sibling methods`, `reuses`, `extends`, `departure` and
`finding`. Two review records left by earlier cases were committed into their
base, so their verdicts came in modified records (Git status `M`). As first
split, the records were new (status `A`), and no test covered a modified one.
This record said that every input was unchanged, which was wrong.

Since fix round 1 `Cases::scored` plants both records at the base, so the nine
cases modify them again. The earlier text is now a fixed line and not what an
earlier case left. The names and expected results of all 50 cases are as before.

## Reuse

`cargo xtask reuse-report --worktree HEAD` ran on the base with the change
in the working tree, and again on the commit's range with the same rows; for fix
round 1 it ran on the working tree and on the whole range. The
report's floor is 40 and its cap five. No added or changed definition has a match that scores
100 or more. The highest score is 98, for `self_test.rs` `run` against the
`run` of `fuzz_deny/self_test.rs`, another check's entry point: both now call
`fixture::with_fresh_dir`. The callers were
traced by hand: `self_test::run` is called by `reuse_report::run` only, and
`requirement::run` by `self_test::run` and `check_group`. `Cases::scores` is
called by `requirement::run` only. The many other
callers in the report call different functions named `run`.

## Findings

1. **Major; origin: the change as first written; kind: missing mechanism (a
   test). Fixed in round 1.** The split lost the coverage of a modified review
   record, and this record and the pull request text said that the inputs were
   unchanged. The author confirmed it in the old and the new code. The two
   groups plant the records again, without a new case, and the texts are
   corrected.
2. **Minor; origin: the change as first written; kind: consistency between
   parts. Fixed in round 1.** `self_test::run` repeated the steps of
   `fixture::with_fresh_dir`, and `Cases::edits` wrote the section heading
   inline beside the new helper `heading`. Both call the helper now.
3. **Minor; origin: the change as first written; kind: other (the texts).
   Fixed in round 1.** This record lacked the implementer's effort and the
   caller of `Cases::scores`. The pull request text did not use `Closes`, and
   its time for the old test did not match the recorded runs. The issue draft
   carried its labels in the text and had no evidence labels.

### Fix round 1

`76c3318c` for the code; the texts are in the commit that adds this section.
EXECUTED on macOS Arm64 on 2026-12-24:

| What | Result |
|---|---|
| `reuse_report/diff.rs` changed to accept only status `A` for a record, tests as at `67bebac1` | all 12 self-test tests passed: the gap |
| the same fault, tests with the fix | `a_new_verdict_is_refused_from_the_threshold_up` and `other_labels_are_accepted_at_the_threshold` failed with `no added or modified docs/reviews/*.md record`; the other 10 passed |
| fault removed, `cargo nextest run -p xtask --retries 0 --no-tests fail reuse_report` | 55 passed |
| `cargo xtask reuse-report --self-test` | exit 0, the same line as before |
| `cargo clippy --all-targets -p xtask`, `cargo fmt --all --check`, `cargo xtask check-length` | no warnings, exit 0 |

## Consistency pass

Commit: 76c3318cef28bf73493eeb1b5a494b47f48c052c

- **Writer:** `gemini:gemini-4-neon-high`, in round 1, on the report from
  `6f362e30` to `67bebac1`. It wrote all 22 lines.
- **After fix round 1** the report was made again, on the commit above. It has
  the same 22 definitions, 19 added and 3 changed. Positions are taken from it.
- **Six lines are changed by the author** and have had no further check:
  - `run` in `self_test.rs`: `[finding]` is now `[extends]`, with a new reason;
  - `Cases::edits`: `[finding]` is now `[reuses]`, with a new reason;
  - `Cases::scored`: the reason names the two records at the base;
  - `heading`: the reason names its third caller, `Cases::edits`;
  - `Cases::sections` and `Cases::verdicts`: only the line number of
    `Cases::refuse` in the reason.
- **Verifier:** MISSING. A second family checks all 22 lines.
- **Report:** floor 40, cap 5. Seven definitions have no candidate. The highest
  score is 98.
- **Findings:** finding 2 above, on two lines; fixed. None is open.

- [extends] crates/xtask/src/reuse_report/self_test.rs:526 - run	fn	18445..19308 | Extends reuse_report self_test::run to iterate requirement::GROUPS inside fixture::with_fresh_dir (crates/xtask/src/fixture.rs:403), as fuzz_deny/self_test.rs:116 - run and deps/self_test.rs:3417 - run do; compared also fuzz/self_test.rs:302 - run, fuzz_deny/self_test.rs:120 - run_in, length/self_test.rs:92 - run and bans/self_test.rs:309 - run (distinct checks).
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:18 - UPSTREAM	const	733..777 | Extracts the upstream fixture source previously inlined in requirement::run; compared neighbouring constants PAIR, FIRST, SECOND and STRANGER in requirement.rs:12-17, no equivalent constant exists.
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:41 - Group	enum	1766..2362 | Names the eight independent verdict-case groups for requirement::run; compared crates/ironafs-crypto/tests/it/wycheproof.rs:41 - Group (crypto vector struct) and requirement.rs items, no equivalent enum exists.
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:61 - GROUPS	const	2404..2603 | Lists all eight Group variants for self_test::run and verdict_groups_hold_every_case_once; compared crates/ironafs-crypto/tests/it/wycheproof.rs:48 - GROUPS and crates/xtask/src/os/contract.rs:126 - GROUPS, which hold unrelated crypto and target-triple tables.
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:74 - Scored	struct	2694..2784 | Holds base/code commits and early/late records shared by Cases::scores and Cases::labels; compared requirement.rs types (Cases), no equivalent struct exists.
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:81 - heading	fn	2786..2875 | Formats the Consistency pass section header for record_parts, Cases::scored and Cases::edits; compared cell_name/tests.rs:54 - name, syntax.rs:209 - quote, support.rs:147 - read_vector_file, field/tests.rs:18 - escaped, property.rs:732 - regression_test_name and require/record.rs:19 - heading (parser, not formatter), no equivalent formatter exists.
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:87 - record_parts	fn	2974..3199 | Calls heading (requirement.rs:81) with FIRST and SECOND to share the PAIR record parts across Cases::sections, Cases::verdicts and Cases::commits instead of repeating the old Cases::records setup.
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:146 impl(Cases,<,'_,>) reports	fn	5109..7352 | Replaces removed Cases::doctored by calling Cases::change, self_test::report and Cases::check_reports (requirement.rs:104,121) for the 9 doctored-report cases; compared sibling group methods verdicts, sections, edits and ranges.
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:203 impl(Cases,<,'_,>) scored	fn	7489..8961 | Extracts shared threshold fixture setup from Cases::scores, calling fixture::write_file (also for the two records that exist at the base), Cases::change and heading (requirement.rs:81) for Cases::scores and Cases::labels; compared unrelated constructors reply.rs:690, capability.rs:260,279 and os/self_test.rs:60.
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:235 impl(Cases,<,'_,>) scores	fn	8967..11431 | Calls extracted Cases::scored (requirement.rs:203), self_test::report, Cases::tops, Cases::check_reports, Cases::change and Cases::check for the 6 threshold cases after moving the 4 non-[new] label cases to Cases::labels; compared labels, ranges, edits, verdicts and commits.
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:305 impl(Cases,<,'_,>) labels	fn	11437..12245 | Split from Cases::scores, calling Cases::scored (requirement.rs:203), fixture::write_file, Cases::change and Cases::check for the 4 non-[new] threshold-label cases; compared scores, commits, ranges, edits and sections.
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:377 impl(Cases,<,'_,>) refuse	fn	14029..14372 | Extracts the refusal loop from removed Cases::refusals, calling Cases::change and Cases::check for Cases::sections and Cases::verdicts; compared unrelated model/fs.rs:292, model/vl.rs:63 and cell/machine.rs:257 - refuse.
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:390 impl(Cases,<,'_,>) sections	fn	14378..15873 | Split from removed Cases::refusals, calling Cases::change, record_parts (requirement.rs:87) and Cases::refuse (requirement.rs:377) for the 6 section/commit-line refusal cases; compared verdicts, reports, commits, ranges and scores.
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:434 impl(Cases,<,'_,>) verdicts	fn	15879..17585 | Split from removed Cases::refusals, calling Cases::change, record_parts (requirement.rs:87), self_test::report and Cases::refuse (requirement.rs:377) for the 7 verdict-format refusal cases; compared reports, sections, scores, edits and ranges.
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:484 impl(Cases,<,'_,>) commits	fn	17591..19854 | Split from removed Cases::records, calling Cases::change, record_parts (requirement.rs:87), commit_with_parents, fixture::write_file and Cases::check for the 9 commit-freshness and split-record cases; compared edits, ranges, labels, sections and scores.
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:530 impl(Cases,<,'_,>) ranges	fn	19860..21593 | Extracts the 7 scope/range cases from requirement::run, calling Cases::change, Cases::check, self_test::report and Cases::check_reports; compared edits, scores, commits, reports and verdicts.
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:585 impl(Cases,<,'_,>) edits	fn	21599..22877 | Extracts the 2 edit-origin cases from requirement::run, calling Cases::change, self_test::report, Cases::check_reports, Cases::check and heading (requirement.rs:81); compared ranges, commits, scores, reports and verdicts.
- [extends] crates/xtask/src/reuse_report/self_test/requirement.rs:625 - run	fn	22946..23960 | Extends requirement::run to accept Group and dispatch to one Cases method in an isolated fixture repository; compared deps/self_test.rs:1296, seams.rs:2118, length/self_test.rs:92, sched.rs:421 and supervisor.rs:78, which run unrelated checks or simulation loops.
- [reuses] crates/xtask/src/reuse_report/self_test/tests.rs:56 - check_group	fn	2145..2587 | Calls fixture::test_dir, requirement::run and fixture::remove_dir matching sibling self_test/tests.rs:10 and 216; compared seams/tests.rs:572, abi/tests.rs:1397,1450 and cell/state/tests.rs:309.
- [new] crates/xtask/src/reuse_report/self_test/tests.rs:70 verdict_groups! VERDICT_GROUPS	const	2824..2901 | Maps each Group to its expected case slice from the same macro invocation that generates the tests; compared requirement::GROUPS (requirement.rs:61), which lists only groups without case expectations.
- [reuses] crates/xtask/src/reuse_report/self_test/tests.rs:73 verdict_groups! $test	fn	2925..3024 | Macro-generated #[test] wrapper delegating directly to check_group (self_test/tests.rs:56) for each entry in verdict_groups!.
- [new] crates/xtask/src/reuse_report/self_test/tests.rs:150 - verdict_groups_hold_every_case_once	fn	4908..6680 | Keeps the 50 expected case names from removed reuse_report_plants_enforce_verdicts and checks VERDICT_GROUPS against requirement::GROUPS and the sorted 50-name list; compared sibling tests in self_test/tests.rs, no equivalent completeness check exists.

Written by claude-code:claude-opus-5-6.
