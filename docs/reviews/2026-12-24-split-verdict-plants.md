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
`a01dd6f392b1269168c7cdaf2a52fde4c07a40d6`, without a conflict. Fix rounds 3
to 5 change only this record, the issue text and the pull request text.

**State.** Closed after six review rounds. The last one had only minor findings
on the wording; they are fixed, and no further round follows. The full
`cargo xtask check` on Linux x86-64 at `ece6957b` is reported in the pull
request text. Only this record changes after that commit.

## What the change does

`reuse_report_plants_enforce_verdicts` ran 50 planted cases in sequence and
reached the test runner's limit of 60 seconds in four recorded full checks on
a busy Mac. The cases are now in eight groups, each with its own repository,
scratch directory and test. The limit, the names of the cases and their
expected results are unchanged. What a case finds in its repository before it
starts is not: see [Starting state](#starting-state).

| Seat | Agent, served model and effort | Result |
|---|---|---|
| Implementation and fix rounds 1 to 5 | `claude-code`, `claude-opus-5-6`, the lane's default effort | The commits above |
| Round 1, code review and consistency pass (writer) | `gemini`, `gemini-4-neon-high`, high effort, through the Antigravity CLI | FAIL 0/1/2 (blocker/major/minor) at `67bebac1`; uncalibrated on IronAFS |
| Round 2, check of the verdict lines, and of the issue text | `codex`, `gpt-6.2-sol`, xhigh effort | at `e0bf3fb3`: verdict lines FAIL 0/0/5, issue text FAIL 0/4/4 |
| Round 3, verdict lines written anew, fix round 2 verified, issue and pull request texts | `gemini`, `gemini-4-neon-high`, high effort, through the Antigravity CLI | FAIL 0/3/4 at `0b9437bc`, all on the two texts; no finding on the code |
| Round 4, verdict lines at the merged head, fix round 3 verified, the whole change and its texts | `gemini`, `gemini-4-neon-high`, high effort, through the Antigravity CLI | PASS 0/0/0 at `663c6abf`, in two seats; it found the three refutations sound and no case lost in the split; uncalibrated on IronAFS |
| Round 5, second family: the verdict lines, the split, the issue and pull request texts | `codex`, `gpt-6.2-sol`, xhigh effort | FAIL 0/1/4 at `7482e699`, 22 of 22 lines checked; the split keeps all 50 cases; no finding on the code |
| Round 6, second family: fix round 4 verified | `codex`, `gpt-6.2-sol`, xhigh effort | FAIL 0/0/3 at `ece6957b`, all on wording; it confirmed the line of `record_parts`, the timing texts and the evidence of the planted faults |

## Measurements

EXECUTED on macOS Arm64 on 2026-12-24, at `460585f9` and again at the merge
`e8812c2b`, with the same counts. For the runs at the merge, the old test was
built from the tree of `e8812c2b` with `crates/xtask/src/reuse_report` restored
from `a01dd6f3`, and the new tests from `e8812c2b` as it is. A wrapper in front
of `git` and `cargo` counted the processes.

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
25 and 33). The table compares the old test with the eight group tests listed
above. The new `verdict_groups_hold_every_case_once`, which starts no process,
and the three tests that this change leaves alone ran too and are not compared.

| Run | Old test | Slowest of the eight group tests |
|---|---|---|
| 1 | 15.1 s | 4.7 s |
| 2 | 9.7 s | 4.6 s |
| 3 | 9.5 s | 2.0 s |

At `460585f9`, with a load average between 67 and 84, the old test took 21.5,
10.6 and 10.6 seconds, and a few minutes later the slowest group test took 5.1,
5.2 and 5.7. This shows a margin. It does not prove that no load can reach the
limit. MISSING: a time on a quiet machine.

The old test in earlier runs of the full `cargo xtask check` on macOS Arm64, on
2026-12-24, on other branches. INSPECTED in the logs, and in the review records
of #477, #76 and #98:

| Revision | Old test | Outcome of the check |
|---|---|---|
| `410435ce`, first run | ended at 60 s | failed on this test alone |
| `410435ce`, second run | ended at 60 s | failed on this test alone |
| `410435ce`, third run | 56.4 s | passed |
| `7cc9da3c`, first run | ended at 60 s | failed on this test alone |
| `7cc9da3c`, second run | 56.8 s | passed |
| `76e19a52` | ended at 60 s | failed on this test alone |
| `76e866a2` | 46 s | passed |
| `0a8ea7fb` | 10 s | passed |

