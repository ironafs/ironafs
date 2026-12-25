<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: the planted verdict cases as independent tests

Class I. The change has no issue number yet. Implementation commit
`460585f983c14dcb079e8b81568244c899019dfb`
(tree `9c28a563b35cf6ac03fade97796a71e4b3ef1031`) on base
`6f362e30bdca93b3e8cd56534dd3977ce5a7d9e4`.

Fix round 1 is `76c3318cef28bf73493eeb1b5a494b47f48c052c`
(tree `09f422f893b0bf928e7644206092e9a56632cc01`).

Fix round 2 is `0b9437bc83eb5de46b728b080c681c085abec1a4`. The merge
`e8812c2bc8e814239659ebb7f429feb18e5413f0`
(tree `974677aa9cb70f17ff609b008cb369d1f809a09b`) joins `main` at
`a01dd6f392b1269168c7cdaf2a52fde4c07a40d6`, without a conflict. Fix round 3
changes only this record, the issue text and the pull request text.

**State.** Three review rounds have run, and their findings are settled below.
MISSING: the verification of fix round 3, verdict lines at the merged head and
their check by a second family (see [Consistency pass](#consistency-pass)),
and the full `cargo xtask check` at the final head.

## What the change does

`reuse_report_plants_enforce_verdicts` ran 50 planted cases in sequence and
reached the test runner's limit of 60 seconds in five recorded runs of the
whole test suite on a busy Mac. The cases are now in eight groups, each with its own repository,
scratch directory and test. The limit, the names of the cases and their
expected results are unchanged. What a case finds in its repository before it
starts is not: see [Starting state](#starting-state).

| Seat | Agent, served model and effort | Result |
|---|---|---|
| Implementation and fix rounds 1 to 3 | `claude-code`, `claude-opus-5-6`, the lane's default effort | The commits above |
| Round 1, code review and consistency pass (writer) | `gemini`, `gemini-4-neon-high`, high effort, through the Antigravity CLI | FAIL 0/1/2 (blocker/major/minor) at `67bebac1`; uncalibrated on IronAFS |
| Round 2, check of the verdict lines, and of the issue text | `codex`, `gpt-6.2-sol`, xhigh effort | at `e0bf3fb3`: verdict lines FAIL 0/0/5, issue text FAIL 0/4/4 |
| Round 3, verdict lines written anew, fix round 2 verified, issue and pull request texts | `gemini`, `gemini-4-neon-high`, high effort, through the Antigravity CLI | FAIL 0/3/4 at `0b9437bc`, all on the two texts; no finding on the code |

## Measurements

EXECUTED on macOS Arm64 on 2026-12-24, at `460585f9` and again at the merge
`e8812c2b`, with the same counts. The old test was built from the merge with
the files of `reuse_report` as on `main`. A wrapper in front of `git` and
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

At the merge, the self-test's tests of the old and the new code ran in turn
under nextest, with `--retries 0`, while other builds ran (load average between
25 and 33). `verdict_groups_hold_every_case_once` and the three tests that
this change leaves alone are not in the table.

| Run | Old test | Slowest new test |
|---|---|---|
| 1 | 15.1 s | 4.7 s |
| 2 | 9.7 s | 4.6 s |
| 3 | 9.5 s | 2.0 s |

At `460585f9`, with a load average between 67 and 84, the old test took 21.5,
10.6 and 10.6 seconds, and a few minutes later the slowest new test took 5.1,
5.2 and 5.7. This shows a margin. It does not prove that no load can reach the
limit. MISSING: a time on a quiet machine.

Logs are kept of 29 runs of the whole test suite on this Mac, on several
branches, that ran the old test. It took between 5.5 and 60 seconds, with a
median of 8.1. Nine runs took more than 40, and five of those reached the
limit. These numbers replace a count of 85 runs that this record gave before:
its list of runs was not kept, and it could not be made again.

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

EXECUTED again at the merge `e8812c2b`, on macOS Arm64 on 2026-12-24, with
`cargo nextest run -p xtask --retries 0 --no-tests fail` on the tests of
`reuse_report::self_test`, or as named:

| What | Result |
|---|---|
| no fault, all tests that match `reuse_report` | 55 passed |
| no fault, `cargo test -p xtask reuse_report::self_test`: all groups in one process | 12 passed |
| every group's test given the same directory name, the same command, three times | 7, 8 and 8 of the eight group tests failed |
| the same fault under nextest, which gives each test its own process | 12 passed: nextest does not see it |
| the groups of the command given one directory | the command exited 1 at `two records` |
| one wrong expected result planted in each group | all eight group tests failed; the command exited 1 and named every planted case |
| `finding` in no group; `finding` in two groups; `Edits` without a test | `verdict_groups_hold_every_case_once` failed each time |
| `reuse_report/diff.rs` changed to accept only status `A` for a record | the threshold test and the label test failed, the other 10 passed |
| no fault, `cargo xtask reuse-report --self-test` | exit 0; the line is the one in the code on `main` |
| `cargo clippy --all-targets -p xtask`, `cargo fmt --all --check`, `cargo xtask check-length` | no warnings, exit 0 |

The 50 names in `verdict_groups_hold_every_case_once` are those of the old
test on `main`, compared as sorted lists.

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

### Round 2 and fix round 2

Findings of the second family on the verdict lines, all minor:

4. **Origin: the change as first written; kind: consistency between parts.
   Fixed in fix round 2, in part refuted.** `Cases::verdicts` and
   `Cases::commits` put a complete record together again, as `Cases::sections`
   does, and `Cases::commits` wrote the stale heading inline. `record_parts`
   now returns the whole record, and the stale heading comes from `heading`.
   Refuted: sharing the set-up of the two repositories. It is one commit and
   one call of `report` in `Cases::reports` and `Cases::verdicts`, and two
   commits in `Cases::sections` and `Cases::commits`; a helper would only name
   a pair of calls. Round 3 agreed.
5. **Origin: this record; kind: consistency between parts. Fixed in fix
   round 3.** The cut counts, two line numbers in the reasons and the reason of
   `record_parts` (three findings). The counts are corrected below. The reasons
   go with the lines that a reviewer has to write anew.

On the issue text, four major and four minor:

6. **Fixed before round 3:** the two opening lines, the assertions without a
   case name, the nine cases with modified records, the comparison of each
   test's cases with its own list, the skipped optional checks, and the claim
   about every other test.
7. **Fixed in fix round 3:** distinct directories, the valid controls that the
   test in the note on scope skips, and the measured claims, which now come
   from logs that are kept. The logs hold private paths and are not attached.
8. **Refuted: a load that makes the old test time out again, as a condition of
   acceptance.** It strains a shared machine, and one load proves nothing for
   another. The criterion now compares each test with the old one under the
   same recorded load, and can fail.
9. **Refuted: a separate run of `cargo nextest list` against the groups.**
   `verdict_groups!` makes the test and the entry in `VERDICT_GROUPS` from one
   line, and `verdict_groups_hold_every_case_once` compares those entries with
   `requirement::GROUPS`. The planted group without a test failed it.

### Round 3 and fix round 3

All seven findings are on the issue text and the pull request text. No code
changed.

10. **Major; origin: the texts; kind: missing acceptance evidence. Fixed.** The
    criterion on processes and time had no result that fails. It now asks for
    fewer processes than the old test, a shorter time and the limit.
11. **Major; origin: the texts; kind: missing acceptance evidence. Fixed.** No
    criterion covered two tests that share a directory, and nextest cannot see
    it. The groups now also run in one process; the red and green runs are in
    [Evidence](#evidence).
12. **Major; origin: the texts; kind: other (evidence labels). Fixed.** The pull
    request text named no revision. The checks were run again at the merge.
13. **Four minor; origin: the texts; kind: other. Fixed.** The load, the claim
    that single cases are isolated (only groups are), the valid controls in the
    note on scope, and the platform, revision and commands in the issue text.

## Consistency pass

**These lines are out of date.** They hold for the commit named here, not for
the merged head, so `cargo xtask reuse-report --require` refuses them. A
reviewer has to write them again. The report at `e8812c2b` has the same 22
definitions. Twelve have a new position: the eleven from `record_parts` to
`Cases::edits`, and `run` in `requirement.rs`. `run` in `self_test.rs` has a new
candidate from `main`, `retries/self_test.rs:261 - run`, with a score of 80. In
`fixture.rs` the join moved `with_fresh_dir` to line 416, `test_dir` to 436,
`remove_dir` to 490 and `git` to 495.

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
- **Report** at `e8812c2b`: floor 40, cap 5. Seven definitions have no
  candidate. The highest score is 98. Candidates cut: 72 for `run` in
  `self_test.rs`, 63 for `run` in `requirement.rs`, 35 for `heading`, 4 for
  `check_group`, 3 each for `reports`, `scores`, `labels`, `sections` and
  `verdicts`, and 2 each for `commits`, `ranges` and `edits`.
- **Findings:** 2, 4 and 5 above; the code is fixed. The lines are open, as
  said above.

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