The log line of the second run at `7cc9da3c`, whose record gives no time:
`PASS [  56.777s] (2674/2674) xtask reuse_report::self_test::tests::reuse_report_plants_enforce_verdicts`.

The table is a part of the known full checks, not all of them. Totals
over more runs that this record gave before are taken out, because those runs
cannot all be tied to a revision.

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
| one wrong expected result planted in each group | at `7482e699`, eight changed expectations hit eleven cases: all eight group tests failed, each on its planted cases; see [below](#one-planted-fault-in-each-group) |
| `finding` in no group; `finding` in two groups; `Edits` without a test | `verdict_groups_hold_every_case_once` failed each time |
| `reuse_report/diff.rs` changed to accept only status `A` for a record | the threshold test and the label test failed, the other 10 passed |
| no fault, `cargo xtask reuse-report --self-test` | exit 0; the line is the one in the code on `main` |
| `cargo clippy --all-targets -p xtask`, `cargo fmt --all --check`, `cargo xtask check-length` | no warnings, exit 0 |

The 50 names in `verdict_groups_hold_every_case_once` are those of the old
test on `main`, compared as sorted lists.

### One planted fault in each group

EXECUTED on macOS Arm64 on 2026-12-24, at `7482e699`, whose code is that of
`e8812c2b`. In `self_test/requirement.rs` one expected result in each group was
replaced by `PLANTED`, all eight at once. The eight changes hit eleven cases,
because the four cases of `Labels` share one expected result. The command

`cargo nextest run -p xtask --retries 0 --no-tests fail --no-fail-fast reuse_report::self_test`

exited 100, with 8 failed and 4 passed. Each of the eight failed on the last
assertion of `check_group`, which compares the list of failures with an empty
one. So the set-up had succeeded and the names of the cases that ran were
right. The lists held only these entries (commit ids shortened to `..`):

| Test | Its failure text |
|---|---|
| `ranges_ask_for_verdicts_on_definitions_only` | `only removals: expected Ok("PLANTED"), got Ok("reuse-report --require: ..: no verdicts required\n")` |
| `an_edited_item_keeps_its_origin` | `edit beside unchanged item: expected Ok("PLANTED"), got Ok("reuse-report --require: ..: 1 verdict\n")` |
| `doctored_reports_are_refused` | `malformed score: expected PLANTED, got reuse-report found 1 violations:\n  invalid report row 2 after legend` |
| `records_without_a_valid_section_are_refused` | `abbreviated commit: expected Err("PLANTED"), got Err(Rules { check: "reuse-report", violations: ["docs/reviews/pass.md:2: expected Commit: followed by 40 lowercase hex digits"] })` |
| `records_without_exact_verdicts_are_refused` | `unknown label: expected Err("PLANTED"), got Err(Rules { check: "reuse-report", violations: ["docs/reviews/pass.md:3: invalid verdict label"] })` |
| `records_must_be_current_at_the_head` | `changed merge base: expected Err("PLANTED"), got Err(Rules { check: "reuse-report", violations: ["stale merge base ..: crates/alpha/src/lib.rs differs at .."] })` |
| `a_new_verdict_is_refused_from_the_threshold_up` | `below threshold: expected Ok("PLANTED"), got Ok("reuse-report --require: ..: 7 verdicts\n")` |
| `other_labels_are_accepted_at_the_threshold` | `reuses: expected Ok("PLANTED"), got Ok("reuse-report --require: ..: 7 verdicts\n")`, and the same for `extends`, `departure` and `finding` |

With the same faults, `cargo xtask reuse-report --self-test` exited 1 and named
the same eleven cases. The faults were removed again.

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

### Round 5 and fix round 4

One finding is on a verdict line, the others on the texts. No code changed.

14. **Major; origin: the texts; kind: missing acceptance evidence. Fixed.** The
    criterion and this record counted failed tests, which a failed set-up could
    also give. Each group's failure text is now recorded, and the issue asks for
    the planted case on the intended assertion.
15. **Minor; origin: the texts; kind: other. Fixed.** The texts now name the
    eight group tests as what was timed, and the sources of the old test.
16. **Minor; origin: the texts; kind: other (evidence labels). Fixed.** The
    totals over earlier runs had no revisions. A table of the runs with a known
    revision replaces them, and the times of the `abi` test are taken out.
17. **Minor; origin: the issue text; kind: other. Fixed.** It said that a busy
    machine slows every process start, which was not measured. It now gives the
    number of processes and that they run in sequence.
18. **Minor; origin: the verdict list; kind: consistency between parts. Fixed.**
    The reason of `record_parts` said that `heading` gets `FIRST` and `SECOND`.
    It gets `code`.

### Round 6, fix round 5 and closing

Three minor findings; origin: the texts; kind: other. All fixed, no code
changed:

19. Eight changed expectations hit eleven cases, and the table of evidence did
    not name `7482e699` for that run.
20. The table of earlier full checks is a part of the known ones, and the time
    of 56.8 seconds needed its log line.
21. The issue text said that the test's time is the sum of its processes'
    times. It now says that they run one after another and took about 11 of the
    16 seconds of the counted run.

Closing: only minor findings were left. They are fixed and recorded, and the
review stops here.

## Consistency pass

Commit: e8812c2bc8e814239659ebb7f429feb18e5413f0

- **Writer:** `gemini:gemini-4-neon-high`. It wrote the lines anew in round 4,
  on the report from `a01dd6f3` to the commit above, which has 22 definitions,
  19 added and 3 changed. The lines of round 1 are replaced.
- **Verifier:** `codex:gpt-6.2-sol`, xhigh effort. It checked 22 of 22 lines
  at `7482e699` in round 5, where 21 held, and the corrected one at `ece6957b`
  in round 6, where it holds.
- **One line is corrected by the author** after the verifier's finding:
  `record_parts`. Its label stays, and its reason is new.
- **Report:** floor 40, cap 5. Seven definitions have no candidate. The highest
  score is 98. Candidates cut: 72 for `run` in `self_test.rs`, 63 for `run` in
  `requirement.rs`, 35 for `heading`, 4 for `check_group`, 3 each for `reports`,
  `scores`, `labels`, `sections` and `verdicts`, and 2 each for `commits`,
  `ranges` and `edits`.
- **Findings:** 2, 4, 5 and 18 above; all are fixed.

- [reuses] crates/xtask/src/reuse_report/self_test.rs:526 - run	fn	18445..19308 | Calls fixture::with_fresh_dir (crates/xtask/src/fixture.rs:416) instead of manual fresh_dir and remove_dir, matching fuzz_deny/self_test.rs:116 - run, grants/self_test.rs:295 - run, pure/self_test.rs:775 - run and deps/self_test.rs:3417 - run, and iterates requirement::GROUPS calling requirement::run beside planted and historical. Compared report candidates fuzz_deny/self_test.rs:116 - run and :120 - run_in, fuzz/self_test.rs:302 - run, length/self_test.rs:92 - run and retries/self_test.rs:261 - run (72 lower-scoring hits cut), which drive other checks.
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:18 - UPSTREAM	const	733..777 | Shared planted source constant extracted from requirement::run for Cases::sections and Cases::commits (no report candidates). Compared neighbouring fixture constants FIRST, SECOND, STRANGER and PAIR in requirement.rs:14-17 and BASE and NEW in reuse_report/self_test.rs:23,40; no equivalent constant exists.
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:41 - Group	enum	1766..2362 | Eight-variant enum naming the independent verdict self-test groups dispatched by requirement::run (no report candidates). Compared crates/ironafs-crypto/tests/it/wycheproof.rs:41 - Group (a Wycheproof vector struct) and Cases in requirement.rs:95; no equivalent enum exists.
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:61 - GROUPS	const	2404..2603 | Fixed eight-element Group list iterated by reuse_report/self_test.rs:526 - run and checked by verdict_groups_hold_every_case_once. Compared report candidates crates/ironafs-crypto/tests/it/wycheproof.rs:48 - GROUPS and crates/xtask/src/os/contract.rs:126 - GROUPS, which share only the constant name and hold Wycheproof MAC ranges and target-triple groups.
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:74 - Scored	struct	2694..2784 | Holds the planted base and code commits and early and late verdict records returned by Cases::scored for Cases::scores and Cases::labels (no report candidates). Compared Cases in requirement.rs:95 and Entries in reuse_report/self_test.rs:106; no equivalent struct exists.
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:81 - heading	fn	2786..2875 | Formats the Consistency pass section header and Commit line shared by record_parts, Cases::scored, Cases::commits and Cases::edits. Compared report candidates ironafs-config/src/cell_name/tests.rs:54 - name, ironafs-config/tests/it/syntax.rs:209 - quote, ironafs-crypto/tests/it/support.rs:147 - read_vector_file, ironafs-events/src/field/tests.rs:18 - escaped and ironafs-test-support/src/property.rs:732 - regression_test_name (35 cut, signature-only matches), plus require/record.rs:19 - heading (a parser) and require/record/tests.rs:10 (builds variable-level headings with trailing hashes).
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:87 - record_parts	fn	2995..3309 | Calls heading (requirement.rs:81) with its own argument code, formats the FIRST and SECOND verdict lines separately, and returns the heading, the two lines and the three joined as the full record, for Cases::sections, Cases::verdicts and Cases::commits (no report candidates). Compared Cases::scored (requirement.rs:203), which builds a seven-verdict split fixture for SCORES.
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:146 impl(Cases,<,'_,>) reports	fn	5219..7462 | Calls Cases::change (requirement.rs:103), super::report and Cases::check_reports (requirement.rs:121) to run the nine doctored-report refusal cases previously in Cases::doctored. Compared sibling Cases methods verdicts, check_reports, sections, ranges and edits (3 lower-scoring hits cut).
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:203 impl(Cases,<,'_,>) scored	fn	7599..9071 | Calls fixture::write_file (including planting RECORD and OTHER at base so verdicts modify them), Cases::change (requirement.rs:103) and heading (requirement.rs:81) to build the shared Scored fixture for Cases::scores and Cases::labels. Compared report candidates ironafs-fuse/src/reply.rs:690 - InitReply::new, ironafs-vfs/src/capability.rs:260 - Mint::caller and :279 - Mint::handle, and os/self_test.rs:60 - replace_compiled, which only construct unrelated structs.
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:235 impl(Cases,<,'_,>) scores	fn	9077..11541 | Calls Cases::scored (requirement.rs:203), super::report, Cases::tops (requirement.rs:328), Cases::check_reports (requirement.rs:121), fixture::write_file, Cases::change (requirement.rs:103) and Cases::check (requirement.rs:108) for the six threshold score cases after moving label-acceptance cases to Cases::labels. Compared sibling Cases methods labels, ranges, edits, verdicts and commits (3 lower-scoring hits cut).
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:305 impl(Cases,<,'_,>) labels	fn	11547..12355 | Calls Cases::scored (requirement.rs:203), fixture::write_file, Cases::change (requirement.rs:103) and Cases::check (requirement.rs:108) for the four non-[new] threshold-label cases split out of Cases::scores. Compared sibling Cases methods scores, commits, ranges, edits and sections (3 lower-scoring hits cut).
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:377 impl(Cases,<,'_,>) refuse	fn	14139..14482 | Calls Cases::change (requirement.rs:103) and Cases::check (requirement.rs:108) in a loop over planted refusal records for Cases::sections and Cases::verdicts. Compared report candidates ironafs-sim/src/model/fs.rs:292 - FileServer::refuse, ironafs-sim/src/model/vl.rs:63 - VlDb::refuse and cell/machine.rs:257 - refuse, which share only the function name.
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:390 impl(Cases,<,'_,>) sections	fn	14488..15928 | Calls Cases::change (requirement.rs:103), record_parts (requirement.rs:87) and Cases::refuse (requirement.rs:377) for the six section and Commit-line refusal cases split from removed Cases::refusals. Compared sibling Cases methods verdicts, reports, commits, ranges and scores (3 lower-scoring hits cut).
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:433 impl(Cases,<,'_,>) verdicts	fn	15934..17585 | Calls Cases::change (requirement.rs:103), record_parts (requirement.rs:87), super::report and Cases::refuse (requirement.rs:377) for the seven verdict-line refusal cases split from removed Cases::refusals. Compared sibling Cases methods reports, sections, scores, edits and ranges (3 lower-scoring hits cut).
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:482 impl(Cases,<,'_,>) commits	fn	17591..19740 | Calls Cases::change (requirement.rs:103), record_parts (requirement.rs:87), heading (requirement.rs:81), commit_with_parents, fixture::write_file and Cases::check (requirement.rs:108) for the nine commit-history and split-record cases split from removed Cases::records. Compared sibling Cases methods ranges, edits, sections, labels and scores (2 lower-scoring hits cut).
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:523 impl(Cases,<,'_,>) ranges	fn	19746..21479 | Calls Cases::change (requirement.rs:103), Cases::check (requirement.rs:108), fixture::write_file, commit, super::report and Cases::check_reports (requirement.rs:121) for the seven range and scope cases moved out of requirement::run. Compared sibling Cases methods edits, scores, commits, reports and verdicts (2 lower-scoring hits cut).
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:578 impl(Cases,<,'_,>) edits	fn	21485..22763 | Calls Cases::change (requirement.rs:103), super::report, Cases::check_reports (requirement.rs:121), heading (requirement.rs:81) and Cases::check (requirement.rs:108) for the two edited-origin cases moved out of requirement::run. Compared sibling Cases methods ranges, commits, scores, verdicts and reports (2 lower-scoring hits cut).
- [extends] crates/xtask/src/reuse_report/self_test/requirement.rs:618 - run	fn	22832..23846 | Extends requirement::run to accept Group and dispatch one group method in a fresh sha1 git fixture, reusing Fixture::add_crate, Fixture::write, fixture::git (crates/xtask/src/fixture.rs:495) and commit. Compared report candidates deps/self_test.rs:1296 - run_purpose_fixtures, seams.rs:2118 - run, length/self_test.rs:92 - run, ironafs-sim/src/sched.rs:421 - run and ironafs-sim/src/supervisor.rs:78 - run (63 lower-scoring hits cut).
- [reuses] crates/xtask/src/reuse_report/self_test/tests.rs:56 - check_group	fn	2145..2587 | Calls fixture::test_dir (crates/xtask/src/fixture.rs:436), requirement::run (requirement.rs:618) and fixture::remove_dir (crates/xtask/src/fixture.rs:490) to run one group with no #[cfg] platform gate (requires git supporting --object-format=sha1 and cargo metadata). Compared seams/tests.rs:572 - workspace_check_reports_exact_written_implementations, reuse_report/self_test/tests.rs:10,216, abi/tests.rs:1397,1450 and cell/state/tests.rs:309 (4 lower-scoring hits cut).
- [new] crates/xtask/src/reuse_report/self_test/tests.rs:70 verdict_groups! VERDICT_GROUPS	const	2824..2901 | Macro-generated table pairing each listed Group with its expected case slice from the same invocation that defines the eight tests (no report candidates). Compared requirement::GROUPS (requirement.rs:61, groups only without case lists) and crates/ironafs-config/src/cell_name/tests.rs:14 - ERRORS (unrelated error-variant list).
- [reuses] crates/xtask/src/reuse_report/self_test/tests.rs:73 verdict_groups! $test	fn	2925..3024 | Macro-generated #[test] wrapper calling check_group (self_test/tests.rs:56) for each of the eight listed verdict_groups! entries, inheriting its git and cargo metadata requirements with no #[cfg] platform gate (no report candidates). Compared sibling tests report_reads_sha256_commits_and_blobs and worktree_reports_strong_matches_and_unchanged_callers in self_test/tests.rs:10,216.
- [new] crates/xtask/src/reuse_report/self_test/tests.rs:150 - verdict_groups_hold_every_case_once	fn	4908..6680 | In-memory unit test with no #[cfg] platform gate comparing VERDICT_GROUPS against requirement::GROUPS in order and comparing the sorted flattened case list against the 50 expected case names from removed reuse_report_plants_enforce_verdicts (no report candidates). Compared crates/ironafs-events/src/limit/tests.rs:184 - every_variants_index_is_in_range_and_matches_all (which uses an exhaustive match on enum variants, unlike this check) and sibling tests in self_test/tests.rs.
